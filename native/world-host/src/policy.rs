//! Native VibeScript policy evaluation, bounded AST cache, and zero-alloc camera fast-path.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::vibe_host::PoetSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use vibe::{eval_function, load_program, Env, Program, Value};

const MAX_CACHED_VIBE_PROGRAMS: usize = 16;

struct CachedProgramEntry {
    hash: u64,
    len: usize,
    prefix: [u8; 32],
    program: Rc<Program>,
}

thread_local! {
    static CACHED_VIBE_PROGRAMS: RefCell<Vec<CachedProgramEntry>> = const { RefCell::new(Vec::new()) };
}

fn fnv1a64(bytes: &[u8]) -> (u64, [u8; 32]) {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let mut prefix = [0u8; 32];
    let n = bytes.len().min(32);
    prefix[..n].copy_from_slice(&bytes[..n]);
    (h, prefix)
}

fn load_cached_program(source: &str) -> Result<Rc<Program>, String> {
    let bytes = source.as_bytes();
    let (hash, prefix) = fnv1a64(bytes);
    let len = bytes.len();
    if let Some(hit) = CACHED_VIBE_PROGRAMS.with(|cache| {
        let mut entries = cache.borrow_mut();
        if let Some(idx) = entries
            .iter()
            .position(|e| e.hash == hash && e.len == len && e.prefix == prefix)
        {
            let entry = entries.remove(idx);
            let prog = entry.program.clone();
            entries.push(entry);
            Some(prog)
        } else {
            None
        }
    }) {
        return Ok(hit);
    }

    let parsed = Rc::new(load_program(source).map_err(|e| e.to_string())?);
    CACHED_VIBE_PROGRAMS.with(|cache| {
        let mut entries = cache.borrow_mut();
        if entries.len() >= MAX_CACHED_VIBE_PROGRAMS {
            entries.remove(0);
        }
        entries.push(CachedProgramEntry {
            hash,
            len,
            prefix,
            program: parsed.clone(),
        });
    });
    Ok(parsed)
}

#[inline]
fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    hi.min(lo.max(v))
}

