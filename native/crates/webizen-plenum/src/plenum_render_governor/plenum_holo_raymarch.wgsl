// Webizen Plenum (`webizen-plenum`) Depth-Interleaved `HOLO 0x0306` Phase-Space Raymarch Shader.
// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//
// Renders static and rigid-articulated (`AREF`/`INST`) `.10d` v2 `M64HoloRecord` volumes inside
// a 12-triangle proxy lens box with adaptive scale-space harmonic order `K in [1..12]`,
// bounded `< 32`-step sphere tracing, and exact `@builtin(frag_depth)` output so holographic
// geometry interleaves cleanly with GPU-skinned triangle actors and `M64` terrain.

struct PlenumHoloParams {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    sun_dir: vec4<f32>,
    harmonic_k: u32,
    max_steps: u32,
    segment_count: u32,
    _pad: u32,
};

struct M64HoloRecord {
    center_radius: vec4<f32>,   // xyz = center in local space, w = base radius
    albedo_rough: vec4<f32>,    // rgb = linear albedo, a = roughness
    harmonic_coeffs: vec4<f32>, // low-order scale-space harmonic amplitudes (k = 1..4)
    harmonic_freq: vec4<f32>,   // spatial frequencies for k = 1..4
};

@group(0) @binding(0) var<uniform> u_params: PlenumHoloParams;
@group(0) @binding(1) var<storage, read> u_segments: array<M64HoloRecord>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
};

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@vertex
fn vs_holo_proxy(@location(0) world_vertex: vec3<f32>) -> VsOut {
    var out: VsOut;
    out.clip_pos = u_params.view_proj * vec4<f32>(world_vertex, 1.0);
    out.world_pos = world_vertex;
    return out;
}

fn eval_holo_sdf(p: vec3<f32>, k_max: u32) -> vec2<f32> {
    var d_min = 1e6;
    var hit_idx = 0.0;
    let n = min(u_params.segment_count, 64u);
    for (var i = 0u; i < n; i = i + 1u) {
        let seg = u_segments[i];
        let q = p - seg.center_radius.xyz;
        var d = length(q) - seg.center_radius.w;
        if (k_max >= 2u) {
            let f1 = seg.harmonic_freq.x;
            d = d + seg.harmonic_coeffs.x * sin(q.x * f1) * cos(q.y * f1) * sin(q.z * f1);
        }
        if (k_max >= 4u) {
            let f2 = seg.harmonic_freq.y;
            d = d + seg.harmonic_coeffs.y * sin(q.x * f2 + q.z * f2);
        }
        if (d < d_min) {
            d_min = d;
            hit_idx = f32(i);
        }
    }
    return vec2<f32>(d_min, hit_idx);
}

fn eval_normal(p: vec3<f32>, k_max: u32) -> vec3<f32> {
    let e = 0.0025;
    let dx = eval_holo_sdf(p + vec3<f32>(e, 0.0, 0.0), k_max).x - eval_holo_sdf(p - vec3<f32>(e, 0.0, 0.0), k_max).x;
    let dy = eval_holo_sdf(p + vec3<f32>(0.0, e, 0.0), k_max).x - eval_holo_sdf(p - vec3<f32>(0.0, e, 0.0), k_max).x;
    let dz = eval_holo_sdf(p + vec3<f32>(0.0, 0.0, e), k_max).x - eval_holo_sdf(p - vec3<f32>(0.0, 0.0, e), k_max).x;
    return normalize(vec3<f32>(dx, dy, dz));
}

@fragment
fn fs_holo_raymarch(in: VsOut) -> FsOut {
    let ro = u_params.camera_pos.xyz;
    let rd = normalize(in.world_pos - ro);
    let max_steps = min(u_params.max_steps, 31u);
    let k_max = clamp(u_params.harmonic_k, 1u, 12u);

    var t = max(length(in.world_pos - ro) - 2.0, 0.05);
    var hit = false;
    var hit_idx = 0u;
    var p = ro + rd * t;

    for (var s = 0u; s < max_steps; s = s + 1u) {
        p = ro + rd * t;
        let res = eval_holo_sdf(p, k_max);
        if (res.x < 0.0015) {
            hit = true;
            hit_idx = u32(res.y);
            break;
        }
        t = t + max(res.x, 0.01);
        if (t > 600.0) {
            break;
        }
    }

    if (!hit) {
        discard;
    }

    let n = eval_normal(p, k_max);
    let sun = normalize(u_params.sun_dir.xyz);
    let ndotl = max(dot(n, sun), 0.0);
    let seg = u_segments[hit_idx];
    let lit = seg.albedo_rough.rgb * (0.28 + 0.72 * ndotl);

    let clip = u_params.view_proj * vec4<f32>(p, 1.0);
    let frag_z = clamp(clip.z / max(clip.w, 1e-5), 0.0, 1.0);

    var out: FsOut;
    out.color = vec4<f32>(lit, 1.0);
    out.depth = frag_z;
    return out;
}
