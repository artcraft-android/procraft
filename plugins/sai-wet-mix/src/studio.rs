//! The SAI wet mix brush studio: a panel of the plugin's own (the app's `panel` permission) showing
//! a brush of the motor's settings as the studio page names them — how much ink a dab carries and
//! how small a light pen's dab stays, the dab's edge, how much paint the bristles pick up, how
//! watery it lays and how long it holds what it has picked up, how much the path is smoothed and
//! how the tooth bites, how much it drags the paint under it and how softly, and the paint mode.
//! The app opens it in place of its own brush studio for a brush this plugin's engine made; each
//! change is written back to the brush (the app's `brush.data` permission) and draws from the next
//! stroke on.

use crate::appdata::{read_data, write_data};
use crate::motor::Params;

#[cfg(target_arch = "wasm32")]
mod app {
    #[link(wasm_import_module = "procraft")]
    unsafe extern "C" {
        pub fn show_panel(at: i32, len: i32) -> i32;
        pub fn close_panel();
    }
}

fn show(json: &str) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        app::show_panel(json.as_ptr() as i32, json.len() as i32);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = json;
}

fn close() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        app::close_panel();
    }
}

/// What a touch on a row does.
#[derive(Clone, Debug, PartialEq)]
enum Does {
    /// The row shows and changes nothing.
    Nothing,
    /// One of the brush's settings, by its place in the studio's list.
    Set(Field),
    /// The brush as it was when the studio opened.
    Reset,
}

/// A setting of the brush, by its place in the data's order.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Field {
    MinSize,
    Density,
    MinDensity,
    Hardness,
    Blending,
    Dilution,
    Persistence,
    Stabilizer,
    Grain,
    Drag,
    Blur,
    PaintMode,
    Eraser,
    KeepWet,
    Taps,
    Capped,
    Opacity,
    Saturation,
    Lightness,
    BlendingCurve,
    DilutionCurve,
    PersistenceCurve,
}

