// Paint laid apart reads the saved layer and its own paint, and synthesizes directly
// into the layer. The mixed color still rounds through the same packed RGBA8 words.
@group(0) @binding(1) var layer_out: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var grained_tex: texture_storage_2d<rgba8unorm, read_write>;
@group(0) @binding(4) var amount_tex: texture_storage_2d<rgba8unorm, read_write>;
@group(0) @binding(10) var shown_tex: texture_storage_2d<rgba8unorm, read_write>;

fn work_at(p: vec2<i32>) -> vec4<f32> {
    return before_at(p);
}

fn wet_pixel(p: vec2<i32>) -> vec2<i32> {
    return (p - vec2<i32>(st.origin_x, st.origin_y)) >> vec2<u32>(st.run.z);
}

fn grained_at(p: vec2<i32>) -> vec4<f32> {
    return unpack4x8unorm(pack4x8unorm(textureLoad(grained_tex, wet_pixel(p))));
}

// The legacy tile snapshots store each f32 as four raw bytes in RGBA8. Use the same
// encoding so marks and the replaceable tip can copy both paths the same way.
fn amount_at(p: vec2<i32>) -> f32 {
    return bitcast<f32>(pack4x8unorm(textureLoad(amount_tex, wet_pixel(p))));
}

fn shown_at(p: vec2<i32>) -> f32 {
    return bitcast<f32>(pack4x8unorm(textureLoad(shown_tex, wet_pixel(p))));
}

fn put_work(p: vec2<i32>, word: u32) {
    textureStore(layer_out, (p - st.target_origin) >> vec2<u32>(st.run.z), unpack4x8unorm(word));
}

fn put_grained(p: vec2<i32>, word: u32) {
    textureStore(grained_tex, wet_pixel(p), unpack4x8unorm(word));
}

fn put_amount(p: vec2<i32>, value: f32) {
    textureStore(amount_tex, wet_pixel(p), unpack4x8unorm(bitcast<u32>(value)));
}

fn put_shown(p: vec2<i32>, value: f32) {
    textureStore(shown_tex, wet_pixel(p), unpack4x8unorm(bitcast<u32>(value)));
}

@group(2) @binding(0) var<storage, read> stamps: array<WetStamp>;
@group(2) @binding(1) var<storage, read> tiles: array<u32>;

// Each tile finishes its own pixels in stroke order, including the rounding after each dab.
@compute @workgroup_size(8, 8)
fn cs_paint_tiles(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_id) lane: vec3<u32>) {
    var pos = group.xy * 8u + lane.xy;
    let across = tiles[2];
    let shift = st.run.w;
    let tile = pos >> vec2<u32>(shift);
    var at = tile.y * across + tile.x;
    let occupied = tiles[3];
    if (occupied != 0u) {
        at = tiles[occupied + group.x];
        let corner = vec2<u32>(at % across, at / across) << vec2<u32>(shift);
        let blocks = shift - 3u;
        pos = corner + vec2<u32>(group.y & ((1u << blocks) - 1u), group.y >> blocks) * 8u + lane.xy;
    }
    let header = 4u + 2u * at;
    let first = tiles[header];
    let count = tiles[header + 1u];
    let p = wet_sample(pos);
    if (count == 0u || any(p >= st.bbox.zw)) {
        return;
    }
    let selection = selected_at(p);
    if (selection <= 0.0) {
        return;
    }
    var found = found_at(p);
    var laid = false;
    var amount_set = false;
    var shown_set = false;
    for (var i = first; i < first + count; i++) {
        let k = tiles[i];
        let bounds = stamps[k].bbox;
        if (any(p < bounds.xy) || any(p >= bounds.zw)) {
            continue;
        }
        let w = stamps[k];
        let d = deposit_turned(listed_dab(w, k), p, found, selection, stamp_turn(w.at.w));
        if (d.laid) {
            laid = true;
            found.grained = unpack4x8unorm(pack4x8unorm(d.out));
            if (d.amount_set) {
                found.amount = d.amount;
                amount_set = true;
            }
            if (d.shown_set) {
                found.shown = d.shown;
                shown_set = true;
            }
        }
    }
    if (laid) {
        put_grained(p, pack4x8unorm(found.grained));
    }
    if (amount_set) {
        put_amount(p, found.amount);
    }
    if (shown_set) {
        put_shown(p, found.shown);
    }
}

const BLOCK: u32 = 16u;

fn atlas_cell(p: vec2<u32>, k: u32) -> u32 {
    return 2u * CARRIED + (k * st.plot + p.y) * st.plot + p.x;
}

var<workgroup> block_under: array<vec4<f32>, 64>;

@compute @workgroup_size(16, 4)
fn cs_atlas_pickup(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_id) local: vec3<u32>) {
    let lane = local.y * BLOCK + local.x;
    let p = group.xy * 2u + vec2<u32>(local.y & 1u, local.y / 2u);
    let k = group.z * BLOCK + local.x;
    let inside = all(p < vec2<u32>(st.plot));
    if (inside && k < st.count) {
        let w = stamps[k];
        let under = to_mix(layer_at(plot_point(w, plot_t(vec2<f32>(p), st.plot), stamp_turn(w.at.w))));
        block_under[lane] = under;
        carry[atlas_cell(p, k)] = under;
    }
    workgroupBarrier();
    if (inside && local.x == 0u) {
        var color = vec4<f32>(0.0);
        for (var j = 0u; j < min(BLOCK, st.count - k); j++) {
            let w = stamps[k + j];
            color = mix(mix(block_under[lane + j], color, w.mixing.y), to_mix(w.paint), w.mixing.z);
        }
        carry[atlas_cell(p, st.count + group.z)] = color;
    }
}

@compute @workgroup_size(8, 8)
fn cs_atlas_carries(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.xy;
    if (any(p >= vec2<u32>(st.plot))) { return; }
    let first = carry[atlas_cell(p, 0u)];
    let blocks = (st.count + BLOCK - 1u) / BLOCK;
    carry[atlas_cell(p, st.count + blocks)] = first;
    var color = first;
    if (st.kept >= 0) {
        color = plot_at(CARRIED_PLOT, 0u, st.carried, plot_t(vec2<f32>(p), st.plot));
    }
    // A block has already mixed the sampled colors. Its first stamp also
    // holds the fraction of incoming paint that survives all sixteen dabs.
    for (var b = 0u; b < blocks; b++) {
        let offset = atlas_cell(p, st.count + b);
        let mixture = carry[offset];
        carry[offset] = color;
        color = mixture + stamps[b * BLOCK].more.z * color;
    }
}

@compute @workgroup_size(8, 8)
fn cs_atlas_plots(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = id.xy;
    if (any(p >= vec2<u32>(st.plot))) { return; }
    let blocks = (st.count + BLOCK - 1u) / BLOCK;
    var walk: WetWalk;
    walk.under_first = carry[atlas_cell(p, st.count + blocks)];
    walk.carried = carry[atlas_cell(p, st.count + id.z)];
    for (var k = id.z * BLOCK; k < min((id.z + 1u) * BLOCK, st.count); k++) {
        let site = atlas_cell(p, k);
        let w = stamps[k];
        walk = wet_mix_step(walk, w.mixing, carry[site], to_mix(w.paint));
        carry[site] = kept_paint(from_mix(walk.out), vec4<f32>(0.0));
    }
    if (id.z + 1u == blocks) {
        carry[(1u - st.index) * CARRIED + p.y * st.plot + p.x] = kept_paint(walk.out, vec4<f32>(0.0));
    }
}
