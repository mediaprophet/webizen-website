# Webizen / QualiaDB — 30 cm Computational World Grid, Neutral Base-Tile Library, Soil Strata & `.emf` Surface Architecture (Review Brief)

**Author / Project:** Timothy Charles Holborn — Webizen / QualiaDB / Etalon / Eco-intent / Poiesis / Civics.au  
**Status:** Comprehensive N3/Q42 + VibeScript ontology suite (`2,096` `NQuin48` quins) authored, compiled via QualiaDB, SPARQL-verified, and VibeScript typechecked; ready for architectural review before runtime renderer integration.  
**Licence:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0) — UDHR Art. 27 moral & material rights preserved; non-violent open world; human-rights agreement vocabulary throughout.

---

## 1. Ecosystem Context & Hard Architectural Invariants

We are building a continuously growable, peaceful, real-world-grounded 3D open world (`webizen.au` — starting with the **Cotter Valley / Murrumbidgee River Confluence / Mt Stromlo / Community Grounds** corridor in the ACT, Australia) running natively via Rust/WASM (`webizen_world.wasm`, `< 25 MiB` Cloudflare Pages limit) and native desktop (`Aether` + `Etalon` GPU).

### Core Stack & Data Formats (Zero JSON at Runtime)
- **QualiaDB (`qualia-core-db`):** Semantic knowledge graph, SPARQL, N3Logic, SHACL, and deterministic container runtime embedded directly inside `webizen_world.wasm` (`PoetSnapshot`, `WasmSliceQ42Reader`, `BundleReader`).
- **`.n3` → `.q42` (`NQuin48` + CBOR-LD):** Canonical ontology, world-framework, placement, provenance, and logic format. **No JSON** is used for runtime world definitions, tile catalogs, or logic.
- **`.vibe` (VibeScript 0.1/0.2):** Authored application, narrative, mission, civics, and procedural placement logic evaluated natively inside `PoetSnapshot` (zero JavaScript/V8 application logic).
- **`.10d` (Holographic 10D v2):** Sealed 3D geometry & field container supporting `QuantizedMesh`, `FieldSidecar` (`NRM1`), `SurfaceReading` (`SRD1`), `VoxelLattice` (`VOX0`), `SignedDistanceBrick` (`SDFB`), `MultiscaleStrata`, `ProvenanceSidecar` (`PRV1`), and hardware instancing (`set_mesh_instance_groups`).
- **`.emf` (`Q42EMF64`):** Electromagnetic / spectral optical field container bound onto `.10d` geometry via QualiaDB's `portal_emf_binding` (`urn:qualia:anatomy:atlas:appearance:*`).
- **`M64` (`M64StrataCell`):** Existing 64-byte SIMD/GPU-aligned stratigraphic column in `qualia-core-db` (`bedrock_m`, `saprolite_m`, `regolith_m`, `sand_m`, `silt_m`, `snow_ice_m`, `water_depth_m`, `flow_vel_ms`, `moisture_01`, `flow_wear_01`, `deposition_01`, `biome_province_id` across 323 ESA Sentinel-2 L2A biome provinces).
- **`.hmc` (`QBDL`):** Transparent page-aligned bundle packaging `.10d`, `.q42`, `.emf`, and `.vibe` files for zero-copy streaming.
- **Asset Repositories:**
  - `eco-intent` (`intenteco`): `40+` real Australian flora & fauna species (Yellow Box, River Red Gum, Mountain Gum, Golden Wattle, Banksia, Kangaroo Grass, Lomandra, Tree Ferns, Eastern Grey Kangaroos, Wombats, Meat Ants `Iridomyrmex purpureus`, Platypus, Kookaburras).
  - `poiesis` (`qualia-poiesis`): Civic & community built structures (Community Civic Hall, Active Maker/Rig Workshop, Solar/LiFePO4 Microgrid, Growing Station, Water Tower, Mesh Comms Mast, Footbridge, Picnic Shelters, Touring Campervans, 4WDs, Foldout Campers).

---

## 2. Why We Are Moving to a 30 cm Computational Tile Grid + `.emf` Overlay

