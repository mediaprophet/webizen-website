// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Deterministic capability host handlers for `poiesis` and `eco-intent` `.hmc`
//! `actuation.vibe` controllers across `WorldVibeHost`, `VibeControllerBank`, and Plenum.

use std::collections::BTreeMap;
use vibe::{Diagnostic, Host, LocalHost, Span, Value};

/// Canonical capability namespace prefixes permitted for `.hmc` zone and entity
/// `actuation.vibe` controllers at runtime.
pub const ACTUATION_CAPABILITY_PREFIXES: &[(&str, &str)] = &[
    ("civics.", "civics"),
    ("poiesis.", "poiesis"),
    ("biosphere.", "biosphere"),
    ("flora.", "flora"),
    ("fauna.", "fauna"),
    ("geomorphic.", "geomorphic"),
    ("hydrology.", "hydrology"),
    ("cosmos.", "cosmos"),
    ("spaceweather.", "spaceweather"),
    ("mycology.", "mycology"),
    ("humanoid.", "humanoid"),
    ("qualia.architecture.", "qualia.architecture"),
    ("qualia.civics.", "qualia.civics"),
    ("qualia.geodesy.", "qualia.geodesy"),
    ("qualia.heritage.", "qualia.heritage"),
    ("hypermedia.kinetics.", "hypermedia.kinetics"),
];

/// Return the canonical actuation domain namespace if `id` belongs to a supported
/// `.hmc` actuation capability family and names a non-empty operation after the prefix.
pub fn actuation_capability_domain(id: &str) -> Option<&'static str> {
    let trimmed = id.trim();
    for &(prefix, domain) in ACTUATION_CAPABILITY_PREFIXES {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if !rest.is_empty() && !rest.ends_with('.') {
                return Some(domain);
            }
        }
    }
    None
}

/// Returns `true` when `id` is a supported `.hmc` actuation capability identifier.
pub fn is_actuation_capability_id(id: &str) -> bool {
    actuation_capability_domain(id).is_some()
}

fn record_f64(fields: &BTreeMap<String, Value>, key: &str) -> Option<f64> {
    match fields.get(key)? {
        Value::F64(v) if v.is_finite() => Some(*v),
        Value::I64(i) => Some(*i as f64),
        Value::U64(u) => Some(*u as f64),
        _ => None,
    }
}

/// Deterministically evaluate an `.hmc` actuation capability call, returning a structured
/// state acknowledgement `Value::Record` preserving input state parameters and enriching
/// domain invariants without side-channel mutation or external I/O.
pub fn invoke_actuation_capability(id: &str, payload: &Value) -> Option<Value> {
    let domain = actuation_capability_domain(id)?;
    let trimmed_id = id.trim();
    let mut out = match payload {
        Value::Record(fields) => fields.clone(),
        Value::Null => BTreeMap::new(),
        other => {
            let mut m = BTreeMap::new();
            m.insert("payload".to_string(), other.clone());
            m
        }
    };

    out.insert("acknowledged".to_string(), Value::Bool(true));
    out.insert("ok".to_string(), Value::Bool(true));
    out.insert(
        "capability_id".to_string(),
        Value::String(trimmed_id.to_string()),
    );
    out.insert(
        "domain_namespace".to_string(),
        Value::String(domain.to_string()),
    );
    out.insert(
        "status".to_string(),
        Value::String("acknowledged".to_string()),
    );
    out.entry("non_violent".to_string())
        .or_insert(Value::Bool(true));

    match domain {
        "geomorphic" => {
            let u = record_f64(&out, "u").unwrap_or(0.5).clamp(0.0, 1.0);
            let v = record_f64(&out, "v").unwrap_or(0.5).clamp(0.0, 1.0);
            let min_m = record_f64(&out, "elevation_min_m").unwrap_or(0.0);
            let max_m = record_f64(&out, "elevation_max_m").unwrap_or(min_m + 1.0);
            let blend = (0.6 * u + 0.4 * v).clamp(0.0, 1.0);
            let elev = min_m + (max_m - min_m) * blend;
            out.entry("elevation_m".to_string())
                .or_insert(Value::F64(elev));
            if trimmed_id == "geomorphic.sample_dem_and_soil" {
                out.entry("soil_moisture_01".to_string())
                    .or_insert(Value::F64((0.35 + 0.25 * (1.0 - u)).clamp(0.0, 1.0)));
            }
        }
        "hydrology" => {
            out.entry("water_ior".to_string())
                .or_insert(Value::F64(1.333));
            out.entry("flow_active".to_string())
                .or_insert(Value::Bool(true));
        }
        "cosmos" | "spaceweather" => {
            out.entry("ephemeris_valid".to_string())
                .or_insert(Value::Bool(true));
        }
        "biosphere" | "flora" | "fauna" | "mycology" | "humanoid" | "hypermedia.kinetics" => {
            out.entry("kinematics_stepped".to_string())
                .or_insert(Value::Bool(true));
        }
        _ => {
            out.entry("stewardship_active".to_string())
                .or_insert(Value::Bool(true));
        }
    }

    Some(Value::Record(out))
}

