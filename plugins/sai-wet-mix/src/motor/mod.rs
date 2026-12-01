//! The SAI-style wet-mix motor, as the studio page (`sai_style_wet_mix_brush_motor_studio.html`)
//! draws it, as a brush engine's strokes and dabs.
//!
//! - All mixing is in linear light, and the reservoir's mixing is in OKLab, so a long mix keeps
//!   its chroma: blue and red make a vivid purple, and gradients stay true. The colours the app
//!   hands over (sRGB 0..1, the layer's pixels as it stores them) go through the sRGB transfer
//!   both ways.
//! - A stroke's samples walk a Catmull-Rom spline (eased by a stabiliser like the studio's), laying
//!   dabs as far apart as a share of the dab's radius carries, and each dab asks the colours under
//!   where it lands (the app's `tells under` dabs, up to three of them: its middle and its two
//!   sides along the stroke, so a stroke crossing a colour's edge carries the gradient it finds),
//!   which answer before the stroke's next samples: the reservoir is a batch late at most.
//! - Blending, dilution and persistence are mapped by the pen's pressure through the brush's own
//!   curves: a light touch blends more and lays less, a heavy one deposits, as SAI's does.
//! - Where the brush drags (its `drag`), its dabs move the paint under them as a wet brush does:
//!   the GPU's smudge carries what lies behind the stroke to the dab, laid over what is there,
//!   blurred as softly as the brush's `blur` says, mixed with the reservoir by how much of what
//!   it lays is its own colour.
//! - Where the brush keeps its paint wet (`keep wet`), its strokes keep what they lay with the
//!   layer between strokes, so paint piles up and the strokes after meet it, as real paint does.

mod color;
mod dab;
mod params;
mod stroke;
mod texture;

pub use color::{linear_to_oklab, linear_to_srgb, oklab_to_linear, srgb_to_linear};
pub use dab::{Dab, FILTERS, LAID_OVER, MOVES_PAINT, OWN_COLOUR, PICKS_BEFORE, PICKS_FROM, TELLS_UNDER, Under};
pub use params::{Curve, MAGIC, Params, data_from_text, read_saimix};
pub use stroke::Stroke;
pub use texture::{TEXTURE_SIDE, paper_grain, tip_mask};

use crate::rec::Record;

// ---------------------------------------------------------------------------
// How a brush looks to the app
// ---------------------------------------------------------------------------

/// How a brush of the motor looks: its tip (the hardness profile), how its dabs build up (each
/// over the last, as the studio page's dabs do), its blend mode, whether it erases, the paper's
/// tooth as the texture its dabs read where they land, whether its dabs move paint and what the
/// strokes of one that does keep with their layer between strokes, and how big a square of its
/// layer's colours under where it starts it wants.
pub fn look(p: &Params) -> Vec<u8> {
    let mut look = Record::new();
    let mut tip = Record::new();
    // the tip: the user's picture where there is one, the hardness profile where there is not
    let (tip_width, tip_height, pixels) = match &p.tip {
        Some((width, height, pixels)) if !pixels.is_empty() => (*width, *height, pixels.clone()),
        _ => (TEXTURE_SIDE, TEXTURE_SIDE, tip_mask(p.hardness)),
    };
    tip.word(1, tip_width).word(2, tip_height).field(3, &pixels);
    look.field(1, &tip.bytes());
    // each dab laid over the last, or towards the dab's ink and never past it (SAI's density
    // capping a stroke), as the brush says
    look.byte(2, u8::from(p.capped && !p.eraser));
    if p.paint_mode == 2 {
        look.word(3, 1);
    }
    if p.eraser {
        look.byte(4, 1);
    }
    if p.grain > 0.001 {
        let mut texture = Record::new();
        let grain = paper_grain();
        // the tooth, softly: the strength takes the texture away, not the paint
        texture.word(1, TEXTURE_SIDE).word(2, TEXTURE_SIDE).field(3, &grain).real(4, 1.0).word(5, 48);
        look.field(5, &texture.bytes());
    }
    let dragging = p.drag > 0.001 && !p.eraser;
    if dragging {
        // its dabs move paint: a wet brush's smear
        look.byte(9, 1);
        if p.keep_wet {
            // the paint its strokes lay stays with the layer, wet, for the strokes after
            look.byte(12, 1);
        }
    }
    if !p.eraser && p.blending > 0.001 {
        // the colours under where the stroke starts, for its first dab's pickup
        look.word(11, 256);
    }
    look.bytes()
}
