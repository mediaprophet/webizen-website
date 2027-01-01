//! Historical epoch filtering, interned semantic IDs, and fast-pack scratch buffers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[derive(Default)]
pub(super) struct FastInstancePackScratch {
    pub transforms: Vec<f32>,
    pub ids: Vec<u32>,
    pub groups: Vec<u32>,
    pub packed: Vec<u8>,
    pub seen_semantics: std::collections::HashSet<u64>,
    pub last_groups: Vec<u32>,
    pub last_packed: Vec<u8>,
}

thread_local! {
    static ACTIVE_EPOCH_BAND: std::cell::Cell<Option<(i64, i64)>> = const { std::cell::Cell::new(None) };
    static PLACEMENT_EPOCH_BOUNDS: std::cell::RefCell<std::collections::BTreeMap<String, (i64, i64)>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    static PLACEMENT_SEMANTIC_CACHE: std::cell::RefCell<std::collections::HashMap<String, u64>> =
        std::cell::RefCell::new(std::collections::HashMap::with_capacity(1024));
    static SENTINEL_SEMANTIC_CACHE: std::cell::RefCell<std::collections::HashMap<String, u64>> =
        std::cell::RefCell::new(std::collections::HashMap::with_capacity(128));
    pub(super) static FAST_PACK_SCRATCH: std::cell::RefCell<FastInstancePackScratch> =
        std::cell::RefCell::new(FastInstancePackScratch::default());
    pub(super) static CACHED_UPLOAD_INDEX_COUNT: std::cell::Cell<Option<((usize, u64), u32)>> =
        const { std::cell::Cell::new(None) };
    pub(super) static ACTIVE_INSTANCED_DRAW_BUDGET: std::cell::Cell<u64> =
        const { std::cell::Cell::new(1_400_000) };
}

#[inline]
pub(super) fn interned_placement_semantic_id(placement_id: &str) -> u64 {
    PLACEMENT_SEMANTIC_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(&h) = map.get(placement_id) {
            return h;
        }
        let h = qualia_core_db::mini_parser::hash_token(&format!(
            "urn:webizen:placement:{placement_id}"
        ));
        map.insert(placement_id.to_string(), h);
        h
    })
}

#[inline]
pub(super) fn interned_sentinel_semantic_id(part_id: &str) -> u64 {
    SENTINEL_SEMANTIC_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(&h) = map.get(part_id) {
            return h;
        }
        let h = qualia_core_db::mini_parser::hash_token(&format!(
            "urn:webizen:placement:culled-sentinel-{part_id}"
        ));
        map.insert(part_id.to_string(), h);
        h
    })
}

pub(in super::super) fn invalidate_fast_pack_cache() {
    CACHED_UPLOAD_INDEX_COUNT.with(|c| c.set(None));
    FAST_PACK_SCRATCH.with(|s| {
        let mut ws = s.borrow_mut();
        ws.last_groups.clear();
        ws.last_packed.clear();
    });
}

pub fn set_historical_epoch_year(year: Option<i64>) {
    ACTIVE_EPOCH_BAND.with(|c| c.set(year.map(|y| (y, y))));
}

pub fn set_historical_epoch_band(band: Option<(i64, i64)>) {
    ACTIVE_EPOCH_BAND.with(|c| {
        c.set(band.map(|(a, b)| if a <= b { (a, b) } else { (b, a) }));
    });
}

pub fn historical_epoch_year() -> Option<i64> {
    ACTIVE_EPOCH_BAND.with(|c| c.get().map(|(_, end_y)| end_y))
}

pub fn historical_epoch_band() -> Option<(i64, i64)> {
    ACTIVE_EPOCH_BAND.with(|c| c.get())
}

pub fn register_placement_epoch(placement_id: &str, from_year: i64, to_year: i64) {
    PLACEMENT_EPOCH_BOUNDS.with(|m| {
        m.borrow_mut()
            .insert(placement_id.to_string(), (from_year, to_year));
    });
}

pub(super) fn is_placement_visible_in_epoch(placement_id: &str) -> bool {
    let band_opt = ACTIVE_EPOCH_BAND.with(|c| c.get());
    if let Some((band_start, band_end)) = band_opt {
        let in_legacy_epoch = PLACEMENT_EPOCH_BOUNDS.with(|m| {
            m.borrow()
                .get(placement_id)
                .map(|(from_y, to_y)| *from_y <= band_end && *to_y >= band_start)
                .unwrap_or(true)
        });
        if !in_legacy_epoch {
            return false;
        }
    }
    #[cfg(feature = "qualia-runtime")]
    {
        let (plenum_year, plenum_branch) =
            super::super::plenum_world::with_live_plenum_world(|p| {
                (p.clock.valid_year, p.clock.scenario_branch)
            });
        let live_year_opt = band_opt.map(|(_, e)| e as f64).or_else(|| {
            if (plenum_year - 2026.0).abs() > 1.0e-3 {
                Some(plenum_year)
            } else {
                None
            }
        });
        if !super::super::epistemic_grid::is_placement_epistemically_visible(
            placement_id,
            live_year_opt,
            plenum_branch,
        ) {
            return false;
        }
    }
    true
}

pub(in super::super) fn set_active_instanced_draw_budget(budget_triangles: u64) {
    ACTIVE_INSTANCED_DRAW_BUDGET.with(|c| c.set(budget_triangles.max(150_000)));
}
