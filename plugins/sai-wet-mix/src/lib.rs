//! SAI wet mix, a plugin for ProCraft: a brush engine (the app's `brush_engines`) that draws
//! Paint Tool SAI-style wet-mix brushes the way the studio page draws them
//! (`sai_style_wet_mix_brush_motor_studio.html`). The app hands it each stroke's input and lays
//! the dabs it answers on the GPU.
//!
//! - Importing: a `.saimix` brush file (text, `key = value` in a `[Name]` section a brush) read
//!   into brushes whose data is the motor's parameters. See the `motor` module.
//! - Loading: the data read again, and how the brush looks to the app: its tip (the hardness
//!   profile), its texture (the paper's tooth), whether it erases, its blend mode, and how big a
//!   square of its layer's colours under where a stroke starts it wants.
//! - Drawing: the wet mixer itself — the reservoir, the blending, the dilution and the
//!   persistence, the pressure-mapped size and density, the stabiliser and the spline — dab by
//!   dab, each asking the colours under where it lands. See the `motor` module.

pub mod appdata;
pub mod motor;
mod rec;
mod studio;

use std::cell::RefCell;
use std::rc::Rc;

use motor::{Params, Stroke};
use rec::{fields, f32_of, f32s, u32_of, u64_of};

/// What it holds between calls: what the app hands over and takes back, the brushes it has read by
/// the app's ids for them (the latest last), the strokes being drawn, and its studio while it is
/// open.
#[derive(Default)]
struct State {
    input: Vec<u8>,
    /// A curve row's points, for the next `procraft_panel_points`.
    points: Vec<u8>,
    output: Vec<u8>,
    brushes: Vec<(u64, Rc<Params>)>,
    strokes: Vec<(i32, Stroke)>,
    next_stroke: i32,
    studio: studio::Studio,
    /// The file the app hands over, by the control's place in the manifest.
    files: Vec<Vec<u8>>,
    /// A tip picture picked and waiting for the brush it is to go into: applied when the studio
    /// of a brush of the motor's opens (the brush data is only writable then, or while the brush
    /// in use is one of the motor's).
    pending_tip: Option<(u32, u32, Vec<u8>)>,
}

/// How many brushes it keeps read, and strokes open at once.
const BRUSHES_KEPT: usize = 24;
const MOST_STROKES: usize = 16;

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

/// Where `len` bytes go for the next call.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_in(len: i32) -> i32 {
    with(|s| {
        s.input.clear();
        s.input.resize(usize::try_from(len).unwrap_or(0), 0);
        s.input.as_mut_ptr() as i32
    })
}

/// Where the last answer is.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_out() -> i32 {
    with(|s| s.output.as_ptr() as i32)
}

/// A brush file (a record of its name and bytes): the brushes made of it, as a record; its length.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_import(_engine: i32, len: i32) -> i32 {
    with(|s| {
        let input = s.input.get(..usize::try_from(len).unwrap_or(0)).unwrap_or_default();
        let (mut name, mut bytes) = (String::new(), &[][..]);
        for (id, value) in fields(input) {
            match id {
                1 => name = String::from_utf8_lossy(value).into_owned(),
                2 => bytes = value,
                _ => {}
            }
        }
        let mut out = rec::Record::new();
        // a binary brush of its own, or a text file of sections
        let brushes = if bytes.starts_with(motor::MAGIC) {
            Params::read(bytes).map(|_| vec![(clean_name(&name), bytes.to_vec())]).unwrap_or_default()
        } else {
            motor::read_saimix(bytes)
        };
        for (name, data) in brushes {
            let mut made = rec::Record::new();
            made.field(1, name.as_bytes()).field(2, &data);
            out.field(1, &made.bytes());
        }
        s.output = out.bytes();
        s.output.len() as i32
    })
}

/// The brush's name, as the file's is: the ending and the folder gone, empty names Brush.
fn clean_name(name: &str) -> String {
    let stem = name.rsplit_once('/').map_or(name, |(_, s)| s).rsplit_once('.').map_or(name, |(s, _)| s);
    let stem = stem.trim();
    if stem.is_empty() { "Brush".to_owned() } else { stem.chars().take(256).collect() }
}

