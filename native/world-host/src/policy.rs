//! Native VibeScript policy evaluation, bounded AST cache, and live `scene3d.*` host bridge.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_poet_host::PoetSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use vibe::{eval_function, load_program, Diagnostic, Env, Host, Program, Span, Value};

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

/// Host wrapper forwarding all graph/capability calls to [`PoetSnapshot`] while answering
/// `scene3d.terrain_height` and `scene3d.terrain_normal` from the live resident `.10d` mesh.
struct WorldVibeHost<'a>(&'a mut PoetSnapshot);

impl Host for WorldVibeHost<'_> {
    fn graph_query(&mut self, args: &[Value], take: u64, span: Span) -> Result<Value, Diagnostic> {
        self.0.graph_query(args, take, span)
    }
    fn graph_stage(&mut self, term: &Value, span: Span) -> Result<Value, Diagnostic> {
        self.0.graph_stage(term, span)
    }
    fn graph_commit(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.0.graph_commit(span)
    }
    fn graph_begin(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.0.graph_begin(span)
    }
    fn graph_abort(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.0.graph_abort(span)
    }
    fn graph_end(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.0.graph_end(span)
    }
    fn aura_validate(
        &mut self,
        node: &Value,
        shape: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.0.aura_validate(node, shape, span)
    }
    fn pulse_publish(
        &mut self,
        topic: &str,
        payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.0.pulse_publish(topic, payload, span)
    }
    fn graph_snapshot(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.0.graph_snapshot(span)
    }
    fn capability_resolve(&mut self, id: &str, span: Span) -> Result<Value, Diagnostic> {
        if let Some(resolved) =
            world_canvas_core::resolve_actuation_capability(id, "webizen-world-host")
        {
            return Ok(resolved);
        }
        self.0.capability_resolve(id, span)
    }
    fn capability_invoke(
        &mut self,
        id: &str,
        payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        if let Some(ack) = world_canvas_core::invoke_actuation_capability(id, payload) {
            return Ok(ack);
        }
        self.0.capability_invoke(id, payload, span)
    }
    fn hash_iri(&self, iri: &str) -> u64 {
        self.0.hash_iri(iri)
    }
    fn time_unix(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.0.time_unix(span)
    }
    fn time_now(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.0.time_now(span)
    }
    fn time_unix_nanos(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.0.time_unix_nanos(span)
    }
    fn time_monotonic_nanos(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.0.time_monotonic_nanos(span)
    }
    fn scene3d_terrain_height(
        &mut self,
        x: f64,
        z: f64,
        _span: Span,
    ) -> Result<Option<f64>, Diagnostic> {
        Ok(crate::terrain_grid::sample_active_terrain_height(x, z))
    }
    fn scene3d_terrain_normal(
        &mut self,
        x: f64,
        z: f64,
        _span: Span,
    ) -> Result<Option<[f32; 3]>, Diagnostic> {
        Ok(crate::terrain_grid::live_terrain_normal_at(x, z))
    }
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
    let program = load_cached_program(source)?;
    let mut env = Env::default();
    let mut world_host = WorldVibeHost(host);
    let vibe_args: Vec<Value> = args.iter().map(into_vibe).collect();
    let out = eval_function(&program, name, vibe_args, &mut world_host, &mut env)
        .map_err(|e| e.to_string())?;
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
#[path = "policy_tests.rs"]
mod tests;
