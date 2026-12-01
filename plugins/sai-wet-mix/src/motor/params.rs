// ---------------------------------------------------------------------------
// Brush parameters
// ---------------------------------------------------------------------------
/// A pressure curve: points from 0 to 1 across (the pen's pressure), 0 to 1 up (what a control
/// makes of it), straight between them. Without points, the pressure as it came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    pub points: Vec<(f32, f32)>,
}

impl Curve {
    /// A point's place as text, held to two places so the panel's JSON stays short.
    pub fn point_text(v: f32) -> String {
        format!("{:.2}", v.clamp(0.0, 1.0))
    }

    /// A curve that stands at one: the setting does not follow the pressure at all.
    pub fn flat() -> Curve {
        Curve { points: vec![(0.0, 1.0), (1.0, 1.0)] }
    }

    /// A curve that leans backwards: full at a light pen, falling to `end` at a heavy one (a wet
    /// brush's dilution does this: a light touch washes, a heavy one lays). SAI keeps them level
    /// — the mixing follows the brush over the paint, not the hand's pressure — and a curve the
    /// user draws can bend any of them.
    pub fn backwards(end: f32) -> Curve {
        Curve { points: vec![(0.0, 1.0), (1.0, end.clamp(0.0, 1.0))] }
    }

    pub fn eval(&self, p: f32) -> f32 {
        if self.points.is_empty() {
            return p.clamp(0.0, 1.0);
        }
        let p = p.clamp(0.0, 1.0);
        let mut last = (0.0_f32, self.points[0].1);
        for &(x, y) in &self.points {
            if p <= x {
                let (x0, y0) = last;
                let t = if x > x0 { (p - x0) / (x - x0) } else { 0.0 };
                return y0 + (y - y0) * t.clamp(0.0, 1.0);
            }
            last = (x, y);
        }
        last.1
    }

    /// The curve from `key = value` text: `0:1.0, 0.5:0.9, 1:0.6`.
    fn from_text(value: &str) -> Option<Curve> {
        let mut points = Vec::new();
        for part in value.split(',') {
            let (x, y) = part.trim().split_once(':')?;
            points.push((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?));
        }
        if points.len() < 2 {
            return None;
        }
        Some(Curve { points })
    }

    /// The curve's points, held to 0..1 across and up, rising across, at most 16 of them.
    pub fn tidy(mut points: Vec<(f32, f32)>) -> Curve {
        points.retain(|(x, y)| x.is_finite() && y.is_finite());
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.dedup_by(|a, b| (a.0 - b.0).abs() < 0.001);
        points.truncate(16);
        let points =
            points.into_iter().map(|(x, y)| (unit(x), unit(y))).collect::<Vec<_>>();
        if points.len() < 2 {
            return Curve { points: Vec::new() };
        }
        Curve { points }
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.push(self.points.len().min(255) as u8);
        for &(x, y) in &self.points {
            out.push((x * 255.0 + 0.5) as u8);
            out.push((y * 255.0 + 0.5) as u8);
        }
    }

