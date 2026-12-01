use super::texture::smoothstep;

// ---------------------------------------------------------------------------
// Dabs
// ---------------------------------------------------------------------------
/// A dab, as the app takes it: 24 words.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dab {
    pub x: f32,
    pub y: f32,
    pub diameter: f32,
    pub angle: f32,
    pub ratio: f32,
    pub opacity: f32,
    pub flow: f32,
    pub tip: u32,
    pub flags: u32,
    pub colour: [f32; 3],
    /// The texture's strength in the dab (the tooth, as its bite).
    pub strength: f32,
    pub texture_offset: (f32, f32),
    pub lightness: f32,
    pub threshold: f32,
    pub softness: f32,
    /// Where the dab drags: how much of what it lays is its colour, what is left the paint it
    /// moved.
    pub paint_share: f32,
    pub radius: f32,
    pub extra: [f32; 3],
    /// A dab that asks the colours under where it lands: how they are weighed (0 the disc).
    pub kind: u32,
}

/// Its own colour (the reservoir's), not the stroke's.
pub const OWN_COLOUR: u32 = 4;
/// It moves the paint under where the stroke's last lay to where it lies, as a smudge's.
pub const MOVES_PAINT: u32 = 16;
/// What it moves laid over what is there, never thinning it, rather than in its place.
pub const LAID_OVER: u32 = 256;
/// It picks up from elsewhere: as far from where it lies as words 20 and 21 say.
pub const PICKS_FROM: u32 = 1024;
/// What it picks up is blurred (word 22, 0..1) before it is laid.
pub const FILTERS: u32 = 4096;
/// It lays nothing: its engine is told the colours of the layer under it before the stroke's next
/// samples.
pub const TELLS_UNDER: u32 = 16384;
/// What it moves picked up from the layer as it was before the stroke.
pub const PICKS_BEFORE: u32 = 8192;

impl Dab {
    pub fn write(&self, out: &mut Vec<u8>) {
        let words: [u32; 24] = [
            self.x.to_bits(),
            self.y.to_bits(),
            self.diameter.to_bits(),
            self.angle.to_bits(),
            self.ratio.to_bits(),
            self.opacity.to_bits(),
            self.flow.to_bits(),
            self.tip,
            self.flags,
            self.colour[0].to_bits(),
            self.colour[1].to_bits(),
            self.colour[2].to_bits(),
            self.strength.to_bits(),
            self.texture_offset.0.to_bits(),
            self.texture_offset.1.to_bits(),
            self.lightness.to_bits(),
            self.threshold.to_bits(),
            self.softness.to_bits(),
            self.paint_share.to_bits(),
            self.radius.to_bits(),
            self.extra[0].to_bits(),
            self.extra[1].to_bits(),
            self.extra[2].to_bits(),
            self.kind,
        ];
        for w in words {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
}
/// Where a stroke starts, the colours of its layer under it, as the app hands them: a square's
/// left and top (canvas pixels), its side and its pixels (RGBA8, straight).
pub struct Under {
    pub x0: i32,
    pub y0: i32,
    pub side: u32,
    pub pixels: Vec<u8>,
}

impl Under {
    pub fn read(bytes: &[u8]) -> Option<Under> {
        let word = |i: usize| bytes.get(i * 4..i * 4 + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
        let (x0, y0, side) = (word(0)? as i32, word(1)? as i32, word(2)?);
        let pixels = bytes.get(12..)?.to_vec();
        (pixels.len() as u64 == u64::from(side) * u64::from(side) * 4).then_some(Under { x0, y0, side, pixels })
    }
}
/// The colour and alpha the canvas holds under a dab's footprint, as the studio page's Step A
/// weighs them: each pixel by the dab's own radial mask, the colour by how much paint is there.
pub(crate) fn sample_under(under: &Under, cx: f32, cy: f32, radius: f32, hardness: f32) -> Option<(f32, [f32; 3])> {
    let side = under.side as usize;
    let half = radius.max(0.5);
    let x0 = (cx - half).floor() as i32;
    let y0 = (cy - half).floor() as i32;
    let x1 = (cx + half).ceil() as i32;
    let y1 = (cy + half).ceil() as i32;
    let (mut sum_weight, mut sum_alpha_weight, mut colour) = (0.0_f64, 0.0_f64, [0.0_f64; 3]);
    for py in y0..=y1 {
        for px in x0..=x1 {
            let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
            let d2 = dx * dx + dy * dy;
            if d2 >= half * half {
                continue;
            }
            let r = d2.sqrt() / half;
            let weight = (1.0 - smoothstep(hardness * 0.95, 1.0, r)) as f64;
            sum_weight += weight;
            let (ix, iy) = (px - under.x0, py - under.y0);
            if ix < 0 || iy < 0 || ix >= side as i32 || iy >= side as i32 {
                continue;
            }
            let at = (iy as usize * side + ix as usize) * 4;
            let Some(p) = under.pixels.get(at..at + 4) else { continue };
            let a = f64::from(p[3]) / 255.0;
            if a > 0.0001 {
                let aw = weight * a;
                sum_alpha_weight += aw;
                for (s, v) in colour.iter_mut().zip(p[..3].iter()) {
                    *s += f64::from(*v) / 255.0 * aw;
                }
            }
        }
    }
    if sum_alpha_weight <= 0.0001 {
        return Some((0.0, [0.0; 3]));
    }
    let alpha = sum_alpha_weight / sum_weight;
    let colour = colour.map(|c| (c / sum_alpha_weight) as f32);
    Some((alpha as f32, colour))
}
