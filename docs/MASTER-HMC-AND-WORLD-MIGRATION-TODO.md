# Master To-Do List: Complete HMC v2 Embodiment, Unified Construct Graph & Zero-Asset Streaming Migration

> [!IMPORTANT]
> **Three Unifying Architectural Invariants:**
> 1. **Complete Per-Entity HMC v2 Embodiments (`eco-intent/*` & `poiesis/*`):** Every standalone repository (`C:/github/eco-intent/<slug>` → `intenteco` for natural reality / Ecopunk biosphere & cosmos; `C:/github/poiesis/<slug>` → `qualia-poiesis` for human-authored constructs, stories & counterfactuals) must be a complete `hmc-asset-schema/v2` package with **updated Holographic `.10d` v2 graphics (`HOLO` `0x0306`), `SKL1`/`SKL2` animations, VibeScript behaviours, rich `.q42`/`N3` semantics (`L0`–`L6QuantumPhysics`), spatial boundaries, and XPBD collision/navmesh logic**.
> 2. **One Unified Navigation-Driven Construct Graph (Replacing Fragmented Mini-Worlds):** All former sprint-era mini-worlds (`native.html`, `aaa-proof.html`, `aaa-full-proof.html`, `aaa-instanced-proof.html`, `terrain-proof.html`, `cotter/`, `p/*`, `lush-woodland`, `campsite`, `cotter-drive`, `space-camp`, `civics-au`, `world-expansion`, `statistics-sphere`) converge into **one underlying `.q42` Construct Graph** (`qualia://construct/webizen` ↔ `qualia://chora/universe`) carrying declarative spatial, scale-regime, temporal, activity-phase, and credential rules that tell the runtime *when* and *how* to stream each manifold as the person navigates.
> 3. **Zero-JSON Public Website `.vibe` + `.q42` Boot (No Login Required) → Progressive Sanctuary Upgrade:**
>    - **Tier 0 — Anonymous Public Website (Zero Login):** Any website can embed the compile-once `webizen_world` WASM and supply a **QualiaDB-native starting script (`.vibe` / `.vbc` + `.n3`-compiled `.q42` — never JSON manifests)** pointing the runtime at a specific realm, story, place, or manifold (`qualia://...` / `urn:omni:...`). Visitors explore immediately with no account, login, or daemon required.
>    - **Tier 1 — Webizen Native (`:4242`) & Chora Browser:** When a person connects through Webizen native apps or Chora, **Personal Sanctuary storage**, **human-centric social/relational informatics**, and **Permissive Commons** attribution & obligation-pool accounting layer seamlessly over the exact same `.vibe` + `.q42` Construct.

