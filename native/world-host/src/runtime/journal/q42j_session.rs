// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Offline-first `.q42j` `MutableQ42Session` binary journal adapter.
//!
//! Adapted from `poiesis/game-demo/crates/rolling-commons-shell/src/session_journal.rs`
//! to run platform-neutrally across both native and WASM targets without requiring `wasm-bindgen`.

use qualia_core_db::q42::journal::{
    JournalApplicationProfile, JournalHeader, MutableQ42Session, Q42Journal,
};
use qualia_core_db::{q_hash, NQuin, PermissiveRoutingLane};
use std::io::Cursor;

/// Platform-neutral offline-first `.q42j` transaction-framed session journal backed by
/// `qualia_core_db::q42::journal::MutableQ42Session`.
pub struct Q42jSessionJournal {
    session: MutableQ42Session<Cursor<Vec<u8>>>,
    world_did_hash: u64,
    author_did_hash: u64,
    lamport_clock: u64,
    frame_count: u32,
}

impl Q42jSessionJournal {
    /// Creates a new in-memory `.q42j` session journal for the given world and author hashes.
    /// Passing `0` derives deterministic fallback tokens from anonymous URNs.
    pub fn new(world_did_hash: u64, author_did_hash: u64) -> Result<Self, String> {
        let w_hash = if world_did_hash != 0 {
            world_did_hash
        } else {
            q_hash("urn:world:webizen:default")
        };
        let a_hash = if author_did_hash != 0 {
            author_did_hash
        } else {
            q_hash("did:key:anonymous_surveyor")
        };
        let header = JournalHeader::new(
            JournalApplicationProfile::SimulationWorld,
            w_hash,
            [0u8; 32],
            1,
        );
        let storage = Cursor::new(Vec::with_capacity(4096));
        let journal = Q42Journal::create(storage, header)
            .map_err(|e| format!("create q42j journal error: {e:?}"))?;
        let session = MutableQ42Session::open(journal, &[])
            .map_err(|e| format!("open q42j session error: {e:?}"))?;

        Ok(Self {
            session,
            world_did_hash: w_hash,
            author_did_hash: a_hash,
            lamport_clock: 1,
            frame_count: 0,
        })
    }

    /// Commits a geospatial waypoint `(x, z)` as a `geo:hasWaypoint` `NQuin` frame.
    pub fn record_waypoint(&mut self, x: f64, _y: f64, z: f64, _speed: f64) -> Result<u32, String> {
        if !x.is_finite() || !z.is_finite() {
            return Err("waypoint coordinates must be finite".to_string());
        }
        self.lamport_clock = self.lamport_clock.saturating_add(1);
        let pred_hash = q_hash("geo:hasWaypoint");
        let x_int = ((x * 100.0) as i32) as u32 as u64;
        let z_int = ((z * 100.0) as i32) as u32 as u64;
        let packed_obj = (x_int << 32) | z_int;

        let lane = PermissiveRoutingLane::SpatiotemporalAmbiguous as u64;
        let meta = (lane << 61) | (self.lamport_clock & 0x1FFF_FFFF);

        let mut quin = NQuin {
            subject: self.author_did_hash,
            predicate: pred_hash,
            object: packed_obj,
            context: self.world_did_hash,
            metadata: meta,
            parity: 0,
        };
        quin.parity = quin.subject ^ quin.predicate ^ quin.object ^ quin.context ^ quin.metadata;

        self.session.advance_tick(self.lamport_clock);
        self.session.stage_add(quin);
        self.session
            .commit_transaction(pred_hash, self.author_did_hash)
            .map_err(|e| format!("q42j waypoint commit error: {e:?}"))?;

        self.frame_count = self.frame_count.saturating_add(1);
        Ok(self.frame_count)
    }

    /// Commits a biodiversity field observation as a `dwc:scientificName` `NQuin` frame.
    pub fn record_observation(
        &mut self,
        taxon_iri: &str,
        confidence_permill: u16,
    ) -> Result<u32, String> {
        if taxon_iri.trim().is_empty() {
            return Err("taxon_iri must not be empty".to_string());
        }
        self.lamport_clock = self.lamport_clock.saturating_add(1);
        let pred_hash = q_hash("dwc:scientificName");
        let taxon_hash = q_hash(taxon_iri.trim());

        let lane = PermissiveRoutingLane::EnforcePermissiveCommons as u64;
        let meta = (lane << 61)
            | ((confidence_permill.min(1000) as u64) << 32)
            | (self.lamport_clock & 0x1FFF_FFFF);

        let mut quin = NQuin {
            subject: self.author_did_hash,
            predicate: pred_hash,
            object: taxon_hash,
            context: self.world_did_hash,
            metadata: meta,
            parity: 0,
        };
        quin.parity = quin.subject ^ quin.predicate ^ quin.object ^ quin.context ^ quin.metadata;

        self.session.advance_tick(self.lamport_clock);
        self.session.stage_add(quin);
        self.session
            .commit_transaction(pred_hash, self.author_did_hash)
            .map_err(|e| format!("q42j observation commit error: {e:?}"))?;

        self.frame_count = self.frame_count.saturating_add(1);
        Ok(self.frame_count)
    }

