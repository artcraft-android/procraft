struct Patch {
    source: vec2<i32>,
    dest: vec2<i32>,
    size: vec2<i32>,
    amount: u32,
    empty: u32,
}

@group(0) @binding(0) var<uniform> region: Patch;
@group(0) @binding(1) var before: texture_2d<f32>;
@group(0) @binding(2) var grained: texture_2d<f32>;
@group(0) @binding(3) var amount: texture_2d<f32>;
@group(0) @binding(4) var shown: texture_2d<f32>;
@group(0) @binding(5) var out_before: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(6) var out_grained: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(7) var out_amount: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(8) var out_shown: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8)
fn copy_half(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    if (any(at >= region.size)) { return; }
    let src = region.source + at * 2;
    let dst = region.dest + at;
    let base = textureLoad(before, src, 0);
    var color = base;
    var cover = vec4<f32>(0.0);
    var fill = vec4<f32>(0.0);
    if (region.empty == 0u) {
        color = textureLoad(grained, src, 0);
        cover = textureLoad(shown, src, 0);
        if (region.amount != 0u) { fill = textureLoad(amount, src, 0); }
    }
    textureStore(out_before, dst, base);
    textureStore(out_grained, dst, color);
    textureStore(out_shown, dst, cover);
    if (region.amount != 0u) { textureStore(out_amount, dst, fill); }
}

// Only upscale the change made by the tip, so settled edges and grain stay sharp.
fn difference(at: vec2<i32>) -> vec4<f32> {
    return textureLoad(grained, at, 0) - textureLoad(before, region.source + at * 2, 0);
}

@compute @workgroup_size(8, 8)
fn expand_half(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    if (any(at >= region.size)) { return; }
    let p = region.dest + at;
    let q = p / 2;
    let last = vec2<i32>(i32(region.amount), i32(region.empty));
    let f = vec2<f32>(p % 2) * 0.5;
    let a = difference(q);
    let b = difference(min(q + vec2<i32>(1, 0), last));
    let c = difference(min(q + vec2<i32>(0, 1), last));
    let d = difference(min(q + vec2<i32>(1, 1), last));
    let base = textureLoad(before, region.source + p, 0);
    let mixed = clamp(base + mix(mix(a, b, f.x), mix(c, d, f.x), f.y), vec4<f32>(0.0), vec4<f32>(1.0));
    textureStore(out_before, p, vec4<f32>(min(mixed.rgb, vec3<f32>(mixed.a)), mixed.a));
}
