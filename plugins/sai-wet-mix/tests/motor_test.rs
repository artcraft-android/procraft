use sai_wet_mix::motor::*;

fn under_square(colour: [u8; 4], side: u32) -> Under {
    let mut pixels = Vec::new();
    for _ in 0..side * side {
        pixels.extend_from_slice(&colour);
    }
    let bytes = {
        let mut b = Vec::new();
        b.extend_from_slice(&0_i32.to_le_bytes());
        b.extend_from_slice(&0_i32.to_le_bytes());
        b.extend_from_slice(&side.to_le_bytes());
        b.extend_from_slice(&pixels);
        b
    };
    Under::read(&bytes).unwrap()
}

#[test]
fn initial_pickup_mixes_the_canvas() {
    let p = Params { blending: 0.65, dilution: 0.35, persistence: 0.72, ..Params::default() };
    // blue canvas, blue colour: the reservoir is blue
    let mut s = Stroke::new(p, [0.0, 0.0, 1.0], 1.0, 34.0, 0, 1, Some(under_square([0, 0, 255, 255], 256)));
    assert!(s.brush[0] < 0.001 && s.brush[2] > 0.999, "blue on blue is blue: {:?}", s.brush);
    // a dab asks what lies under it, and the red it finds is told back: the reservoir moves to
    // purple
    // a few dabs over the red, each told what it found: the reading eases, the brush follows
    for step in 0..6 {
        s.add(&[[100.0 + step as f32 * 3.0, 100.0, 1.0, 0.0, 0.0, 0.0, step as f32 * 8.0]]);
        let asks = s.out.iter().filter(|d| d.flags & TELLS_UNDER != 0).count();
        assert!(asks > 0, "it asks");
        s.told(&vec![[1.0, 0.0, 0.0, 1.0]; asks]);
    }
    println!("after red: {:?}", s.brush);
    assert!(s.brush[0] > 0.2, "red picked up from the first dabs: {:?}", s.brush);
    assert!(s.brush[2] > 0.2, "blue kept: {:?}", s.brush);
}

#[test]
fn stamps_carry_the_reservoir_and_drag() {
    let p = Params { blending: 0.65, dilution: 0.35, persistence: 0.72, drag: 0.25, blur: 0.05, taps: 3, ..Params::default() };
    let mut s = Stroke::new(p, [0.0, 0.0, 1.0], 1.0, 34.0, 0, 1, None);
    let samples: Vec<[f32; 7]> = (0..8).map(|i| [100.0 + i as f32 * 4.0, 100.0, 1.0, 0.0, 0.0, 0.0, i as f32 * 8.0]).collect();
    s.add(&samples);
    let paint: Vec<&Dab> = s.out.iter().filter(|d| d.flags & TELLS_UNDER == 0).collect();
    let asks = s.out.iter().filter(|d| d.flags & TELLS_UNDER != 0).count();
    assert!(asks > 0, "it asks what lies under its dabs");
    assert!(paint.iter().all(|d| d.flags & OWN_COLOUR != 0), "own colour");
    assert!(paint.iter().all(|d| d.flags & MOVES_PAINT != 0 && d.flags & PICKS_BEFORE != 0), "it drags: {:?}", paint.first().map(|d| d.flags));
    let drag = paint.first().unwrap();
    assert!((drag.paint_share - 0.75).abs() < 0.01, "the share of its colour: {}", drag.paint_share);
    // mixing: the taps answered red, the next dabs are purple
    let told: Vec<[f32; 4]> = std::iter::repeat([1.0, 0.0, 0.0, 1.0]).take(asks).collect();
    s.out.clear();
    s.told(&told);
    // the mixing takes the canvas's paint in a pace a dab: the dabs after the answers graduate
    // towards the red, the last of them well into it
    s.add(&samples);
    let laid: Vec<&Dab> = s.out.iter().filter(|d| d.flags & TELLS_UNDER == 0).collect();
    let last = laid.last().unwrap();
    println!("after red told: {:?} -> {:?}", laid.first().unwrap().colour, last.colour);
    assert!(laid.first().unwrap().colour[0] < last.colour[0], "the mixing moves towards the red");
    assert!(last.colour[0] > 0.2, "the last dabs carry the red: {:?}", last.colour);
}

