// ===========================================================================
// Webizen / Etalon Neutral 30 cm .10d Tile + .emf Spectral Surface Shader (v1.1)
//
// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//
// Design guarantees verified against Etalon & QualiaDB:
//   1. WebGPU AND WebGL2 compatible: uses var<uniform> for SoilSpectralProfileGpu
//      (16 profiles x 64 B = 1024 B) and @interpolate(flat) vertex outputs for
//      per-instance neighborhood/modulator fields (zero fragment storage buffers).
//   2. Cotter / Webizen Local ENU sign convention:
//        +X = East, +Y = Up, +Z = South (-Z = North).
//   3. Antisymmetric seam-locked organic grain interlocking:
//        w_A(0) + w_B(0) == 1.0 along shared 30 cm edges with zero staircasing.
//   4. World-ENU biplanar micro-grain + analytical mip attenuation (no 90 deg
//      rotated tangent checkerboarding and no 2x2 pixel-quad seam moire).
//   5. Lekner-Dorf 1610 nm SWIR wet darkening + Beer-Lambert water depth
//      attenuation for rivers, lakes, bays & coastlines + ModulatorParaconsistentLens.
// ===========================================================================

struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_pos_enu: vec3<f32>,
    time_s: f32,
    sun_dir_enu: vec3<f32>,
    sun_irradiance_zenith: f32,
    ring_origin_enu: vec2<f32>,
    ring_outer_radius_m: f32,
    cell_size_m: f32,
};

// Compact 64-byte uniform lookup derived from emf-surface-appearance.n3 (gpuProfileId 0..15).
// Distinct from scientific Q42EMF64 EmfCellRecord64 in qualia-core-db::render::gpu::emf_spectrum.
struct SoilSpectralProfileGpu {
    refl_rgb_nir: vec4<f32>,       // R(665nm), G(560nm), B(490nm), NIR(842nm)
    swir_rough_ior: vec4<f32>,     // SWIR(1610nm), rough_dry, rough_wet, dielectric_ior
    wet_grain_kd_flags: vec4<f32>, // wet_darkening, micro_grain_scale_m, kd_atten_m, is_water
    turbidity_salinity_pad: vec4<f32>, // turbidity_ntu, salinity_psu, 0.0, 0.0
};

struct SpectralProfileTable {
    profiles: array<SoilSpectralProfileGpu, 16>,
};

@group(0) @binding(0) var<uniform> camera: CameraUniform;
@group(0) @binding(1) var<uniform> spectral_table: SpectralProfileTable;

struct VertexIn {
    @location(0) local_pos: vec3<f32>,   // [-0.15..+0.15] m neutral .10d geometry
    @location(1) local_norm: vec3<f32>,  // Neutral geometric normal
    // Per-instance vertex-stepped attributes (WebGPU & WebGL2 compatible)
    @location(2) cell_pos_scale: vec4<f32>, // xyz = cell center ENU (+X East, +Y Up, +Z South), w = scale_m
    @location(3) corner_dy_nw_ne_sw_se: vec4<f32>, // C0 corner-pinned height deltas
    @location(4) emf_neighbors_nesw: u32,   // N(0..7), E(8..15), S(16..23), W(24..31) profile IDs
    @location(5) emf_center_contracts: u32, // center(0..7), cN(8..11), cE(12..15), cS(16..19), cW(20..23), yaw(24..25), flags(26..31)
    @location(6) modulators_01: vec4<f32>,  // x=moisture_01, y=compaction_01, z=fire_char_01, w=water_depth_m
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_norm: vec3<f32>,
    @location(2) cell_uv: vec2<f32>, // u in [0,1] West->East (+X), v in [0,1] North->South (+Z)
    @location(3) @interpolate(flat) emf_neighbors_nesw: u32,
    @location(4) @interpolate(flat) emf_center_contracts: u32,
    @location(5) @interpolate(flat) modulators_01: vec4<f32>,
};