    fn read(bytes: &mut impl Iterator<Item = u8>) -> Curve {
        let mut points = Vec::new();
        let n = bytes.next().unwrap_or(0).min(16) as usize;
        for _ in 0..n {
            let (x, y) = match (bytes.next(), bytes.next()) {
                (Some(x), Some(y)) => (f32::from(x) / 255.0, f32::from(y) / 255.0),
                _ => break,
            };
            points.push((x, y));
        }
        Curve { points }
    }
}
/// What a brush of the motor is set to, as its data keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// The brush's size at full pressure, canvas pixels of diameter (the size slider's own, where
    /// the app's goes by, is handed to a stroke as it begins).
    pub size: f32,
    /// How small a light pen's dab stays, 0..1 of the size.
    pub min_size: f32,
    /// How much ink a full-pressure dab carries, 0..1.
    pub density: f32,
    /// How much ink a light pen's dab carries at the least, 0..1.
    pub min_density: f32,
    /// The edge of the dab: 0 soft all the way in, 1 hard at the rim.
    pub hardness: f32,
    /// How much paint the bristles pick up from the canvas, 0..1, as the pressure curve bends it.
    pub blending: f32,
    /// How watery the paint lays, 0..1, as the pressure curve bends it.
    pub dilution: f32,
    /// How long the brush holds what it has picked up before the foreground colour takes over,
    /// 0..1, as the pressure curve bends it.
    pub persistence: f32,
    /// How much the stroke's path is smoothed (the studio's stabiliser, 0..10).
    pub stabilizer: f32,
    /// How strongly the paper's tooth bites into the dab, 0..1.
    pub grain: f32,
    /// How much its dabs drag the paint under them, 0..1: 0 mixes pigment alone, 1 smears like a
    /// wet brush. What it drags is softened by `blur`.
    pub drag: f32,
    /// How much what a dragging dab picks up is blurred, 0..1.
    pub blur: f32,
    /// 0 normal, 1 vivid, 2 multiply.
    pub paint_mode: u8,
    /// Whether it takes paint away.
    pub eraser: bool,
    /// Whether its strokes keep their paint with the layer between strokes, wet, so the strokes
    /// after meet it (only where it drags: a brush that mixes pigment alone dries as it lays).
    pub keep_wet: bool,
    /// How many questions of what lies under a dab it asks: 1 its middle alone, 3 its middle and
    /// its two sides along the stroke.
    pub taps: u8,
    /// Whether the stroke's opacity is capped at the dab's ink (as SAI's density caps a stroke),
    /// rather than each dab building over the last towards the opacity slider.
    pub capped: bool,
    /// How much of its own ink a dab lays, over what the stroke's opacity slider says: the
    /// brush's own opacity, 0..1.
    pub opacity: f32,
    /// How far the mixes lean away from grey, as a chroma multiplier: 1 the mix as it comes, 1.2
    /// a fifth past itself, 2 twice as strong, 0 dulled to grey.
    pub saturation: f32,
    /// How much a mix keeps the brush's own lightness, 0..1: 0 the mix's as it comes, 1 the
    /// brush's lightness whatever it mixed with.
    pub lightness: f32,
    /// Blending, dilution and persistence, each bent by the pen's pressure.
    pub curves: [Curve; 3],
    /// The dab's tip as a picture (its grey, how much it paints: the app's straight greys, 255
    /// painting), in place of the hardness profile — a tip the user picked. None: the profile.
    pub tip: Option<(u32, u32, Vec<u8>)>,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            size: 34.0,
            min_size: 0.15,
            density: 0.78,
            min_density: 0.10,
            hardness: 0.45,
            blending: 0.65,
            dilution: 0.35,
            persistence: 0.72,
            stabilizer: 4.0,
            grain: 0.18,
            drag: 0.0,
            blur: 0.0,
            paint_mode: 0,
            eraser: false,
            keep_wet: false,
            taps: 1,
            capped: false,
            opacity: 1.0,
            saturation: 1.0,
            lightness: 0.0,
            tip: None,
            curves: [Curve::flat(), Curve::flat(), Curve::flat()],
        }
    }
}