#[test]
fn the_brush_preset_s_mix_over_red_reaches_purple() {
    // the Brush's preset as the brushset keeps it
    let curve = || {
        let mut c = vec![2u8];
        for (x, y) in [(0u8, 255u8), (255, 0)] { c.push(x); c.push(y); }
        c
    };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"SAIMIX"); bytes.push(2);
    for v in [34.0f32, 0.15, 0.78, 0.10, 0.45, 0.65, 0.35, 0.72, 4.0, 0.18, 0.25, 0.05] {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes.push(0); bytes.push(0); bytes.push(1); bytes.push(3);
    bytes.extend_from_slice(&vec![0]); bytes.extend_from_slice(&curve()); bytes.extend_from_slice(&vec![0]);
    let p = Params::read(&bytes).unwrap();
    let mut s = Stroke::new(p, [0.0, 0.0, 1.0], 1.0, 34.0, 0, 1, Some(under_square([0, 0, 255, 255], 256)));
    // 40 dabs, each told the red it asked about
    for step in 0..40 {
        let samples: Vec<[f32; 7]> = (0..1).map(|i| [100.0 + (step * 4 + i) as f32 * 4.0, 100.0, 1.0, 0.0, 0.0, 0.0, (step * 4 + i) as f32 * 8.0]).collect();
        s.out.clear();
        s.add(&samples);
        let asks = s.out.iter().filter(|d| d.flags & TELLS_UNDER != 0).count();
        let told: Vec<[f32; 4]> = std::iter::repeat([1.0, 0.0, 0.0, 1.0]).take(asks).collect();
        s.told(&told);
        if step % 8 == 0 {
            let laid = s.out.iter().find(|d| d.flags & TELLS_UNDER == 0).unwrap();
            println!("dab {step}: reservoir {:?} laid {:?}", s.brush, laid.colour);
        }
    }
    println!("final reservoir: {:?}", s.brush);
    assert!(s.brush[0] > 0.3, "a brush over red for a stroke's length leans to what blending makes of red: {:?}", s.brush);
}

/// A quiet blue, laid over the same blue again and again, stays that blue: a correction of the
/// mixes applied again and again is what walked it round the wheel to a purple, and piled its
/// chroma past anything either colour had.
#[test]
fn a_mix_correction_keeps_the_hue_and_the_chroma_of_its_colours() {
    // a blue with some grey in it
    let fg = [0.25_f32, 0.35, 0.7];
    let mut p = Params::default();
    p.blending = 0.65;
    p.persistence = 0.72;
    p.saturation = 1.2;
    let mut stroke = Stroke::new(p.clone(), fg, 1.0, 34.0, 0, 0, Some(under_square([60, 80, 160, 255], 64)));
    let _lab = linear_to_oklab(fg.map(srgb_to_linear));
    let hue_of = |c: [f32; 3]| linear_to_oklab(c.map(srgb_to_linear))[1].atan2(linear_to_oklab(c.map(srgb_to_linear))[2]);
    let chroma_of = |c: [f32; 3]| {
        let l = linear_to_oklab(c.map(srgb_to_linear));
        l[1].hypot(l[2])
    };
    let mut first_hue = None;
    for i in 0..80 {
        stroke.add(&[[100.0 + i as f32, 100.0, 0.6, 0.0, 0.0, 1.0, 0.0]]);
        stroke.told(&[[0.24, 0.31, 0.55, 0.6]]);
    }
    stroke.finish();
    let mut worst_hue = 0.0_f32;
    let mut most_chroma = 0.0_f32;
    let mut paints = 0;
    for dab in &stroke.out {
        if dab.flags & OWN_COLOUR == 0 {
            continue;
        }
        paints += 1;
        let hue = hue_of(dab.colour);
        let first = *first_hue.get_or_insert(hue);
        let apart = (hue - first).abs();
        let apart = apart.min((apart - std::f32::consts::PI).abs());
        worst_hue = worst_hue.max(apart);
        most_chroma = most_chroma.max(chroma_of(dab.colour));
    }
    eprintln!("dabs {paints}: worst hue walk {worst_hue:.4} rad, most chroma {most_chroma:.4} (fg {})", chroma_of(fg));
    assert!(paints > 40, "the stroke laid its dabs");
    assert!(worst_hue < 0.2, "the hue walked {worst_hue:.4} rad round the wheel");
    // its chroma never passes the more saturated of the two colours it mixed, by a fifth at most
    // (the canvas's colour as it is: the readings are premultiplied, held by their alpha)
    let canvas = [0.24_f32 / 0.6, 0.31 / 0.6, 0.55 / 0.6];
    let most_parent = chroma_of(fg).max(chroma_of(canvas));
    eprintln!("most chroma {most_chroma:.4}, the parents' {most_parent:.4}");
    assert!(most_chroma <= most_parent * 1.25 + 0.01, "the chroma ran away to {most_chroma} of {most_parent}");
}