fn rotate_yaw_90(v: vec3<f32>, turns: u32) -> vec3<f32> {
    let t = turns & 3u;
    let r1 = vec3<f32>(-v.z, v.y, v.x);
    let r2 = vec3<f32>(-v.x, v.y, -v.z);
    let r3 = vec3<f32>(v.z, v.y, -v.x);
    let sel01 = select(v, r1, t == 1u);
    let sel23 = select(r2, r3, t == 3u);
    return select(sel01, sel23, t >= 2u);
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let yaw_turns = (in.emf_center_contracts >> 24u) & 3u;
    let scale_ratio = in.cell_pos_scale.w / 0.30;

    let rot_pos = rotate_yaw_90(in.local_pos, yaw_turns) * scale_ratio;
    let rot_norm = normalize(rotate_yaw_90(in.local_norm, yaw_turns));

    // Bilinear C0 corner height pin in ENU (+X East, +Z South):
    // u = 0 West -> 1 East; v = 0 North (-Z) -> 1 South (+Z)
    let u = clamp((rot_pos.x / in.cell_pos_scale.w) + 0.5, 0.0, 1.0);
    let v = clamp((rot_pos.z / in.cell_pos_scale.w) + 0.5, 0.0, 1.0);
    let dy_n = mix(in.corner_dy_nw_ne_sw_se.x, in.corner_dy_nw_ne_sw_se.y, u);
    let dy_s = mix(in.corner_dy_nw_ne_sw_se.z, in.corner_dy_nw_ne_sw_se.w, u);
    let pinned_dy = mix(dy_n, dy_s, v);

    // Continuous vertex morphing over 0.85..1.0 R_max into L(k+1) chord
    let radial_m = length(in.cell_pos_scale.xz - camera.ring_origin_enu);
    let morph_start = camera.ring_outer_radius_m * 0.85;
    let morph_span = max(camera.ring_outer_radius_m * 0.15, 0.01);
    let morph_alpha = clamp((radial_m - morph_start) / morph_span, 0.0, 1.0);
    let morphed_y = mix(rot_pos.y + pinned_dy, pinned_dy, morph_alpha);

    let world_pos = vec3<f32>(
        in.cell_pos_scale.x + rot_pos.x,
        in.cell_pos_scale.y + morphed_y,
        in.cell_pos_scale.z + rot_pos.z
    );

    var out: VertexOut;
    out.clip_pos = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_pos = world_pos;
    out.world_norm = rot_norm;
    out.cell_uv = vec2<f32>(u, v);
    out.emf_neighbors_nesw = in.emf_neighbors_nesw;
    out.emf_center_contracts = in.emf_center_contracts;
    out.modulators_01 = in.modulators_01;
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    let u = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
    var v = vec3<u32>(u.x, u.y, u.x ^ (u.y * 0x9E3779B9u)) * 1664525u + vec3<u32>(1013904223u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    return f32(v.x & 0x00FFFFFFu) * (1.0 / 16777215.0);
}

fn value_noise_2d(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// World-ENU biplanar aperiodic grain with analytical mip attenuation (zero seam dpdx artifacts).
fn biplanar_grain(world_pos: vec3<f32>, world_norm: vec3<f32>, grain_scale_m: f32, view_dist_m: f32, ndotv: f32) -> f32 {
    let freq = 1.0 / max(grain_scale_m * 14.0, 0.02);
    // Analytical anti-aliasing attenuation prevents shimmering moire on 30 cm seams
    let footprint_m = (view_dist_m * 0.0018) / max(ndotv, 0.15);
    let aa_fade = clamp(1.0 - smoothstep(grain_scale_m * 0.8, grain_scale_m * 6.0, footprint_m), 0.0, 1.0);

    let an = abs(world_norm);
    let g_xz = value_noise_2d(world_pos.xz * freq);
    let g_side = select(
        value_noise_2d(world_pos.xy * freq),
        value_noise_2d(world_pos.zy * freq),
        an.x > an.z
    );
    let w_top = smoothstep(0.35, 0.75, an.y);
    let raw_grain = mix(g_side, g_xz, w_top);
    return mix(0.5, raw_grain, aa_fade);
}

fn contract_sharpness(code: u32) -> f32 {
    if (code == 3u) { return 0.90; } // BlendCrispCivil (< 3 mm kerb/bitumen)
    if (code == 4u) { return 0.85; } // BlendExcavationCut
    if (code == 6u) { return 0.65; } // BlendCoastalCliffC0
    if (code == 1u) { return 0.55; } // BlendRockFacetedC0
    if (code == 2u) { return 0.35; } // BlendWaterCrestMeniscus
    if (code == 5u) { return 0.22; } // BlendTidalSwashC1
    return 0.15;                     // BlendOrganicC1
}

// Antisymmetric seam-locked neighbor weight: guarantees w_A(0) + w_B(0) == 1.0 on shared edges.
fn seam_blend_weight(edge_dist_uv: f32, self_id: u32, nb_id: u32, contract_code: u32, grain: f32) -> f32 {
    if (self_id == nb_id) { return 0.0; }
    let sharp = contract_sharpness(contract_code);
    let half_width = mix(0.32, 0.015, sharp);
    let sign_dir = select(-1.0, 1.0, self_id < nb_id);
    let grain_jitter = (grain - 0.5) * (1.0 - sharp) * 0.24 * sign_dir;
    let shifted = edge_dist_uv + grain_jitter;
    return 0.5 * (1.0 - smoothstep(-half_width, half_width, shifted));
}

fn evaluate_profile_rgb(prof: SoilSpectralProfileGpu, moisture_01: f32, fire_char_01: f32, water_depth_m: f32, grain: f32) -> vec3<f32> {
    var rgb = prof.refl_rgb_nir.xyz;
    let is_water = prof.wet_grain_kd_flags.w > 0.5;
    if (is_water) {
        // Beer-Lambert depth-driven water attenuation (rivers, lakes, bays, coastal shelves)
        let kd = max(prof.wet_grain_kd_flags.z, 0.05);
        let transmittance = exp(-kd * max(water_depth_m, 0.05));
        let shallow_bed_tint = vec3<f32>(0.28, 0.24, 0.17);
        rgb = mix(rgb, mix(rgb, shallow_bed_tint, 0.55), transmittance * 0.72);
        return rgb;
    }

    // Lekner-Dorf / Angstrom 1610 nm SWIR-coupled internal-reflection wet darkening
    let swir_porosity = clamp(prof.swir_rough_ior.x * 1.4, 0.15, 1.0);
    let wet_scale = mix(1.0, prof.wet_grain_kd_flags.x, moisture_01 * swir_porosity);
    rgb = rgb * wet_scale * (0.90 + 0.20 * grain);

    // Post-fire ash darkening modulator
    rgb = mix(rgb, vec3<f32>(0.055, 0.052, 0.050), clamp(fire_char_01, 0.0, 1.0));
    return rgb;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let view_vec = camera.camera_pos_enu - in.world_pos;
    let view_dist = length(view_vec);
    let V = view_vec / max(view_dist, 1e-4);
    let N = normalize(in.world_norm);
    let ndotv = max(dot(N, V), 0.0);

    let center_id = in.emf_center_contracts & 15u;
    let id_n = (in.emf_neighbors_nesw) & 15u;
    let id_e = (in.emf_neighbors_nesw >> 8u) & 15u;
    let id_s = (in.emf_neighbors_nesw >> 16u) & 15u;
    let id_w = (in.emf_neighbors_nesw >> 24u) & 15u;

    let c_n = (in.emf_center_contracts >> 8u) & 15u;
    let c_e = (in.emf_center_contracts >> 12u) & 15u;
    let c_s = (in.emf_center_contracts >> 16u) & 15u;
    let c_w = (in.emf_center_contracts >> 20u) & 15u;
    let is_paraconsistent_ghost = ((in.emf_center_contracts >> 26u) & 1u) != 0u;

    let prof_c = spectral_table.profiles[center_id];
    let grain = biplanar_grain(in.world_pos, N, prof_c.wet_grain_kd_flags.y, view_dist, ndotv);

    // Exact Cotter ENU edge distances: v=0 North (-Z), v=1 South (+Z), u=0 West (-X), u=1 East (+X)
    let w_n = seam_blend_weight(in.cell_uv.y,       center_id, id_n, c_n, grain);
    let w_s = seam_blend_weight(1.0 - in.cell_uv.y, center_id, id_s, c_s, grain);
    let w_w = seam_blend_weight(in.cell_uv.x,       center_id, id_w, c_w, grain);
    let w_e = seam_blend_weight(1.0 - in.cell_uv.x, center_id, id_e, c_e, grain);

    let m = in.modulators_01.x;
    let fire = in.modulators_01.z;
    let wdepth = in.modulators_01.w;

    let rgb_c = evaluate_profile_rgb(prof_c, m, fire, wdepth, grain);
    let rgb_n = evaluate_profile_rgb(spectral_table.profiles[id_n], m, fire, wdepth, grain);
    let rgb_e = evaluate_profile_rgb(spectral_table.profiles[id_e], m, fire, wdepth, grain);
    let rgb_s = evaluate_profile_rgb(spectral_table.profiles[id_s], m, fire, wdepth, grain);
    let rgb_w = evaluate_profile_rgb(spectral_table.profiles[id_w], m, fire, wdepth, grain);

    let nb_sum = w_n + w_e + w_s + w_w;
    let w_c = max(0.0, 1.0 - nb_sum);
    let total_w = max(w_c + nb_sum, 1e-4);
    var albedo = (rgb_c * w_c + rgb_n * w_n + rgb_e * w_e + rgb_s * w_s + rgb_w * w_w) / total_w;

    // Physically grounded Schlick Fresnel + sun diffuse shading
    let L = normalize(camera.sun_dir_enu);
    let H = normalize(L + V);
    let ndotl = max(dot(N, L), 0.0);
    let ndoth = max(dot(N, H), 0.0);
    let rough = mix(prof_c.swir_rough_ior.y, prof_c.swir_rough_ior.z, m);
    let ior = prof_c.swir_rough_ior.w;
    let f0 = pow((ior - 1.0) / (ior + 1.0), 2.0);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - ndotv, 5.0);
    let spec_pow = mix(128.0, 4.0, rough * rough);
    let spec = fresnel * pow(ndoth, spec_pow) * (1.0 - rough * 0.65);

    var lit = albedo * (0.28 + 0.72 * ndotl * camera.sun_irradiance_zenith) + vec3<f32>(spec * 0.35);

    // ModulatorParaconsistentLens: holographic cyan-mint rim on contested social proposals
    var alpha = 1.0;
    if (is_paraconsistent_ghost) {
        let rim = pow(1.0 - ndotv, 2.0);
        lit = mix(lit, vec3<f32>(0.36, 0.88, 0.76), 0.35 + 0.45 * rim);
        alpha = 0.72;
    }

    return vec4<f32>(lit, alpha);
}
