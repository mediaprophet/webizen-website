# Master To-Do List: Complete HMC v2 Embodiment, Unified Construct Graph & Zero-Asset Streaming Migration

> [!IMPORTANT]
> **Three Unifying Architectural Invariants:**
> 1. **Complete Per-Entity HMC v2 Embodiments (`eco-intent/*` & `poiesis/*`):** Every standalone repository (`../eco-intent/<slug>` → `intenteco` for natural reality / Ecopunk biosphere & cosmos; `../poiesis/<slug>` → `qualia-poiesis` for human-authored constructs, stories & counterfactuals) must be a complete `hmc-asset-schema/v2` package with **updated Holographic `.10d` v2 graphics (`HOLO` `0x0306`), `SKL1`/`SKL2` animations, VibeScript behaviours, rich `.q42`/`N3` semantics (`L0`–`L6QuantumPhysics`), spatial boundaries, and XPBD collision/navmesh logic**.
> 2. **One Unified Navigation-Driven Construct Graph (Replacing Fragmented Mini-Worlds):** All former sprint-era mini-worlds (`native.html`, `aaa-proof.html`, `aaa-full-proof.html`, `aaa-instanced-proof.html`, `terrain-proof.html`, `cotter/`, `p/*`, `lush-woodland`, `campsite`, `cotter-drive`, `space-camp`, `civics-au`, `world-expansion`, `statistics-sphere`) converge into **one underlying `.q42` Construct Graph** (`qualia://construct/webizen` ↔ `qualia://chora/universe`) carrying declarative spatial, scale-regime, temporal, activity-phase, and credential rules that tell the runtime *when* and *how* to stream each manifold as the person navigates.
> 3. **Zero-JSON Public Website `.vibe` + `.q42` Boot (No Login Required) → Progressive Sanctuary Upgrade:**
>    - **Tier 0 — Anonymous Public Website (Zero Login):** Any website can embed the compile-once `webizen_world` WASM and supply a **QualiaDB-native starting script (`.vibe` / `.vbc` + `.n3`-compiled `.q42` — never JSON manifests)** pointing the runtime at a specific realm, story, place, or manifold (`qualia://...` / `urn:omni:...`). Visitors explore immediately with no account, login, or daemon required.
>    - **Tier 1 — Webizen Native (`:4242`) & Chora Browser:** When a person connects through Webizen native apps or Chora, **Personal Sanctuary storage**, **human-centric social/relational informatics**, and **Permissive Commons** attribution & obligation-pool accounting layer seamlessly over the exact same `.vibe` + `.q42` Construct.

- **Machine-Readable Ledger:** `../artifacts/track-b/final-corpus-receipt.json`
- **Verified Corpus Receipt SHA-256:** `b565fa63cb154852d67a7ca799dffdc94498036319ce18fccc9f381a96f2119d` (`2026-12-29T02:31:28.060655+00:00`)
- **Synth Production Workspace:** `$SYNTH_OUTPUT_ROOT/projects/webizen-world-migration` (`~/.synth/workspace.json`)
- **Licensing & Human-Rights Invariant:** `Copyright (c) 2026 Timothy Charles Holborn` — `CC BY-NC-ND 4.0` (UDHR Art. 27(2) / ICESCR Art. 15(1)(c), Permissive Commons; zero `.py`/`.ps1` scripts inside `eco-intent` repositories).

---

## Architecture Overview: One Graph-Driven Construct Across Many Manifolds

```mermaid
flowchart TB
    subgraph WebBoot["Tier 0: Public Website Embed (No Login, Zero JSON)"]
        VibeBoot["Website Realm Script (.vibe + .q42 via QualiaDB Tooling)"]
    end

    subgraph Human["Tier 1: Optional Human-Centric Attach (Webizen Native :4242 / Chora Browser)"]
        Sanctuary["Personal Sanctuary Storage (sanctuary:// .q42 Vaults, .qar Bitemporal Archives, Field Journal)"]
        Social["Social & Relational Informatics (Trusted Directory, Stewardship Roles, PQ SD-CBOR-LD Credentials)"]
        Commons["Permissive Commons Engine (Moral Rights Lineage, Dual-Regime Contracts, Bounded Obligation Pools)"]
    end

    subgraph Graph["Unified Construct Navigation Graph (Root .q42 + Streamed Shard .q42s)"]
        OCS["Continuous OCS Frame Tree: 1cm LocalEnu (WGS84/GIS) -> PlanetaryWgs84 -> HeliocentricIcrf -> GalacticCosmos"]
        Rules["Declarative Fetch & Hydration Rules (Proximity/Stillness, Scale Hysteresis, Epoch Clock, ShEx Stub->Payload)"]
        Manifolds["Co-Located Manifolds: Empirical Base-Coat + ModelEstimate + Hypothesis + Counterfactual + Fictional"]
    end

    subgraph Assets["External Streamable HMC v2 Repositories (HTTP 206 Byte-Range)"]
        Eco["intenteco / eco-intent/<slug> (Earth Terrain, Rivers, Biomes, Flora, Fauna, Celestial Bodies)"]
        Poi["qualia-poiesis / poiesis/<slug> (Vehicles, Campers, Civic/Civics Kits, Pavilions, Orbital Craft)"]
        Peer["External Websites & Peer Sanctuary Pods (Consented Origin + Quarantine Gate)"]
    end

    VibeBoot -- "Points runtime at realm / manifold (no login)" --> Graph
    Sanctuary -. "Optional overlay when attached" .-> Graph
    Social --> Manifolds
    Commons --> Assets
    OCS --> Rules
    Rules --> Manifolds
    Eco -- "Streamed on navigation trigger" --> Manifolds
    Poi -- "Streamed on navigation trigger" --> Manifolds
    Peer -- "collect != activate quarantine -> consent" --> Manifolds
```

---

## Workstream 0 — Pre-Flight & Toolchain Readiness