impl Params {
    /// The brush's data (see [`Params::write`]) as parameters; none if it isn't one. Version 1's
    /// brushes read with none of the newer settings, as they always drew. What is out of range is
    /// taken to its edge.
    pub fn read(bytes: &[u8]) -> Option<Params> {
        let after = bytes.strip_prefix(MAGIC)?;
        let (&version, after) = after.split_first()?;
        if version > 5 {
            return None;
        }
        let (reals, tail_from) = match version {
            1 => (10, 40),
            5 => (15, 60),
            _ => (12, 48),
        };
        let mut reals = vec![0.0_f32; reals];
        let (words, tail) = after.split_at(tail_from);
        let mut words = words.iter().copied();
        for v in &mut reals {
            let word: [u8; 4] = [words.next()?, words.next()?, words.next()?, words.next()?];
            *v = f32::from_le_bytes(word);
        }
        if reals.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let mut reals = reals.into_iter();
        let mut next = || reals.next().unwrap_or(0.0);
        let size = next();
        let min_size = next();
        let density = next();
        let min_density = next();
        let hardness = next();
        let blending = next();
        let dilution = next();
        let persistence = next();
        let stabilizer = next();
        let grain = next();
        // the first version's brushes carry none of the wet settings: they take the all-rounder's,
        // a quarter of a drag and the blur a third, so they paint as the wet ones do
        let (drag, blur) = if version >= 2 { (next(), next()) } else { (0.25, 0.3) };
        // the brush's own opacity, and the colour's corrections
        let (opacity, saturation, lightness) = match version {
            5 => (next().clamp(0.0, 1.0), next().clamp(0.0, 2.0), next().clamp(0.0, 1.0)),
            _ => (1.0, 1.0, 0.0),
        };
        let mut tail = tail.iter().copied();
        let mut next_byte = || tail.next().unwrap_or(0);
        let paint_mode = next_byte();
        let eraser = next_byte();
        let (keep_wet, taps, capped) = match version {
            1 => (false, 1, false),
            2 => (next_byte() != 0, next_byte().clamp(1, 3), false),
            _ => (next_byte() != 0, next_byte().clamp(1, 3), next_byte() != 0),
        };
        let curves = match version {
            1 => [Curve::flat(), Curve::flat(), Curve::flat()],
            _ => [Curve::read(&mut tail), Curve::read(&mut tail), Curve::read(&mut tail)],
        };
        let tip = if version < 4 {
            // (a version 3 write carried a tip, and read never took it: the picked tips were
            // written and lost. Version 4's and 5's read.)
            None
        } else {
            let has = tail.next().unwrap_or(0) != 0;
            if !has {
                None
            } else {
                let mut word = |_i: usize| -> u32 {
                    u32::from_le_bytes([
                        tail.next().unwrap_or(0),
                        tail.next().unwrap_or(0),
                        tail.next().unwrap_or(0),
                        tail.next().unwrap_or(0),
                    ])
                };
                let (width, height) = (word(0), word(1));
                let side = width.clamp(1, 2048) as usize;
                let side_y = height.clamp(1, 2048) as usize;
                let pixels = tail.take(side * side_y).collect();
                Some((width.min(2048), height.min(2048), pixels))
            }
        };
        Some(Params {
            size: size.max(1.0),
            min_size: unit(min_size),
            density: unit(density),
            min_density: unit(min_density),
            hardness: unit(hardness),
            blending: unit(blending),
            dilution: unit(dilution),
            persistence: unit(persistence),
            stabilizer: stabilizer.clamp(0.0, 10.0),
            grain: unit(grain),
            drag: unit(drag),
            blur: unit(blur),
            paint_mode: paint_mode.min(2),
            eraser: eraser != 0,
            keep_wet,
            taps,
            capped,
            opacity,
            saturation,
            lightness,
            curves,
            tip,
        })
    }

    /// The brush's data as it is kept with it (`Engine/Data.bin` of its folder).
    pub fn write(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.push(5);
        for v in [
            self.size,
            self.min_size,
            self.density,
            self.min_density,
            self.hardness,
            self.blending,
            self.dilution,
            self.persistence,
            self.stabilizer,
            self.grain,
            self.drag,
            self.blur,
            self.opacity,
            self.saturation,
            self.lightness,
        ] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes.push(self.paint_mode);
        bytes.push(u8::from(self.eraser));
        bytes.push(u8::from(self.keep_wet));
        bytes.push(self.taps.clamp(1, 3));
        bytes.push(u8::from(self.capped));
        for curve in &self.curves {
            curve.write(&mut bytes);
        }
        // the tip picture, if the user picked one
        bytes.push(u8::from(self.tip.is_some()));
        if let Some((width, height, pixels)) = &self.tip {
            bytes.extend_from_slice(&width.to_le_bytes());
            bytes.extend_from_slice(&height.to_le_bytes());
            bytes.extend_from_slice(pixels);
        }
        bytes
    }
}
/// The magic a brush's data and a `.saimix` file's binary brush begin with; a version byte follows.
pub const MAGIC: &[u8; 6] = b"SAIMIX";