/// The guide's experiments, as the motor's own: how the brush takes the canvas's paint in, at the
/// pace the blending asks and the persistence allows, laying its own only where the canvas is
/// blank. (The mixing is SAI's: the pigment is replaced by the canvas's paint as the stroke goes.)
#[test]
fn the_mixing_is_sais() {
    // a stroke laid over solid paint, dab by dab, its readings answered at once
    fn stroke_over(
        blending: f32,
        persistence: f32,
        dilution: f32,
        canvas: [u8; 4],
        dabs: usize,
    ) -> Vec<[f32; 3]> {
        let mut p = Params::default();
        p.blending = blending;
        p.persistence = persistence;
        p.dilution = dilution;
        let mut stroke = Stroke::new(p, [0.0, 0.0, 1.0], 1.0, 34.0, 0, 0, None);
        let mut laid = Vec::new();
        for i in 0..dabs {
            stroke.add(&[[100.0 + i as f32 * 2.0, 100.0, 1.0, 0.0, 0.0, 1.0, 0.0]]);
            // the app's answer, for the dab it asked: the canvas's paint, whole
            stroke.told(&[[canvas[0] as f32 / 255.0, canvas[1] as f32 / 255.0, canvas[2] as f32 / 255.0, canvas[3] as f32 / 255.0]]);
            if let Some(dab) = stroke.out.iter().rev().find(|d| d.flags & OWN_COLOUR != 0) {
                laid.push(dab.colour);
            }
        }
        laid
    }
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.08);

    // blending 100: the brush's own colour never shows over paint — it lays the canvas's paint
    let laid = stroke_over(1.0, 0.0, 0.0, [0, 255, 0, 255], 12);
    assert!(laid.len() > 8, "the stroke laid its dabs");
    assert!(near(laid[7], [0.0, 1.0, 0.0]), "at blending 100 the brush lays the canvas's paint: {:?}", laid[7]);

    // blending 0: nothing is picked up — the brush lays its own colour over paint
    let laid = stroke_over(0.0, 0.0, 0.0, [255, 0, 0, 255], 12);
    assert!(near(laid[7], [0.0, 0.0, 1.0]), "at blending 0 the brush keeps its own colour: {:?}", laid[7]);

    // blending 50, persistence low: the pigment turns to the canvas's paint fast
    let laid = stroke_over(0.5, 0.1, 0.0, [255, 0, 0, 255], 12);
    assert!(laid[7][0] > 0.8, "at a low persistence the shift is quick: {:?}", laid[7]);

    // blending 50, persistence high: the picked-up paint lasts — the shift is slow, and it goes
    // towards the canvas's colour, never back to the brush's own
    let slow = stroke_over(0.5, 0.9, 0.0, [255, 0, 0, 255], 12);
    assert!(slow[7][0] < 0.6, "at a high persistence the picked-up paint lasts: {:?}", slow[7]);
    assert!(slow[11][0] >= slow[7][0], "the shift goes towards the canvas: {:?} then {:?}", slow[7], slow[11]);

    // the dilution holds a brush back over blank canvas alone: over paint it lays its ink whole
    let mut p = Params::default();
    p.dilution = 1.0;
    // a pen's, so the pressure the dab lays with is the sample's own
    let mut stroke = Stroke::new(p, [0.0, 0.0, 1.0], 1.0, 34.0, 0, 1, Some(under_square([255, 0, 0, 255], 64)));
    let mut flow = |x: f32, alpha: f32| {
        stroke.add(&[[x, 320.0, 1.0, 0.0, 0.0, 1.0, 0.0]]);
        stroke.told(&[[1.0, 0.0, 0.0, alpha]]);
        stroke.out.iter().rev().find(|d| d.flags & OWN_COLOUR != 0).map(|d| d.flow).unwrap_or(-1.0)
    };
    // over the square (x 218..282) the canvas's alpha is whole, and the dilution holds nothing
    // back; past it the canvas is blank, and at dilution 100 nothing lays. The hand walks out
    // bit by bit, the app's answers coming back between its chunks, so the gate follows where
    // the brush was a dab or two before
    let mut flows = Vec::new();
    for i in 0..60 {
        let x = 250.0 + i as f32 * 3.0;
        flows.push(flow(x, if x > 282.0 { 0.0 } else { 1.0 }));
    }
    let over_paint = flows[0];
    let over_blank = *flows.last().unwrap();
    eprintln!("over paint {over_paint:.3}, over blank {over_blank:.3}");
    // the reference's dilution lowers the fresh ink wherever it lays (100 leaves about a fifth),
    // and the taper holds a blending brush back over the empty canvas besides
    assert!((over_paint - 0.78 * 0.18).abs() < 0.03, "the dilution waters the fresh ink: {over_paint}");
    assert!(over_blank < over_paint * 0.45, "over blank canvas the taper holds it back besides: {over_blank}");
}