Our current Cotter Valley prototype uses a single baked `4.2 km × 2.53 km` GIS terrain mesh (`10 m` vertex spacing from Terrarium z=14 Geoscience Australia/Mapzen DEM + ACTmapi Vegetation 2026 / Water / Roads / 2,000 LiDAR Mature Trees). While visually recognizable from afar, monolithic terrain meshes hit hard limits:
1. **Insufficient close-up fidelity:** At `10 m` vertex spacing, you cannot represent `30 cm` kerbstones, road verges, stormwater table-drains, wheel ruts, river shingle crests, granite ledges, camp-bay sleepers, or animal burrows.
2. **Coupling shape to material explodes asset count:** Baking soil/grass/moisture colour directly into terrain geometry means every landform × soil type × wetness × season state requires a separate mesh or massive stretched texture.
3. **No excavation or subsurface biology:** A 2.5D baked sheet cannot support digging trenches (`sim_trench_excavation`), soil compaction (`sim_soil_compaction`), or living subterranean structures like meat-ant nests and wombat burrows.
4. **Hard to stream & share socially:** Swapping or proposing a small community-ground modification shouldn't require rebaking megabytes of terrain mesh.

---

## 3. Proposed 4-Layer Ontological Architecture (Already Compiled to `.q42` — `2,096` Quins)

Instead of monolithic terrain meshes, we separate the world into **four strictly orthogonal ontological layers**, all authored in **N3 (`.n3` → `.q42`) + VibeScript (`.vibe`)**:

### Layer 1 — `computational-grid.n3` (`grid:`, `229` quins)
- **Canonical Atomic Unit (`L0 = 0.30 m` / 30 cm):** Deterministic 3D spatial lattice `(ix, iy, iz)` anchored in Local ENU + GDA2020/WGS84 (`EPSG:7844`) + AHD (`EPSG:5711`) with 64-bit Hilbert indexing (`qualia-geospatial::hilbert`).
  - `iy = 0`: undisturbed ground surface.
  - `iy < 0`: `30 cm` vertical subsurface slices (excavation, soil horizons, roots, burrows, ant nests).
  - `iy > 0`: raised earthworks, berms, spoil heaps, and biogenic mounds.
- **Nested Multi-Scale Pyramid (4× aggregation per level) to keep 60 FPS:**
  - `L0`: **`0.30 m`** (`0–18 m` near-field interaction bubble around person/vehicle/tools + on-demand anywhere excavation, burrows, kerbs, or social edits occur).
  - `L1`: `1.20 m` (`4×4` L0, `18–72 m` ring).
  - `L2`: `4.80 m` (`16×16` L0, `72–288 m` ring).
  - `L3`: `19.20 m` (`64×64` L0, `288–1600 m` valley & ridges).
  - `L4`: `76.80 m` (`256×256` L0, distant horizon).
- **Seam Stitching (`grid:ChordLockStitching`):** Perimeter vertices of finer `L(k)` cells lock onto the linear edge chord of bordering `L(k+1)` cells to eliminate T-junction pinholes.

### Layer 2 — `base-tile-morphology.n3` (`tile:`, `594` quins)
- **Load-Once Neutral ("Grey") `.10d` Base-Tile Library (`28` Archetypes):**
  - Every base-tile is **strictly neutral grey geometry** (`tile:neutralAlbedoOnly true`) — pure landform/structural shape loaded **once** onto the GPU and hardware-instanced across matching grid cells.
  - **6 Morphology Families:**
    1. *Planar & Undulating (7):* `FlatLevel`, `SlopeGentle`, `SlopeModerate`, `UndulatingAngulating`, `HillRidgeCrest`, `ValleySwaleConcave`, `TerraceBenchStep`.
    2. *Cliffs & Rock (5):* `CliffFaceLedge`, `CliffCornerOuter`, `CliffCornerInner`, `CliffTalusScree`, `RockOutcropTor`.
    3. *Hydrology & Water-Crest (5):* `WaterSurfaceCalm`, `WaterSurfaceRiffle`, `WaterCrestBankStraight`, `WaterCrestBankCorner`, `IncisedCreekChannel`.
    4. *Civil Groundworks & Pavement (6):* `PavementSlabFlat`, `CrownedCarriageway`, `BevelledKerbStraight`, `RoadShoulderTaper`, `StormwaterTableDrain`, `CampPadBorderEdge`.
    5. *Excavation & Subsurface (4):* `ExcavationRimLip`, `ExcavationCutWall`, `ExcavationTrenchFloor`, `SpoilMoundHeaped`.
    6. *Biogenic Aperture (1):* `BiogenicMoundAperture`.
