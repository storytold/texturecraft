// Invert a clone destination's blending once per source texel (the single-draw case of
// CloneBase::paint in crates/paint/src/pickup/clone_base.rs, whose guards and clamps this repeats)

struct CloneOverParams {
    // The first source texel and the texel of the band below the destination that it is painted on
    source: vec2<u32>,
    under: vec2<u32>,
    size: vec2<u32>,
    // Texels per output row
    pitch: u32,
    layer: u32,
    // Per component of the texel: BLEND_* below, and whether it stores a signed value
    blends: vec4<u32>,
    signs: vec4<u32>,
    // 1 when the texel holds one channel of three components, all read from the first map
    color: u32,
}

@group(0) @binding(0) var<uniform> params: CloneOverParams;
@group(0) @binding(1) var source_map: texture_2d_array<u32>;
@group(0) @binding(2) var under_0: texture_2d<f32>;
@group(0) @binding(3) var under_1: texture_2d<f32>;
@group(0) @binding(4) var under_2: texture_2d<f32>;
@group(0) @binding(5) var under_3: texture_2d<f32>;
// Two words per texel, laid out as the RGBA16 source map
@group(0) @binding(6) var<storage, read_write> compensated: array<u32>;

const BLEND_KEEP: u32 = 0u;
const BLEND_ADD: u32 = 1u;
const BLEND_MULTIPLY: u32 = 2u;
const BLEND_NORMAL_DETAIL: u32 = 3u;

// f32::EPSILON
const EPSILON: f32 = 1.1920929e-7;

fn to_u16(value: f32) -> u32 {
    return u32(clamp(value, 0.0, 1.0) * 65535.0 + 0.5);
}

fn component(blend: u32, has_sign: bool, stored: u32, base: f32) -> u32 {
    if blend == BLEND_KEEP { return stored; }

    var goal = f32(stored) * (1.0 / 65535.0);
    if has_sign { goal = goal * 2.0 - 1.0; }

    // Any paint leaves a black background black, so the CPU stores the neutral one
    var paint = 1.0;
    if blend == BLEND_ADD {
        paint = goal - base;
    } else if abs(base) > EPSILON {
        paint = 1.0 + (goal - base) / base;
    }
    return select(to_u16(paint), to_u16(paint * 0.5 + 0.5), has_sign);
}

// The detail normal whose reorientation onto `base` gives `goal`
fn detail(base: vec3<f32>, goal: vec3<f32>) -> vec3<f32> {
    let t = base * 2.0 - vec3(1.0, 1.0, 0.0);
    let n = goal * 2.0 - 1.0;
    let divisor = dot(t, t) - t.z;
    if abs(divisor) <= EPSILON || t.z <= EPSILON { return goal; }

    let u = t * (dot(t, n) / divisor) - n;
    let size = length(u);
    if size <= 0.0 { return vec3(0.5); }
    return vec3(-u.xy, u.z) / size * 0.5 + 0.5;
}

@compute @workgroup_size(8, 8)
fn take_out(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= params.size) { return; }

    var texel = textureLoad(source_map, params.source + id.xy, params.layer, 0);
    let below = params.under + id.xy;
    let first = textureLoad(under_0, below, 0);
    if params.blends.x == BLEND_NORMAL_DETAIL {
        let paint = detail(first.rgb, vec3<f32>(texel.rgb) * (1.0 / 65535.0));
        texel = vec4(to_u16(paint.x), to_u16(paint.y), to_u16(paint.z), texel.a);
    } else {
        var base = first;
        if params.color == 0u {
            base = vec4(first.x, textureLoad(under_1, below, 0).x, textureLoad(under_2, below, 0).x, textureLoad(under_3, below, 0).x);
        }
        texel = vec4(
            component(params.blends.x, params.signs.x != 0u, texel.x, base.x),
            component(params.blends.y, params.signs.y != 0u, texel.y, base.y),
            component(params.blends.z, params.signs.z != 0u, texel.z, base.z),
            component(params.blends.w, params.signs.w != 0u, texel.w, base.w),
        );
    }

    let index = 2u * (id.y * params.pitch + id.x);
    compensated[index] = texel.x | (texel.y << 16u);
    compensated[index + 1u] = texel.z | (texel.w << 16u);
}
