//! Color space conversions (sRGB ↔ Linear ↔ OKLab) and perceptual pigment mixing.

// ---------------------------------------------------------------------------
// Constants & Conversion Matrices
// ---------------------------------------------------------------------------

const SRGB_GAMMA: f32 = 2.4;
const CHROMA_EPSILON: f32 = 1e-4;
const BLEND_EPSILON: f32 = 1e-4;
const GAMUT_TOLERANCE: f32 = 1e-4;

/// Linear RGB to LMS cone response matrix (Björn Ottosson's OKLab specification).
const RGB_TO_LMS: [[f32; 3]; 3] = [
    [0.412_221_47, 0.536_332_54, 0.051_445_993],
    [0.211_903_50, 0.680_699_50, 0.107_396_950],
    [0.088_302_46, 0.281_718_85, 0.629_978_700],
];

/// Cube-root LMS to OKLab (`L`, `a`, `b`) matrix.
const LMS_TO_OKLAB: [[f32; 3]; 3] = [
    [0.210_454_26, 0.793_617_80, -0.004_072_047],
    [1.977_998_50, -2.428_592_20, 0.450_593_700],
    [0.025_904_037, 0.782_771_77, -0.808_675_770],
];

/// OKLab (`L`, `a`, `b`) to cube-root LMS matrix.
const OKLAB_TO_LMS: [[f32; 3]; 3] = [
    [1.0, 0.396_337_78, 0.215_803_76],
    [1.0, -0.105_561_35, -0.063_854_17],
    [1.0, -0.089_484_18, -1.291_485_50],
];

/// LMS cone response to Linear RGB matrix.
const LMS_TO_RGB: [[f32; 3]; 3] = [
    [4.076_741_700, -3.307_711_6, 0.230_969_93],
    [-1.268_438_000, 2.609_757_4, -0.341_319_40],
    [-0.004_196_086_3, -0.703_418_6, 1.707_614_70],
];

// ---------------------------------------------------------------------------
// sRGB ↔ Linear Light
// ---------------------------------------------------------------------------

/// Converts a single sRGB channel (`0.0..=1.0`) to linear light.
pub fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(SRGB_GAMMA)
    }
}

/// Converts a single linear light channel (`0.0..=1.0`) to sRGB.
pub fn linear_to_srgb(channel: f32) -> f32 {
    if channel <= 0.0 {
        return 0.0;
    }
    if channel >= 1.0 {
        return 1.0;
    }
    if channel <= 0.0031308 {
        12.92 * channel
    } else {
        1.055 * channel.powf(1.0 / SRGB_GAMMA) - 0.055
    }
}

// ---------------------------------------------------------------------------
// Linear Light ↔ OKLab
// ---------------------------------------------------------------------------

/// Converts linear RGB to perceptual OKLab (`[L, a, b]`).
pub fn linear_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
    let lms = mul_mat3(RGB_TO_LMS, rgb);
    let lms_cbrt = [lms[0].cbrt(), lms[1].cbrt(), lms[2].cbrt()];
    mul_mat3(LMS_TO_OKLAB, lms_cbrt)
}

/// Converts perceptual OKLab (`[L, a, b]`) back to linear RGB.
pub fn oklab_to_linear(lab: [f32; 3]) -> [f32; 3] {
    let lms_cbrt = mul_mat3(OKLAB_TO_LMS, lab);
    let lms = [lms_cbrt[0].powi(3), lms_cbrt[1].powi(3), lms_cbrt[2].powi(3)];
    mul_mat3(LMS_TO_RGB, lms)
}

// ---------------------------------------------------------------------------
// Mixing & Saturation Preservation
// ---------------------------------------------------------------------------

/// Blends two linear RGB colors by factor `t` (`0.0..=1.0`), boosting chroma in OKLab
/// when `saturation_boost > 1.0` and clamping chroma to `max_chroma` along the original hue.
pub(crate) fn mix_saturated(
    from: [f32; 3],
    to: [f32; 3],
    t: f32,
    saturation_boost: f32,
    max_chroma: f32,
) -> [f32; 3] {
    let base_mix = if saturation_boost <= 1.0 {
        lerp_rgb(from, to, t)
    } else {
        mix_oklab(from, to, t)
    };

    let [lightness, a, b] = linear_to_oklab(base_mix);
    let chroma = a.hypot(b);
    if chroma < CHROMA_EPSILON {
        return base_mix;
    }

    let is_intermediate_mix = t > BLEND_EPSILON && t < (1.0 - BLEND_EPSILON);
    let mut target_chroma = if is_intermediate_mix && saturation_boost > 1.0 {
        (chroma * saturation_boost.clamp(1.0, 4.0)).min(max_chroma)
    } else {
        chroma.min(max_chroma)
    };

    if (target_chroma - chroma).abs() < CHROMA_EPSILON {
        return base_mix;
    }

    // Scale chroma along the existing hue angle and step back if it exceeds the sRGB gamut.
    let (hue_a, hue_b) = (a / chroma, b / chroma);
    for _ in 0..8 {
        let candidate_rgb = oklab_to_linear([lightness, hue_a * target_chroma, hue_b * target_chroma]);
        if is_in_gamut(candidate_rgb) {
            return candidate_rgb.map(|c| c.clamp(0.0, 1.0));
        }
        target_chroma *= 0.8;
    }

    base_mix
}

// ---------------------------------------------------------------------------
// Internal Helpers
// ---------------------------------------------------------------------------

fn mix_oklab(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    let lab_a = linear_to_oklab(from);
    let lab_b = linear_to_oklab(to);
    let mixed = lerp_rgb(lab_a, lab_b, t);
    oklab_to_linear(mixed).map(|c| c.clamp(0.0, 1.0))
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn mul_mat3(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0].mul_add(v[0], m[0][1] * v[1]) + m[0][2] * v[2],
        m[1][0].mul_add(v[0], m[1][1] * v[1]) + m[1][2] * v[2],
        m[2][0].mul_add(v[0], m[2][1] * v[1]) + m[2][2] * v[2],
    ]
}

#[inline]
fn is_in_gamut(rgb: [f32; 3]) -> bool {
    rgb.iter().all(|c| (-GAMUT_TOLERANCE..=1.0 + GAMUT_TOLERANCE).contains(c))
}