- **Built-In Edge-Blending Smarts:**
  - Every tile declares 4 cardinal edge sockets (`N/E/S/W`) + 2 vertical sockets (`Top/Bottom`): `SocketNaturalContinuous`, `SocketRockLedge`, `SocketWaterSurface`, `SocketWaterCrestLip`, `SocketCrispCivilEdge`, `SocketExcavationRim`, `SocketExcavationVoid`.
  - **5 Blending Contracts:** `BlendOrganicC1` (`C0` corner-pinned + `C1` normal-smoothed, soft `.emf` feathering `0.15`), `BlendRockFacetedC0`, `BlendWaterCrestMeniscus`, `BlendCrispCivil` (sharp `0.90` kerb/bitumen edge), `BlendExcavationCut`.
  - **N3Logic Neighbor-Promotion Rules:** Automatically promote boundary cells where dissimilar tiles meet (e.g., `WaterSurfaceCalm` next to natural ground → `WaterCrestBankStraight`; `PavementSlabFlat` next to natural ground → `BevelledKerbStraight`; `SlopeModerate` next to `CliffFaceLedge` → `CliffTalusScree`).

### Layer 3 — `soil-strata-substrate.n3` (`soil:`, `604` quins)
- **Physical Substrate & Stratigraphy (Aligned with `M64StrataCell`):**
  - **All 14 Australian Soil Classification (ASC) Orders:** `Kandosol`, `Chromosol`, `Rudosol`, `Tenosol`, `Sodosol`, `Dermosol`, `Ferrosol`, `Hydrosol`, `Vertosol`, `Kurosol`, `Podosol`, `Calcarosol`, `Organosol`, `Anthroposol`.
  - **6 Stratigraphic Horizons (`O`, `A1`, `A2`, `B`, `C`, `R`)** mapped directly to `M64StrataCell` fields (`regolith_m`, `silt_m`, `sand_m`, `saprolite_m`, `bedrock_m`).
  - **Geotechnical & Physics Parameters:** `bulkDensityKgM3`, `cohesionKpa`, `frictionAngleDeg`, `infiltrationRateMmHr`, `rollingResistanceCoeff`, `tyreGripDry`, `tyreGripWet`, `excavationDifficulty01`, `supportsBurrowing`.
  - **Bedrock Lithologies** (Cotter Silurian Volcanics, Murrumbidgee Granite) + **5 Constructed Substrates** (Bitumen Asphalt, Crushed Granite, Concrete, Hardwood Timber, Mulched Garden Bed) + **ACTmapi Cotter Soil Landscapes**.
  - **N3Logic Excavation Rules:** Digging `>= 0.30 m` exposes `HorizonB_SubsoilClay` and clears surface litter; digging `>= 0.90 m` exposes `HorizonC_Saprolite`.

### Layer 4 — `emf-surface-appearance.n3` (`emf:`, `365` quins)
- **Neutral Grey Tiles + `.emf` Spectral Appearance Draped Over the Top:**
  - Reuses QualiaDB's `portal_emf_binding` (`urn:qualia:anatomy:atlas:appearance:*`).
  - **Dual-Mode `.emf` Composition:**
    1. **10 Reusable `.emf` Spectral Material Profiles** calibrated to Sentinel-2 L2A bands (`490 nm`, `560 nm`, `665 nm`, `842 nm` NIR, `1610 nm` SWIR) + `roughnessDry01` / `roughnessWet01`, `wetDarkeningFactor` (water-film refractive darkening), `dielectricIor`, and `microGrainScaleM`.
    2. **Spatial `.emf` Optical Field Companions** per region/chunk for macro landcover, seasonal phenology, wetness plumes, and fire scars.
  - **5 Dynamic Physical Modulators:** `ModulatorMoistureFilm`, `ModulatorExcavationSubsoil`, `ModulatorTyreCompactionWear`, `ModulatorBiogenicMoundApron`, `ModulatorFireEcologyChar`.