    /// Exports the raw `.q42j` binary journal bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.session.journal.storage.get_ref().clone()
    }

    /// Returns the count of committed transaction frames.
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }
}

struct LiveQ42jState {
    journal: Q42jSessionJournal,
    last_wp_xz: Option<[f64; 2]>,
}

thread_local! {
    static LIVE_Q42J_SESSION: std::cell::RefCell<Option<LiveQ42jState>> =
        const { std::cell::RefCell::new(None) };
}

fn publish_live_q42j_telemetry(frames: u32, bytes_len: usize) {
    #[cfg(target_arch = "wasm32")]
    if let Some(win) = web_sys::window() {
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &"frame_count".into(), &wasm_bindgen::JsValue::from_f64(frames as f64));
        let _ = js_sys::Reflect::set(&obj, &"bytes_len".into(), &wasm_bindgen::JsValue::from_f64(bytes_len as f64));
        let _ = js_sys::Reflect::set(&win, &"__webizenQ42jJournal".into(), &obj);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (frames, bytes_len);
}

/// Commit a live movement waypoint into the thread-local `Q42jSessionJournal` when moved `>= 2.0 m`.
pub fn commit_live_waypoint(x: f64, y: f64, z: f64, speed: f64) -> Result<Option<u32>, String> {
    if !x.is_finite() || !z.is_finite() {
        return Err("waypoint coordinates must be finite".to_string());
    }
    LIVE_Q42J_SESSION.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(LiveQ42jState {
                journal: Q42jSessionJournal::new(0, 0)?,
                last_wp_xz: None,
            });
        }
        let st = slot.as_mut().expect("initialized");
        if let Some([lx, lz]) = st.last_wp_xz {
            if (x - lx).hypot(z - lz) < 2.0 {
                return Ok(None);
            }
        }
        let n = st.journal.record_waypoint(x, y, z, speed)?;
        st.last_wp_xz = Some([x, z]);
        let bytes_len = st.journal.to_bytes().len();
        publish_live_q42j_telemetry(n, bytes_len);
        Ok(Some(n))
    })
}

/// Commit a live biodiversity observation into the thread-local `Q42jSessionJournal`.
#[allow(dead_code)]
pub fn commit_live_observation(taxon_iri: &str, confidence_permill: u16) -> Result<u32, String> {
    LIVE_Q42J_SESSION.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some(LiveQ42jState {
                journal: Q42jSessionJournal::new(0, 0)?,
                last_wp_xz: None,
            });
        }
        let st = slot.as_mut().expect("initialized");
        let n = st.journal.record_observation(taxon_iri, confidence_permill)?;
        let bytes_len = st.journal.to_bytes().len();
        publish_live_q42j_telemetry(n, bytes_len);
        Ok(n)
    })
}

/// Return current live session journal committed frame count.
#[allow(dead_code)]
pub fn live_journal_frame_count() -> u32 {
    LIVE_Q42J_SESSION.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|st| st.journal.frame_count())
            .unwrap_or(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q42j_session_journal_commits_waypoints_and_observations() {
        let mut j = Q42jSessionJournal::new(0, 0).expect("new q42j journal");
        assert_eq!(j.frame_count(), 0);
        assert_eq!(j.record_waypoint(-22.0, 480.0, 28.0, 1.5).expect("wp"), 1);
        assert_eq!(
            j.record_observation("https://ns.civics.au/taxon/eucalyptus-camaldulensis", 920)
                .expect("obs"),
            2
        );
        assert!(j.record_waypoint(f64::NAN, 0.0, 0.0, 0.0).is_err());
        assert!(j.record_observation("", 500).is_err());
        assert!(!j.to_bytes().is_empty());
        assert_eq!(j.frame_count(), 2);
        assert_eq!(commit_live_waypoint(-22.0, 480.0, 28.0, 0.5).expect("wp1"), Some(1));
        assert_eq!(commit_live_waypoint(-22.5, 480.0, 28.2, 0.5).expect("dedup"), None);
        assert_eq!(commit_live_waypoint(-19.0, 480.0, 28.0, 1.2).expect("wp2"), Some(2));
        assert_eq!(
            commit_live_observation("https://ns.civics.au/taxon/gymnorhina-tibicen", 950)
                .expect("live obs"),
            3
        );
        assert_eq!(live_journal_frame_count(), 3);
    }
}
