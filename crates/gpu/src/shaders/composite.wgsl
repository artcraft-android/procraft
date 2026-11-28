// Layer compositing, blend modes and stroke commits. Read pixels directly, offsetting cropped
// stroke previews by their origin.
// Colours are premultiplied; blend modes work on straight colour (separable and non-separable
// modes as usually defined for compositing).

struct LayerUniform {
    opacity: f32,
    // 0: no stroke on this layer, 1: the stroke paints, 2: it erases, 3: it paints alpha-locked,
    // 4: it takes the layer's place where it reaches (5: the same, 8 bits a channel); 6: the
    // colour `solid` fills what is selected (the selection bound as the stroke), 7: the same
    // alpha-locked
    stroke_mode: u32,
    stroke_opacity: f32,
    blend: u32,
    // how the layer is clipped: CLIP_NONE, CLIP_BY_BASE, CLIP_ATOP or CLIP_BASE
    clipped: u32,
    // the stroke's texturized grain: -1 for none, else a layer of `grains`
    grain: i32,
    grain_scale: f32,
    grain_depth: f32,
    // premultiplied colour for fs_solid
    solid: vec4<f32>,
    // the stroke's wet edges (0..1, negative as a preview draws them) and burnt edges (0..1), its
    // alpha threshold (negative for none), and its grain's brightness and contrast (-1..1)
    wet: f32,
    burnt: f32,
    threshold: f32,
    grain_brightness: f32,
    grain_contrast: f32,
    // 1: the layer shows through its mask (mask_tex); 1: the stroke being drawn is on the mask
    masked: f32,
    stroke_on_mask: f32,
    // how the stroke blends into the layer: a blend mode's number (0: normal) in the low byte,
    // with STROKE_LUMINANCE for luminance blending
    stroke_blend: u32,
    // an onion skin's colour (rgb), screened over the layer, and how much (a)
    tint: vec4<f32>,
    // the stroke's texturized grain turned, radians, and how it and the burnt edges combine with
    // the stroke (blend modes' numbers)
    grain_rotation: f32,
    grain_blend: u32,
    burnt_blend: u32,
    // 1: the grain read unfiltered (sharp)
    grain_sharp: f32,
    // a dual brush's second stroke (second_tex): how its coverage combines with the first's (a
    // blend mode's number + 1; 0: none), and where it is cut first (negative: not cut)
    dual: u32,
    dual_threshold: f32,
    // 1: the clip base shows through its own mask (clip_mask_tex), which clipping follows
    clip_masked: f32,
    // pixels a side of the image the grain is read from
    grain_side: f32,
    // how many of this canvas's pixels a pixel of the canvas its strokes are given in takes, and
    // where this one's top left is in those (x: the scale, yz: the point): grain fixed to the
    // canvas is read where it is on that canvas
    scaled: vec4<f32>,
    // the paper: how strongly its hollows take the stroke's paint away (0: the stroke takes no
    // paper), how many canvas pixels a pixel of its tile covers, how deep it shows in the
    // background (0: a flat colour), and its tooth (0: soft, 1: only what stands above the
    // strength takes paint)
    paper: vec4<f32>,
    // where the grain fixed to the canvas starts, in tiles (xy): a fill's place of its own
    grain_start: vec4<f32>,
    layer_origin: vec2<i32>,
    clip_origin: vec2<i32>,
    mask_origin: vec2<i32>,
    clip_mask_origin: vec2<i32>,
}

// in stroke_blend: the stroke mixed in by its coverage in squared colour (nearer to light)
const STROKE_LUMINANCE: u32 = 256u;
// in stroke_blend: the stroke's paint mixes into what the layer holds as it goes and is cut at its
// alpha threshold, as mixed in (see `mixed_cut`)
const STROKE_MIXES: u32 = 512u;

// in clipped: not clipped; multiplied by the alpha of the base it is clipped to (clip_tex), drawn
// without it; blended onto its base (the backdrop) in their clipping group; the group's base,
// written as it is (fs_blend, nothing read below)
const CLIP_NONE: u32 = 0u;
const CLIP_BY_BASE: u32 = 1u;
const CLIP_ATOP: u32 = 2u;
const CLIP_BASE: u32 = 3u;

