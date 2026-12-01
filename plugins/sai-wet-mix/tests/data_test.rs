use sai_wet_mix::motor::*;

#[test]
fn the_core_test_s_data_reads_back() {
    // what plugin_file.rs's sai_data writes for the Brush, byte for byte
    let curve = || {
        let mut c = vec![2u8];
        for (x, y) in [(0u8, 255u8), (255, 0)] {
            c.push(x);
            c.push(y);
        }
        c
    };
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"SAIMIX");
    bytes.push(2);
    for v in [34.0f32, 0.15, 0.78, 0.10, 0.45, 0.65, 0.35, 0.72, 4.0, 0.18, 0.25, 0.05] {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes.push(0); // paint mode
    bytes.push(0); // eraser
    bytes.push(1); // keep wet
    bytes.push(3); // taps
    bytes.extend_from_slice(&vec![0]); // blending curve: none
    bytes.extend_from_slice(&curve());
    bytes.extend_from_slice(&vec![0]); // persistence curve: none
    let p = Params::read(&bytes).expect("the data reads");
    assert_eq!(p.taps, 3);
    assert!(p.keep_wet);
    assert!((p.drag - 0.25).abs() < 0.01);
    assert!(p.curves[1].eval(0.0) > 0.9, "wet at a light pen: {}", p.curves[1].eval(0.0));
    assert!(p.curves[1].eval(1.0) < 0.1, "dry at a heavy one");
    assert!(p.curves[0].eval(0.3) > 0.28, "identity");
}