#[test]
fn all_basic_color_transitions_mix_accurately() {
    let mut p = Params::default();
    p.blending = 0.65;
    p.persistence = 0.72;
    p.dilution = 0.25;

    let hue_of = |c: [f32; 3]| {
        let lab = linear_to_oklab(c.map(srgb_to_linear));
        lab[1].atan2(lab[2])
    };
    let chroma_of = |c: [f32; 3]| {
        let lab = linear_to_oklab(c.map(srgb_to_linear));
        lab[1].hypot(lab[2])
    };

    // Helper to run a stroke of `fg` over a solid `canvas` color and return the final reservoir & laid dabs
    let run_transition = |fg: [f32; 3], canvas_u8: [u8; 4], dabs: usize| -> ([f32; 3], Vec<[f32; 3]>) {
        let mut stroke = Stroke::new(
            p.clone(),
            fg,
            1.0,
            34.0,
            0,
            1,
            Some(under_square(canvas_u8, 128)),
        );
        let canvas_f32 = [
            canvas_u8[0] as f32 / 255.0,
            canvas_u8[1] as f32 / 255.0,
            canvas_u8[2] as f32 / 255.0,
            canvas_u8[3] as f32 / 255.0,
        ];
        let mut laid = Vec::new();
        for step in 0..dabs {
            stroke.out.clear();
            stroke.add(&[[100.0 + step as f32 * 3.0, 100.0, 1.0, 0.0, 0.0, 0.0, step as f32 * 8.0]]);
            let asks = stroke.out.iter().filter(|d| d.flags & TELLS_UNDER != 0).count();
            if asks > 0 {
                stroke.told(&vec![canvas_f32; asks]);
            }
            for d in stroke.out.iter().filter(|d| d.flags & OWN_COLOUR != 0) {
                laid.push(d.colour);
            }
        }
        (stroke.brush, laid)
    };

    // 1. Yellow over Blue -> Green (subtractive/perceptual check: should NOT turn muddy gray)
    let (res_green, _) = run_transition([1.0, 1.0, 0.0], [0, 0, 255, 255], 12);
    assert!(res_green[1] > 0.35, "yellow + blue should yield strong green channel: {:?}", res_green);
    assert!(chroma_of(res_green) > 0.08, "yellow + blue should stay chromatic (green), not muddy gray: {:?}", res_green);

    // 2. Red over Yellow -> Orange
    let (res_orange, _) = run_transition([1.0, 0.0, 0.0], [255, 255, 0, 255], 12);
    assert!(
        res_orange[0] > 0.6 && res_orange[1] > 0.25 && res_orange[2] < 0.15,
        "red + yellow should yield orange: {:?}",
        res_orange
    );

    // 3. Blue over Red -> Purple/Magenta
    let (res_purple, _) = run_transition([0.0, 0.0, 1.0], [255, 0, 0, 255], 12);
    assert!(
        res_purple[0] > 0.25 && res_purple[2] > 0.25 && res_purple[1] < 0.15,
        "blue + red should yield purple: {:?}",
        res_purple
    );

    // 4. White over Black -> Neutral Gray (no hue drift or chroma artifacts)
    let (res_gray, _) = run_transition([1.0, 1.0, 1.0], [0, 0, 0, 255], 12);
    assert!(
        (res_gray[0] - res_gray[1]).abs() < 0.03 && (res_gray[1] - res_gray[2]).abs() < 0.03,
        "white + black must stay neutral gray without tinting: {:?}",
        res_gray
    );
    assert!(chroma_of(res_gray) < 0.02, "gray mix must have near-zero chroma: {:?}", res_gray);

    // 5. Complementary Colors: Red over Cyan -> Desaturated Neutral (must lose chroma, not swing around the hue wheel)
    let (res_comp, laid_comp) = run_transition([1.0, 0.0, 0.0], [0, 255, 255, 255], 20);
    let start_chroma = chroma_of([1.0, 0.0, 0.0]);
    assert!(
        chroma_of(res_comp) < start_chroma * 0.5,
        "complementary mix should desaturate toward neutral: {:?}",
        res_comp
    );
    // Ensure laid dabs smoothly reduce chroma rather than spiking
    let max_laid_chroma = laid_comp.iter().map(|&c| chroma_of(c)).fold(0.0_f32, f32::max);
    assert!(
        max_laid_chroma <= start_chroma * 1.05,
        "complementary transition should not spike in chroma: {max_laid_chroma}"
    );

    // 6. Analogous Transition: Cyan -> Blue -> Purple progression check
    let (_, laid_analogous) = run_transition([0.0, 1.0, 1.0], [0, 0, 255, 255], 15);
    let first_hue = hue_of(*laid_analogous.first().unwrap());
    let last_hue = hue_of(*laid_analogous.last().unwrap());
    assert!(
        (first_hue - last_hue).abs() > 0.05,
        "hue should smoothly progress from cyan toward blue"
    );
}