- [ ] (unverified — pending SOTA-13) Fix cross-platform `Synth Release` GitHub Actions CI (`windows-latest`, `macos-15`, `Debian amd64`, `Debian arm64`).
- [ ] (unverified — pending SOTA-13) Configure external Synth workspace root `$SYNTH_OUTPUT_ROOT` (`~/.synth/workspace.json`), project/run hierarchy, and purge `14.50 GiB` garbage + relocate `96.29 GiB` out of `../synth/production`.
- [ ] (unverified — pending SOTA-13) Push `v0.0.41.32` release tag ([run 48776951364](https://github.com/mediaprophet/synth/actions/runs/48776951364)).
- [ ] (unverified — pending SOTA-13) Export and SHA-256 deduplicate all `2,602` unique `webizen-website/production` asset files across **269 standalone repo folders** (`24` new + `245` existing) under `../eco-intent/*` and `../poiesis/*`, excluding `4,443` `.dxf`/`__pycache__`/`.lock` scratch files.
- [ ] (unverified — pending SOTA-13) Run `synth update upgrade` (or `/operator` **Upgrade**) once `v0.0.41.32` finishes publishing so the installed `synth.exe` / `synth-mcp.exe` sidecar matches `0.0.41.32`.

---

## Workstream 1 — Mandatory Per-Asset HMC v2 Definition of Done (`[G] [A] [B] [S] [C] [H]`)

Every repository in **Workstream 2 (Priorities A, B, C, and D)** must satisfy all six embodiment gates before being checked off:

1. **`[G]` Graphical & Multi-LOD Holographic `.10d` v2 Upgrade (`spatial_topology.render_profiles` & `sensory_spectral_acoustic`):**
   - [ ] (unverified — pending SOTA-13) Seal primary `dist/<slug>-pbr.10d` (and `dist/<slug>.10d`) with `FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE = 0x0306` (`HOLO`: `M64HoloRecord` + `EulerianWavefieldRecord` + scale-space harmonic LODs $k=0..K$).
   - [ ] (unverified — pending SOTA-13) Convert all remaining legacy non-`HOLO` `.10d` files (`47`) and raw `.glb`/`.obj` files (`212`) via `synth_convert_3d` with `source-asset-licensing.n3` attestation.
   - [ ] (unverified — pending SOTA-13) Generate complete streaming render tiers: `dist/lods/lod0.10d`, `dist/lods/lod1.10d`, `dist/lods/lod2.10d`, octahedral impostor `dist/lods/<slug>.impo` (or `foliage-aggregate.10d` for flora), PBR/spectral textures (`albedo`, `normal`, `orm`), `.emf` spectral field, `.m64` continuum/material grid, and `.qac` acoustic cue.
   - [ ] (unverified — pending SOTA-13) Render and visually inspect multi-angle preview PNGs (`synth preview` + `synth_verify_outputs`) — file existence alone is never visual acceptance.
2. **`[A]` Animations, Rigging & Kinematics (`kinematics_animation`):**
   - [ ] (unverified — pending SOTA-13) Populate `SKL1` / `SKL2` skeletal hierarchy (`joint_count`, `root_joint_index`, swing-twist joint cones) where articulated (fauna, flora wind-chains, vehicles, hinged structures/apertures, flight suits).
   - [ ] (unverified — pending SOTA-13) Bind IK targets (`ik_ground_contact` / `terrain_plant` for feet, paws, roots, wheels, and outriggers) and secondary motion (foliage wind-hierarchy vertex weights, suspension travel, antenna/canopy flex).
   - [ ] (unverified — pending SOTA-13) Author NLA state-graph clips & transitions (`rest_alert`, `active`, `locomotion` / `growth_phenology` / `deploy_stow`, `interact`) with valid `duration_s`, `looping`, and `stride_m` (or explicit documented static `not_applicable_reason` for rigid geomorphic substrates).
3. **`[B]` Behaviours, Affordances & VibeScript State Machines (`interactions_affordances` & `source/actuation.vibe` + `dist/actuation.vbc`):**
   - [ ] (unverified — pending SOTA-13) Author domain-authentic `source/actuation.vibe` implementing `on_spawn`, `on_tick`, `on_trigger`, `on_macro`, and `summarize_observation` (ecological/ethological diurnal, foraging, flocking, wildlife-yield, and phenology logic for `eco-intent`; vehicle dynamics, microgrid/water/solar telemetry, door/awning actuation, and civic/civics workflow hooks for `poiesis`).
   - [ ] (unverified — pending SOTA-13) Declare `smart_object_slots` (`ecopunk:InspectableSpecimen`, `poiesis:EnterablePortal`, `poiesis:OperableInstrument`, socket mounts), `EONT:SectionType=17` affordances, and WCAG keyboard/switch focus equivalence (`qualia.accessibility.compile_scene_focus_graph`).
4. **`[S]` Rich Semantic Information, Epistemics, Provenance & Permissive Commons (`dist/index.q42`, `dist/taxon.q42` | `dist/artefact.q42`, `manifest.q42.yaml`, `source/custodianship.n3`):**
   - [ ] (unverified — pending SOTA-13) Map across the 7-Layer Multi-Scale Computational Hierarchy (`L0` Continuum, `L1` Rigid/Articulated PGA/XPBD/SKL2, `L2` Soft-Body/Fluid, `L3` Molecular/Chemical, `L4` Cellular/Biological, `L5` Ecological/Geomorphic, `L6` `L6QuantumPhysics`).
   - [ ] (unverified — pending SOTA-13) Seal sourced `.q42` knowledge volumes (`dist/taxon.q42` with taxonomy, bioregion, conservation & trait citations for biosphere non-fiction; `dist/artefact.q42` with QUDT physical bounds, `ClaimBasis`, and reference bindings for made-world), plus `CBLD` & `PROV` inside `.10d`.
   - [ ] (unverified — pending SOTA-13) Stamp explicit `EpistemicClass` (`Empirical`, `ModelEstimate`, `Hypothesis`, `Counterfactual`, `Fictional`), OCS/USRI/socket anchors (`DOM-AX-1`: manufactured models expose planting/stocking/equipment sockets via `AREF`/`INST` rather than baking organisms), 4-profile `custodianship.n3` (`REQ-CIVICS-001` civic vs. civics distinction), and Dual-Regime Permissive Commons licensing metadata.
5. **`[C]` Spatial Boundaries, XPBD Collision Hulls & Navmesh Logic (`spatial_topology` & `physics_matter`):**
   - [ ] (unverified — pending SOTA-13) Enforce canonical coordinate frame (`+Y` up, `+Z` forward, metres, `base_centered_ground_contact` pivot with `0.0 m` ground datum alignment — no floating or sunken origins).
   - [ ] (unverified — pending SOTA-13) Compute exact `aabb_min_m`, `aabb_max_m`, `bounding_sphere_m`, and proximity wake/interaction trigger volumes (`trig_proximity_wake`).
   - [ ] (unverified — pending SOTA-13) Define dual-tier collision logic: fast analytical XPBD primitives (`capsule` / `box` / `convex_hull` in `collision_hulls.simple`) + `dist/lods/lod1.10d` complex contact mesh (`foot_trace`, `wheel_contact`, `decal_projection`), visibility/shadow/SDF-GI proxies, mass/friction/restitution/surface-traction tags, and `navigation_markup` (`navmesh_carve`: `dynamic_obstacle` / `static_obstacle` / `walkable_surface` + traversal cost).
6. **`[H]` Sealed Byte-Range `.hmc` v2 Bundle & Validation Pass:**
   - [ ] (unverified — pending SOTA-13) Seal `dist/<slug>.hmc` (`QBDL` 64-byte header + CBOR footer index for HTTP `206` selective streaming) and `dist/index.q42`.
   - [ ] (unverified — pending SOTA-13) Pass `synth_validate_model` + `synth_verify_outputs` on `dist/`, remove temporary `webizen-world-import/` staging directory once merged, and verify `0` `.py`/`.ps1` files in `eco-intent` repos.

---

## Workstream 2 — Master 269-Repository HMC v2 Upgrade & Completion Checklist

> [!TIP]
> Gate tracking key per row: **`G`** = Graphics/`HOLO` v2 & LODs · **`A`** = Animation/`SKL` · **`B`** = Behaviour/`.vibe` · **`S`** = Semantics/`.q42` & Commons · **`C`** = Boundaries/Collision/Nav · **`H`** = Sealed `dist/<slug>.hmc` & Verified

### 2A. Priority A — Convert Non-HOLO `.10d` / Raw `.glb`/`.obj` + Full HMC v2 Embodiment (18 repos)

Contains legacy non-`HOLO` `.10d` and/or raw `.glb`/`.obj` files in `webizen-world-import/` requiring `synth_convert_3d` upgrade plus full `[G][A][B][S][C][H]` authoring and sealing.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cotter-bend-river](https://github.com/intenteco/cotter-bend-river) | No | 6 | 0 / 1 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cotter-bend-terrain](https://github.com/intenteco/cotter-bend-terrain) | No | 131 | 0 / 11 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cotter-river-riparian-substrate](https://github.com/intenteco/cotter-river-riparian-substrate) | Yes | 86 | 0 / 7 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cotter-woodland-foliage-assemblage](https://github.com/intenteco/cotter-woodland-foliage-assemblage) | Yes | 821 | 0 / 64 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [geomorphic-terrain-base-tiles](https://github.com/intenteco/geomorphic-terrain-base-tiles) | Yes | 235 | 0 / 44 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [biology-helix-sculpture](https://github.com/qualia-poiesis/biology-helix-sculpture) | Yes | 32 | 1 / 4 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [canopy-timber-pavilion](https://github.com/qualia-poiesis/canopy-timber-pavilion) | Yes | 46 | 0 / 4 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [civil-corridor-base-tiles](https://github.com/qualia-poiesis/civil-corridor-base-tiles) | Yes | 20 | 0 / 10 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [cotter-road-corridor](https://github.com/qualia-poiesis/cotter-road-corridor) | No | 4 | 0 / 1 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [field-observatory-dome](https://github.com/qualia-poiesis/field-observatory-dome) | Yes | 32 | 0 / 4 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [field-studio-explorer-kit](https://github.com/qualia-poiesis/field-studio-explorer-kit) | Yes | 67 | 2 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [jayco-vintage-windup-camper](https://github.com/qualia-poiesis/jayco-vintage-windup-camper) | Yes | 396 | 29 / 17 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [memory-frond-sculpture](https://github.com/qualia-poiesis/memory-frond-sculpture) | Yes | 49 | 0 / 4 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [portable-folding-solar-array](https://github.com/qualia-poiesis/portable-folding-solar-array) | Yes | 100 | 4 / 11 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [starlink-mini-field-terminal](https://github.com/qualia-poiesis/starlink-mini-field-terminal) | Yes | 63 | 6 / 7 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [station-wagon-field-car](https://github.com/qualia-poiesis/station-wagon-field-car) | No | 185 | 0 / 15 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [tidal-vessel-sculpture](https://github.com/qualia-poiesis/tidal-vessel-sculpture) | Yes | 47 | 0 / 4 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [timber-truss-footbridge](https://github.com/qualia-poiesis/timber-truss-footbridge) | No | 33 | 1 / 4 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |

### 2B. Priority B — New / Unsealed Standalone Folders → Full HMC v2 Embodiment & Seal (13 repos)

Newly scaffolded or unsealed standalone folders whose imported geometry/fields already carry `HOLO` v2 headers, requiring full animations, behaviours, `.q42` semantics, collision/boundary hulls, and `dist/<slug>.hmc` sealing.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [australian-bush-soundscapes](https://github.com/intenteco/australian-bush-soundscapes) | Yes | 10 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-jupiter](https://github.com/intenteco/celestial-jupiter) | Yes | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-mars](https://github.com/intenteco/celestial-mars) | Yes | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-saturn](https://github.com/intenteco/celestial-saturn) | Yes | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-venus](https://github.com/intenteco/celestial-venus) | Yes | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [heliospheric-catchment-light-field](https://github.com/intenteco/heliospheric-catchment-light-field) | Yes | 10 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ptilonorhynchus-violaceus](https://github.com/intenteco/ptilonorhynchus-violaceus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [civics-au-counterfactual-scenarios](https://github.com/qualia-poiesis/civics-au-counterfactual-scenarios) | Yes | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-grounds-kit](https://github.com/qualia-poiesis/community-grounds-kit) | No | 9 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [cotter-camp-bbq-shelter](https://github.com/qualia-poiesis/cotter-camp-bbq-shelter) | Yes | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [cotter-dome-field-tent](https://github.com/qualia-poiesis/cotter-dome-field-tent) | Yes | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [eva-orbital-flight-suit](https://github.com/qualia-poiesis/eva-orbital-flight-suit) | Yes | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [webizen-loader-emblem](https://github.com/qualia-poiesis/webizen-loader-emblem) | Yes | 65 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |

### 2C. Priority C — Existing `dist/<slug>.hmc` Repos With Staged `webizen-world` Variants → Merge & Full Embodiment Audit (97 repos)

Existing standalone repos that received additional `cotter-drive` `SKL1` pose LODs, `space-camp` `-pbr.10d`, `civics-kit` `.hmc` variants, or `.vibe` scripts in `webizen-world-import/`. Merge variants and verify complete `[G][A][B][S][C][H]` quality.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [acacia-pycnantha](https://github.com/intenteco/acacia-pycnantha) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [anas-superciliosa](https://github.com/intenteco/anas-superciliosa) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [banksia-integrifolia](https://github.com/intenteco/banksia-integrifolia) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [bursaria-spinosa](https://github.com/intenteco/bursaria-spinosa) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cacatua-galerita](https://github.com/intenteco/cacatua-galerita) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [canberra-basin-terrain](https://github.com/intenteco/canberra-basin-terrain) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [casuarina-cunninghamiana](https://github.com/intenteco/casuarina-cunninghamiana) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-earth](https://github.com/intenteco/celestial-earth) | No | 4 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-moon](https://github.com/intenteco/celestial-moon) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-sun](https://github.com/intenteco/celestial-sun) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [celestial-sun-activity](https://github.com/intenteco/celestial-sun-activity) | No | 4 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [chrysocephalum-apiculatum](https://github.com/intenteco/chrysocephalum-apiculatum) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [citrus-sinensis](https://github.com/intenteco/citrus-sinensis) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [corvus-coronoides](https://github.com/intenteco/corvus-coronoides) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [dacelo-novaeguineae](https://github.com/intenteco/dacelo-novaeguineae) | No | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [dicksonia-antarctica](https://github.com/intenteco/dicksonia-antarctica) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [earth-magnetosphere](https://github.com/intenteco/earth-magnetosphere) | No | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-melliodora](https://github.com/intenteco/eucalyptus-melliodora) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [gymnorhina-tibicen](https://github.com/intenteco/gymnorhina-tibicen) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [jatropha-curcas](https://github.com/intenteco/jatropha-curcas) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [lomandra-longifolia](https://github.com/intenteco/lomandra-longifolia) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [macropus-giganteus](https://github.com/intenteco/macropus-giganteus) | No | 7 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [malurus-cyaneus](https://github.com/intenteco/malurus-cyaneus) | No | 4 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [malus-domestica](https://github.com/intenteco/malus-domestica) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [millettia-pinnata](https://github.com/intenteco/millettia-pinnata) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ornithorhynchus-anatinus](https://github.com/intenteco/ornithorhynchus-anatinus) | No | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [poa-labillardierei](https://github.com/intenteco/poa-labillardierei) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [themeda-triandra](https://github.com/intenteco/themeda-triandra) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [vombatus-ursinus](https://github.com/intenteco/vombatus-ursinus) | No | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [wahlenbergia-capillaris](https://github.com/intenteco/wahlenbergia-capillaris) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [wallabia-bicolor](https://github.com/intenteco/wallabia-bicolor) | No | 4 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [camelina-plot](https://github.com/qualia-poiesis/camelina-plot) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [camp-route-marker](https://github.com/qualia-poiesis/camp-route-marker) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [commons-rig-workshop](https://github.com/qualia-poiesis/commons-rig-workshop) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-ablution-block](https://github.com/qualia-poiesis/community-ablution-block) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-battery-bank](https://github.com/qualia-poiesis/community-battery-bank) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-civic-hall](https://github.com/qualia-poiesis/community-civic-hall) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-edge-databox](https://github.com/qualia-poiesis/community-edge-databox) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-kitchen-block](https://github.com/qualia-poiesis/community-kitchen-block) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-laundry-block](https://github.com/qualia-poiesis/community-laundry-block) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-mesh-comms-mast](https://github.com/qualia-poiesis/community-mesh-comms-mast) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-microgrid-switchgear](https://github.com/qualia-poiesis/community-microgrid-switchgear) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-noticeboard](https://github.com/qualia-poiesis/community-noticeboard) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-potable-standpipe](https://github.com/qualia-poiesis/community-potable-standpipe) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-powered-site-bay](https://github.com/qualia-poiesis/community-powered-site-bay) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-pv-farm-row](https://github.com/qualia-poiesis/community-pv-farm-row) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-solar-shade-canopy](https://github.com/qualia-poiesis/community-solar-shade-canopy) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [community-sports-lighting-pole](https://github.com/qualia-poiesis/community-sports-lighting-pole) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [compost-bay](https://github.com/qualia-poiesis/compost-bay) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [cotter-picnic-shelter](https://github.com/qualia-poiesis/cotter-picnic-shelter) | No | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [farmers-market-harvest-stall](https://github.com/qualia-poiesis/farmers-market-harvest-stall) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [foldout-camp-shelter-trailer](https://github.com/qualia-poiesis/foldout-camp-shelter-trailer) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [market-garden-bed](https://github.com/qualia-poiesis/market-garden-bed) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [natural-pool](https://github.com/qualia-poiesis/natural-pool) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [ocs-star-taxi](https://github.com/qualia-poiesis/ocs-star-taxi) | No | 3 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [offgrid-solar-battery-station](https://github.com/qualia-poiesis/offgrid-solar-battery-station) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-comms-sat](https://github.com/qualia-poiesis/orbital-comms-sat) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-cubesat](https://github.com/qualia-poiesis/orbital-cubesat) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-eo-sat](https://github.com/qualia-poiesis/orbital-eo-sat) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-habitat](https://github.com/qualia-poiesis/orbital-habitat) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-panel-debris](https://github.com/qualia-poiesis/orbital-panel-debris) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-rocket-body](https://github.com/qualia-poiesis/orbital-rocket-body) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [orbital-shard-debris](https://github.com/qualia-poiesis/orbital-shard-debris) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [pastoral-stockyard-rail](https://github.com/qualia-poiesis/pastoral-stockyard-rail) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [project-connect-node](https://github.com/qualia-poiesis/project-connect-node) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [rainwater-tank-stand](https://github.com/qualia-poiesis/rainwater-tank-stand) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [reed-bed-wetland](https://github.com/qualia-poiesis/reed-bed-wetland) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [river-pontoon](https://github.com/qualia-poiesis/river-pontoon) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [rover-field-utility-4wd](https://github.com/qualia-poiesis/rover-field-utility-4wd) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [showground-diesel-genset](https://github.com/qualia-poiesis/showground-diesel-genset) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-iso-20](https://github.com/qualia-poiesis/skid-iso-20) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-iso-20-materials](https://github.com/qualia-poiesis/skid-iso-20-materials) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-iso-20-plant](https://github.com/qualia-poiesis/skid-iso-20-plant) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-iso-20-synfuel](https://github.com/qualia-poiesis/skid-iso-20-synfuel) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-battery](https://github.com/qualia-poiesis/skid-mod-battery) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-biochar](https://github.com/qualia-poiesis/skid-mod-biochar) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-brick-press](https://github.com/qualia-poiesis/skid-mod-brick-press) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-ceramic-h2](https://github.com/qualia-poiesis/skid-mod-ceramic-h2) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-compute](https://github.com/qualia-poiesis/skid-mod-compute) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-filament](https://github.com/qualia-poiesis/skid-mod-filament) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-hydrotreat](https://github.com/qualia-poiesis/skid-mod-hydrotreat) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-oil-blend](https://github.com/qualia-poiesis/skid-mod-oil-blend) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-oil-press](https://github.com/qualia-poiesis/skid-mod-oil-press) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-power-heat](https://github.com/qualia-poiesis/skid-mod-power-heat) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-pyrolysis](https://github.com/qualia-poiesis/skid-mod-pyrolysis) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-sand-battery](https://github.com/qualia-poiesis/skid-mod-sand-battery) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-urea-recovery](https://github.com/qualia-poiesis/skid-mod-urea-recovery) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-wash](https://github.com/qualia-poiesis/skid-mod-wash) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [skid-mod-water](https://github.com/qualia-poiesis/skid-mod-water) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [small-livestock-shelter](https://github.com/qualia-poiesis/small-livestock-shelter) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [starman-roadster-exhibit](https://github.com/qualia-poiesis/starman-roadster-exhibit) | No | 2 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [sunflower-phytoremediation](https://github.com/qualia-poiesis/sunflower-phytoremediation) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [timber-storage-barn](https://github.com/qualia-poiesis/timber-storage-barn) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [tomato-trellis-bed](https://github.com/qualia-poiesis/tomato-trellis-bed) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [touring-campervan](https://github.com/qualia-poiesis/touring-campervan) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [windpump-water-tank-tower](https://github.com/qualia-poiesis/windpump-water-tank-tower) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [worm-farm](https://github.com/qualia-poiesis/worm-farm) | No | 1 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |

### 2D. Priority D — Geometry SHA-256 Matched Repos → Audit & Enrich Animations, Behaviours, Semantics & Collision (141 repos)

Existing standalone repos whose exported `webizen-world` files already match `dist/` by SHA-256. Audit every repo so stub clips, placeholder `.vibe` behaviours, generic AABB bounds, or missing collision/semantic triples are upgraded to production completeness.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [acacia-dealbata](https://github.com/intenteco/acacia-dealbata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [agrotis-infusa](https://github.com/intenteco/agrotis-infusa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [alectura-lathami](https://github.com/intenteco/alectura-lathami) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [alisterus-scapularis](https://github.com/intenteco/alisterus-scapularis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [amegilla-bombiformis](https://github.com/intenteco/amegilla-bombiformis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [amegilla-cingulata](https://github.com/intenteco/amegilla-cingulata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [anax-papuensis](https://github.com/intenteco/anax-papuensis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [angophora-costata](https://github.com/intenteco/angophora-costata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [anoplognathus-pallidicollis](https://github.com/intenteco/anoplognathus-pallidicollis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [antechinus-agilis](https://github.com/intenteco/antechinus-agilis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [antigone-rubicunda](https://github.com/intenteco/antigone-rubicunda) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [aquila-audax](https://github.com/intenteco/aquila-audax) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [araucaria-cunninghamii](https://github.com/intenteco/araucaria-cunninghamii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [archimantis-latistyla](https://github.com/intenteco/archimantis-latistyla) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [archontophoenix-cunninghamiana](https://github.com/intenteco/archontophoenix-cunninghamiana) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [austracantha-minax](https://github.com/intenteco/austracantha-minax) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [austrolestes-annulosus](https://github.com/intenteco/austrolestes-annulosus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [brachychiton-populneus](https://github.com/intenteco/brachychiton-populneus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cacatua-leadbeateri](https://github.com/intenteco/cacatua-leadbeateri) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [caedicia-simplex](https://github.com/intenteco/caedicia-simplex) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [callocephalon-fimbriatum](https://github.com/intenteco/callocephalon-fimbriatum) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [calyptorhynchus-banksii](https://github.com/intenteco/calyptorhynchus-banksii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [canis-dingo](https://github.com/intenteco/canis-dingo) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [canis-lupus-familiaris-border-collie](https://github.com/intenteco/canis-lupus-familiaris-border-collie) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [casuarius-casuarius](https://github.com/intenteco/casuarius-casuarius) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ceyx-azureus](https://github.com/intenteco/ceyx-azureus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [chalinolobus-gouldii](https://github.com/intenteco/chalinolobus-gouldii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [chelodina-longicollis](https://github.com/intenteco/chelodina-longicollis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [chelonia-mydas](https://github.com/intenteco/chelonia-mydas) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [chenonetta-jubata](https://github.com/intenteco/chenonetta-jubata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cherax-destructor](https://github.com/intenteco/cherax-destructor) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [chlamydosaurus-kingii](https://github.com/intenteco/chlamydosaurus-kingii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [corymbia-aparrerinja](https://github.com/intenteco/corymbia-aparrerinja) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [corymbia-maculata](https://github.com/intenteco/corymbia-maculata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [crocodylus-porosus](https://github.com/intenteco/crocodylus-porosus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cyclochila-australasiae](https://github.com/intenteco/cyclochila-australasiae) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [cygnus-atratus](https://github.com/intenteco/cygnus-atratus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [danaus-plexippus](https://github.com/intenteco/danaus-plexippus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [dasyurus-maculatus](https://github.com/intenteco/dasyurus-maculatus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [dendrolagus-lumholtzi](https://github.com/intenteco/dendrolagus-lumholtzi) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [diplacodes-bipunctata](https://github.com/intenteco/diplacodes-bipunctata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [doryanthes-excelsa](https://github.com/intenteco/doryanthes-excelsa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [egernia-cunninghami](https://github.com/intenteco/egernia-cunninghami) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [endoxyla-cinereus](https://github.com/intenteco/endoxyla-cinereus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eolophus-roseicapilla](https://github.com/intenteco/eolophus-roseicapilla) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eopsaltria-australis](https://github.com/intenteco/eopsaltria-australis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eubalaena-australis](https://github.com/intenteco/eubalaena-australis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-blakelyi](https://github.com/intenteco/eucalyptus-blakelyi) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-diversicolor](https://github.com/intenteco/eucalyptus-diversicolor) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-mannifera](https://github.com/intenteco/eucalyptus-mannifera) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-pauciflora](https://github.com/intenteco/eucalyptus-pauciflora) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-rossii](https://github.com/intenteco/eucalyptus-rossii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eucalyptus-viminalis](https://github.com/intenteco/eucalyptus-viminalis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eudyptula-minor](https://github.com/intenteco/eudyptula-minor) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [eupoecila-australasiae](https://github.com/intenteco/eupoecila-australasiae) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ficus-macrophylla](https://github.com/intenteco/ficus-macrophylla) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ficus-virens](https://github.com/intenteco/ficus-virens) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [grallina-cyanoleuca](https://github.com/intenteco/grallina-cyanoleuca) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [hydromys-chrysogaster](https://github.com/intenteco/hydromys-chrysogaster) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [intellagama-lesueurii](https://github.com/intenteco/intellagama-lesueurii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [lamprima-aurata](https://github.com/intenteco/lamprima-aurata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [lates-calcarifer](https://github.com/intenteco/lates-calcarifer) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [licuala-ramsayi](https://github.com/intenteco/licuala-ramsayi) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [limnodynastes-dumerilii](https://github.com/intenteco/limnodynastes-dumerilii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [limnodynastes-peronii](https://github.com/intenteco/limnodynastes-peronii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [litoria-peronii](https://github.com/intenteco/litoria-peronii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [lophosaurus-boydii](https://github.com/intenteco/lophosaurus-boydii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [maccullochella-peelii](https://github.com/intenteco/maccullochella-peelii) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [macquaria-australasica](https://github.com/intenteco/macquaria-australasica) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [maratus-volans](https://github.com/intenteco/maratus-volans) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [megaptera-novaeangliae](https://github.com/intenteco/megaptera-novaeangliae) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [melaleuca-quinquenervia](https://github.com/intenteco/melaleuca-quinquenervia) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [melopsittacus-undulatus](https://github.com/intenteco/melopsittacus-undulatus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [menura-novaehollandiae](https://github.com/intenteco/menura-novaehollandiae) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [morelia-spilota](https://github.com/intenteco/morelia-spilota) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [mycena-interrupta](https://github.com/intenteco/mycena-interrupta) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [myrmecia-gulosa](https://github.com/intenteco/myrmecia-gulosa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [myrmecia-pilosula](https://github.com/intenteco/myrmecia-pilosula) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [nasutitermes-triodiae](https://github.com/intenteco/nasutitermes-triodiae) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [neoceratodus-forsteri](https://github.com/intenteco/neoceratodus-forsteri) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [notamacropus-irma](https://github.com/intenteco/notamacropus-irma) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [notamacropus-rufogriseus](https://github.com/intenteco/notamacropus-rufogriseus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [nothofagus-moorei](https://github.com/intenteco/nothofagus-moorei) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [nuytsia-floribunda](https://github.com/intenteco/nuytsia-floribunda) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [oecophylla-smaragdina](https://github.com/intenteco/oecophylla-smaragdina) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [omphalotus-nidiformis](https://github.com/intenteco/omphalotus-nidiformis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [opodiphthera-eucalypti](https://github.com/intenteco/opodiphthera-eucalypti) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ornithoptera-euphorion](https://github.com/intenteco/ornithoptera-euphorion) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [osphranter-rufus](https://github.com/intenteco/osphranter-rufus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pandanus-tectorius](https://github.com/intenteco/pandanus-tectorius) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pandion-cristatus](https://github.com/intenteco/pandion-cristatus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [papilio-aegeus](https://github.com/intenteco/papilio-aegeus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [papilio-ulysses](https://github.com/intenteco/papilio-ulysses) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pelecanus-conspicillatus](https://github.com/intenteco/pelecanus-conspicillatus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [perameles-nasuta](https://github.com/intenteco/perameles-nasuta) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [petauroides-volans](https://github.com/intenteco/petauroides-volans) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [petaurus-breviceps](https://github.com/intenteco/petaurus-breviceps) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [phascolarctos-cinereus](https://github.com/intenteco/phascolarctos-cinereus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [platalea-regia](https://github.com/intenteco/platalea-regia) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [platycercus-elegans](https://github.com/intenteco/platycercus-elegans) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [platycercus-eximius](https://github.com/intenteco/platycercus-eximius) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [podargus-strigoides](https://github.com/intenteco/podargus-strigoides) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [psaltoda-plaga](https://github.com/intenteco/psaltoda-plaga) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pseudechis-porphyriacus](https://github.com/intenteco/pseudechis-porphyriacus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pseudocheirus-peregrinus](https://github.com/intenteco/pseudocheirus-peregrinus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pseudophryne-corroboree](https://github.com/intenteco/pseudophryne-corroboree) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pteropus-conspicillatus](https://github.com/intenteco/pteropus-conspicillatus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pteropus-poliocephalus](https://github.com/intenteco/pteropus-poliocephalus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [pterostylis-nutans](https://github.com/intenteco/pterostylis-nutans) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ptilinopus-magnificus](https://github.com/intenteco/ptilinopus-magnificus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [ranoidea-caerulea](https://github.com/intenteco/ranoidea-caerulea) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [rhipidura-leucophrys](https://github.com/intenteco/rhipidura-leucophrys) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [rhizophora-stylosa](https://github.com/intenteco/rhizophora-stylosa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [scylla-serrata](https://github.com/intenteco/scylla-serrata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [setonix-brachyurus](https://github.com/intenteco/setonix-brachyurus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [strepera-graculina](https://github.com/intenteco/strepera-graculina) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [swainsona-formosa](https://github.com/intenteco/swainsona-formosa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [tachyglossus-aculeatus](https://github.com/intenteco/tachyglossus-aculeatus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [telopea-speciosissima](https://github.com/intenteco/telopea-speciosissima) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [tetragonula-carbonaria](https://github.com/intenteco/tetragonula-carbonaria) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [thopha-saccata](https://github.com/intenteco/thopha-saccata) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [threskiornis-molucca](https://github.com/intenteco/threskiornis-molucca) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [thylogale-thetis](https://github.com/intenteco/thylogale-thetis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [tiliqua-rugosa](https://github.com/intenteco/tiliqua-rugosa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [tiliqua-scincoides](https://github.com/intenteco/tiliqua-scincoides) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [trichoglossus-moluccanus](https://github.com/intenteco/trichoglossus-moluccanus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [trichonephila-edulis](https://github.com/intenteco/trichonephila-edulis) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [trichosurus-vulpecula](https://github.com/intenteco/trichosurus-vulpecula) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [tursiops-aduncus](https://github.com/intenteco/tursiops-aduncus) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [vanellus-miles](https://github.com/intenteco/vanellus-miles) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [vanessa-kershawi](https://github.com/intenteco/vanessa-kershawi) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [wahlenbergia-gloriosa](https://github.com/intenteco/wahlenbergia-gloriosa) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [xylocopa-aruana](https://github.com/intenteco/xylocopa-aruana) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `eco-intent` (`intenteco`) | [zanda-funerea](https://github.com/intenteco/zanda-funerea) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [audi-a4-avant-2009-silver](https://github.com/qualia-poiesis/audi-a4-avant-2009-silver) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [canberra-metro-lrv-tram](https://github.com/qualia-poiesis/canberra-metro-lrv-tram) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [passat-mib-aero-kit](https://github.com/qualia-poiesis/passat-mib-aero-kit) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [peugeot-306-cabriolet-red](https://github.com/qualia-poiesis/peugeot-306-cabriolet-red) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [poultry-house-and-run](https://github.com/qualia-poiesis/poultry-house-and-run) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [subaru-liberty-wagon-1996-white](https://github.com/qualia-poiesis/subaru-liberty-wagon-1996-white) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |
| [x] [receipt](../artifacts/track-b/final-corpus-receipt.json) | `poiesis` (`qualia-poiesis`) | [volvo-xc70-2006-grey](https://github.com/qualia-poiesis/volvo-xc70-2006-grey) | No | 0 | 0 / 0 | `[x]`G `[x]`A `[x]`B `[x]`S `[x]`C `[x]`H |

---

## Workstream 3 — Consolidating Fragmented "Worlds" Into One Navigation-Driven Construct Graph

> [!NOTE]
> Historically, sprint iterations created separate HTML pages (`native.html`, `aaa-proof.html`, `aaa-full-proof.html`, `aaa-instanced-proof.html`, `terrain-proof.html`, `cotter/index.html`, `p/*/index.html`, `statistics-sphere.html`) and separate catalogs (`construct-directory.q42`, `plenum-world-index.json`, `camp.q42`, `scene.q42`, `orbital-catalog.n3`, `civics-au-zone-manifest.json`). Instead of disconnected worlds, they unify into **one hierarchical `.q42` Construct Graph** (`qualia://construct/webizen`, compatible with `qualia://chora/universe`).

- [ ] (unverified — pending SOTA-13) **3.1 Unified Multi-Scale Construct Ontology & Zero-JSON Graph Index (`data/ewm/construct-graph.n3` → `construct-graph.q42`):**
  - Merge `construct-directory.n3` (`M0` Heliosphere, `M1` Cotter Corridor, `M2` Field Studio), `plenum-world-index.n3` (all Wave 1 regional corridors, campuses, showgrounds, coastal/alpine biomes), `orbital-catalog.n3`, `civics-grounds/place.n3`, `civics-au-counterfactual.n3`, and `statistics-sphere` into **one federated `.q42` graph hierarchy** compiled via `synth_compile_q42` (root index `.q42` pointing to lazy-streamed regional/manifold `.q42` shards inside the 42 MiB Prolog Sentinel).
  - **Retire legacy JSON world/scene manifests:** Replace `plenum-world-index.json`, `first-paint.json`, `scene.json`, `world-tiles.json`, `terrain-manifest.json`, `era-fleet-descriptors.json`, `buddy-companion-profile.json`, and `civics-au-zone-manifest.json` with canonical `.n3` → `.q42` volumes (`WasmSliceQ42Reader`) and `.vibe` scripts (`PoetSnapshot`).
- [ ] (unverified — pending SOTA-13) **3.2 Graph-Authored Navigation & Fetch Instructions (Declarative Streaming Rules):**
  - Encode *when* and *how* each manifold/asset streams directly as RDF/N3 properties and N3Logic rules in the graph rather than imperative Rust branches:
    - **Spatial & Scale Triggers:** `ocs:ocsRegime` (`LocalEnu` ↔ `PlanetaryWgs84` ↔ `HeliocentricIcrf` ↔ `GalacticCosmos`), `ocs:hilbertCell` / `ocs:healpixCell`, `ocs:wgs84Anchor`, `ocs:streamRadiusM`, and `ocs:hysteresisSkirtM`.
    - **Motion / Stillness Triggers ([proximity_scheduler.rs](../native/world-host/src/runtime/proximity_scheduler.rs)):** Bind `Moving` / `Calm` / `Idle` horizon expansion and emergent ambient wildlife/biome encounters (`on_idle_encounter`) to graph-declared species & probabilities per bioregion instead of hardcoded kangaroo/magpie fields in Rust.
    - **Bitemporal & Epistemic Triggers:** `ocs:epochValidFrom` / `ocs:epochValidTo` (`HistoricalEpochClock`), `ocs:epistemicClass` (`Empirical` base-coat vs. `ModelEstimate`, `Hypothesis`, `Counterfactual`, `Fictional`), and portal/route transitions (`/p/<manifold>/<zone>/` or `qualia://...` deep links become viewpoints/bookmarks into the *same* continuous Construct rather than isolated mini-apps).
    - **ShEx Progressive Hydration (`WireframeStub` → `LoadedHmcPayload`):** Far or unentered manifolds remain zero-mesh `.q42` bounding stubs until navigation/gaze/credential predicates fire, streaming `KLOD3 → KLOD0` / `HOLO` `.10d` slices via HTTP `206` Byte-Range and evicting cleanly outside the hysteresis skirt.
- [ ] (unverified — pending SOTA-13) **3.3 Retire Redundant Standalone Proof HTML Pages Into Graph Viewpoints:**
  - Consolidate `aaa-proof.html`, `aaa-full-proof.html`, `aaa-instanced-proof.html`, `terrain-proof.html`, and `native-prototype.html` into bookmarks / diagnostic presets targeting the single universal WASM Construct player (`native.html` / `index.html`), preserving historical evidence receipts in `evidence/` without maintaining duplicate world runtimes.

---

## Workstream 4 — Compile-Once Zero-Asset WASM / Chora Runtime Refactor (`world-host` & `qualiaDB`)

- [ ] (unverified — pending SOTA-13) **4.1 Expand WASM HTTP Byte-Range Egress & Manifold Prefixes ([fetch_range_wasm.rs](../../qualiaDB/crates/qualia-core-db/src/net/fetch_range_wasm.rs)):**
  - Replace legacy `/production/` coupling with external manifold mounts (`/intenteco/`, `/poiesis/`, `/packages/`, `/manifolds/`) while keeping external `https://` / `qualia://` website and sanctuary pod origins governed by `NetworkDisclosureRegistry` + `ExternalLayerConsentLedger` (`HTTP 206` exact window verification + SHA-256 / QECP signature admission).
- [ ] (unverified — pending SOTA-13) **4.2 No-Login Public Website `.vibe` + `.q42` Realm/Manifold Boot Contract ([boot.rs](../native/world-host/src/runtime/boot.rs), [site/native.html](../site/native.html)):**
  - Remove hardcoded `WOODLAND_SCENE_VOLUME = "/production/lush-woodland/scene.q42"`, `WOODLAND_LOGIC_VOLUME`, and `SPACE_CAMP_TAXI_PARK` constants from `boot.rs`, and eliminate JSON boot configs.
  - Provide a clean, **no-login website scripting contract using QualiaDB tooling only (`.vibe` / `.vbc` + `.q42` / CBOR-LD)**:
    - A public web page embeds `<canvas id="native-world" data-boot-vibe="/realms/cotter.vibe" data-boot-q42="/realms/cotter.q42">` (or inline `<script type="application/vnd.qualia.vibescript">`) with **no user login or `:4242` daemon required**.
    - The `.vibe` realm script executes inside `PoetSnapshot` against the admitted `.q42` volume (`WasmSliceQ42Reader`) to select the target **realm / manifold / place IRI**, initial OCS coordinate anchor & scale regime, camera pose, active epoch & public epistemic layer (`Empirical`, `ModelEstimate`, or a public `Hypothesis`/`Counterfactual`/`Fictional` showcase), HUD instruments, and public `.hmc` / `.q42` manifold URLs to stream.
- [ ] (unverified — pending SOTA-13) **4.3 Mathematical Cold-Boot Substrate (Earth GIS → Cosmic Coordinates & 30 cm World Grid):**
  - Synthesize analytical WGS84/ICRF celestial spheres ([celestial_bodies.rs](../native/world-host/src/runtime/celestial_bodies.rs)) and procedural 30 cm world-grid base cells ([world_grid.rs](../native/world-host/src/runtime/world_grid.rs)) mathematically on cold boot when zero `.10d` assets are streamed yet, replacing all hardcoded `/production/space-camp/*` and `/production/base-tiles/*` constants with `.q42` graph discovery.
- [ ] (unverified — pending SOTA-13) **4.4 Data-Driven 10D Epistemic & Socket Resolution ([epistemic_grid.rs](../native/world-host/src/runtime/epistemic_grid.rs)):**
  - Remove `COTTER_RESERVE_ANCHOR`, `JAYCO_1980S_STARLINK_ROOF_SOCKET`, and hardcoded ID prefix checks (`"car-passat-b7"`, `"ocs-star-taxi"`) from Rust; read `OcsGridAnchor`, `AREF`/`INST` parent sockets, and `EpistemicClass` directly from streamed `.10d` (`CBLD` / EMF Schema 134) and `.q42` headers.
- [ ] (unverified — pending SOTA-13) **4.5 Clean Remaining `/production/...` Literals Across `world-host` & Compile Single Universal WASM:**
  - Remove all remaining `/production/` string literals across the 18 `world-host` modules, pass `cargo test`, and build the single asset-free `webizen_world` WASM runtime.

---

## Workstream 5 — Near-Future Webizen Native, Chora Browser, Personal Sanctuary Social Informatics & Permissive Commons Seam

> [!IMPORTANT]
> Design and wire the Construct Graph and manifold loader seams so the exact same `.q42` / `.hmc` / `.vibe` manifolds work seamlessly today in standalone WASM and tomorrow inside **Webizen native products (`:4242` local daemon / `Poet` / `webizen-os-shell`)** and **Chora / Webizen Browser**:

- [ ] (unverified — pending SOTA-13) **5.1 Personal Sanctuary Storage & Bitemporal Graph Overlay ([port_4242_bridge.rs](../native/world-host/src/port_4242_bridge.rs), [journal.rs](../native/world-host/src/runtime/journal.rs)):**
  - Support mounting a natural person's private sanctuary graph overlay (`sanctuary://...` via paired local `:4242` QualiaDB daemon or Solid-compatible `.q42` pod, falling back cleanly to local bitemporal `LocalFieldJournal` in standalone browser mode).
  - Enforce the Sanctuary Staging Quarantine invariant (`collect != activate` in `sanctuary://qap/staging/collected` / manifold inbox): visiting a website or receiving a peer link can *discover and stage* a manifold descriptor, but execution/mounting requires explicit policy & user consent, with superseded historical snapshots archivable to `.qar` cold storage.
- [ ] (unverified — pending SOTA-13) **5.2 Human-Centric Social & Relational Informatics ([dynamic_world.rs](../native/world-host/src/runtime/dynamic_world.rs), `shacl_credential_gate`, `SD-CBOR-LD`):**
  - Integrate QualiaDB's Social/Relational Directory readiness context and verifiable credential gates (`shacl_credential_gate` + post-quantum selective disclosure `SD-CBOR-LD` / `SD-NQuin` & `QECP` signatures) into Construct Graph navigation:
    - Personal history, lived experiences (`LifeChapterRoleState`), stewardship roles, and peer/community relationships dynamically unlock or tailor manifolds around the person without central tracking or unconsented network egress.
    - Support **paraconsistent multi-steward overlays**: multiple people, civic bodies, or people-led civics groups can publish co-located `Hypothesis` or `Counterfactual` manifolds over the same physical coordinates, filtered/compared through the user's social trust & relational lenses while `Empirical` reality stays immutable underneath.
- [ ] (unverified — pending SOTA-13) **5.3 Permissive Commons Attribution, Moral Rights & Obligation-Pool Plumbing (`semantic_instruments`, `.synth/license-contract.json`):**
  - Preserve unbroken contributor attribution, moral rights (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), and `DualRegimeLicenseContract` descriptors (`PermissiveCommonsPaydown`, `PerpetualCreativeRoyalty`, `CC-BY-NC-ND-4.0`) inside every streamed `.hmc` / `.10d` (`CBLD` + `PROV`) and `.q42` manifold node.
  - Surface live provenance & contribution lineage in the Construct's inspection HUD (`instruments/references.rs` & `production.rs`), and expose clean host hooks to QualiaDB's native `semantic_instruments` / QDNF project & commons obligation pools (distinguishing no-charge human-rights/personal/civics use from qualifying commercial obligation-pool paydown, without inventing private billing logic).

---

## Workstream 6 — Local Streaming Gateway, Evacuation of `webizen-website/production` & GitHub Publication

- [ ] (unverified — pending SOTA-13) **6.1 Update Local Review Host ([world_server.py](../tooling/world_server.py)):**
  - Dynamically serve `/intenteco/<slug>/<subpath>` from `../eco-intent/<slug>` and `/poiesis/<slug>/<subpath>` from `../poiesis/<slug>` with RFC 7233 `HTTP 206 Partial Content` byte-range streaming.
- [ ] (unverified — pending SOTA-13) **6.2 Author Zero-JSON Public Website Realm Scripts (`.vibe` + `.n3` → `.q42`) & Rewire `webizen-website` References:**
  - Author canonical no-login website realm scripts (`site/realms/*.vibe` + `data/ewm/realms/*.q42` compiled via `synth_compile_q42` from `.n3` — zero JSON) pointing the universal WASM runtime at each public realm/manifold (*Field Studio & Cotter Riparian Woodland*, *Community Grounds & Civics.au Counterfactuals*, *Heliosphere & Solar System*, *Bare Earth/Cosmos Explorer*).
  - Re-point all `2,767` former `production/...` references into unified Construct Graph `.q42` shards referencing `/intenteco/<slug>/dist/...` and `/poiesis/<slug>/dist/...` (or consented remote origins).
- [ ] (unverified — pending SOTA-13) **6.3 Relocate Python Authoring Utilities & Delete `./production`:**
  - Move reusable authoring helpers into `../synth/scripts/` or `webizen-website/tooling/` and delete `./production` so `webizen-website` ships zero 3D world assets.
- [ ] (unverified — pending SOTA-13) **6.4a Verify End-to-End Construct Navigation & HTTP `206` Streaming (`PASS`):**
  - `python tooling/add_world_content.py check-all` passed (`status: PASS`, `max_seam_delta_m: 0.0`, `production/` deleted), `python tooling/build_pages.py` passed (`917` files, `252.68 MiB`), `cargo test --lib` passed (`84/84` in `world-host`, `9/9` in `qualia-core-db::net::fetch_range_wasm`), universal WASM built (`14,118,431` bytes), and live HTTP `206 Partial Content` Byte-Range streaming verified across `/intenteco/*`, `/poiesis/*`, `/data/ewm/construct-graph.q42`, and `/realms/*.vibe`.
- [ ] (unverified — pending SOTA-13) **6.4b Publish Standalone GitHub Repos (`intenteco/*` & `qualia-poiesis/*` — `269/269 PUSHED_OK`):**
  - Published all `269` verified standalone repositories (`177` `intenteco/*` + `92` `qualia-poiesis/*`: `30` newly created repos + `239` updated/synced repos, `0` failures, `0` tokens leaked) via [publish_standalone_repos.py](../../synth/scripts/world-expansion/publish_standalone_repos.py).