/// A brush (a record of the app's id for it, its data, and whether the app holds its look): read,
/// kept, and how it looks (nothing if the app holds that); its length, or -1 if it isn't one this
/// engine draws.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_load(_engine: i32, len: i32) -> i32 {
    with(|s| {
        let input = s.input.get(..usize::try_from(len).unwrap_or(0)).unwrap_or_default();
        let (mut id, mut data, mut look_held) = (None, &[][..], false);
        for (field, value) in fields(input) {
            match field {
                1 => id = u64_of(value),
                2 => data = value,
                3 => look_held = value.first() == Some(&1),
                _ => {}
            }
        }
        let Some(p) = Params::read(data) else { return -1 };
        let look = if look_held { Vec::new() } else { motor::look(&p) };
        if let Some(id) = id {
            s.brushes.retain(|(i, _)| *i != id);
            s.brushes.push((id, Rc::new(p)));
            let over = s.brushes.len().saturating_sub(BRUSHES_KEPT);
            s.brushes.drain(..over);
        }
        s.output = look;
        s.output.len() as i32
    })
}

/// A stroke starts (a record of the brush's id, colours, size and seed): its number, or -1 if its
/// brush isn't read yet.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_begin(len: i32) -> i32 {
    with(|s| {
        let input = s.input.get(..usize::try_from(len).unwrap_or(0)).unwrap_or_default();
        let (mut id, mut under) = (None, None);
        let (mut colour, mut secondary) = ([0.0_f32; 3], [1.0_f32; 3]);
        let (mut diameter, mut start_diameter, mut opacity, mut turn) = (1.0_f32, 1.0_f32, 1.0_f32, 0.0_f32);
        let (mut tool, mut pointer, mut seed) = (0_u8, 0_u8, 1_u32);
        for (field, value) in fields(input) {
            let three = |v: &[u8]| {
                let f = f32s(v);
                (f.len() >= 3).then(|| [f[0], f[1], f[2]].map(|c| if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 }))
            };
            match field {
                1 => id = u64_of(value),
                2 => colour = three(value).unwrap_or(colour),
                3 => secondary = three(value).unwrap_or(secondary),
                4 => diameter = f32_of(value).unwrap_or(1.0),
                5 => opacity = f32_of(value).unwrap_or(1.0),
                6 => tool = value.first().copied().unwrap_or(0),
                7 => pointer = value.first().copied().unwrap_or(0),
                8 => seed = u32_of(value).unwrap_or(1),
                9 => turn = f32_of(value).unwrap_or(0.0),
                10 => start_diameter = f32_of(value).unwrap_or(1.0),
                11 => under = motor::Under::read(value),
                12 => {}
                _ => {}
            }
        }
        let Some(p) = id.and_then(|id| s.brushes.iter().find(|(i, _)| *i == id)).map(|(_, p)| Rc::clone(p)) else {
            return -1;
        };
        let number = s.next_stroke;
        s.next_stroke = s.next_stroke.wrapping_add(1).max(0);
        // a stroke the app let go of long ago goes
        if s.strokes.len() >= MOST_STROKES {
            s.strokes.remove(0);
        }
        // the size it lays at: the slider's, held to the brush's own (the app keeps its brush's
        // size in its data for this)
        let _ = (start_diameter, turn, seed, secondary);
        s.strokes.push((number, Stroke::new((*p).clone(), colour, opacity, diameter.max(1.0), tool, pointer, under)));
        number
    })
}

/// Samples of stroke `stroke` (32 bytes each): the dabs they lay, at out; how many.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_add(stroke: i32, len: i32) -> i32 {
    with(|s| {
        let input = s.input.get(..usize::try_from(len).unwrap_or(0)).unwrap_or_default();
        let samples: Vec<[f32; 7]> = input
            .as_chunks::<32>()
            .0
            .iter()
            .map(|b| {
                let f = f32s(&b[..24]);
                let ms = f64::from_le_bytes(b[24..32].try_into().unwrap_or([0; 8])) as f32;
                [f[0], f[1], f[2], f[3], f[4], f[5], ms]
            })
            .collect();
        let State { strokes, output, .. } = s;
        output.clear();
        let Some((_, open)) = strokes.iter_mut().find(|(n, _)| *n == stroke) else { return 0 };
        open.add(&samples);
        let dabs = std::mem::take(&mut open.out);
        for d in &dabs {
            d.write(output);
        }
        dabs.len() as i32
    })
}