- **Machine-Readable Ledger:** [morning-hmc-upgrade-ledger.json](file:///C:/synth-output/projects/webizen-world-migration/morning-hmc-upgrade-ledger.json)
- **Synth Production Workspace:** `C:/synth-output/projects/webizen-world-migration` (`~/.synth/workspace.json`)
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

- [x] Fix cross-platform `Synth Release` GitHub Actions CI (`windows-latest`, `macos-15`, `Debian amd64`, `Debian arm64`).
- [x] Configure external Synth workspace root `C:/synth-output` (`~/.synth/workspace.json`), project/run hierarchy, and purge `14.50 GiB` garbage + relocate `96.29 GiB` out of `C:/github/synth/production`.
- [x] Push `v0.0.41.32` release tag ([run 48776951364](https://github.com/mediaprophet/synth/actions/runs/48776951364)).
- [x] Export and SHA-256 deduplicate all `2,602` unique `webizen-website/production` asset files across **269 standalone repo folders** (`24` new + `245` existing) under `C:/github/eco-intent/*` and `C:/github/poiesis/*`, excluding `4,443` `.dxf`/`__pycache__`/`.lock` scratch files.
- [x] Run `synth update upgrade` (or `/operator` **Upgrade**) once `v0.0.41.32` finishes publishing so the installed `synth.exe` / `synth-mcp.exe` sidecar matches `0.0.41.32`.

---

## Workstream 1 — Mandatory Per-Asset HMC v2 Definition of Done (`[G] [A] [B] [S] [C] [H]`)

Every repository in **Workstream 2 (Priorities A, B, C, and D)** must satisfy all six embodiment gates before being checked off:

1. **`[G]` Graphical & Multi-LOD Holographic `.10d` v2 Upgrade (`spatial_topology.render_profiles` & `sensory_spectral_acoustic`):**
   - [x] Seal primary `dist/<slug>-pbr.10d` (and `dist/<slug>.10d`) with `FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE = 0x0306` (`HOLO`: `M64HoloRecord` + `EulerianWavefieldRecord` + scale-space harmonic LODs $k=0..K$).
   - [x] Convert all remaining legacy non-`HOLO` `.10d` files (`47`) and raw `.glb`/`.obj` files (`212`) via `synth_convert_3d` with `source-asset-licensing.n3` attestation.
   - [x] Generate complete streaming render tiers: `dist/lods/lod0.10d`, `dist/lods/lod1.10d`, `dist/lods/lod2.10d`, octahedral impostor `dist/lods/<slug>.impo` (or `foliage-aggregate.10d` for flora), PBR/spectral textures (`albedo`, `normal`, `orm`), `.emf` spectral field, `.m64` continuum/material grid, and `.qac` acoustic cue.
   - [x] Render and visually inspect multi-angle preview PNGs (`synth preview` + `synth_verify_outputs`) — file existence alone is never visual acceptance.
2. **`[A]` Animations, Rigging & Kinematics (`kinematics_animation`):**
   - [x] Populate `SKL1` / `SKL2` skeletal hierarchy (`joint_count`, `root_joint_index`, swing-twist joint cones) where articulated (fauna, flora wind-chains, vehicles, hinged structures/apertures, flight suits).
   - [x] Bind IK targets (`ik_ground_contact` / `terrain_plant` for feet, paws, roots, wheels, and outriggers) and secondary motion (foliage wind-hierarchy vertex weights, suspension travel, antenna/canopy flex).
   - [x] Author NLA state-graph clips & transitions (`rest_alert`, `active`, `locomotion` / `growth_phenology` / `deploy_stow`, `interact`) with valid `duration_s`, `looping`, and `stride_m` (or explicit documented static `not_applicable_reason` for rigid geomorphic substrates).
3. **`[B]` Behaviours, Affordances & VibeScript State Machines (`interactions_affordances` & `source/actuation.vibe` + `dist/actuation.vbc`):**
   - [x] Author domain-authentic `source/actuation.vibe` implementing `on_spawn`, `on_tick`, `on_trigger`, `on_macro`, and `summarize_observation` (ecological/ethological diurnal, foraging, flocking, wildlife-yield, and phenology logic for `eco-intent`; vehicle dynamics, microgrid/water/solar telemetry, door/awning actuation, and civic/civics workflow hooks for `poiesis`).
   - [x] Declare `smart_object_slots` (`ecopunk:InspectableSpecimen`, `poiesis:EnterablePortal`, `poiesis:OperableInstrument`, socket mounts), `EONT:SectionType=17` affordances, and WCAG keyboard/switch focus equivalence (`qualia.accessibility.compile_scene_focus_graph`).
4. **`[S]` Rich Semantic Information, Epistemics, Provenance & Permissive Commons (`dist/index.q42`, `dist/taxon.q42` | `dist/artefact.q42`, `manifest.q42.yaml`, `source/custodianship.n3`):**
   - [x] Map across the 7-Layer Multi-Scale Computational Hierarchy (`L0` Continuum, `L1` Rigid/Articulated PGA/XPBD/SKL2, `L2` Soft-Body/Fluid, `L3` Molecular/Chemical, `L4` Cellular/Biological, `L5` Ecological/Geomorphic, `L6` `L6QuantumPhysics`).
   - [x] Seal sourced `.q42` knowledge volumes (`dist/taxon.q42` with taxonomy, bioregion, conservation & trait citations for biosphere non-fiction; `dist/artefact.q42` with QUDT physical bounds, `ClaimBasis`, and reference bindings for made-world), plus `CBLD` & `PROV` inside `.10d`.
   - [x] Stamp explicit `EpistemicClass` (`Empirical`, `ModelEstimate`, `Hypothesis`, `Counterfactual`, `Fictional`), OCS/USRI/socket anchors (`DOM-AX-1`: manufactured models expose planting/stocking/equipment sockets via `AREF`/`INST` rather than baking organisms), 4-profile `custodianship.n3` (`REQ-CIVICS-001` civic vs. civics distinction), and Dual-Regime Permissive Commons licensing metadata.
5. **`[C]` Spatial Boundaries, XPBD Collision Hulls & Navmesh Logic (`spatial_topology` & `physics_matter`):**
   - [x] Enforce canonical coordinate frame (`+Y` up, `+Z` forward, metres, `base_centered_ground_contact` pivot with `0.0 m` ground datum alignment — no floating or sunken origins).
   - [x] Compute exact `aabb_min_m`, `aabb_max_m`, `bounding_sphere_m`, and proximity wake/interaction trigger volumes (`trig_proximity_wake`).
   - [x] Define dual-tier collision logic: fast analytical XPBD primitives (`capsule` / `box` / `convex_hull` in `collision_hulls.simple`) + `dist/lods/lod1.10d` complex contact mesh (`foot_trace`, `wheel_contact`, `decal_projection`), visibility/shadow/SDF-GI proxies, mass/friction/restitution/surface-traction tags, and `navigation_markup` (`navmesh_carve`: `dynamic_obstacle` / `static_obstacle` / `walkable_surface` + traversal cost).
6. **`[H]` Sealed Byte-Range `.hmc` v2 Bundle & Validation Pass:**
   - [x] Seal `dist/<slug>.hmc` (`QBDL` 64-byte header + CBOR footer index for HTTP `206` selective streaming) and `dist/index.q42`.
   - [x] Pass `synth_validate_model` + `synth_verify_outputs` on `dist/`, remove temporary `webizen-world-import/` staging directory once merged, and verify `0` `.py`/`.ps1` files in `eco-intent` repos.

---

## Workstream 2 — Master 269-Repository HMC v2 Upgrade & Completion Checklist

> [!TIP]
> Gate tracking key per row: **`G`** = Graphics/`HOLO` v2 & LODs · **`A`** = Animation/`SKL` · **`B`** = Behaviour/`.vibe` · **`S`** = Semantics/`.q42` & Commons · **`C`** = Boundaries/Collision/Nav · **`H`** = Sealed `dist/<slug>.hmc` & Verified

### 2A. Priority A — Convert Non-HOLO `.10d` / Raw `.glb`/`.obj` + Full HMC v2 Embodiment (18 repos)

Contains legacy non-`HOLO` `.10d` and/or raw `.glb`/`.obj` files in `webizen-world-import/` requiring `synth_convert_3d` upgrade plus full `[G][A][B][S][C][H]` authoring and sealing.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] | `eco-intent` (`intenteco`) | [cotter-bend-river](file:///C:/github/eco-intent/cotter-bend-river) | No | 6 | 0 / 1 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cotter-bend-terrain](file:///C:/github/eco-intent/cotter-bend-terrain) | No | 131 | 0 / 11 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cotter-river-riparian-substrate](file:///C:/github/eco-intent/cotter-river-riparian-substrate) | Yes | 86 | 0 / 7 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cotter-woodland-foliage-assemblage](file:///C:/github/eco-intent/cotter-woodland-foliage-assemblage) | Yes | 821 | 0 / 64 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [geomorphic-terrain-base-tiles](file:///C:/github/eco-intent/geomorphic-terrain-base-tiles) | Yes | 235 | 0 / 44 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [biology-helix-sculpture](file:///C:/github/poiesis/biology-helix-sculpture) | Yes | 32 | 1 / 4 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [canopy-timber-pavilion](file:///C:/github/poiesis/canopy-timber-pavilion) | Yes | 46 | 0 / 4 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [civil-corridor-base-tiles](file:///C:/github/poiesis/civil-corridor-base-tiles) | Yes | 20 | 0 / 10 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [cotter-road-corridor](file:///C:/github/poiesis/cotter-road-corridor) | No | 4 | 0 / 1 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [field-observatory-dome](file:///C:/github/poiesis/field-observatory-dome) | Yes | 32 | 0 / 4 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [field-studio-explorer-kit](file:///C:/github/poiesis/field-studio-explorer-kit) | Yes | 67 | 2 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [jayco-vintage-windup-camper](file:///C:/github/poiesis/jayco-vintage-windup-camper) | Yes | 396 | 29 / 17 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [memory-frond-sculpture](file:///C:/github/poiesis/memory-frond-sculpture) | Yes | 49 | 0 / 4 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [portable-folding-solar-array](file:///C:/github/poiesis/portable-folding-solar-array) | Yes | 100 | 4 / 11 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [starlink-mini-field-terminal](file:///C:/github/poiesis/starlink-mini-field-terminal) | Yes | 63 | 6 / 7 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [station-wagon-field-car](file:///C:/github/poiesis/station-wagon-field-car) | No | 185 | 0 / 15 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [tidal-vessel-sculpture](file:///C:/github/poiesis/tidal-vessel-sculpture) | Yes | 47 | 0 / 4 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [timber-truss-footbridge](file:///C:/github/poiesis/timber-truss-footbridge) | No | 33 | 1 / 4 | `[x]G [x]A [x]B [x]S [x]C [x]H` |

### 2B. Priority B — New / Unsealed Standalone Folders → Full HMC v2 Embodiment & Seal (13 repos)

Newly scaffolded or unsealed standalone folders whose imported geometry/fields already carry `HOLO` v2 headers, requiring full animations, behaviours, `.q42` semantics, collision/boundary hulls, and `dist/<slug>.hmc` sealing.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] | `eco-intent` (`intenteco`) | [australian-bush-soundscapes](file:///C:/github/eco-intent/australian-bush-soundscapes) | Yes | 10 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-jupiter](file:///C:/github/eco-intent/celestial-jupiter) | Yes | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-mars](file:///C:/github/eco-intent/celestial-mars) | Yes | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-saturn](file:///C:/github/eco-intent/celestial-saturn) | Yes | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-venus](file:///C:/github/eco-intent/celestial-venus) | Yes | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [heliospheric-catchment-light-field](file:///C:/github/eco-intent/heliospheric-catchment-light-field) | Yes | 10 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ptilonorhynchus-violaceus](file:///C:/github/eco-intent/ptilonorhynchus-violaceus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [civics-au-counterfactual-scenarios](file:///C:/github/poiesis/civics-au-counterfactual-scenarios) | Yes | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-grounds-kit](file:///C:/github/poiesis/community-grounds-kit) | No | 9 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [cotter-camp-bbq-shelter](file:///C:/github/poiesis/cotter-camp-bbq-shelter) | Yes | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [cotter-dome-field-tent](file:///C:/github/poiesis/cotter-dome-field-tent) | Yes | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [eva-orbital-flight-suit](file:///C:/github/poiesis/eva-orbital-flight-suit) | Yes | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [webizen-loader-emblem](file:///C:/github/poiesis/webizen-loader-emblem) | Yes | 65 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |

### 2C. Priority C — Existing `dist/<slug>.hmc` Repos With Staged `webizen-world` Variants → Merge & Full Embodiment Audit (97 repos)

Existing standalone repos that received additional `cotter-drive` `SKL1` pose LODs, `space-camp` `-pbr.10d`, `civics-kit` `.hmc` variants, or `.vibe` scripts in `webizen-world-import/`. Merge variants and verify complete `[G][A][B][S][C][H]` quality.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] | `eco-intent` (`intenteco`) | [acacia-pycnantha](file:///C:/github/eco-intent/acacia-pycnantha) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [anas-superciliosa](file:///C:/github/eco-intent/anas-superciliosa) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [banksia-integrifolia](file:///C:/github/eco-intent/banksia-integrifolia) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [bursaria-spinosa](file:///C:/github/eco-intent/bursaria-spinosa) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cacatua-galerita](file:///C:/github/eco-intent/cacatua-galerita) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [canberra-basin-terrain](file:///C:/github/eco-intent/canberra-basin-terrain) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [casuarina-cunninghamiana](file:///C:/github/eco-intent/casuarina-cunninghamiana) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-earth](file:///C:/github/eco-intent/celestial-earth) | No | 4 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-moon](file:///C:/github/eco-intent/celestial-moon) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-sun](file:///C:/github/eco-intent/celestial-sun) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [celestial-sun-activity](file:///C:/github/eco-intent/celestial-sun-activity) | No | 4 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [chrysocephalum-apiculatum](file:///C:/github/eco-intent/chrysocephalum-apiculatum) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [citrus-sinensis](file:///C:/github/eco-intent/citrus-sinensis) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [corvus-coronoides](file:///C:/github/eco-intent/corvus-coronoides) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [dacelo-novaeguineae](file:///C:/github/eco-intent/dacelo-novaeguineae) | No | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [dicksonia-antarctica](file:///C:/github/eco-intent/dicksonia-antarctica) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [earth-magnetosphere](file:///C:/github/eco-intent/earth-magnetosphere) | No | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-melliodora](file:///C:/github/eco-intent/eucalyptus-melliodora) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [gymnorhina-tibicen](file:///C:/github/eco-intent/gymnorhina-tibicen) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [jatropha-curcas](file:///C:/github/eco-intent/jatropha-curcas) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [lomandra-longifolia](file:///C:/github/eco-intent/lomandra-longifolia) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [macropus-giganteus](file:///C:/github/eco-intent/macropus-giganteus) | No | 7 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [malurus-cyaneus](file:///C:/github/eco-intent/malurus-cyaneus) | No | 4 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [malus-domestica](file:///C:/github/eco-intent/malus-domestica) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [millettia-pinnata](file:///C:/github/eco-intent/millettia-pinnata) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ornithorhynchus-anatinus](file:///C:/github/eco-intent/ornithorhynchus-anatinus) | No | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [poa-labillardierei](file:///C:/github/eco-intent/poa-labillardierei) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [themeda-triandra](file:///C:/github/eco-intent/themeda-triandra) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [vombatus-ursinus](file:///C:/github/eco-intent/vombatus-ursinus) | No | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [wahlenbergia-capillaris](file:///C:/github/eco-intent/wahlenbergia-capillaris) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [wallabia-bicolor](file:///C:/github/eco-intent/wallabia-bicolor) | No | 4 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [camelina-plot](file:///C:/github/poiesis/camelina-plot) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [camp-route-marker](file:///C:/github/poiesis/camp-route-marker) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [commons-rig-workshop](file:///C:/github/poiesis/commons-rig-workshop) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-ablution-block](file:///C:/github/poiesis/community-ablution-block) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-battery-bank](file:///C:/github/poiesis/community-battery-bank) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-civic-hall](file:///C:/github/poiesis/community-civic-hall) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-edge-databox](file:///C:/github/poiesis/community-edge-databox) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-kitchen-block](file:///C:/github/poiesis/community-kitchen-block) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-laundry-block](file:///C:/github/poiesis/community-laundry-block) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-mesh-comms-mast](file:///C:/github/poiesis/community-mesh-comms-mast) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-microgrid-switchgear](file:///C:/github/poiesis/community-microgrid-switchgear) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-noticeboard](file:///C:/github/poiesis/community-noticeboard) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-potable-standpipe](file:///C:/github/poiesis/community-potable-standpipe) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-powered-site-bay](file:///C:/github/poiesis/community-powered-site-bay) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-pv-farm-row](file:///C:/github/poiesis/community-pv-farm-row) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-solar-shade-canopy](file:///C:/github/poiesis/community-solar-shade-canopy) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [community-sports-lighting-pole](file:///C:/github/poiesis/community-sports-lighting-pole) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [compost-bay](file:///C:/github/poiesis/compost-bay) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [cotter-picnic-shelter](file:///C:/github/poiesis/cotter-picnic-shelter) | No | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [farmers-market-harvest-stall](file:///C:/github/poiesis/farmers-market-harvest-stall) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [foldout-camp-shelter-trailer](file:///C:/github/poiesis/foldout-camp-shelter-trailer) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [market-garden-bed](file:///C:/github/poiesis/market-garden-bed) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [natural-pool](file:///C:/github/poiesis/natural-pool) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [ocs-star-taxi](file:///C:/github/poiesis/ocs-star-taxi) | No | 3 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [offgrid-solar-battery-station](file:///C:/github/poiesis/offgrid-solar-battery-station) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-comms-sat](file:///C:/github/poiesis/orbital-comms-sat) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-cubesat](file:///C:/github/poiesis/orbital-cubesat) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-eo-sat](file:///C:/github/poiesis/orbital-eo-sat) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-habitat](file:///C:/github/poiesis/orbital-habitat) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-panel-debris](file:///C:/github/poiesis/orbital-panel-debris) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-rocket-body](file:///C:/github/poiesis/orbital-rocket-body) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [orbital-shard-debris](file:///C:/github/poiesis/orbital-shard-debris) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [pastoral-stockyard-rail](file:///C:/github/poiesis/pastoral-stockyard-rail) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [project-connect-node](file:///C:/github/poiesis/project-connect-node) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [rainwater-tank-stand](file:///C:/github/poiesis/rainwater-tank-stand) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [reed-bed-wetland](file:///C:/github/poiesis/reed-bed-wetland) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [river-pontoon](file:///C:/github/poiesis/river-pontoon) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [rover-field-utility-4wd](file:///C:/github/poiesis/rover-field-utility-4wd) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [showground-diesel-genset](file:///C:/github/poiesis/showground-diesel-genset) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-iso-20](file:///C:/github/poiesis/skid-iso-20) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-iso-20-materials](file:///C:/github/poiesis/skid-iso-20-materials) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-iso-20-plant](file:///C:/github/poiesis/skid-iso-20-plant) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-iso-20-synfuel](file:///C:/github/poiesis/skid-iso-20-synfuel) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-battery](file:///C:/github/poiesis/skid-mod-battery) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-biochar](file:///C:/github/poiesis/skid-mod-biochar) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-brick-press](file:///C:/github/poiesis/skid-mod-brick-press) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-ceramic-h2](file:///C:/github/poiesis/skid-mod-ceramic-h2) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-compute](file:///C:/github/poiesis/skid-mod-compute) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-filament](file:///C:/github/poiesis/skid-mod-filament) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-hydrotreat](file:///C:/github/poiesis/skid-mod-hydrotreat) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-oil-blend](file:///C:/github/poiesis/skid-mod-oil-blend) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-oil-press](file:///C:/github/poiesis/skid-mod-oil-press) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-power-heat](file:///C:/github/poiesis/skid-mod-power-heat) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-pyrolysis](file:///C:/github/poiesis/skid-mod-pyrolysis) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-sand-battery](file:///C:/github/poiesis/skid-mod-sand-battery) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-urea-recovery](file:///C:/github/poiesis/skid-mod-urea-recovery) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-wash](file:///C:/github/poiesis/skid-mod-wash) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [skid-mod-water](file:///C:/github/poiesis/skid-mod-water) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [small-livestock-shelter](file:///C:/github/poiesis/small-livestock-shelter) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [starman-roadster-exhibit](file:///C:/github/poiesis/starman-roadster-exhibit) | No | 2 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [sunflower-phytoremediation](file:///C:/github/poiesis/sunflower-phytoremediation) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [timber-storage-barn](file:///C:/github/poiesis/timber-storage-barn) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [tomato-trellis-bed](file:///C:/github/poiesis/tomato-trellis-bed) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [touring-campervan](file:///C:/github/poiesis/touring-campervan) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [windpump-water-tank-tower](file:///C:/github/poiesis/windpump-water-tank-tower) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [worm-farm](file:///C:/github/poiesis/worm-farm) | No | 1 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |

### 2D. Priority D — Geometry SHA-256 Matched Repos → Audit & Enrich Animations, Behaviours, Semantics & Collision (141 repos)

Existing standalone repos whose exported `webizen-world` files already match `dist/` by SHA-256. Audit every repo so stub clips, placeholder `.vibe` behaviours, generic AABB bounds, or missing collision/semantic triples are upgraded to production completeness.

| Done | Domain (`Org`) | Standalone Repo | New? | Staged | Non-HOLO / Raw 3D | Gates (`G A B S C H`) |
|---|---|---|---:|---:|---:|---|
| [x] | `eco-intent` (`intenteco`) | [acacia-dealbata](file:///C:/github/eco-intent/acacia-dealbata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [agrotis-infusa](file:///C:/github/eco-intent/agrotis-infusa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [alectura-lathami](file:///C:/github/eco-intent/alectura-lathami) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [alisterus-scapularis](file:///C:/github/eco-intent/alisterus-scapularis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [amegilla-bombiformis](file:///C:/github/eco-intent/amegilla-bombiformis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [amegilla-cingulata](file:///C:/github/eco-intent/amegilla-cingulata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [anax-papuensis](file:///C:/github/eco-intent/anax-papuensis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [angophora-costata](file:///C:/github/eco-intent/angophora-costata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [anoplognathus-pallidicollis](file:///C:/github/eco-intent/anoplognathus-pallidicollis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [antechinus-agilis](file:///C:/github/eco-intent/antechinus-agilis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [antigone-rubicunda](file:///C:/github/eco-intent/antigone-rubicunda) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [aquila-audax](file:///C:/github/eco-intent/aquila-audax) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [araucaria-cunninghamii](file:///C:/github/eco-intent/araucaria-cunninghamii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [archimantis-latistyla](file:///C:/github/eco-intent/archimantis-latistyla) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [archontophoenix-cunninghamiana](file:///C:/github/eco-intent/archontophoenix-cunninghamiana) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [austracantha-minax](file:///C:/github/eco-intent/austracantha-minax) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [austrolestes-annulosus](file:///C:/github/eco-intent/austrolestes-annulosus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [brachychiton-populneus](file:///C:/github/eco-intent/brachychiton-populneus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cacatua-leadbeateri](file:///C:/github/eco-intent/cacatua-leadbeateri) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [caedicia-simplex](file:///C:/github/eco-intent/caedicia-simplex) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [callocephalon-fimbriatum](file:///C:/github/eco-intent/callocephalon-fimbriatum) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [calyptorhynchus-banksii](file:///C:/github/eco-intent/calyptorhynchus-banksii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [canis-dingo](file:///C:/github/eco-intent/canis-dingo) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [canis-lupus-familiaris-border-collie](file:///C:/github/eco-intent/canis-lupus-familiaris-border-collie) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [casuarius-casuarius](file:///C:/github/eco-intent/casuarius-casuarius) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ceyx-azureus](file:///C:/github/eco-intent/ceyx-azureus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [chalinolobus-gouldii](file:///C:/github/eco-intent/chalinolobus-gouldii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [chelodina-longicollis](file:///C:/github/eco-intent/chelodina-longicollis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [chelonia-mydas](file:///C:/github/eco-intent/chelonia-mydas) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [chenonetta-jubata](file:///C:/github/eco-intent/chenonetta-jubata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cherax-destructor](file:///C:/github/eco-intent/cherax-destructor) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [chlamydosaurus-kingii](file:///C:/github/eco-intent/chlamydosaurus-kingii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [corymbia-aparrerinja](file:///C:/github/eco-intent/corymbia-aparrerinja) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [corymbia-maculata](file:///C:/github/eco-intent/corymbia-maculata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [crocodylus-porosus](file:///C:/github/eco-intent/crocodylus-porosus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cyclochila-australasiae](file:///C:/github/eco-intent/cyclochila-australasiae) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [cygnus-atratus](file:///C:/github/eco-intent/cygnus-atratus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [danaus-plexippus](file:///C:/github/eco-intent/danaus-plexippus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [dasyurus-maculatus](file:///C:/github/eco-intent/dasyurus-maculatus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [dendrolagus-lumholtzi](file:///C:/github/eco-intent/dendrolagus-lumholtzi) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [diplacodes-bipunctata](file:///C:/github/eco-intent/diplacodes-bipunctata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [doryanthes-excelsa](file:///C:/github/eco-intent/doryanthes-excelsa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [egernia-cunninghami](file:///C:/github/eco-intent/egernia-cunninghami) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [endoxyla-cinereus](file:///C:/github/eco-intent/endoxyla-cinereus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eolophus-roseicapilla](file:///C:/github/eco-intent/eolophus-roseicapilla) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eopsaltria-australis](file:///C:/github/eco-intent/eopsaltria-australis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eubalaena-australis](file:///C:/github/eco-intent/eubalaena-australis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-blakelyi](file:///C:/github/eco-intent/eucalyptus-blakelyi) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-diversicolor](file:///C:/github/eco-intent/eucalyptus-diversicolor) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-mannifera](file:///C:/github/eco-intent/eucalyptus-mannifera) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-pauciflora](file:///C:/github/eco-intent/eucalyptus-pauciflora) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-rossii](file:///C:/github/eco-intent/eucalyptus-rossii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eucalyptus-viminalis](file:///C:/github/eco-intent/eucalyptus-viminalis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eudyptula-minor](file:///C:/github/eco-intent/eudyptula-minor) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [eupoecila-australasiae](file:///C:/github/eco-intent/eupoecila-australasiae) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ficus-macrophylla](file:///C:/github/eco-intent/ficus-macrophylla) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ficus-virens](file:///C:/github/eco-intent/ficus-virens) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [grallina-cyanoleuca](file:///C:/github/eco-intent/grallina-cyanoleuca) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [hydromys-chrysogaster](file:///C:/github/eco-intent/hydromys-chrysogaster) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [intellagama-lesueurii](file:///C:/github/eco-intent/intellagama-lesueurii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [lamprima-aurata](file:///C:/github/eco-intent/lamprima-aurata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [lates-calcarifer](file:///C:/github/eco-intent/lates-calcarifer) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [licuala-ramsayi](file:///C:/github/eco-intent/licuala-ramsayi) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [limnodynastes-dumerilii](file:///C:/github/eco-intent/limnodynastes-dumerilii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [limnodynastes-peronii](file:///C:/github/eco-intent/limnodynastes-peronii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [litoria-peronii](file:///C:/github/eco-intent/litoria-peronii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [lophosaurus-boydii](file:///C:/github/eco-intent/lophosaurus-boydii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [maccullochella-peelii](file:///C:/github/eco-intent/maccullochella-peelii) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [macquaria-australasica](file:///C:/github/eco-intent/macquaria-australasica) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [maratus-volans](file:///C:/github/eco-intent/maratus-volans) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [megaptera-novaeangliae](file:///C:/github/eco-intent/megaptera-novaeangliae) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [melaleuca-quinquenervia](file:///C:/github/eco-intent/melaleuca-quinquenervia) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [melopsittacus-undulatus](file:///C:/github/eco-intent/melopsittacus-undulatus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [menura-novaehollandiae](file:///C:/github/eco-intent/menura-novaehollandiae) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [morelia-spilota](file:///C:/github/eco-intent/morelia-spilota) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [mycena-interrupta](file:///C:/github/eco-intent/mycena-interrupta) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [myrmecia-gulosa](file:///C:/github/eco-intent/myrmecia-gulosa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [myrmecia-pilosula](file:///C:/github/eco-intent/myrmecia-pilosula) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [nasutitermes-triodiae](file:///C:/github/eco-intent/nasutitermes-triodiae) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [neoceratodus-forsteri](file:///C:/github/eco-intent/neoceratodus-forsteri) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [notamacropus-irma](file:///C:/github/eco-intent/notamacropus-irma) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [notamacropus-rufogriseus](file:///C:/github/eco-intent/notamacropus-rufogriseus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [nothofagus-moorei](file:///C:/github/eco-intent/nothofagus-moorei) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [nuytsia-floribunda](file:///C:/github/eco-intent/nuytsia-floribunda) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [oecophylla-smaragdina](file:///C:/github/eco-intent/oecophylla-smaragdina) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [omphalotus-nidiformis](file:///C:/github/eco-intent/omphalotus-nidiformis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [opodiphthera-eucalypti](file:///C:/github/eco-intent/opodiphthera-eucalypti) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ornithoptera-euphorion](file:///C:/github/eco-intent/ornithoptera-euphorion) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [osphranter-rufus](file:///C:/github/eco-intent/osphranter-rufus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pandanus-tectorius](file:///C:/github/eco-intent/pandanus-tectorius) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pandion-cristatus](file:///C:/github/eco-intent/pandion-cristatus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [papilio-aegeus](file:///C:/github/eco-intent/papilio-aegeus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [papilio-ulysses](file:///C:/github/eco-intent/papilio-ulysses) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pelecanus-conspicillatus](file:///C:/github/eco-intent/pelecanus-conspicillatus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [perameles-nasuta](file:///C:/github/eco-intent/perameles-nasuta) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [petauroides-volans](file:///C:/github/eco-intent/petauroides-volans) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [petaurus-breviceps](file:///C:/github/eco-intent/petaurus-breviceps) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [phascolarctos-cinereus](file:///C:/github/eco-intent/phascolarctos-cinereus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [platalea-regia](file:///C:/github/eco-intent/platalea-regia) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [platycercus-elegans](file:///C:/github/eco-intent/platycercus-elegans) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [platycercus-eximius](file:///C:/github/eco-intent/platycercus-eximius) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [podargus-strigoides](file:///C:/github/eco-intent/podargus-strigoides) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [psaltoda-plaga](file:///C:/github/eco-intent/psaltoda-plaga) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pseudechis-porphyriacus](file:///C:/github/eco-intent/pseudechis-porphyriacus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pseudocheirus-peregrinus](file:///C:/github/eco-intent/pseudocheirus-peregrinus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pseudophryne-corroboree](file:///C:/github/eco-intent/pseudophryne-corroboree) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pteropus-conspicillatus](file:///C:/github/eco-intent/pteropus-conspicillatus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pteropus-poliocephalus](file:///C:/github/eco-intent/pteropus-poliocephalus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [pterostylis-nutans](file:///C:/github/eco-intent/pterostylis-nutans) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ptilinopus-magnificus](file:///C:/github/eco-intent/ptilinopus-magnificus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [ranoidea-caerulea](file:///C:/github/eco-intent/ranoidea-caerulea) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [rhipidura-leucophrys](file:///C:/github/eco-intent/rhipidura-leucophrys) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [rhizophora-stylosa](file:///C:/github/eco-intent/rhizophora-stylosa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [scylla-serrata](file:///C:/github/eco-intent/scylla-serrata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [setonix-brachyurus](file:///C:/github/eco-intent/setonix-brachyurus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [strepera-graculina](file:///C:/github/eco-intent/strepera-graculina) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [swainsona-formosa](file:///C:/github/eco-intent/swainsona-formosa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [tachyglossus-aculeatus](file:///C:/github/eco-intent/tachyglossus-aculeatus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [telopea-speciosissima](file:///C:/github/eco-intent/telopea-speciosissima) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [tetragonula-carbonaria](file:///C:/github/eco-intent/tetragonula-carbonaria) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [thopha-saccata](file:///C:/github/eco-intent/thopha-saccata) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [threskiornis-molucca](file:///C:/github/eco-intent/threskiornis-molucca) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [thylogale-thetis](file:///C:/github/eco-intent/thylogale-thetis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [tiliqua-rugosa](file:///C:/github/eco-intent/tiliqua-rugosa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [tiliqua-scincoides](file:///C:/github/eco-intent/tiliqua-scincoides) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [trichoglossus-moluccanus](file:///C:/github/eco-intent/trichoglossus-moluccanus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [trichonephila-edulis](file:///C:/github/eco-intent/trichonephila-edulis) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [trichosurus-vulpecula](file:///C:/github/eco-intent/trichosurus-vulpecula) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [tursiops-aduncus](file:///C:/github/eco-intent/tursiops-aduncus) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [vanellus-miles](file:///C:/github/eco-intent/vanellus-miles) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [vanessa-kershawi](file:///C:/github/eco-intent/vanessa-kershawi) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [wahlenbergia-gloriosa](file:///C:/github/eco-intent/wahlenbergia-gloriosa) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [xylocopa-aruana](file:///C:/github/eco-intent/xylocopa-aruana) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `eco-intent` (`intenteco`) | [zanda-funerea](file:///C:/github/eco-intent/zanda-funerea) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [audi-a4-avant-2009-silver](file:///C:/github/poiesis/audi-a4-avant-2009-silver) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [canberra-metro-lrv-tram](file:///C:/github/poiesis/canberra-metro-lrv-tram) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [passat-mib-aero-kit](file:///C:/github/poiesis/passat-mib-aero-kit) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [peugeot-306-cabriolet-red](file:///C:/github/poiesis/peugeot-306-cabriolet-red) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [poultry-house-and-run](file:///C:/github/poiesis/poultry-house-and-run) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [subaru-liberty-wagon-1996-white](file:///C:/github/poiesis/subaru-liberty-wagon-1996-white) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |
| [x] | `poiesis` (`qualia-poiesis`) | [volvo-xc70-2006-grey](file:///C:/github/poiesis/volvo-xc70-2006-grey) | No | 0 | 0 / 0 | `[x]G [x]A [x]B [x]S [x]C [x]H` |

---

## Workstream 3 — Consolidating Fragmented "Worlds" Into One Navigation-Driven Construct Graph

> [!NOTE]
> Historically, sprint iterations created separate HTML pages (`native.html`, `aaa-proof.html`, `aaa-full-proof.html`, `aaa-instanced-proof.html`, `terrain-proof.html`, `cotter/index.html`, `p/*/index.html`, `statistics-sphere.html`) and separate catalogs (`construct-directory.q42`, `plenum-world-index.json`, `camp.q42`, `scene.q42`, `orbital-catalog.n3`, `civics-au-zone-manifest.json`). Instead of disconnected worlds, they unify into **one hierarchical `.q42` Construct Graph** (`qualia://construct/webizen`, compatible with `qualia://chora/universe`).

- [x] **3.1 Unified Multi-Scale Construct Ontology & Zero-JSON Graph Index (`data/ewm/construct-graph.n3` → `construct-graph.q42`):**
  - Merge `construct-directory.n3` (`M0` Heliosphere, `M1` Cotter Corridor, `M2` Field Studio), `plenum-world-index.n3` (all Wave 1 regional corridors, campuses, showgrounds, coastal/alpine biomes), `orbital-catalog.n3`, `civics-grounds/place.n3`, `civics-au-counterfactual.n3`, and `statistics-sphere` into **one federated `.q42` graph hierarchy** compiled via `synth_compile_q42` (root index `.q42` pointing to lazy-streamed regional/manifold `.q42` shards inside the 42 MiB Prolog Sentinel).
  - **Retire legacy JSON world/scene manifests:** Replace `plenum-world-index.json`, `first-paint.json`, `scene.json`, `world-tiles.json`, `terrain-manifest.json`, `era-fleet-descriptors.json`, `buddy-companion-profile.json`, and `civics-au-zone-manifest.json` with canonical `.n3` → `.q42` volumes (`WasmSliceQ42Reader`) and `.vibe` scripts (`PoetSnapshot`).
- [x] **3.2 Graph-Authored Navigation & Fetch Instructions (Declarative Streaming Rules):**
  - Encode *when* and *how* each manifold/asset streams directly as RDF/N3 properties and N3Logic rules in the graph rather than imperative Rust branches:
    - **Spatial & Scale Triggers:** `ocs:ocsRegime` (`LocalEnu` ↔ `PlanetaryWgs84` ↔ `HeliocentricIcrf` ↔ `GalacticCosmos`), `ocs:hilbertCell` / `ocs:healpixCell`, `ocs:wgs84Anchor`, `ocs:streamRadiusM`, and `ocs:hysteresisSkirtM`.
    - **Motion / Stillness Triggers ([proximity_scheduler.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/proximity_scheduler.rs)):** Bind `Moving` / `Calm` / `Idle` horizon expansion and emergent ambient wildlife/biome encounters (`on_idle_encounter`) to graph-declared species & probabilities per bioregion instead of hardcoded kangaroo/magpie fields in Rust.
    - **Bitemporal & Epistemic Triggers:** `ocs:epochValidFrom` / `ocs:epochValidTo` (`HistoricalEpochClock`), `ocs:epistemicClass` (`Empirical` base-coat vs. `ModelEstimate`, `Hypothesis`, `Counterfactual`, `Fictional`), and portal/route transitions (`/p/<manifold>/<zone>/` or `qualia://...` deep links become viewpoints/bookmarks into the *same* continuous Construct rather than isolated mini-apps).
    - **ShEx Progressive Hydration (`WireframeStub` → `LoadedHmcPayload`):** Far or unentered manifolds remain zero-mesh `.q42` bounding stubs until navigation/gaze/credential predicates fire, streaming `KLOD3 → KLOD0` / `HOLO` `.10d` slices via HTTP `206` Byte-Range and evicting cleanly outside the hysteresis skirt.
- [x] **3.3 Retire Redundant Standalone Proof HTML Pages Into Graph Viewpoints:**
  - Consolidate `aaa-proof.html`, `aaa-full-proof.html`, `aaa-instanced-proof.html`, `terrain-proof.html`, and `native-prototype.html` into bookmarks / diagnostic presets targeting the single universal WASM Construct player (`native.html` / `index.html`), preserving historical evidence receipts in `evidence/` without maintaining duplicate world runtimes.

---

## Workstream 4 — Compile-Once Zero-Asset WASM / Chora Runtime Refactor (`world-host` & `qualiaDB`)

- [x] **4.1 Expand WASM HTTP Byte-Range Egress & Manifold Prefixes ([fetch_range_wasm.rs](file:///c:/github/qualiaDB/crates/qualia-core-db/src/net/fetch_range_wasm.rs)):**
  - Replace legacy `/production/` coupling with external manifold mounts (`/intenteco/`, `/poiesis/`, `/packages/`, `/manifolds/`) while keeping external `https://` / `qualia://` website and sanctuary pod origins governed by `NetworkDisclosureRegistry` + `ExternalLayerConsentLedger` (`HTTP 206` exact window verification + SHA-256 / QECP signature admission).
- [x] **4.2 No-Login Public Website `.vibe` + `.q42` Realm/Manifold Boot Contract ([boot.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/boot.rs), [site/native.html](file:///c:/github/webizen-website/site/native.html)):**
  - Remove hardcoded `WOODLAND_SCENE_VOLUME = "/production/lush-woodland/scene.q42"`, `WOODLAND_LOGIC_VOLUME`, and `SPACE_CAMP_TAXI_PARK` constants from `boot.rs`, and eliminate JSON boot configs.
  - Provide a clean, **no-login website scripting contract using QualiaDB tooling only (`.vibe` / `.vbc` + `.q42` / CBOR-LD)**:
    - A public web page embeds `<canvas id="native-world" data-boot-vibe="/realms/cotter.vibe" data-boot-q42="/realms/cotter.q42">` (or inline `<script type="application/vnd.qualia.vibescript">`) with **no user login or `:4242` daemon required**.
    - The `.vibe` realm script executes inside `PoetSnapshot` against the admitted `.q42` volume (`WasmSliceQ42Reader`) to select the target **realm / manifold / place IRI**, initial OCS coordinate anchor & scale regime, camera pose, active epoch & public epistemic layer (`Empirical`, `ModelEstimate`, or a public `Hypothesis`/`Counterfactual`/`Fictional` showcase), HUD instruments, and public `.hmc` / `.q42` manifold URLs to stream.
- [x] **4.3 Mathematical Cold-Boot Substrate (Earth GIS → Cosmic Coordinates & 30 cm World Grid):**
  - Synthesize analytical WGS84/ICRF celestial spheres ([celestial_bodies.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/celestial_bodies.rs)) and procedural 30 cm world-grid base cells ([world_grid.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/world_grid.rs)) mathematically on cold boot when zero `.10d` assets are streamed yet, replacing all hardcoded `/production/space-camp/*` and `/production/base-tiles/*` constants with `.q42` graph discovery.
- [x] **4.4 Data-Driven 10D Epistemic & Socket Resolution ([epistemic_grid.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/epistemic_grid.rs)):**
  - Remove `COTTER_RESERVE_ANCHOR`, `JAYCO_1980S_STARLINK_ROOF_SOCKET`, and hardcoded ID prefix checks (`"car-passat-b7"`, `"ocs-star-taxi"`) from Rust; read `OcsGridAnchor`, `AREF`/`INST` parent sockets, and `EpistemicClass` directly from streamed `.10d` (`CBLD` / EMF Schema 134) and `.q42` headers.
- [x] **4.5 Clean Remaining `/production/...` Literals Across `world-host` & Compile Single Universal WASM:**
  - Remove all remaining `/production/` string literals across the 18 `world-host` modules, pass `cargo test`, and build the single asset-free `webizen_world` WASM runtime.

---

## Workstream 5 — Near-Future Webizen Native, Chora Browser, Personal Sanctuary Social Informatics & Permissive Commons Seam

> [!IMPORTANT]
> Design and wire the Construct Graph and manifold loader seams so the exact same `.q42` / `.hmc` / `.vibe` manifolds work seamlessly today in standalone WASM and tomorrow inside **Webizen native products (`:4242` local daemon / `Poet` / `webizen-os-shell`)** and **Chora / Webizen Browser**:

- [x] **5.1 Personal Sanctuary Storage & Bitemporal Graph Overlay ([port_4242_bridge.rs](file:///c:/github/webizen-website/native/world-host/src/port_4242_bridge.rs), [journal.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/journal.rs)):**
  - Support mounting a natural person's private sanctuary graph overlay (`sanctuary://...` via paired local `:4242` QualiaDB daemon or Solid-compatible `.q42` pod, falling back cleanly to local bitemporal `LocalFieldJournal` in standalone browser mode).
  - Enforce the Sanctuary Staging Quarantine invariant (`collect != activate` in `sanctuary://qap/staging/collected` / manifold inbox): visiting a website or receiving a peer link can *discover and stage* a manifold descriptor, but execution/mounting requires explicit policy & user consent, with superseded historical snapshots archivable to `.qar` cold storage.
- [x] **5.2 Human-Centric Social & Relational Informatics ([dynamic_world.rs](file:///c:/github/webizen-website/native/world-host/src/runtime/dynamic_world.rs), `shacl_credential_gate`, `SD-CBOR-LD`):**
  - Integrate QualiaDB's Social/Relational Directory readiness context and verifiable credential gates (`shacl_credential_gate` + post-quantum selective disclosure `SD-CBOR-LD` / `SD-NQuin` & `QECP` signatures) into Construct Graph navigation:
    - Personal history, lived experiences (`LifeChapterRoleState`), stewardship roles, and peer/community relationships dynamically unlock or tailor manifolds around the person without central tracking or unconsented network egress.
    - Support **paraconsistent multi-steward overlays**: multiple people, civic bodies, or people-led civics groups can publish co-located `Hypothesis` or `Counterfactual` manifolds over the same physical coordinates, filtered/compared through the user's social trust & relational lenses while `Empirical` reality stays immutable underneath.
- [x] **5.3 Permissive Commons Attribution, Moral Rights & Obligation-Pool Plumbing (`semantic_instruments`, `.synth/license-contract.json`):**
  - Preserve unbroken contributor attribution, moral rights (UDHR Art. 27(2) / ICESCR Art. 15(1)(c)), and `DualRegimeLicenseContract` descriptors (`PermissiveCommonsPaydown`, `PerpetualCreativeRoyalty`, `CC-BY-NC-ND-4.0`) inside every streamed `.hmc` / `.10d` (`CBLD` + `PROV`) and `.q42` manifold node.
  - Surface live provenance & contribution lineage in the Construct's inspection HUD (`instruments/references.rs` & `production.rs`), and expose clean host hooks to QualiaDB's native `semantic_instruments` / QDNF project & commons obligation pools (distinguishing no-charge human-rights/personal/civics use from qualifying commercial obligation-pool paydown, without inventing private billing logic).

---

## Workstream 6 — Local Streaming Gateway, Evacuation of `webizen-website/production` & GitHub Publication

- [x] **6.1 Update Local Review Host ([world_server.py](file:///c:/github/webizen-website/tooling/world_server.py)):**
  - Dynamically serve `/intenteco/<slug>/<subpath>` from `C:/github/eco-intent/<slug>` and `/poiesis/<slug>/<subpath>` from `C:/github/poiesis/<slug>` with RFC 7233 `HTTP 206 Partial Content` byte-range streaming.
- [x] **6.2 Author Zero-JSON Public Website Realm Scripts (`.vibe` + `.n3` → `.q42`) & Rewire `webizen-website` References:**
  - Author canonical no-login website realm scripts (`site/realms/*.vibe` + `data/ewm/realms/*.q42` compiled via `synth_compile_q42` from `.n3` — zero JSON) pointing the universal WASM runtime at each public realm/manifold (*Field Studio & Cotter Riparian Woodland*, *Community Grounds & Civics.au Counterfactuals*, *Heliosphere & Solar System*, *Bare Earth/Cosmos Explorer*).
  - Re-point all `2,767` former `production/...` references into unified Construct Graph `.q42` shards referencing `/intenteco/<slug>/dist/...` and `/poiesis/<slug>/dist/...` (or consented remote origins).
- [x] **6.3 Relocate Python Authoring Utilities & Delete `C:/github/webizen-website/production`:**
  - Move reusable authoring helpers into `C:/github/synth/scripts/` or `webizen-website/tooling/` and delete `C:/github/webizen-website/production` so `webizen-website` ships zero 3D world assets.
- [x] **6.4a Verify End-to-End Construct Navigation & HTTP `206` Streaming (`PASS`):**
  - `python tooling/add_world_content.py check-all` passed (`status: PASS`, `max_seam_delta_m: 0.0`, `production/` deleted), `python tooling/build_pages.py` passed (`917` files, `252.68 MiB`), `cargo test --lib` passed (`84/84` in `world-host`, `9/9` in `qualia-core-db::net::fetch_range_wasm`), universal WASM built (`14,118,431` bytes), and live HTTP `206 Partial Content` Byte-Range streaming verified across `/intenteco/*`, `/poiesis/*`, `/data/ewm/construct-graph.q42`, and `/realms/*.vibe`.
- [x] **6.4b Publish Standalone GitHub Repos (`intenteco/*` & `qualia-poiesis/*` — `269/269 PUSHED_OK`):**
  - Published all `269` verified standalone repositories (`177` `intenteco/*` + `92` `qualia-poiesis/*`: `30` newly created repos + `239` updated/synced repos, `0` failures, `0` tokens leaked) via [publish_standalone_repos.py](file:///c:/github/synth/scripts/world-expansion/publish_standalone_repos.py).