@group(0) @binding(0) var layer_tex: texture_2d<f32>;
@group(0) @binding(1) var stroke_tex: texture_2d<f32>;
@group(0) @binding(2) var clip_tex: texture_2d<f32>;
@group(0) @binding(3) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(4) var grains: texture_2d_array<f32>;
@group(0) @binding(5) var grain_smp: sampler;
@group(0) @binding(6) var mask_tex: texture_2d<f32>;
@group(0) @binding(7) var second_tex: texture_2d<f32>;
@group(0) @binding(8) var clip_mask_tex: texture_2d<f32>;
@group(0) @binding(9) var paper_tex: texture_2d<f32>;
@group(1) @binding(0) var<uniform> lu: LayerUniform;

// one triangle covering the target
@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// the stroke's coverage at p moved by o, held at the edges
fn stroke_alpha(p: vec2<i32>, o: vec2<i32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(stroke_tex));
    return textureLoad(stroke_tex, clamp(p + o, vec2<i32>(0), dims - 1), 0).a;
}

// a grain's value made lighter or darker and of more or less contrast
fn grain_look(g: f32) -> f32 {
    return clamp((g - 0.5) * (1.0 + lu.grain_contrast) + 0.5 + lu.grain_brightness, 0.0, 1.0);
}

// the stroke at a pixel, and how much its burnt edges show there
struct StrokePixel {
    s: vec4<f32>,
    burn: f32,
}

// a stroke cut as its paint mixes into the layer (see `mixed_cut`): what it lays over the layer,
// and how much of it (with its second's) shows before the cut
struct Cut {
    s: vec4<f32>,
    shown: f32,
}