/// The colours under the dabs stroke `stroke` asked about (four f32 each, premultiplied, in
/// order), told before its next samples.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_under(stroke: i32, len: i32) -> i32 {
    with(|s| {
        let input = s.input.get(..usize::try_from(len).unwrap_or(0)).unwrap_or_default();
        let told: Vec<[f32; 4]> = input
            .as_chunks::<16>()
            .0
            .iter()
            .map(|b| {
                let f = f32s(b);
                [f[0], f[1], f[2], f[3]].map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 })
            })
            .collect();
        if let Some((_, open)) = s.strokes.iter_mut().find(|(n, _)| *n == stroke) {
            open.told(&told);
        }
        0
    })
}

/// Stroke `stroke` ends: its last dabs (most are laid as their samples come).
#[unsafe(no_mangle)]
pub extern "C" fn procraft_brush_end(stroke: i32) -> i32 {
    with(|s| {
        let State { strokes, output, .. } = s;
        output.clear();
        let mut laid = 0;
        if let Some((_, open)) = strokes.iter_mut().find(|(n, _)| *n == stroke) {
            open.finish();
            let dabs = std::mem::take(&mut open.out);
            for d in &dabs {
                d.write(output);
            }
            laid = dabs.len() as i32;
        }
        strokes.retain(|(n, _)| *n != stroke);
        laid
    })
}

/// The action: the SAI wet mix brush studio, on the brush the app hands over.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_action(_index: i32) -> i32 {
    with(|s| s.studio.open(&mut s.pending_tip));
    0
}

/// A touch on the studio's panel.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_panel_event(row: i32, value: f32) -> i32 {
    with(|s| s.studio.touched(usize::try_from(row).unwrap_or(usize::MAX), value, &mut s.pending_tip));
    0
}

/// Where `len` bytes go for the next call: a curve row's points, told whole.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_panel_in(len: i32) -> i32 {
    with(|s| {
        s.points.clear();
        let n = usize::try_from(len).unwrap_or(0);
        s.points.resize(n, 0);
        s.points.as_mut_ptr() as i32
    })
}

/// A curve row `row` of the studio's panel touched with its whole curve (f32s, x and y flat),
/// read from where `procraft_panel_in` pointed.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_panel_points(row: i32) -> i32 {
    with(|s| {
        let points: Vec<f32> = s
            .points
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .filter(|f| f.is_finite())
            .collect();
        s.studio.curve_touched(usize::try_from(row).unwrap_or(usize::MAX), &points, &mut s.pending_tip);
        0
    })
}

/// A control's value, by its place in the manifest, as it starts and as it changes: the tip
/// picture's file is 1 while a file is picked and 0 while none is.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_control(index: i32, value: f32) {
    with(|s| {
        // (the tip's file arrives by `procraft_file`; a picked file let go here leaves the brush's
        // tip as it was)
        let _ = (index, value, s);
    });
}

/// Where `len` bytes of the file of control `index` go for the next call.
#[unsafe(no_mangle)]
pub extern "C" fn procraft_file_buffer(index: i32, len: i32) -> i32 {
    with(|s| {
        let at = usize::try_from(index).unwrap_or(usize::MAX);
        while s.files.len() <= at {
            s.files.push(Vec::new());
        }
        s.files[at].clear();
        s.files[at].resize(usize::try_from(len).unwrap_or(0), 0);
        s.files[at].as_mut_ptr() as i32
    })
}

/// The file of control `index`, `len` bytes (0: let go). A picture picked for the tip: decoded
/// and held for the brush the studio next edits (the brush's data is only writable while the
/// studio is open or the brush in use is one of the motor's, and the session the writes go by is
/// only set while those calls run).
#[unsafe(no_mangle)]
pub extern "C" fn procraft_file(index: i32, len: i32) -> i32 {
    with(|s| {
        let at = usize::try_from(index).unwrap_or(usize::MAX);
        let Some(file) = s.files.get_mut(at) else { return 0 };
        file.truncate(usize::try_from(len).unwrap_or(0));
        if file.is_empty() {
            return 0;
        }
        // the picture as the app decoded it: RGBA, straight, rows from the top
        let Some((width, height, rgba)) = appdata::decode_image(file) else { return 0 };
        let grey: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|[r, g, b, a]| {
                let paint = u32::from(*a);
                // its grey as it paints: the luma the picture shows, held by its alpha
                let luma = (u32::from(*r) * 299 + u32::from(*g) * 587 + u32::from(*b) * 114) / 1000;
                ((luma * paint + 127) / 255).min(255) as u8
            })
            .collect();
        s.pending_tip = Some((width.min(2048), height.min(2048), grey));
        0
    })
}
