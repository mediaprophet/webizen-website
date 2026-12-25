//! Continuous 3x3 multi-tile geospatial grid and LRU eviction tracker.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::query::{tile_xz, TILE_METRES};

/// Integer tile coordinate `(tx, ty, zoom)` on the local 100 m ENU grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileCoord {
    pub tx: i32,
    pub ty: i32,
    pub zoom: u8,
}

impl TileCoord {
    pub const fn new(tx: i32, ty: i32, zoom: u8) -> Self {
        Self { tx, ty, zoom }
    }

    /// Map a world-space `(x, z)` metre coordinate to its containing [`TileCoord`].
    pub fn from_world_xz(x: f32, z: f32, zoom: u8) -> Self {
        let (tx, ty) = tile_xz(x, z);
        Self { tx, ty, zoom }
    }

    /// Minimum `(x, z)` corner of this tile in world metres.
    pub fn world_origin_xz(self) -> (f32, f32) {
        (self.tx as f32 * TILE_METRES, self.ty as f32 * TILE_METRES)
    }

    /// Deterministic 3x3 active ring centered on `self` (9 tiles, row-major `dy`, `dx`).
    pub fn ring_3x3(self) -> [TileCoord; 9] {
        [
            TileCoord::new(self.tx - 1, self.ty - 1, self.zoom),
            TileCoord::new(self.tx, self.ty - 1, self.zoom),
            TileCoord::new(self.tx + 1, self.ty - 1, self.zoom),
            TileCoord::new(self.tx - 1, self.ty, self.zoom),
            TileCoord::new(self.tx, self.ty, self.zoom),
            TileCoord::new(self.tx + 1, self.ty, self.zoom),
            TileCoord::new(self.tx - 1, self.ty + 1, self.zoom),
            TileCoord::new(self.tx, self.ty + 1, self.zoom),
            TileCoord::new(self.tx + 1, self.ty + 1, self.zoom),
        ]
    }
}

/// Diff produced when the camera/player/vehicle updates the 3x3 active tile ring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileRingDelta {
    pub center: TileCoord,
    pub active: Vec<TileCoord>,
    pub entering: Vec<TileCoord>,
    pub departing: Vec<TileCoord>,
    pub lru_evicted: Vec<TileCoord>,
}

/// Stateful 3x3 active tile ring with LRU eviction tracking for departing tiles.
#[derive(Clone, Debug)]
pub struct ActiveTileRing {
    center: Option<TileCoord>,
    active: Vec<TileCoord>,
    /// Most-recently-used at the back; least-recently-used at index 0.
    lru_resident: Vec<TileCoord>,
    max_resident_tiles: usize,
}

impl Default for ActiveTileRing {
    fn default() -> Self {
        Self::new(9)
    }
}

impl ActiveTileRing {
    /// Construct a ring tracker retaining at most `max_resident_tiles` (clamped >= 9).
    pub fn new(max_resident_tiles: usize) -> Self {
        Self {
            center: None,
            active: Vec::new(),
            lru_resident: Vec::new(),
            max_resident_tiles: max_resident_tiles.max(9),
        }
    }

    pub fn center(&self) -> Option<TileCoord> {
        self.center
    }

    pub fn active_tiles(&self) -> &[TileCoord] {
        &self.active
    }

    pub fn resident_tiles(&self) -> &[TileCoord] {
        &self.lru_resident
    }

    /// Update the active 3x3 ring for world position `(x, z)` at `zoom`.
    /// Returns entering tiles, departing tiles, and any LRU-evicted tiles beyond `max_resident_tiles`.
    pub fn update_for_position(&mut self, x: f32, z: f32, zoom: u8) -> TileRingDelta {
        let next_center = TileCoord::from_world_xz(x, z, zoom);
        if self.center == Some(next_center) {
            return TileRingDelta {
                center: next_center,
                active: self.active.clone(),
                entering: Vec::new(),
                departing: Vec::new(),
                lru_evicted: Vec::new(),
            };
        }

        let next_ring: Vec<TileCoord> = next_center.ring_3x3().to_vec();
        let entering: Vec<TileCoord> = next_ring
            .iter()
            .copied()
            .filter(|t| !self.active.contains(t))
            .collect();
        let departing: Vec<TileCoord> = self
            .active
            .iter()
            .copied()
            .filter(|t| !next_ring.contains(t))
            .collect();

        // Touch all active ring tiles as most-recently-used.
        for &tile in &next_ring {
            if let Some(pos) = self.lru_resident.iter().position(|t| *t == tile) {
                self.lru_resident.remove(pos);
            }
            self.lru_resident.push(tile);
        }

        // Evict least-recently-used non-active tiles if residency exceeds budget.
        let mut lru_evicted = Vec::new();
        while self.lru_resident.len() > self.max_resident_tiles {
            if let Some(evict_idx) = self
                .lru_resident
                .iter()
                .position(|t| !next_ring.contains(t))
            {
                lru_evicted.push(self.lru_resident.remove(evict_idx));
            } else {
                break;
            }
        }

        self.center = Some(next_center);
        self.active = next_ring.clone();

        TileRingDelta {
            center: next_center,
            active: next_ring,
            entering,
            departing,
            lru_evicted,
        }
    }
}