fn unit(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// Which of a brush's three curves a key names.
fn curve_at(key: &str) -> Option<usize> {
    if key.starts_with("blending") {
        Some(0)
    } else if key.starts_with("dilution") {
        Some(1)
    } else if key.starts_with("persistence") {
        Some(2)
    } else {
        None
    }
}

/// The brush's data from a `.saimix` file's section: `key = value` lines. What is missing stays as
/// the defaults say, what is out of range is taken to its edge.
pub fn data_from_text(section: &[(String, String)]) -> Vec<u8> {
    let mut p = Params { ..Params::default() };
    let value = |key: &str| -> Option<f32> {
        section.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v.trim().parse::<f32>().ok())
    };
    let word = |key: &str| -> Option<u8> {
        section.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| {
            let v = v.trim();
            if v.eq_ignore_ascii_case("normal") {
                Some(0)
            } else if v.eq_ignore_ascii_case("vivid") {
                Some(1)
            } else if v.eq_ignore_ascii_case("multiply") {
                Some(2)
            } else {
                v.parse::<f32>().ok().map(|v| v as u8)
            }
        })
    };
    let yes = |key: &str| -> Option<bool> {
        section.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| {
            let v = v.trim().to_ascii_lowercase();
            v == "1" || v == "true" || v == "yes" || v == "on"
        })
    };
    if let Some(v) = value("size") {
        p.size = v.max(1.0);
    }
    if let Some(v) = value("min_size").or_else(|| value("minsize")) {
        p.min_size = unit(v);
    }
    if let Some(v) = value("density") {
        p.density = unit(v);
    }
    if let Some(v) = value("min_density").or_else(|| value("mindensity")) {
        p.min_density = unit(v);
    }
    if let Some(v) = value("hardness").or_else(|| value("softness").map(|v| 1.0 - v)) {
        p.hardness = unit(v);
    }
    if let Some(v) = value("blending") {
        p.blending = unit(v);
    }
    if let Some(v) = value("dilution") {
        p.dilution = unit(v);
    }
    if let Some(v) = value("persistence") {
        p.persistence = unit(v);
    }
    if let Some(v) = value("stabilizer") {
        p.stabilizer = v.clamp(0.0, 10.0);
    }
    if let Some(v) = value("grain").or_else(|| value("grain_strength")) {
        p.grain = unit(v);
    }
    if let Some(v) = value("drag") {
        p.drag = unit(v);
    }
    if let Some(v) = value("blur") {
        p.blur = unit(v);
    }
    if let Some(v) = word("paint_mode").or_else(|| word("paintmode")) {
        p.paint_mode = v.min(2);
    }
    if let Some(v) = yes("eraser") {
        p.eraser = v;
    }
    if let Some(v) = yes("keep_wet").or_else(|| yes("keepwet")) {
        p.keep_wet = v;
    }
    if let Some(v) = yes("capped").or_else(|| yes("cap_density")) {
        p.capped = v;
    }
    if let Some(v) = value("taps") {
        p.taps = v.clamp(1.0, 3.0) as u8;
    }
    if let Some(v) = value("opacity") {
        p.opacity = v.clamp(0.0, 1.0);
    }
    if let Some(v) = value("saturation").or_else(|| value("chroma")) {
        p.saturation = v.clamp(0.0, 2.0);
    }
    if let Some(v) = value("lightness") {
        p.lightness = v.clamp(0.0, 1.0);
    }
    for (key, value) in section {
        if let Some(at) = curve_at(key)
            && let Some(curve) = Curve::from_text(value)
        {
            p.curves[at] = Curve::tidy(curve.points);
        }
    }
    p.write()
}
/// The brushes a `.saimix` file holds: each section's name and its data (the same bytes a brush's
/// `Engine/Data.bin` keeps).
pub fn read_saimix(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let mut brushes = Vec::new();
    let mut name = String::new();
    let mut section: Vec<(String, String)> = Vec::new();
    let flush = |name: &str, section: &mut Vec<(String, String)>, brushes: &mut Vec<(String, Vec<u8>)>| {
        if !section.is_empty() {
            let name = if name.trim().is_empty() { "Brush".to_owned() } else { name.trim().to_owned() };
            brushes.push((name, data_from_text(section)));
            section.clear();
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            flush(&name, &mut section, &mut brushes);
            name = inner.trim().to_owned();
        } else if let Some((key, value)) = line.split_once('=') {
            section.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    flush(&name, &mut section, &mut brushes);
    brushes
}