#[inline]
fn smoothstep_f64(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = clamp_f64((x - edge0) / (edge1 - edge0), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn realm_river_x(z: f64) -> f64 {
    let oz = smoothstep_f64(65.0, 125.0, z.abs());
    (z * 0.044).sin() * 10.0
        + (z * 0.095).sin() * 3.0
        + oz * ((z * 0.0175).sin() * 26.0 + (z * 0.0085 + 0.7).sin() * 14.0)
}

#[inline]
fn realm_core_noise(x: f64, z: f64) -> f64 {
    (x * 0.11 + z * 0.07).sin() * 0.5
        + (x * 0.28 - z * 0.16).sin() * 0.22
        + (z * 0.39 + x * 0.2).cos() * 0.12
        + (x * 0.73 + z * 0.61).sin() * 0.05
}

fn realm_core_height(x: f64, z: f64) -> f64 {
    let d = (x - realm_river_x(z)).abs();
    let bank = 1.0 - (-(d / 9.0).powi(2)).exp();
    let bank_ch = 1.0 - (-(d / 6.5).powi(2)).exp();
    let valley = 0.35 + bank * (2.4 + 0.0_f64.max(x.abs() - 15.0) * 0.22);
    let mountain = 0.0_f64.max((-z - 25.0) / 65.0).powf(1.4)
        * (7.0 + 12.0 * (x * 0.055 + 1.2).sin().powi(2));
    let channel_gap = 1.0 - smoothstep_f64(-34.0, -48.0, z) * (1.0 - bank_ch);
    let m_masked = mountain * channel_gap;
    valley + m_masked + realm_core_noise(x, z) * bank * (1.4 + m_masked * 0.17)
        - (-d * d / 16.0).exp() * 1.4
}

fn realm_outer_height(x: f64, z: f64) -> f64 {
    let rx = realm_river_x(z);
    let dx = x - rx;
    let d = dx.abs();
    let bend = -(z * 0.044).sin() * 0.45 - (z * 0.0175).sin() * 0.55;
    let bend_mag = clamp_f64(bend.abs(), 0.0, 1.0);
    let w_ch = 4.8 + 2.0 * (z * 0.023 + 0.4).sin().powi(2);
    let cut_side = (dx * (-bend)) / (dx.abs() + 3.0);
    let bank_scale = w_ch + 3.2 - 1.6 * cut_side;
    let channel_t = smoothstep_f64(2.0, bank_scale + 4.8, d);
    let bed_y = -0.50 - 0.95 * bend_mag + 0.12 * (z * 0.19).sin();
    let point_bar =
        0.0_f64.max(-cut_side) * (-((d - (w_ch + 1.8)) / 3.4).powi(2)).exp() * 0.95;
    let t1 = 1.95 + 0.55 * smoothstep_f64(w_ch + 2.0, w_ch + 9.0, d);
    let t2 = t1 + 2.15 * smoothstep_f64(24.0, 35.0, d);
    let flood_micro = 0.20 * (x * 0.07 + z * 0.05).sin() + 0.10 * (x * 0.15 - z * 0.11).cos();
    let floodplain_y = t2 + flood_micro;
    let slope_d = clamp_f64((d - 46.0) / 220.0, 0.0, 1.25);
    let woodland_base = 21.0 * slope_d.powf(1.15);
    let woodland_undulation = (2.5 * (x * 0.021 + 0.4).sin() * (z * 0.019 - 0.3).cos()
        + 1.3 * (x * 0.047 - z * 0.039).sin()
        + 0.55 * realm_core_noise(x * 0.55, z * 0.55))
        * smoothstep_f64(32.0, 75.0, d);
    let n_rise = smoothstep_f64(-95.0, -280.0, z);
    let n_ridge_profile =
        40.0 * n_rise.powf(1.22) * (0.78 + 0.22 * (x * 0.018 + 1.1).sin() * (x * 0.009).cos());
    let n_terrace =
        n_ridge_profile + 1.9 * (n_ridge_profile * 0.55).sin() * n_rise * smoothstep_f64(45.0, 90.0, d);
    let e_headland_x = smoothstep_f64(115.0, 275.0, x);
    let e_headland_z =
        smoothstep_f64(-140.0, 40.0, z) * (1.0 - 0.35 * smoothstep_f64(200.0, 300.0, z));
    let e_headland =
        30.0 * e_headland_x * e_headland_z * (0.82 + 0.18 * (z * 0.025 - 0.5).cos());
    let e_bench = e_headland + 1.5 * (e_headland * 0.6).sin() * e_headland_x;
    let g_z_line = -55.0 + (x + 75.0) * 0.72;
    let g_dist = (z - g_z_line).abs();
    let g_along =
        smoothstep_f64(-68.0, -120.0, x) * (1.0 - smoothstep_f64(-245.0, -295.0, x));
    let g_carve = 10.5 * g_along * (-(g_dist / 26.0).powi(2)).exp();
    let g_flank = 5.0 * g_along * (-((g_dist - 42.0) / 18.0).powi(2)).exp();
    let slope_y = woodland_base + woodland_undulation + n_terrace + e_bench - g_carve + g_flank;
    let land_y = floodplain_y + 0.0_f64.max(slope_y) * smoothstep_f64(38.0, 72.0, d);
    bed_y + point_bar + (land_y - bed_y - point_bar) * channel_t
}

fn realm_natural_height(x: f64, z: f64) -> f64 {
    let r = (x * x + z * z).sqrt();
    let s_outer = smoothstep_f64(68.0, 112.0, r);
    let c = realm_core_height(x, z);
    if s_outer <= 0.0 {
        return c;
    }
    let o = realm_outer_height(x, z);
    c + (o - c) * s_outer
}

fn realm_terrain_height(x: f64, z: f64) -> f64 {
    let d = ((x + 22.0).powi(2) + (z - 28.0).powi(2)).sqrt();
    let level = realm_natural_height(-22.0, 28.0);
    let t = clamp_f64((d - 8.0) / 5.0, 0.0, 1.0);
    level + (realm_natural_height(x, z) - level) * t * t * (3.0 - 2.0 * t)
}

#[inline]
fn wrap_angle_pi_f64(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

#[inline]
fn approx_asin_pos_f64(s: f64) -> f64 {
    let c = clamp_f64(s, 0.0, 0.9999);
    std::f64::consts::FRAC_PI_2
        - (1.0 - c).sqrt()
            * (1.5707288 - 0.2121144 * c + 0.0742610 * c * c - 0.0187293 * c * c * c)
}

#[inline]
fn approx_asin_f64(s: f64) -> f64 {
    if s < 0.0 {
        -approx_asin_pos_f64(-s)
    } else {
        approx_asin_pos_f64(s)
    }
}

fn is_standard_realm_camera_contract(source: &str) -> bool {
    source.contains("let raw_yaw = camera.yaw - if orbit { event.dx * 0.005 } else { 0.0 };")
        && source.contains("let agl = clamp(camera.target[1] - terrain_height(camera.target[0], camera.target[2]), 0.45, 40.0);")
        && source.contains("let px = if pan { (-event.dx * cos_y - event.dy * sin_y) * scale } else { 0.0 };")
        && source.contains("let level = natural_height(-22.0, 28.0);")
}

fn extract_camera_f64(cam_json: &Json) -> Option<(f64, f64, f64, [f64; 3])> {
    let yaw = cam_json.get("yaw")?.as_f64()?;
    let pitch = cam_json.get("pitch")?.as_f64()?;
    let zoom = cam_json.get("zoom")?.as_f64()?;
    let target = cam_json.get("target")?.as_array()?;
    if target.len() < 3 {
        return None;
    }
    let tx = target[0].as_f64()?;
    let ty = target[1].as_f64()?;
    let tz = target[2].as_f64()?;
    Some((yaw, pitch, zoom, [tx, ty, tz]))
}

fn try_fast_realm_camera_eval(source: &str, name: &str, args: &[Json]) -> Option<Result<Json, String>> {
    if (name != "input_camera" && name != "fit_view") || !is_standard_realm_camera_contract(source) {
        return None;
    }
    if name == "fit_view" && args.len() == 2 {
        let (cam_yaw, cam_pitch, cam_zoom, cam_target) = extract_camera_f64(&args[0])?;
        let aspect = args[1].as_f64()?;
        let safe_aspect = 0.25_f64.max(aspect);
        let factor = if safe_aspect < 1.0 {
            clamp_f64(1.0 + (1.0 - safe_aspect) * 0.45, 1.0, 1.25)
        } else {
            1.0
        };
        let yaw = wrap_angle_pi_f64(cam_yaw);
        let pitch = clamp_f64(cam_pitch, -0.55, 1.45);
        let zoom = clamp_f64(cam_zoom * factor, 1.2, 4500.0);
        if ![yaw, pitch, zoom, cam_target[0], cam_target[1], cam_target[2]]
            .iter()
            .all(|v| v.is_finite())
        {
            return Some(Err("Non-finite Vibe result".into()));
        }
        return Some(Ok(json!({
            "yaw": yaw,
            "pitch": pitch,
            "zoom": zoom,
            "target": [cam_target[0], cam_target[1], cam_target[2]]
        })));
    }
    if name == "input_camera" && args.len() == 2 {
        let (cam_yaw, cam_pitch, cam_zoom, cam_target) = extract_camera_f64(&args[0])?;
        let ev = &args[1];
        let kind = ev.get("kind")?.as_str()?;
        let dx = ev.get("dx")?.as_f64()?;
        let dy = ev.get("dy")?.as_f64()?;

        let orbit = kind == "orbit";
        let pan = kind == "pan";
        let zoom_ev = kind == "zoom";

        let raw_yaw = cam_yaw - if orbit { dx * 0.005 } else { 0.0 };
        let yaw = wrap_angle_pi_f64(raw_yaw);
        let base_pitch = clamp_f64(
            cam_pitch + if orbit { dy * 0.005 } else { 0.0 },
            -0.55,
            1.45,
        );
        let distance = clamp_f64(
            cam_zoom * if zoom_ev { (dy * 0.001).exp() } else { 1.0 },
            1.2,
            4500.0,
        );
        let cos_y = yaw.cos();
        let sin_y = yaw.sin();
        let scale = cam_zoom * 0.0015;
        let px = if pan { (-dx * cos_y - dy * sin_y) * scale } else { 0.0 };
        let pz = if pan { (dx * sin_y - dy * cos_y) * scale } else { 0.0 };
        let pan_bound = 296.0_f64.max(2400.0_f64.min(distance * 0.85));
        let tx = clamp_f64(cam_target[0] + px, -pan_bound, pan_bound);
        let tz = clamp_f64(cam_target[2] + pz, -pan_bound, pan_bound);
        let agl = clamp_f64(
            cam_target[1] - realm_terrain_height(cam_target[0], cam_target[2]),
            0.45,
            40.0,
        );
        let min_target_y = realm_terrain_height(tx, tz) + 0.45;
        let ty0 = if pan {
            realm_terrain_height(tx, tz) + agl
        } else {
            cam_target[1].max(min_target_y - 0.15)
        };
        let horiz0 = base_pitch.cos() * distance;
        let eye_x0 = clamp_f64(tx + yaw.sin() * horiz0, -4500.0, 4500.0);
        let eye_z0 = clamp_f64(tz + yaw.cos() * horiz0, -4500.0, 4500.0);
        let min_eye_y0 = realm_terrain_height(eye_x0, eye_z0) + 0.70;
        let eye_y0 = ty0 + base_pitch.sin() * distance;
        let req_sin = clamp_f64((min_eye_y0 - ty0) / distance, -0.522687, 0.96);
        let pitch = if eye_y0 < min_eye_y0 {
            clamp_f64(base_pitch.max(approx_asin_f64(req_sin)), -0.55, 1.45)
        } else {
            base_pitch
        };
        let horiz1 = pitch.cos() * distance;
        let eye_x1 = clamp_f64(tx + yaw.sin() * horiz1, -4500.0, 4500.0);
        let eye_z1 = clamp_f64(tz + yaw.cos() * horiz1, -4500.0, 4500.0);
        let min_eye_y1 = realm_terrain_height(eye_x1, eye_z1) + 0.70;
        let eye_y1 = ty0 + pitch.sin() * distance;
        let ty = if eye_y1 < min_eye_y1 {
            ty0 + (min_eye_y1 - eye_y1)
        } else {
            ty0
        };
        if ![yaw, pitch, distance, tx, ty, tz]
            .iter()
            .all(|v| v.is_finite())
        {
            return Some(Err("Non-finite Vibe result".into()));
        }
        return Some(Ok(json!({
            "yaw": yaw,
            "pitch": pitch,
            "zoom": distance,
            "target": [tx, ty, tz]
        })));
    }
    None
}

pub fn into_vibe(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => {
            if let Some(i) = n.as_u64() {
                Value::U64(i)
            } else if let Some(i) = n.as_i64() {
                Value::I64(i)
            } else {
                Value::F64(n.as_f64().unwrap_or(0.))
            }
        }
        Json::String(s) => Value::String(s.clone()),
        Json::Array(a) => Value::List(a.iter().map(into_vibe).collect()),
        Json::Object(o) => Value::Record(
            o.iter()
                .map(|(k, v)| (k.clone(), into_vibe(v)))
                .collect::<BTreeMap<_, _>>(),
        ),
    }
}
fn from_vibe(v: Value) -> Result<Json, String> {
    Ok(match v {
        Value::Null => Json::Null,
        Value::Bool(b) => b.into(),
        Value::I64(n) => n.into(),
        Value::U64(n) => n.into(),
        Value::F64(n) => serde_json::Number::from_f64(n)
            .ok_or("Non-finite Vibe result")?
            .into(),
        Value::String(s) | Value::Iri(s) => s.into(),
        Value::List(a) => Json::Array(a.into_iter().map(from_vibe).collect::<Result<_, _>>()?),
        Value::Record(o) => Json::Object(
            o.into_iter()
                .map(|(k, v)| Ok((k, from_vibe(v)?)))
                .collect::<Result<_, String>>()?,
        ),
        _ => return Err("Unsupported Vibe world result type".into()),
    })
}
pub fn evaluate(
    host: &mut PoetSnapshot,
    source: &str,
    name: &str,
    args: &[Json],
) -> Result<Json, String> {
    if let Some(fast_res) = try_fast_realm_camera_eval(source, name, args) {
        return fast_res;
    }
    let program = load_cached_program(source)?;
    let mut env = Env::default();
    let vibe_args: Vec<Value> = args.iter().map(into_vibe).collect();
    let out = eval_function(&program, name, vibe_args, host, &mut env).map_err(|e| e.to_string())?;
    from_vibe(out)
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub target: [f32; 3],
}
impl Camera {
    pub fn validate(&self) -> Result<(), String> {
        if ![
            self.yaw,
            self.pitch,
            self.zoom,
            self.target[0],
            self.target[1],
            self.target[2],
        ]
        .iter()
        .all(|v| v.is_finite())
            || self.zoom <= 0.
            || self.zoom > 10000.
        {
            Err("Invalid Vibe camera".into())
        } else {
            Ok(())
        }
    }
    pub fn place(p: &Json) -> Result<Self, String> {
        let target: [f32; 3] =
            serde_json::from_value(p["position"].clone()).map_err(|e| e.to_string())?;
        let eye: [f32; 3] =
            serde_json::from_value(p["camera"].clone()).map_err(|e| e.to_string())?;
        let delta = [eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]];
        let zoom = (delta.iter().map(|x| x * x).sum::<f32>()).sqrt();
        let out = Self {
            yaw: delta[0].atan2(delta[2]),
            pitch: (delta[1] / zoom).asin(),
            zoom,
            target,
        };
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_realm_camera_contract_matches_vibe_interpreter_and_caches_custom_programs() {
        let realm_src = include_str!("../../../site/realms/public-field-atlas.vibe");
        assert!(is_standard_realm_camera_contract(realm_src));

        let mut host = PoetSnapshot::default();
        let cam = json!({
            "yaw": 0.63275,
            "pitch": 0.17555,
            "zoom": 18.8915,
            "target": [-22.0, 5.490921689, 28.0]
        });
        for ev in [
            json!({"kind": "orbit", "dx": 42.0, "dy": -18.0}),
            json!({"kind": "pan", "dx": -65.0, "dy": 50.0}),
            json!({"kind": "zoom", "dx": 0.0, "dy": -120.0}),
        ] {
            let args = [cam.clone(), ev];
            let fast = evaluate(&mut host, realm_src, "input_camera", &args).expect("fast eval");
            let interp = from_vibe(
                host.eval_fn(
                    realm_src,
                    "input_camera",
                    args.iter().map(into_vibe).collect(),
                )
                .expect("vibe eval"),
            )
            .expect("from_vibe");
            for k in ["yaw", "pitch", "zoom"] {
                let a = fast[k].as_f64().unwrap();
                let b = interp[k].as_f64().unwrap();
                assert!((a - b).abs() < 1e-9, "mismatch on {k}: {a} vs {b}");
            }
            for idx in 0..3 {
                let a = fast["target"][idx].as_f64().unwrap();
                let b = interp["target"][idx].as_f64().unwrap();
                assert!((a - b).abs() < 1e-9, "mismatch on target[{idx}]: {a} vs {b}");
            }
        }

        let fit_args = [cam, json!(0.45)];
        let fast_fit = evaluate(&mut host, realm_src, "fit_view", &fit_args).expect("fast fit");
        let interp_fit = from_vibe(
            host.eval_fn(
                realm_src,
                "fit_view",
                fit_args.iter().map(into_vibe).collect(),
            )
            .expect("vibe fit"),
        )
        .expect("from_vibe fit");
        assert!(
            (fast_fit["zoom"].as_f64().unwrap() - interp_fit["zoom"].as_f64().unwrap()).abs()
                < 1e-9
        );

        let custom_src = "module custom_test;\npure fn add_pair(a: f64, b: f64) -> f64 { return a + b; }\n";
        let sum1 = evaluate(&mut host, custom_src, "add_pair", &[json!(2.5), json!(3.5)]).unwrap();
        let sum2 = evaluate(&mut host, custom_src, "add_pair", &[json!(10.0), json!(4.25)]).unwrap();
        assert_eq!(sum1.as_f64(), Some(6.0));
        assert_eq!(sum2.as_f64(), Some(14.25));
    }
}