### Layer 5 — `environment-framework.n3`, `world-grid-shapes.shacl.n3` & `environment-resolver.vibe`
- **GIS Evidence Layers (`measured-gis`):** Terrarium/GA DEM, ACTmapi Vegetation 2026, ACTmapi Soil Landscapes, ACTmapi Water Polygons, ACTmapi Roads, ACTmapi LiDAR Mature Trees 2020.
- **Digging, Ant Nests & Wombat Burrows (Entities + Subsurface Voxels, NOT static terrain tiles):**
  - Living colonies (`env:EntityMeatAntNest` for `Iridomyrmex purpureus`, `env:EntityWombatBurrow` for `Vombatus ursinus`) are **ontological living entities** preferring specific soil orders (`Kandosol`/`Chromosol` vs alluvial `Tenosol`).
  - On the surface, they swap the host `30 cm` entrance tile to `tile:BiogenicMoundAperture` and apply `emf:ModulatorBiogenicMoundApron` (cleared grass + gravel apron).
  - Below ground, they own a `SubterraneanGalleryGraph` anchored in `30 cm` `SubsurfaceVoxelCell`s — dormant until exposed by an `ExcavationEvent` or inspected in **Rhizosphere / Subsurface X-Ray mode**.
- **Consented Social-Graph Tile Contributions (Pure N3/Q42):**
  - Default-deny (`env:requiresExplicitConsent true`), non-violent (`env:nonViolent true`), mandatory UDHR Art. 27 attribution, bounded cell/triangle caps, and **paraconsistent competing-proposal retention** (`env:competesParaconsistentlyWith` → `contested-paraconsistent`) so multiple participants can contribute overlapping proposals without silent last-write-wins.
- **SHACL Validation (`world-grid-shapes.shacl.n3`) & Pure VibeScript Resolver (`environment-resolver.vibe`, verified valid via `vibe_check`).**

---

## 4. Specific Questions for Your Feedback (Gemini)

1. **Tile Size & Multi-Scale Nesting (`0.30 m` Atomic Unit):**
   - Is `0.30 m → 1.20 m → 4.80 m → 19.20 m → 76.80 m` (4× per tier) the right scale progression for real-time WebGPU/WebGL2 driving + walking + digging, or would a 2× factor (`0.30 → 0.60 → 1.20 → 2.40...`) or GPU clipmap displacement + sparse discrete `30 cm` tiles be better for avoiding visual popping and instance-count spikes?
2. **Neutral Grey `.10d` Tiles + `.emf` Spectral Layer Blending:**
   - What rendering and shader-architecture pitfalls should we anticipate when draping `.emf` spectral profiles over discrete hardware-instanced neutral grey `30 cm` tiles — specifically regarding seam visibility, normal continuity across rotated tiles, anisotropy/tiling repetition, and sharp vs. smooth `.emf` transitions (e.g. concrete kerb next to grass vs. Kandosol transitioning into alluvial Tenosol)?
3. **Excavation, Digging, Overhangs & Biogenic Cavities:**
   - Is our hybrid approach (undisturbed 2.5D surface shells everywhere, promoting columns on-demand to `30 cm` 3D `SubsurfaceVoxelCell`s + `ExcavationCutWall`/`Floor` tiles + `.10d` `VoxelLattice`/`SignedDistanceBrick` where dug or occupied by ant nests / wombat burrows) architecturally sound? What edge cases arise with undercut riverbanks, tunnel collapses, groundwater seepage (`M64` water table), and vehicle wheel collisions over dug trenches?
4. **Ontology Completeness & External Standards Alignment:**
   - Reviewing our 5 N3 modules (`computational-grid`, `base-tile-morphology`, `soil-strata-substrate`, `emf-surface-appearance`, `environment-framework` + SHACL shapes), what key classes, relations, physical couplings, or standard ontology alignments (e.g., OGC GeoSPARQL, W3C SOSA/SSN, QUDT, ENVO, ANZSoilML / Glosis, W3C PROV, ODRL) are missing or should be refined before we lock v1 and wire the runtime?
5. **Social-Graph Multi-Participant World Composition on a `30 cm` Grid:**
   - What is the cleanest ontological and runtime pattern for letting multiple users contribute consented `30 cm` terrain/soil/civic edits into one unified viewport — including paraconsistent visualization of competing community designs on the same cells, deterministic merge/layer ordering, and anti-griefing spatial/GPU budgets?
