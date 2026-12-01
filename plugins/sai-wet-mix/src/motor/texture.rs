// ---------------------------------------------------------------------------
// The paper's tooth, and a dab's tip
// ---------------------------------------------------------------------------
pub(crate) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge0 >= edge1 {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// The side of the tooth's tile and of a tip.
pub const TEXTURE_SIDE: u32 = 128;

/// The studio page's tileable cold-press paper grain, one byte a pixel.
pub fn paper_grain() -> Vec<u8> {
    fn hash2d(ix: i32, iy: i32, period: i32) -> f32 {
        let x = ((ix % period) + period) % period;
        let y = ((iy % period) + period) % period;
        let mut n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
        n = n.wrapping_mul(1_274_126_177) ^ (n >> 13);
        ((n ^ (n >> 16)) as u32) as f32 / 4_294_967_295.0
    }
    fn tile_noise(u: f32, v: f32, freq: i32) -> f32 {
        let (fx, fy) = ((u * freq as f32).fract(), (v * freq as f32).fract());
        let (ix, iy) = ((u * freq as f32).floor() as i32, (v * freq as f32).floor() as i32);
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let n00 = hash2d(ix, iy, freq);
        let n10 = hash2d(ix + 1, iy, freq);
        let n01 = hash2d(ix, iy + 1, freq);
        let n11 = hash2d(ix + 1, iy + 1, freq);
        let nx0 = n00 + (n10 - n00) * sx;
        let nx1 = n01 + (n11 - n01) * sx;
        nx0 + (nx1 - nx0) * sy
    }
    let side = TEXTURE_SIDE as usize;
    let mut grain = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let (u, v) = (x as f32 / side as f32, y as f32 / side as f32);
            let n1 = tile_noise(u, v, 8);
            let n2 = tile_noise(u, v, 16);
            let n3 = tile_noise(u, v, 32);
            let combined = n1 * 0.45 + n2 * 0.35 + n3 * 0.20;
            grain.push((combined * 255.0 + 0.5) as u8);
        }
    }
    grain
}

/// A dab's tip: the studio page's radial hardness profile, a smoothstep from the edge `h` names
/// in to the rim, one byte a pixel.
pub fn tip_mask(hardness: f32) -> Vec<u8> {
    let side = TEXTURE_SIDE as usize;
    let half = side as f32 * 0.5;
    let mut tip = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let r = (dx * dx + dy * dy).sqrt() / half;
            let mask = 1.0 - smoothstep(hardness * 0.98, 1.0, r);
            tip.push((mask * 255.0 + 0.5) as u8);
        }
    }
    tip
}
/// How much of a disc a tip of `hardness` covers on the mean, by the weighing the app reads a
/// dab's under with (each pixel by 1 − (d / r)²): what its own paint takes of what a reading
/// under it finds, so that a reading's own part can be taken back out.
pub(crate) fn mask_mean_of(hardness: f32) -> f32 {
    let (mut weight, mut covered) = (0.0_f64, 0.0_f64);
    for i in 0..200 {
        let r = (i as f64 + 0.5) / 200.0;
        let w = 1.0 - r * r;
        let m = 1.0 - smoothstep(hardness * 0.98, 1.0, r as f32) as f64;
        weight += w;
        covered += w * m;
    }
    if weight > 0.0 { (covered / weight) as f32 } else { 0.0 }
}