// A stroke whose paint mixes into what the layer holds as it goes (Uniform and Intense Blending),
// cut at its alpha threshold: cut as its paint mixes into the layer's. `first` is the stroke as its
// stamps laid it, `a` how much of it shows (its edges, grain and paper taken in), `under` the
// layer. Over the layer's own paint the paint as mixed always passes the threshold, so the
// stroke's edge there blends into that paint as its stamps mixed it, never cut hard; on a clear
// layer it is cut hard. Wherever the stroke shows past the threshold, the paint as mixed shows
// whole. A Normal second's own colour shows only where neither the first nor the layer holds
// paint past the threshold: its rim rings what the stroke lays on a clear layer and never crosses
// paint the layer already holds, so strokes drawn one over another join.
fn mixed_cut(first: vec4<f32>, a: f32, p: vec2<i32>, under: vec4<f32>) -> Cut {
    let mixed = first + under * (1.0 - first.a);
    let through = mixed.a > lu.threshold;
    var colour = select(vec4<f32>(0.0), vec4<f32>(unpremultiply(mixed), 1.0), through);
    // how much of the colour is the stroke's, the rest the layer's
    var amount = select(first.a, 1.0, through);
    var shown = a;
    if (lu.dual != 0u) {
        let t = textureLoad(second_tex, p, 0);
        var b = t.a;
        let cut = lu.dual_threshold >= 0.0;
        if (cut) {
            b = select(0.0, 1.0, b > lu.dual_threshold);
        }
        let mode = dual_mode(lu.dual);
        shown = dual_rise(dual_combine(a, b, mode), first.a, mode);
        if (mode == 0u) {
            // the second's share of the colour: cut as well, all of it wherever the paint as
            // mixed isn't through; otherwise as far as the first leaves room
            let w = select((1.0 - amount) * b, select(0.0, b, !through), cut);
            colour = mix(colour, vec4<f32>(t.rgb / max(t.a, 1e-6), 1.0), w);
            amount = mix(amount, 1.0, w);
        }
    }
    // the paint as mixed, taken back out of the layer: what goes over it
    var out = colour;
    if (amount > 0.0) {
        out = clamp((colour - under) / amount + under, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    let on = select(0.0, 1.0, shown > lu.threshold);
    return Cut(vec4<f32>(min(out.rgb, vec3<f32>(out.a)), out.a) * on, shown);
}

// the stroke at a pixel over the layer's pixel `under` (read only by a stroke cut as its paint
// mixes in): its build-up, its edges, the paper grain fixed to the canvas, its threshold and its
// opacity
fn stroke_pixel(p: vec2<i32>, under: vec4<f32>) -> StrokePixel {
    var s = textureLoad(stroke_tex, p, 0);
    // what the stamps laid, before the edges, grain and second change it
    let first = s;
    let laid = s.a;
    // cut as its paint mixes into the layer (the classic combine's second as it was)
    let mixes = (lu.stroke_blend & STROKE_MIXES) != 0u && lu.threshold >= 0.0 && (lu.dual & DUAL_CLASSIC) == 0u;
    if (lu.wet < 0.0 && s.a > 0.0) {
        // a preview: how much of an edge the pixel is (its coverage above its neighbours' a few
        // pixels away), the edges a little stronger and the inside as it is (as measured: at
        // full, a wide brush's rim 4% stronger, its middle and a thin line unchanged)
        let d = 3;
        let around = 0.25 * (stroke_alpha(p, vec2<i32>(d, 0)) + stroke_alpha(p, vec2<i32>(-d, 0)) + stroke_alpha(p, vec2<i32>(0, d)) + stroke_alpha(p, vec2<i32>(0, -d)));
        let edge = clamp((s.a - around) * 2.0, 0.0, 1.0);
        let wet_a = min(s.a * (1.0 - lu.wet * 0.1 * edge), 1.0);
        s = s * (wet_a / s.a);
    } else if (lu.wet > 0.0 && s.a > 0.0) {
        // on the canvas the paint pools (see pooled_over)
        s = s * mix(1.0, pooled_over(s.a), lu.wet);
    }
    let built = s.a;
    if (lu.grain >= 0) {
        let at = (vec2<f32>(p) + 0.5) / lu.scaled.x + lu.scaled.yz;
        let gc = cos(lu.grain_rotation);
        let gs = sin(lu.grain_rotation);
        let uv = vec2<f32>(at.x * gc - at.y * gs, at.x * gs + at.y * gc) / lu.grain_scale + lu.grain_start.xy;
        let sharp = lu.grain_sharp > 0.5;
        // a brush file's own image has the fine detail itself; ours only stands in for it
        let own = lu.grain_side > 256.0;
        let level = max(log2(lu.grain_side / lu.grain_scale), 0.0);
        var raw = textureSampleLevel(grains, grain_smp, uv, lu.grain, select(level, 0.0, sharp && !own)).r;
        if (sharp) {
            if (own) {
                // unfiltered: the texel under it at its level
                let l = i32(round(level));
                raw = textureLoad(grains, vec2<i32>(fract(uv) * vec2<f32>(textureDimensions(grains, l))), lu.grain, l).r;
            } else {
                raw = sharp_grain(raw, uv);
            }
        }
        let g = grain_look(raw);
        // the coverage and the grain combined by the grain's blend mode, as deep as it says, and
        // only where the stroke is; a rise held to what the stamps laid (with a second, once
        // that is combined too)
        var a = grain_combine(s.a, g, lu.grain_depth, lu.grain_blend);
        if (lu.dual == 0u) {
            a = rise_held(a, laid);
        }
        s = s * (a / max(s.a, 1e-6));
    }
    // the paper, fixed to the canvas, whatever the brush: its hollows take a share of the paint
    if (lu.paper.x > 0.0) {
        let at = (vec2<f32>(p) + 0.5) / lu.scaled.x + lu.scaled.yz;
        let h = paper_height(at);
        // soft, a share by how low it is; with a tooth, a step a little below the strength
        let soft = 1.0 - lu.paper.x * (1.0 - h);
        let sharp = smoothstep(lu.paper.x - 2.0 * TOOTH_EDGE, lu.paper.x, h);
        s = s * mix(soft, sharp, lu.paper.w);
    }
    // a dual brush's second: its coverage (cut at its threshold) combined with the first's by
    // the dual mode, or by Normal showing where the first doesn't
    if (lu.dual != 0u && !mixes) {
        let t = textureLoad(second_tex, p, 0);
        var b = t.a;
        if (lu.dual_threshold >= 0.0) {
            b = select(0.0, 1.0, b > lu.dual_threshold);
        }
        let mode = dual_mode(lu.dual);
        let a = dual_rise(dual_combine(s.a, b, mode), laid, mode);
        // the first's colour; by Normal turned toward the second's (drawn in the stroke's colour)
        // as far as the second shows where the first laid little, so where the first fades out
        // the two meet smoothly, not at a seam of whatever colour the first's faintest paint
        // holds; the second's wherever the first left nothing
        let toward = select(select(0.0, clamp((1.0 - laid) * b, 0.0, 1.0), mode == 0u), 1.0, s.a <= 0.0);
        let first_colour = s.rgb / max(s.a, 1e-6);
        let second_colour = t.rgb / max(t.a, 1e-6);
        var colour = mix(first_colour, second_colour, toward);
        if ((lu.dual & DUAL_CLASSIC) != 0u && s.a > 0.0) {
            // the classic combine: the first's colour whole and the second's share added up
            colour = (first_colour + second_colour * toward) / (1.0 + toward);
        }
        s = vec4<f32>(colour * a, a);
    }
    var shown = s.a;
    if (mixes) {
        let cut = mixed_cut(first, s.a, p, under);
        s = cut.s;
        shown = cut.shown;
    }
    // burnt edges show where the stroke is thin: where its paper grain or its second took paint
    // away, or without either wherever it is less than full
    var burn = 0.0;
    if (lu.burnt > 0.0 && built > 0.0) {
        burn = lu.burnt * select(1.0 - shown, abs(built - shown), lu.grain >= 0 || lu.dual != 0u);
    }
    if (!mixes && lu.threshold >= 0.0 && s.a > 0.0) {
        let on = select(0.0, 1.0, s.a > lu.threshold);
        s = s * (on / s.a);
    }
    return StrokePixel(s * lu.stroke_opacity, burn);
}

// (never a stroke cut as its paint mixes in, which is committed reading the layer)
fn stroke_at(p: vec2<i32>) -> vec4<f32> {
    return stroke_pixel(p, vec4<f32>(0.0)).s;
}

// burnt edges: the stroke's result `r` blended once more with the paint that was under it, by
// `w` (nothing shows where the layer was empty)
fn burnt(under: vec4<f32>, r: vec4<f32>, w: f32) -> vec4<f32> {
    if (w <= 0.0) {
        return r;
    }
    let b = blend(under, r, lu.burnt_blend);
    return mix(r, vec4<f32>(unpremultiply(b) * r.a, r.a), clamp(w, 0.0, 1.0));
}

// a layer with the stroke in progress on it applied
fn with_stroke(c0: vec4<f32>, p: vec2<i32>) -> vec4<f32> {
    var c = c0;
    if (lu.stroke_mode == 4u) {
        // where it reaches its alpha is marked by 1, so that clear can be laid down as well
        let t = textureLoad(stroke_tex, p, 0);
        return select(c0, vec4<f32>(t.rgb, t.a - 1.0), t.a >= 0.5);
    }
    if (lu.stroke_mode == 5u) {
        // the same in a stroke of 8 bits a channel: its alpha a half more, halved
        let t = textureLoad(stroke_tex, p, 0);
        return select(c0, vec4<f32>(t.rgb, 2.0 * t.a - 1.0), t.a >= 0.25);
    }
    if (lu.stroke_mode == 6u || lu.stroke_mode == 7u) {
        // a colour (solid) filling what is selected (the stroke's red): over the layer as much as
        // is selected (6), or only over its paint with its alpha kept (7)
        let k = textureLoad(stroke_tex, p, 0).r;
        let locked = vec4<f32>(lu.solid.rgb * (k * c0.a) + c0.rgb * (1.0 - k), c0.a);
        let over = vec4<f32>(lu.solid.rgb * k, k) + c0 * (1.0 - k);
        return select(over, locked, lu.stroke_mode == 7u);
    }
    if (lu.stroke_mode != 0u) {
        let px = stroke_pixel(p, c0);
        let s = px.s;
        // where the stroke left nothing (no paint, no burnt edge) the layer is as it was
        if (s.a <= 0.0 && px.burn <= 0.0) {
            return c0;
        }
        if (lu.stroke_mode == 2u) {
            c = c * (1.0 - s.a);
        } else {
            // painted (1), or recoloured keeping the layer's alpha (3): the blend written once, as
            // Direct3D 12's compiler takes a long while over each copy of its modes
            let painted = burnt(c0, stroke_into(c, s), px.burn);
            c = select(painted, painted * (c.a / max(painted.a, 1e-6)), lu.stroke_mode == 3u);
        }
    }
    return c;
}

// a layer as it composites: stroke, mask, clipping, opacity
fn layer_color(p: vec2<i32>) -> vec4<f32> {
    var c = textureLoad(layer_tex, p - lu.layer_origin, 0);
    var m = vec4<f32>(1.0);
    if (lu.masked > 0.5) {
        m = textureLoad(mask_tex, p - lu.mask_origin, 0);
    }
    // the stroke goes into the layer, or into its mask: one place for it (its blend written once)
    let into_mask = lu.stroke_on_mask > 0.5;
    let stroked = with_stroke(select(c, m, into_mask), p);
    if (into_mask) {
        m = stroked;
    } else {
        c = stroked;
    }
    if (lu.masked > 0.5) {
        // the mask shows the layer as much as it is light (and opaque)
        c = c * clamp(dot(m.rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
    }
    if (lu.clipped == CLIP_BY_BASE) {
        var base = textureLoad(clip_tex, p - lu.clip_origin, 0).a;
        if (lu.clip_masked > 0.5) {
            // the base as its mask shows it
            base = base * clamp(dot(textureLoad(clip_mask_tex, p - lu.clip_mask_origin, 0).rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
        }
        c = c * base;
    }
    if (lu.tint.a > 0.0) {
        // screen, premultiplied: black leaves the layer as it is
        c = vec4<f32>(mix(c.rgb, c.rgb + lu.tint.rgb * (vec3<f32>(c.a) - c.rgb), lu.tint.a), c.a);
    }
    return c * lu.opacity;
}

// Normal layers: blended "over" by the pipeline
@fragment
fn fs_layer(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return layer_color(vec2<i32>(pos.xy));
}

// other modes: read what is below and write the result. In a clipping group a layer blends onto
// the base as if that were opaque and shows as much as the base does, the base's alpha kept (as
// alpha lock paints); the base itself is written as it is.
@fragment
fn fs_blend(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let c = layer_color(p);
    let b = textureLoad(backdrop_tex, p, 0);
    let atop = lu.clipped == CLIP_ATOP;
    var r = blend(select(b, vec4<f32>(unpremultiply(b), 1.0), atop), c, lu.blend);
    if (atop) {
        r = vec4<f32>(r.rgb * b.a, b.a);
    }
    return select(r, c, lu.clipped == CLIP_BASE);
}

// A filter layer: what is below it (the backdrop) run through its filter (layer_tex), taken as far
// as the layer's mask shows it; by a mode other than normal, that blended with the backdrop (the
// filtered colour as it is where nothing was below); then taken as far as the layer's opacity, and
// the base it is clipped to, say. Clipped in a clipping group, it shows only as much as the base
// does.
@fragment
fn fs_filter(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let b = textureLoad(backdrop_tex, p, 0);
    var m = textureLoad(layer_tex, p - lu.layer_origin, 0);
    if (lu.masked > 0.5) {
        m = mix(b, m, clamp(dot(textureLoad(mask_tex, p - lu.mask_origin, 0).rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0));
    }
    var r = m;
    if (lu.blend != 0u && m.a > 0.0 && b.a > 0.0) {
        r = vec4<f32>(clamp(blend_rgb(unpremultiply(b), unpremultiply(m), lu.blend), vec3<f32>(0.0), vec3<f32>(1.0)) * m.a, m.a);
    }
    if (lu.clipped == CLIP_ATOP) {
        r = vec4<f32>(unpremultiply(r) * b.a, b.a);
    }
    var k = lu.opacity;
    if (lu.clipped == CLIP_BY_BASE) {
        var base = textureLoad(clip_tex, p - lu.clip_origin, 0).a;
        if (lu.clip_masked > 0.5) {
            base = base * clamp(dot(textureLoad(clip_mask_tex, p - lu.clip_mask_origin, 0).rgb, vec3<f32>(0.299, 0.587, 0.114)), 0.0, 1.0);
        }
        k = k * base;
    }
    return mix(b, r, clamp(k, 0.0, 1.0));
}

// how far below the strength a paper's tooth begins to take paint, and is half way
const TOOTH_EDGE: f32 = 0.04;

// how high the paper stands at canvas point `at` (0 a hollow, 1 a peak): its tile repeated, each
// of its pixels lu.paper.y canvas pixels across
fn paper_height(at: vec2<f32>) -> f32 {
    let side = f32(textureDimensions(paper_tex).x);
    let level = max(log2(1.0 / lu.paper.y), 0.0);
    return textureSampleLevel(paper_tex, grain_smp, at / (lu.paper.y * side), level).r;
}

// the background colour (written, not blended); with a paper that shows in it, its hollows
// darker as deep as it says
@fragment
fn fs_solid(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    if (lu.paper.z > 0.0 && lu.solid.a > 0.0) {
        let at = pos.xy / lu.scaled.x + lu.scaled.yz;
        let shade = 1.0 - lu.paper.z * (1.0 - paper_height(at));
        return vec4<f32>(lu.solid.rgb * shade, lu.solid.a);
    }
    return lu.solid;
}

// the finished stroke at its opacity: blended "over" into the layer to paint, or as
// "destination out" to erase
@fragment
fn fs_commit(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return stroke_at(vec2<i32>(pos.xy));
}

// the finished stroke on an alpha-locked layer, or blended by a mode (written to a scratch
// texture, copied back)
@fragment
fn fs_commit_locked(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    return with_stroke(textureLoad(layer_tex, p - lu.layer_origin, 0), p);
}

// ---- blending -------------------------------------------------------------------------------


// premultiplied colour squared (nearer to light), and back
fn squared(c: vec4<f32>) -> vec4<f32> {
    let u = unpremultiply(c);
    return vec4<f32>(u * u * c.a, c.a);
}

fn unsquared(c: vec4<f32>) -> vec4<f32> {
    let u = unpremultiply(c);
    return vec4<f32>(sqrt(u) * c.a, c.a);
}

// the stroke `s` into the layer `b`: blended by its mode, and with luminance blending mixed in
// by its coverage in squared colour (the colour it lays down where it covers fully, mixed with
// the layer's). One way out, at the end: Samsung's Xclipse compiler, given a return part way
// with more after it, drew every pixel of an open stroke's layer wrong (black, or partly covered
// pixels solid: #153), whichever way the pixel went.
fn stroke_into(b: vec4<f32>, s: vec4<f32>) -> vec4<f32> {
    let mode = lu.stroke_blend & 255u;
    var into = blend(b, s, mode);
    if ((lu.stroke_blend & STROKE_LUMINANCE) != 0u && mode != 26u && mode != 29u && s.a > 0.0) {
        let cb = unpremultiply(b);
        let cs = unpremultiply(s);
        let mixed = clamp(blend_rgb(cb, cs, mode), vec3<f32>(0.0), vec3<f32>(1.0));
        let full = vec4<f32>((1.0 - b.a) * cs + b.a * mixed, 1.0);
        into = unsquared(mix(squared(b), squared(full), s.a));
    }
    return into;
}