/// Build a structured `capability.resolve` descriptor record for a supported actuation capability.
pub fn resolve_actuation_capability(id: &str, host_label: &str) -> Option<Value> {
    let domain = actuation_capability_domain(id)?;
    let mut rec = BTreeMap::new();
    rec.insert("id".to_string(), Value::String(id.trim().to_string()));
    rec.insert("vibe_bound".to_string(), Value::Bool(true));
    rec.insert(
        "domain_namespace".to_string(),
        Value::String(domain.to_string()),
    );
    rec.insert("host".to_string(), Value::String(host_label.to_string()));
    Some(Value::Record(rec))
}

/// Platform-free `vibe::Host` wrapper around [`LocalHost`] supporting deterministic
/// `.hmc` actuation capabilities inside `"VBC1"` bytecode controllers.
#[derive(Default)]
pub struct ActuationLocalHost {
    pub inner: LocalHost,
}

impl Host for ActuationLocalHost {
    fn graph_query(&mut self, args: &[Value], take: u64, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_query(args, take, span)
    }
    fn graph_stage(&mut self, term: &Value, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_stage(term, span)
    }
    fn graph_commit(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_commit(span)
    }
    fn graph_begin(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.inner.graph_begin(span)
    }
    fn graph_abort(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.inner.graph_abort(span)
    }
    fn graph_end(&mut self, span: Span) -> Result<(), Diagnostic> {
        self.inner.graph_end(span)
    }
    fn aura_validate(
        &mut self,
        node: &Value,
        shape: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.inner.aura_validate(node, shape, span)
    }
    fn pulse_publish(
        &mut self,
        topic: &str,
        payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        self.inner.pulse_publish(topic, payload, span)
    }
    fn graph_snapshot(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.graph_snapshot(span)
    }
    fn capability_resolve(&mut self, id: &str, span: Span) -> Result<Value, Diagnostic> {
        if let Some(resolved) = resolve_actuation_capability(id, "world-canvas-core") {
            return Ok(resolved);
        }
        self.inner.capability_resolve(id, span)
    }
    fn capability_invoke(
        &mut self,
        id: &str,
        payload: &Value,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        if let Some(ack) = invoke_actuation_capability(id, payload) {
            return Ok(ack);
        }
        self.inner.capability_invoke(id, payload, span)
    }
    fn hash_iri(&self, iri: &str) -> u64 {
        self.inner.hash_iri(iri)
    }
    fn time_unix(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.time_unix(span)
    }
    fn time_now(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.time_now(span)
    }
    fn time_unix_nanos(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.time_unix_nanos(span)
    }
    fn time_monotonic_nanos(&mut self, span: Span) -> Result<Value, Diagnostic> {
        self.inner.time_monotonic_nanos(span)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vibe_runtime::VibeControllerBank;

    #[test]
    fn all_eleven_actuation_families_evaluate_deterministically_in_vbc1() {
        for cap in [
            "civics.commons.utility_state",
            "poiesis.vehicle.evaluate_ackermann_drive",
            "biosphere.fauna.step_kinematics",
            "flora.wind_canopy_step",
            "fauna.avian_kinematics_step",
            "geomorphic.sample_dem_and_soil",
            "hydrology.shallow_water_step",
            "cosmos.ephemeris_rotation",
            "spaceweather.field_state",
            "mycology.spore_hyphal_step",
            "humanoid.bipedal_gait_step",
        ] {
            assert!(is_actuation_capability_id(cap), "must accept {cap}");
            let mut fields = BTreeMap::new();
            fields.insert("u".into(), Value::F64(0.25));
            fields.insert("v".into(), Value::F64(0.75));
            fields.insert("elevation_min_m".into(), Value::F64(10.0));
            fields.insert("elevation_max_m".into(), Value::F64(30.0));
            let res = invoke_actuation_capability(cap, &Value::Record(fields)).expect("ack");
            let Value::Record(ack) = res else {
                panic!("expected Record for {cap}");
            };
            assert_eq!(ack.get("acknowledged"), Some(&Value::Bool(true)));
            assert_eq!(ack.get("ok"), Some(&Value::Bool(true)));
            assert_eq!(
                ack.get("capability_id"),
                Some(&Value::String(cap.to_string()))
            );
            if cap.starts_with("geomorphic.") {
                assert!(matches!(ack.get("elevation_m"), Some(Value::F64(v)) if *v > 10.0));
            }
        }
        assert!(!is_actuation_capability_id("unknown.domain.op"));
        assert!(!is_actuation_capability_id("civics."));

        let src = r#"
requires [capability("capability.invoke")];
effect fn step(y: f64) {
    return capability.invoke("civics.commons.utility_state", {
        entity_iri: "https://ns.civics.au/poiesis/entities/worm-farm",
        grounded_datum_y_m: y
    });
}
"#;
        let mut bank = VibeControllerBank::new();
        bank.mount_source("worm-farm", src).expect("compile");
        let out = bank
            .call("worm-farm", "step", &[Value::F64(4.25)], 2_000)
            .expect("call step");
        let Value::Record(map) = out else {
            panic!("expected Record");
        };
        assert_eq!(map.get("acknowledged"), Some(&Value::Bool(true)));
        assert_eq!(map.get("grounded_datum_y_m"), Some(&Value::F64(4.25)));
    }
}