/// The studio, while it is open.
#[derive(Default)]
pub struct Studio {
    brush: Option<Params>,
    original: Option<Vec<u8>>,
    rows: Vec<Does>,
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn number(v: f32) -> String {
    if v.fract() == 0.0 && v.abs() < 1_000_000.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// The value a 0..1 setting shows at: as a percentage.
fn per(v: f32) -> f32 {
    v * 100.0
}

/// A tip picture waiting goes into the brush the studio edits: its data read, the tip set, and
/// the data written back. None of it without a brush of the motor's to edit.
fn apply_tip(pending: &mut Option<(u32, u32, Vec<u8>)>) {
    let Some((width, height, grey)) = pending.take() else { return };
    let Some(data) = read_data() else {
        *pending = Some((width, height, grey));
        return;
    };
    let Some(mut p) = Params::read(&data) else {
        *pending = Some((width, height, grey));
        return;
    };
    p.tip = Some((width, height, grey));
    write_data(&p.write());
}

impl Studio {
    /// The studio opens, on the brush the app hands over.
    pub fn open(&mut self, pending: &mut Option<(u32, u32, Vec<u8>)>) {
        apply_tip(pending);
        let Some(data) = read_data() else {
            self.brush = None;
            self.show_text("Pick a brush that the SAI wet mix engine draws, then open its studio.");
            return;
        };
        if self.original.as_ref().is_none_or(|kept| kept != &data) {
            self.original = Some(data.clone());
        }
        self.brush = Params::read(&data);
        self.show();
    }

    /// The studio's panel, as the brush now is: four sections of its own, SAI Ink, SAI Wet, SAI
    /// Path and SAI Colour, all shown at once (the apps scroll a panel's list).
    fn show(&mut self) {
        let Some(p) = self.brush.clone() else { return };
        let mut rows = Vec::new();
        self.rows.clear();

        let section = |rows: &mut Vec<String>, self_rows: &mut Vec<Does>, text: &str| {
            self_rows.push(Does::Nothing);
            rows.push(format!(r#"{{ "type": "text", "text": {} }}"#, quoted(text)));
        };
        let text = section;
        let push = |rows: &mut Vec<String>, self_rows: &mut Vec<Does>, row: String, does: Does| {
            self_rows.push(does);
            rows.push(row);
        };

        let percent = |rows: &mut Vec<String>, self_rows: &mut Vec<Does>, field: Field, label: &str, value: f32| {
            push(
                rows,
                self_rows,
                format!(
                    r#"{{ "type": "slider", "label": {}, "least": 0, "most": 100, "step": 1, "value": {}, "unit": " %" }}"#,
                    quoted(label),
                    number(per(value))
                ),
                Does::Set(field),
            );
        };
        let curve_row = |rows: &mut Vec<String>, self_rows: &mut Vec<Does>, field: Field, label: &str, curve: &crate::motor::Curve| {
            // a curve the file said nothing of shows level: what the studio keeps is what it shows
            let points = if curve.points.is_empty() { vec![(0.0_f32, 1.0), (1.0, 1.0)] } else { curve.points.clone() };
            let mut line = format!(
                r#"{{ "type": "curve", "label": {}, "points": ["#,
                quoted(label)
            );
            for (at, (x, y)) in points.iter().enumerate() {
                if at > 0 {
                    line.push_str(", ");
                }
                line.push_str(&format!("{}, {}", crate::motor::Curve::point_text(*x), crate::motor::Curve::point_text(*y)));
            }
            line.push_str("] }");
            push(rows, self_rows, line, Does::Set(field));
        };
        let choice = |rows: &mut Vec<String>, self_rows: &mut Vec<Does>, field: Field, label: &str, options: [&str; 2], chosen: usize| {
            push(
                rows,
                self_rows,
                format!(
                    r#"{{ "type": "choice", "label": {}, "options": [{}, {}], "chosen": {} }}"#,
                    quoted(label),
                    quoted(options[0]),
                    quoted(options[1]),
                    chosen.min(1)
                ),
                Does::Set(field),
            );
        };
        let reset = |rows: &mut Vec<String>, self_rows: &mut Vec<Does>| {
            push(
                rows,
                self_rows,
                r#"{ "type": "button", "label": "Back to the brush as it was" }"#.to_owned(),
                Does::Reset,
            );
        };

        // SAI Ink: what a dab lays and how its edge stands
        section(&mut rows, &mut self.rows, "SAI Ink — what a dab lays, and its edge.");
        {
            percent(&mut rows, &mut self.rows, Field::MinSize, "Min size", p.min_size);
                percent(&mut rows, &mut self.rows, Field::Density, "Density", p.density);
            percent(&mut rows, &mut self.rows, Field::Opacity, "Opacity", p.opacity);
            percent(&mut rows, &mut self.rows, Field::MinDensity, "Min density", p.min_density);
            percent(&mut rows, &mut self.rows, Field::Hardness, "Hardness", p.hardness);
            percent(&mut rows, &mut self.rows, Field::Grain, "Grain", p.grain);
            push(
                &mut rows,
                &mut self.rows,
                format!(
                    r#"{{ "type": "choice", "label": "Paint mode", "options": ["Normal", "Vivid", "Multiply"], "chosen": {} }}"#,
                    p.paint_mode.min(2)
                ),
                Does::Set(Field::PaintMode),
            );
            choice(&mut rows, &mut self.rows, Field::Eraser, "Eraser", ["Paints", "Takes away"], usize::from(p.eraser));
        }

        // SAI Wet: the mixing of the canvas, the drag, the wet between strokes. Blending is the
        // one that says how much it mixes; its curve says how the hand's pressure turns that
        // down — laid on softly the brush takes the canvas's colour in and carries it, pressed
        // down it lays its own over what is there, and the mixing is less.
        section(
            &mut rows,
            &mut self.rows,
            "SAI Wet — Blending says how much it mixes; its curve says how the hand turns that down.",
        );
        {
            percent(&mut rows, &mut self.rows, Field::Blending, "Blending", p.blending);
            percent(&mut rows, &mut self.rows, Field::Dilution, "Dilution", p.dilution);
            percent(&mut rows, &mut self.rows, Field::Persistence, "Persistence", p.persistence);
            curve_row(&mut rows, &mut self.rows, Field::BlendingCurve, "Blending curve", &p.curves[0]);
            curve_row(&mut rows, &mut self.rows, Field::DilutionCurve, "Dilution curve", &p.curves[1]);
            curve_row(&mut rows, &mut self.rows, Field::PersistenceCurve, "Persistence curve", &p.curves[2]);
            percent(&mut rows, &mut self.rows, Field::Drag, "Drag", p.drag);
            percent(&mut rows, &mut self.rows, Field::Blur, "Blur", p.blur);
            choice(
                &mut rows,
                &mut self.rows,
                Field::KeepWet,
                "Wet between strokes",
                ["Dries", "Stays wet"],
                usize::from(p.keep_wet),
            );
        }

        // SAI Path: the stroke's path, and the dab's questions
        section(&mut rows, &mut self.rows, "SAI Path — the stroke's path, and what a dab asks of the canvas under it.");
        {
            push(
                &mut rows,
                &mut self.rows,
                format!(
                    r#"{{ "type": "slider", "label": "Stabiliser", "least": 0, "most": 10, "step": 1, "value": {}, "unit": "" }}"#,
                    number(p.stabilizer)
                ),
                Does::Set(Field::Stabilizer),
            );
            choice(
                &mut rows,
                &mut self.rows,
                Field::Taps,
                "A dab asks",
                ["Its middle", "Its middle and sides"],
                usize::from(p.taps >= 3),
            );
            choice(
                &mut rows,
                &mut self.rows,
                Field::Capped,
                "How the stroke builds",
                ["Each dab over the last", "Capped at the dab's ink"],
                usize::from(p.capped),
            );
            text(
                &mut rows,
                &mut self.rows,
                "The dab's tip: pick a picture for Tip picture on the plugin's card, and the dabs paint with it.",
            );
        }

        // SAI Colour: how the mixes are corrected
        section(
            &mut rows,
            &mut self.rows,
            "SAI Colour — how the mixes are corrected: their chroma away from grey, their lightness towards the brush's own.",
        );
        {
            push(
                &mut rows,
                &mut self.rows,
                format!(
                    r#"{{ "type": "slider", "label": "Saturation", "least": 0, "most": 200, "step": 5, "value": {}, "unit": " %" }}"#,
                    number(p.saturation * 100.0)
                ),
                Does::Set(Field::Saturation),
            );
            percent(&mut rows, &mut self.rows, Field::Lightness, "Lightness", p.lightness);
        }

        reset(&mut rows, &mut self.rows);
        self.show_rows(&rows);
    }

    fn show_text(&mut self, text: &str) {
        self.rows.clear();
        self.rows.push(Does::Nothing);
        let row = format!(r#"{{ "type": "text", "text": {} }}"#, quoted(text));
        self.show_rows(&[row]);
    }

    fn show_rows(&self, rows: &[String]) {
        let json = format!(r#"{{ "title": "SAI wet mix brush studio", "rows": [{}] }}"#, rows.join(", "));
        show(&json);
    }

    /// A curve row `row` touched with its whole `points` (x and y flat): the setting it names
    /// takes the curve, as the brush now says.
    pub fn curve_touched(&mut self, row: usize, points: &[f32], pending: &mut Option<(u32, u32, Vec<u8>)>) {
        apply_tip(pending);
        let Some(Does::Set(field)) = self.rows.get(row).cloned() else { return };
        if !points.len().is_multiple_of(2) {
            return;
        }
        let curve = crate::motor::Curve::tidy(points.chunks(2).filter(|p| p.len() == 2).map(|p| (p[0], p[1])).collect());
        let Some(p) = self.brush.as_mut() else { close(); return };
        let at = match field {
            Field::BlendingCurve => Some(0),
            Field::DilutionCurve => Some(1),
            Field::PersistenceCurve => Some(2),
            _ => None,
        };
        if let Some(at) = at {
            p.curves[at] = curve;
            write_data(&p.write());
        }
        self.show();
    }

    /// A touch on a row of the panel.
    pub fn touched(&mut self, row: usize, value: f32, pending: &mut Option<(u32, u32, Vec<u8>)>) {
        // a tip picture waiting goes into the brush being edited, whose data is writable while
        // the studio is open
        apply_tip(pending);
        let Some(does) = self.rows.get(row).cloned() else { return };
        match does {
            Does::Nothing => {}
            Does::Reset => {
                if let Some(original) = self.original.clone() {
                    self.brush = Params::read(&original);
                    write_data(&original);
                }
            }
            Does::Set(field) => {
                let Some(p) = self.brush.as_mut() else { close(); return };
                match field {
                    Field::PaintMode => p.paint_mode = (value.max(0.0) as u8).min(2),
                    Field::Eraser => p.eraser = value >= 0.5,
                    Field::KeepWet => p.keep_wet = value >= 0.5,
                    Field::Taps => p.taps = if value >= 0.5 { 3 } else { 1 },
                    Field::Capped => p.capped = value >= 0.5,
                    Field::Stabilizer => p.stabilizer = value.clamp(0.0, 10.0),
                    Field::MinSize => p.min_size = (value / 100.0).clamp(0.0, 1.0),
                    Field::Density => p.density = (value / 100.0).clamp(0.0, 1.0),
                    Field::MinDensity => p.min_density = (value / 100.0).clamp(0.0, 1.0),
                    Field::Hardness => p.hardness = (value / 100.0).clamp(0.0, 1.0),
                    Field::Blending => p.blending = (value / 100.0).clamp(0.0, 1.0),
                    Field::Dilution => p.dilution = (value / 100.0).clamp(0.0, 1.0),
                    Field::Persistence => p.persistence = (value / 100.0).clamp(0.0, 1.0),
                    Field::Grain => p.grain = (value / 100.0).clamp(0.0, 1.0),
                    Field::Drag => p.drag = (value / 100.0).clamp(0.0, 1.0),
                    Field::Blur => p.blur = (value / 100.0).clamp(0.0, 1.0),
                    // a curve's touch comes whole by procraft_panel_points, not here
                    Field::BlendingCurve | Field::DilutionCurve | Field::PersistenceCurve => {}
                    Field::Opacity => p.opacity = (value / 100.0).clamp(0.0, 1.0),
                    Field::Saturation => p.saturation = (value / 100.0).clamp(0.0, 2.0),
                    Field::Lightness => p.lightness = (value / 100.0).clamp(0.0, 1.0),
                }
                write_data(&p.write());
            }
        }
        self.show();
    }
}
