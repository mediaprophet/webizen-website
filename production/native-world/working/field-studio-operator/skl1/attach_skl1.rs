//! Attach SKL1 walk motor clips onto a sealed operator `.10d`.
//! Uses QualiaDB `encode_skeletal_section_into` + `attach_skeletal_section_into`.
//! Motor clips only. Do not call compile_vertebrate_anatomy_10d.
use qualia_core_db::container_10d::skeletal_container::{
    attach_skeletal_section_into, read_skeletal_section, SkeletalContainerError,
};
use qualia_core_db::container_10d::skeletal_section::{
    encode_skeletal_section_into, ClipRecord, Counts, SkeletalData,
};
use qualia_core_db::container_10d::section::SectionTableError;
use qualia_core_db::q_hash;
use qualia_core_db::render::compile_10d::decode_10d_mesh;
use qualia_core_db::render::skeletal::{Joint, Key, Motor, SkinWeight, Track};
use std::env;
use std::fs;
use std::process::ExitCode;

const CLIPS: [&str; 2] = ["walk_to_panels", "walk_to_hitch"];
const JOINTS: [&str; 9] = [
    "urn:webizen:operator:joint:root",
    "urn:webizen:operator:joint:spine",
    "urn:webizen:operator:joint:head",
    "urn:webizen:operator:joint:hip_l",
    "urn:webizen:operator:joint:knee_l",
    "urn:webizen:operator:joint:hip_r",
    "urn:webizen:operator:joint:knee_r",
    "urn:webizen:operator:joint:shoulder_l",
    "urn:webizen:operator:joint:shoulder_r",
];
const DURATION: f64 = 1.2;
const KEY_TIMES: [f64; 5] = [0.0, 0.3, 0.6, 0.9, 1.2];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() == 3 && args[1] == "inspect" {
        return inspect(&args[2]);
    }
    if args.len() != 3 {
        return Err("usage: attach_skl1 IN.10d OUT.10d | attach_skl1 inspect FILE.10d".into());
    }
    let input = fs::read(&args[1]).map_err(|e| e.to_string())?;
    match read_skeletal_section(&input) {
        Ok(_) => return Err("input already has SKL1".into()),
        Err(SkeletalContainerError::Missing) => {}
        Err(e) => return Err(format!("input skeletal probe: {e:?}")),
    }
    let mesh = decode_10d_mesh(&input).map_err(|e| format!("mesh: {e:?}"))?;
    let payload = encode_walk_skl1(&mesh.positions)?;
    let mut out = vec![0u8; input.len().saturating_add(payload.len()).saturating_add(65536)];
    let written = attach_with_resize(&input, &payload, &mut out)?;
    let section = read_skeletal_section(&out[..written]).map_err(|e| format!("readback: {e:?}"))?;
    let counts = section.counts();
    if counts.clips != 2 || counts.vertices != mesh.positions.len() {
        return Err(format!(
            "readback counts clips={} verts={} expected clips=2 verts={}",
            counts.clips,
            counts.vertices,
            mesh.positions.len()
        ));
    }
    let mut names = Vec::new();
    for (i, name) in CLIPS.iter().enumerate() {
        let clip = section.clip(i).ok_or("missing clip")?;
        if clip.id != q_hash(name) {
            return Err(format!("clip {i} id mismatch for {name}"));
        }
        names.push(*name);
    }
    fs::write(&args[2], &out[..written]).map_err(|e| e.to_string())?;
    println!(
        "{{\"passed\":true,\"vertices\":{},\"clips\":{},\"clip_names\":[\"{}\",\"{}\"],\"bytes\":{},\"compile_vertebrate_anatomy_10d\":false}}",
        counts.vertices,
        counts.clips,
        names[0],
        names[1],
        written
    );
    Ok(())
}

fn inspect(path: &str) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let section = read_skeletal_section(&bytes).map_err(|e| format!("SKL1: {e:?}"))?;
    let counts = section.counts();
    let mut clips = Vec::new();
    for i in 0..counts.clips {
        let clip = section.clip(i).ok_or("clip")?;
        let name = CLIPS
            .iter()
            .find(|n| q_hash(n) == clip.id)
            .copied()
            .unwrap_or("unknown");
        clips.push(format!(
            "{{\"name\":\"{name}\",\"id\":{},\"duration\":{},\"looping\":{}}}",
            clip.id, clip.duration, clip.looping
        ));
    }
    println!(
        "{{\"passed\":true,\"vertices\":{},\"joints\":{},\"clips\":{},\"clip_records\":[{}]}}",
        counts.vertices,
        counts.joints,
        counts.clips,
        clips.join(",")
    );
    Ok(())
}

fn attach_with_resize(input: &[u8], payload: &[u8], out: &mut Vec<u8>) -> Result<usize, String> {
    match attach_skeletal_section_into(input, payload, out) {
        Ok(n) => Ok(n),
        Err(SkeletalContainerError::Sections(SectionTableError::OutputBufferTooSmall {
            needed,
            ..
        })) => {
            out.resize(needed, 0);
            attach_skeletal_section_into(input, payload, out).map_err(|e| format!("attach: {e:?}"))
        }
        Err(e) => Err(format!("attach: {e:?}")),
    }
}

