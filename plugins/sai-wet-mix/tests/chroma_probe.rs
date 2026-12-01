//! A probe: what the chromas are (temporary).
use sai_wet_mix::motor::*;

#[test]
fn chromas() {
    for (name, c) in [
        ("fg", [0.25_f32, 0.35, 0.7]),
        ("canvas straight", [0.4, 0.5167, 0.9167]),
        ("canvas premult", [0.24, 0.31, 0.55]),
    ] {
        let lin = c.map(srgb_to_linear);
        let lab = linear_to_oklab(lin);
        println!("{name}: linear {lin:?} a {:.4} b {:.4} chroma {:.4}", lab[1], lab[2], lab[1].hypot(lab[2]));
    }
}
