//! Reproduces the carry problem: a stroke crossing a painted band should take that paint with it.
use sai_wet_mix::motor::*;

#[test]
fn a_wet_stroke_carries_the_canvas_colour_out_of_the_painted_band() {
    let mut p = Params::default();
    p.blending = 0.9;
    p.dilution = 0.35;
    p.persistence = 0.5;
    p.stabilizer = 0.0;
    let mut stroke = Stroke::new(p, [1.0, 0.0, 0.0], 1.0, 34.0, 0, 1, None);

    let mut laid_in_band = Vec::new();
    let mut laid_out = Vec::new();
    for i in 0..24 {
        let samples: Vec<[f32; 7]> = (0..4)
            .map(|j| {
                let n = i * 4 + j;
                [100.0 + n as f32 * 4.0, 100.0, 1.0, 0.0, 0.0, 0.0, n as f32 * 8.0]
            })
            .collect();
        stroke.add(&samples);
        let asks = stroke.out.iter().filter(|d| d.flags & TELLS_UNDER != 0).count();
        let dab = stroke.out.iter().rev().find(|d| d.flags & OWN_COLOUR != 0).unwrap_or_else(|| {
            panic!("step {i}: no paint dab in {:?}", stroke.out.iter().map(|d| d.flags).collect::<Vec<_>>())
        });
        if i < 8 {
            laid_in_band.push(dab.colour);
        } else {
            laid_out.push(dab.colour);
        }
        // What the app tells back: the dab's own paint laid over the canvas (blue for the first
        // eight dabs, then blank), read after the dab has landed.
        let a = dab.flow.clamp(0.0, 1.0);
        let under = if i < 8 { [0.0, 0.0, 1.0] } else { [0.0, 0.0, 0.0] };
        let read = [0usize, 1, 2].map(|j| dab.colour[j] * a + under[j] * (1.0 - a));
        stroke.told(&vec![[read[0], read[1], read[2], a.max(0.0001)]; asks]);
        stroke.out.clear();
    }
    eprintln!("in band: {:?}", laid_in_band.last().unwrap());
    eprintln!("out of band: first {:?}, last {:?}", laid_out.first().unwrap(), laid_out.last().unwrap());
    assert!(laid_in_band.last().unwrap()[2] > 0.25, "it picks blue up over the band");
    assert!(
        laid_out.last().unwrap()[2] > 0.25,
        "the blue it picked up is carried out of the band: {:?}",
        laid_out
    );
}