fn encode_walk_skl1(positions: &[[f32; 3]]) -> Result<Vec<u8>, String> {
    let vertex_count = positions.len();
    if vertex_count == 0 {
        return Err("empty mesh".into());
    }
    let identity = Motor::identity();
    let joints = [
        Joint {
            parent: None,
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(0),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(1),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(0),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(3),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(0),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(5),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(1),
            rest_local: identity,
            inverse_bind: identity,
        },
        Joint {
            parent: Some(1),
            rest_local: identity,
            inverse_bind: identity,
        },
    ];
    let joint_ids = JOINTS.map(q_hash);
    let skin: Vec<SkinWeight> = positions.iter().copied().map(skin_vertex).collect();
    let n_keys = KEY_TIMES.len();
    let tracks_per = joints.len();
    let clips = [
        ClipRecord {
            id: q_hash(CLIPS[0]),
            duration: DURATION,
            first_track: 0,
            track_count: tracks_per as u32,
            looping: true,
        },
        ClipRecord {
            id: q_hash(CLIPS[1]),
            duration: DURATION,
            first_track: tracks_per as u32,
            track_count: tracks_per as u32,
            looping: true,
        },
    ];
    let mut tracks = Vec::with_capacity(tracks_per * 2);
    let mut keys = Vec::with_capacity(tracks_per * 2 * n_keys);
    for clip in 0..2 {
        for joint in 0..tracks_per {
            tracks.push(Track {
                joint: joint as u16,
                first_key: keys.len() as u32,
                key_count: n_keys as u16,
            });
            for &t in &KEY_TIMES {
                keys.push(Key {
                    time: t,
                    local: motor_for(clip, joint, t),
                });
            }
        }
    }
    let counts = Counts {
        joints: joints.len(),
        vertices: vertex_count,
        clips: clips.len(),
        tracks: tracks.len(),
        keys: keys.len(),
    };
    let len = counts
        .encoded_len()
        .ok_or("vertex/joint/clip counts out of range")?;
    let data = SkeletalData {
        joints: &joints,
        joint_ids: &joint_ids,
        skin: &skin,
        clips: &clips,
        tracks: &tracks,
        keys: &keys,
    };
    let mut payload = vec![0u8; len];
    let written = encode_skeletal_section_into(&data, &mut payload)
        .map_err(|e| format!("encode SKL1: {e:?}"))?;
    payload.truncate(written);
    Ok(payload)
}

fn motor_for(clip: usize, joint: usize, t: f64) -> Motor {
    let env = (std::f64::consts::TAU * (t / DURATION)).sin();
    let hitch = clip == 1;
    let hip = if hitch { 0.42 } else { 0.36 };
    let arm = if hitch { 0.22 } else { 0.32 };
    match joint {
        0 => {
            let yaw = if hitch { 0.08 * env } else { 0.0 };
            Motor::from_rotation_translation(quat_y(yaw), [0.0, 0.015 * env.abs(), 0.0])
        }
        1 => rotation_x(0.06 * env),
        3 => rotation_x(hip * env),
        4 => rotation_x(0.55 * env.max(0.0)),
        5 => rotation_x(-hip * env),
        6 => rotation_x(0.55 * (-env).max(0.0)),
        7 => rotation_x(-arm * env),
        8 => rotation_x(arm * env),
        _ => Motor::identity(),
    }
}

fn rotation_x(angle: f64) -> Motor {
    Motor::from_rotation_translation(quat_x(angle), [0.0, 0.0, 0.0])
}

fn quat_x(angle: f64) -> [f64; 4] {
    let h = angle * 0.5;
    [h.cos(), h.sin(), 0.0, 0.0]
}

fn quat_y(angle: f64) -> [f64; 4] {
    let h = angle * 0.5;
    [h.cos(), 0.0, h.sin(), 0.0]
}

fn skin_vertex(p: [f32; 3]) -> SkinWeight {
    let y = p[1];
    let left = p[0] >= 0.0;
    let (a, b, wa, wb) = if y < 0.12 {
        let knee = if left { 4 } else { 6 };
        (knee, 0, 1.0, 0.0)
    } else if y < 0.32 {
        let knee = if left { 4 } else { 6 };
        let hip = if left { 3 } else { 5 };
        (knee, hip, 0.65, 0.35)
    } else if y < 0.52 {
        let hip = if left { 3 } else { 5 };
        (hip, 0, 0.7, 0.3)
    } else if y < 0.78 {
        (0, 1, 0.55, 0.45)
    } else if y < 1.16 {
        if p[0].abs() > 0.18 {
            let sh = if left { 7 } else { 8 };
            (sh, 1, 0.75, 0.25)
        } else {
            (1, 2, 0.85, 0.15)
        }
    } else {
        (2, 1, 0.9, 0.1)
    };
    SkinWeight {
        joints: [a, b, 0, 0],
        weights: [wa, wb, 0.0, 0.0],
    }
}
