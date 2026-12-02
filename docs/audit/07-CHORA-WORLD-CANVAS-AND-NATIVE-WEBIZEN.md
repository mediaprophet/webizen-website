# 07 — Constructs, Nested Manifolds, Content Containers & Multi-Scale Ontological Layers in the Native Webizen World-Canvas

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

---

## Executive Summary: Constructs, Nested Manifolds & Content Containers (Not a WWW Page)

> **[!CAUTION] STRICT LICENSING & NAMING BOUNDARY — `C:\github\chora` (`webizen-WWW-engine`, MPL-2.0) vs. QualiaDB Constructs & Manifolds (`CC BY-NC-ND 4.0`):**  
> As recorded in [`Aether/AGENTS.md`](file:///c:/github/Aether/AGENTS.md) and [`ecopunk/docs/planning/tech/chora-engine-boundary.md`](file:///c:/github/ecopunk/docs/planning/tech/chora-engine-boundary.md), the Servo-derived old-web HTML/CSS/JS engine repository at `C:\github\chora` (`WebCivics/chora`) was mistakenly given the repo name `"chora"` and is slated to be renamed **`webizen-www-engine`**.  
> 1. **`C:\github\chora` (`webizen-WWW-engine`) is MPL-2.0 Covered Software (Servo + SpiderMonkey).** It is **ONLY** for rendering legacy Old-Web (`http://` / `https://` HTML/CSS/JS) pages inside an isolated sibling worker process for the *Webizen Web Browser* Qap.  
> 2. **NEVER link, path-depend on, or copy code between `C:\github\chora` (MPL-2.0) and `webizen-website`, `QualiaDB`, `Poet`, `Aether`, `Ecopunk`, or `Hypermedia-Production` (`CC BY-NC-ND 4.0`).** Doing so would pollute the `CC BY-NC-ND 4.0` / future Ring B anti-slavery licensing with MPL-2.0 obligations (and trigger Stylo/ICU symbol collisions with Aether/Blitz).  
> 3. **Use the terms `Construct`, `Manifold` (and nested `Manifolds`), and `Content Container`** (the canonical **Poet** / **QualiaDB** vocabulary) for the human-centric 3D/holographic world environment—**do NOT depend on or import anything from `C:\github\chora`!**

**`c:\github\webizen-website` is not the final product destination—it is the browser-reachable WASM projection of a fundamentally different kind of medium.**

In the Webizen / Poet / QualiaDB architecture (defined across [`Aether/AGENTS.md`](file:///c:/github/Aether/AGENTS.md), [`ecopunk/docs/planning/tech/poet-comprehensive-authoring-review.md`](file:///c:/github/ecopunk/docs/planning/tech/poet-comprehensive-authoring-review.md), [`ecopunk/docs/planning/tech/webizen-environment-framework.md`](file:///c:/github/ecopunk/docs/planning/tech/webizen-environment-framework.md), and [`ecopunk/docs/planning/tech/biosphere-earth-and-anatomy-capabilities.md`](file:///c:/github/ecopunk/docs/planning/tech/biosphere-earth-and-anatomy-capabilities.md)), the top-level structural vocabulary—shared directly with **Poet**—distinguishes between **Constructs**, **Manifolds** (including **Manifolds nested inside Manifolds**), and **Content Containers**:

1. **Constructs (Top-Level Coherent Environment / World-Scope)**:
   - As defined in [`poet-comprehensive-authoring-review.md`](file:///c:/github/ecopunk/docs/planning/tech/poet-comprehensive-authoring-review.md#L8-L35): *"The original Tool Chest, Constructs, Manifolds, content containers, contextual tools, inspectors and stage/timelines remain the product continuity baseline... A Construct is the observer/agent's coherent scope, not a source application, composition or project."*
   - The Webizen environment supports **multiple Constructs**. A Construct integrates an entire multi-layered ontological reality—spanning **Cosmos & Solar-Terrestrial Space Weather** (`qualia-sim::space_weather`, orbital mechanics, `cosmic_coordinates`), **Planetary / Geomorphic / GIS & Hydrological Strata** (`qualia-geospatial`, `.m64` DEM/SLGA soil horizons, atmospheric & EMF fields `.emf`), **Living Biosphere & Comparative Anatomy** (`L5` down to `L4` cellular/histology, `L3` biochemical, and `L6QuantumPhysics`), **Made-World Infrastructure & Vehicles** (`qualia-poiesis`), and **Sociosphere / Civics / Jural & Deontic Agreements**.
   - Critically, a **Construct** can be **varied, branched, and layered socially, personally, scientifically, or creatively**:
     - **Empirical / Evidentiary Baseline Construct**: Grounded in measured GIS, BioPortal/taxon `.q42` ontologies, SLGA soil data, space-weather telemetry, and bitemporal provenance.
     - **Hypothesis & Counterfactual Construct**: Varying environmental forcing, fire ecology (`sim_fire_ecology_eval`), hydrology, climate, or cooperative civics policy to illustrate and test a scientific or social hypothesis against the baseline.
     - **Personal, Social & Creative / Fantasy Constructs**: Forking or overlaying a Construct to create personal sanctuaries, shared cooperative group spaces, stylized artistic representations (film, open-world game, cartoon profiles per `REQ-NAT-006` / `REQ-QUAL-005`), or fictional/fantasy scenarios and custom assets—all while preserving the underlying ontological graph engine and provenance links.

2. **Manifolds — and Manifolds Nested Within Manifolds**:
   - Inside a Construct, spatial, topological, and semantic domains are organized as **Manifolds** (`hypermedia.manifold.*`, `.10d` Holographic Phase-Space v2 `HOLO` `0x0306` continuous fields, and coordinate frames).
   - **Manifolds are recursively nestable (Manifolds within Manifolds)**:
     - A **Cosmic / Planetary Manifold** (Heliocentric / Geocentric / Geodetic WGS84 / GDA2020 frame + magnetosphere / space-weather field) contains...
     - A **Regional Catchment / GIS Manifold** (e.g., the 26.5 km Cotter / Murrumbidgee / Talbingo ENU corridor with `.m64` Hilbert terrain tiles, `HermiteCorridorSegment` splines, and 6-layer SLGA soil stratigraphy), which contains...
     - A **Local Site / Place or Structure Manifold** (e.g., the Catchment Clearing, `community-civic-hall`, or a moving touring rig `touring-campervan` interior/exterior local PGA $\text{SE}(3)$ motor frame via two-tier `AREF`/`IOVR`/`INST`), which contains...
     - An **Organism / Anatomical Manifold** (e.g., a *Corymbia maculata* tree or *Macropus giganteus* specimen with closed cavity SDF containment $\phi_{\text{parent}}(\mathbf{p}) \le -\epsilon$ and intrinsic radial depth $d \in [0, 1]$), which in turn contains...
     - **Micro-Manifolds / Histological, Cellular & Quantum Sub-Manifolds** (Scale 2 vascular cambium wedges, Scale 3 floral operculum chambers, Scale 4 guard-cell stomatal cavities, `L3` molecular reactions, and `L6QuantumPhysics` wavefields).
   - Traversing from solar orbit down into a catchment, stepping out of a vehicle into a clearing, picking up a leaf in the 5-scale Specimen Loupe, and peeling open its stomatal cavity is **continuous traversal across nested Manifolds inside a Construct**.

3. **Content Containers (Multi-Modal Domain Surfaces Within or Attached to Manifolds)**:
   - Attached to any Construct or Manifold are **Content Containers** (inherited from Poet's unified workspace: 3D/Holographic `.10d` & `.hmc` containers, `.q42` knowledge/ontology graph containers, `.emf` spectral/electromagnetic/acoustic field containers, `.m64` geospatial matrix containers, plus Poet's rich document, vector, raster/RAW, audio/spectral, timeline/film, and spreadsheet/grid containers).

Right now, `webizen-website` flattens this entire hierarchy into a single hardcoded JSON scene list glued to `web-sys` HTML DOM calls. This document specifies the **6 architectural requirements (`WLD-01`..`WLD-06`)** Grok must implement so that `webizen-website` operates as a true **Construct & Nested-Manifold World-Canvas** that runs natively in **Webizen (Aether + Etalon + Poet)** and projects cleanly to **WASM**.

---

## Architecture Diagram: Constructs, Nested Manifolds & Ontological Layers

```mermaid
flowchart TD
  subgraph Construct["Top-Level Construct (Empirical Baseline | Hypothesis Overlay | Personal/Social | Fantasy/Creative)"]
    direction TB
    Onto["Ontological & Physical Substrate (.q42 NQuin48 + .m64 + .emf)\nCosmos & Space Weather • GIS/Terrain/Soil/Hydrology • Biosphere Taxa & Anatomy • Made-World • Civics/Deontic Rules"]
    
    subgraph M0["M0: Cosmic & Planetary Manifold (Cosmic Coordinates / Orbit / Space Weather / Magnetosphere)"]
      subgraph M1["M1: Regional Geomorphic & GIS Catchment Manifold (26.5 km Hilbert .m64 + HermiteCorridorSegment Roads & Rivers)"]
        subgraph M2["M2: Local Place / Assembly Manifold (AREF/IOVR/INST — Clearing, Civic Hall, Workshop, Moving Touring Rig)"]
          subgraph M3["M3: Organism & Cavity SDF Manifold (Scale 1–3 Tree / 18-Joint 3-Layer Vertebrate Osteology-Myology-Integument)"]
            M4["M4: Cellular, Molecular & L6QuantumPhysics Sub-Manifold (Scale 4 Stomata / Guard Cells / Terpinene / Wavefields)"]
          end
        end
      end
    end

    Containers["Poet Content Containers & Tool Chest\n(.10d HOLO • .hmc • .q42 Graph Inspector • .vibe Live Scripts • Document/Grid/Audio/Timeline Surfaces)"]
    Onto --> M0
    M2 <--> Containers
    M3 <--> Containers
  end
```

---

## Issue `WLD-01`: Model Top-Level `Construct`s, Personal/Social/Creative Forking & Hypothesis Overlays

### Root Cause
In [`webizen-website/native/world-host/src/`](file:///c:/github/webizen-website/native/world-host/src/lib.rs), there is no `Construct` abstraction—only a single global static state (`WORLD_STATE`) holding one fixed JSON manifest. Users cannot switch between constructs, cannot layer a personal, social, or hypothesis variation over the empirical baseline construct, and cannot author a fantasy/creative scenario without overwriting files on disk.

### Exact Fix Instructions for `WLD-01`
1. **Introduce `ConstructDescriptor` and `ConstructOverlayStack` in `WorldCanvasCore`**:
   - Define the top-level `Construct` as an addressable, versioned workspace scope (`qualia://construct/<construct-id>`) with an explicit **Epistemic / Creative Regime** (`ConstructRegime`):
     - `ConstructRegime::EmpiricalBaseline` (`fiction = false`, requires verified `.q42` evidence and real GIS/CRS/space-weather/taxonomic provenance per [`biosphere-earth-and-anatomy-capabilities.md`](file:///c:/github/ecopunk/docs/planning/tech/biosphere-earth-and-anatomy-capabilities.md#L77-L103)).
     - `ConstructRegime::HypothesisSimulation` (layers explicit counterfactual parameters—e.g., drought/flood hydrology, fire ecology `sim_fire_ecology_eval`, solar storm `sim_space_weather_eval`, soil compaction, or alternative cooperative civics agreements—on top of an `EmpiricalBaseline` Construct so users can compare baseline vs. hypothesis side-by-side per `REQ-QUAL-008` / `REQ-QUAL-011`).
     - `ConstructRegime::SocialCooperativeCommons` (shared multi-actor Construct governed by SHACL/N3 deontic rules and cooperative contribution ledgers).
     - `ConstructRegime::PersonalSanctuary` (a natural person's private sanctuary overlay and custom annotations/placements).
     - `ConstructRegime::CreativeAndFantasy` (`fiction = true`, unlocked for imaginative world-building, speculative ecosystems, custom assets, and stylized film / game / cartoon depictions per `REQ-NAT-006`).
2. **Support Non-Destructive Construct Layering & Branching (Bitemporal `.q42` Graph Contexts)**:
   - Store each Construct's state as a layered `.q42` named-graph stack (`[S, P, O, G, T, M]` 6-column `NQuin48` records where `G` identifies the Construct layer and `M` records the modality/epistemic status).
   - Add a **Construct Switcher & Fork Bar** in the UI so a visitor or author can:
     - Switch between multiple pre-built Constructs (e.g., *Cotter & Murrumbidgee Empirical Biosphere*, *Rolling Commons Civics & Harvest Scenario*, *Alpine Fire & Hydrology Hypothesis*, or *Creative Sandbox Construct*).
     - Click **"Fork / Layer Construct"** to spin up a personal, social, hypothesis, or fantasy overlay on top of the current Construct without mutating the immutable base HMC/Q42 release (`BGS-03`).

---

## Issue `WLD-02`: Implement Recursive Nested Manifolds (*Manifolds Within Manifolds*) Across All Scales (`M0` Cosmos $\to$ `M4` Cellular/Quantum)

### Root Cause
Currently, `webizen-website`:
- Treats `earth-solar-orbit` as a dummy camera offset `[480, 320, 520] m` inside the local flat catchment scene (`NAV-04`), which blanks the screen because there is no Cosmic/Planetary Manifold.
- Treats `/cotter/` as a separate HTML page reload (`NAV-03`) instead of a sibling/child Manifold inside the Regional Catchment Manifold.
- Treats buildings (`community-civic-hall`, `commons-rig-workshop`), vehicles (`touring-campervan`, `rover-field-utility-4wd`), and organisms (`corymbia-maculata`, `macropus-giganteus`) as flat triangle lists instead of nested Manifolds with their own local coordinate frames, interior spaces, and sub-manifolds.

### Exact Fix Instructions for `WLD-02`
1. **Represent the Scene as a Tree of Nested `ManifoldNode`s (`parent_manifold_id`, `local_to_parent_motor: Motor`, `scale_domain: L0..L6`)**:
   - **`M0` — Cosmic & Solar-Terrestrial Manifold (`qualia-sim::space_weather` + `cosmic_coordinates`)**:
     - Root coordinate manifold for `earth-solar-orbit` and `solar-terrestrial-corridor`.
     - Renders the actual Earth globe, solar irradiance vector, magnetospheric/ionospheric field lines (`.emf`), and orbital frame, with a visible geographic pin on the Australian Alps / Cotter-Murrumbidgee catchment (`-35.32° S, 148.94° E`). Zooming in transitions smoothly from `M0` into `M1` (fixing `NAV-04`).
   - **`M1` — Regional Geomorphic & GIS Catchment Manifold (`RegionalCorridorWorld`)**:
     - Child manifold of `M0` anchored at the catchment geodetic origin.
     - Holds the Hilbert-indexed `.m64` terrain/geology/SLGA soil strata, hydrological creek/reservoir network, and the 26.5 km `HermiteCorridorSegment` road network (`ECO-01`, `ECO-02`).
   - **`M2` — Local Place, Architectural & Moving-Vehicle Manifolds (`AREF` / `IOVR` / `INST`)**:
     - Child manifolds of `M1`. Every community landmark (`community-civic-hall`, `commons-rig-workshop`, `cotter-picnic-shelter`, `electric-canal-narrowboat`) and every drivable touring rig (`touring-campervan`, `rover-field-utility-4wd` + `foldout-camp-shelter-trailer`) is a nested Manifold with its own local PGA `Motor` frame.
     - Because a vehicle or building is a Manifold, characters and tools inside or attached to it inherit its parent `Motor` frame automatically, and entering a workshop or camper transitions into its interior sub-manifold!
   - **`M3` — Organism & Anatomical Cavity Manifolds (`botanical_anatomy.rs`, `zoological_anatomy.rs`)**:
     - Child manifolds of `M1`/`M2`. Each organism specimen contains nested anatomical sub-manifolds (Scale 1 root/crown architecture, Scale 2 coaxial stem/bark tissue layers, Scale 3 floral reproductive chambers, or Vertebrate Layer 0 Osteology / Layer 1 Myology / Layer 2 Integument with closed cavity SDF containment $\phi_{\text{parent}}(\mathbf{p}) \le -\epsilon$ and radial depth $d \in [0, 1]$).
   - **`M4` — Histological, Cellular, Molecular & Quantum Sub-Manifolds (`L3`–`L4`–`L6QuantumPhysics`)**:
     - Child manifolds of `M3` accessed when zooming the Specimen Loupe (`ECO-04`) into Scale 4 foliar histology (stomatal guard cells, palisade mesophyll, essential-oil glands) and `L3`/`L6` biochemical and quantum phase-space fields (`HOLO` `0x0306`).
2. **Provide a Breadcrumb Manifold Navigator Bar in the UI**:
   - Display the live nested Manifold path at the top of the viewport, e.g.:
     `Construct: Empirical Biosphere ▾` $\to$ `M0: Earth-Solar Orbit` $\to$ `M1: Cotter-Talbingo Corridor` $\to$ `M2: Catchment Clearing` $\to$ `M3: Corymbia maculata #04` $\to$ `M4: Foliar Stomatal Manifold (L4)`
   - Clicking any ancestor or child Manifold in the breadcrumb smoothly flies the camera and transitions the active scale and toolset into that Manifold.

---

## Issue `WLD-03`: Connect the Full Volume of Ontological Resources (GIS, Earth/Cosmos, Biosphere/BioPortal, Made-World & Civics) Through `.q42` & `.emf`

### Root Cause
Right now, `webizen-website` only loads a tiny subset of static JSON descriptions (`gis_join.rs` has hardcoded strings for a few species and broken underscore slugs `SPC-07`), leaving the massive ontological and physical-field infrastructure in `QualiaDB`, `Synth`, and `Ecopunk` unused:
- **GIS & Geomorphic Resources**: `.m64` multi-strata rasters, 6-layer SLGA soil horizons, lithology/karst geology, hydrology, and `hypermedia.geodesy.*`.
- **Cosmos & Space Weather**: `qualia-sim::space_weather`, solar wind/IMF, geomagnetic state, and `cosmic_coordinates`.
- **Biosphere & BioPortal Ontologies**: Plant Ontology (`PO:`), Uberon/FMA vertebrate anatomy, GBIF/ALA taxon records, `ShEx` $\to$ `N3Logic` $\to$ `SHACL` biological pipelines, and 4-regime dynamic pathology (`synth_bioportal`).
- **Physical & Spectral Fields (`.emf`)**: Typed electromagnetic (380–780 nm SPD, thermal IR, solar irradiance), acoustic/mechanical wavefields, pressure, and moisture modalities (`BGS-04`..`06` in [`biosphere-graph-spectra-and-streaming.md`](file:///c:/github/ecopunk/docs/planning/tech/biosphere-graph-spectra-and-streaming.md#L75-L126)).
- **Sociosphere, Civics & Semantic Instruments**: Human-rights licensing (`source-asset-licensing.n3`), cooperative contribution chains (`REQ-CIVICS-001`..`005`), and deontic custodial agreements.

### Exact Fix Instructions for `WLD-03`
1. **Make `.q42` (`NQuin48`) the Unified Semantic Spine Across Every Manifold (`BGS-01`, `BGS-08`)**:
   - When the user enters any Manifold or clicks any entity, query its admitted `.q42` vault (`artefact.q42` / regional ontology `.q42`) across all 5 ontological strata:
     1. **Cosmic & Atmospheric Stratum**: Solar elevation/irradiance, space-weather geomagnetic index, and seasonal day-phase forcing.
     2. **Geomorphic, GIS & Soil Stratum**: Exact CRS/geodetic coordinates, terrain slope/aspect, geological lithology, 6-layer SLGA soil profile (`0–200 cm`), and hydrological catchment flow.
     3. **Biosphere & Anatomical Stratum**: Taxon hierarchy, `PO:` / `UBERON:` / `FMA:` organ and tissue identifiers across scales, phenology state (`EONT1`), and sensory/EMF receptor couplings (`BGS-05`).
     4. **Made-World & Engineering Stratum**: CAD assembly hierarchy, materials (`MAT1`/`MAT4`), mechanical/thermal telemetry (`drive-simulation.vibe`), and off-grid energy/water flows.
     5. **Civics, Jural & Provenance Stratum**: Author/contributor attribution, paid/unpaid/self-funded contribution status (`REQ-CIVICS-001`), Permissive Commons / human-rights license terms, and active SHACL/N3 deontic rules (`GAM-05`).
2. **Expose Modality & Hypothesis Field Lenses (`.emf` & `.m64` Overlays)**:
   - Allow the user to toggle physically typed inspection lenses on the active Manifold (with truthful physical units and domain labels per `BGS-04`..`06`):
     - *Visual / True-Color PBR Lens*
     - *GIS Soil & Geological Stratigraphy Lens* (6-layer SLGA soil horizons & traction regimes)
     - *Hydrological & Catchment Flow Lens*
     - *EMF / Spectral & Acoustic Field Lens* (solar irradiance, thermal load, acoustic propagation)
     - *Anatomical X-Ray & Sectioning Lens* (5-scale peelable histology and osteology/myology)
     - *Civics, Custodial & Provenance Graph Lens* (showing cooperative project nodes, SHACL agreements, and contribution lineage)

---

## Issue `WLD-04`: Decouple `WorldCanvasCore` from `web-sys` / `wasm-bindgen` So Constructs & Manifolds Mount Natively in Webizen (`Aether` + `Etalon` + `Poet`)

### Root Cause
Inspect [`native/world-host/Cargo.toml`](file:///c:/github/webizen-website/native/world-host/Cargo.toml#L14-L24):
- `webizen-world-host` currently has unconditional dependencies on `wasm-bindgen`, `js-sys`, and `web-sys` and mutates `web_sys::Document` directly in `dom.rs`, `io.rs`, and `events.rs`.
- That prevents the native Webizen environment (**Aether** `packages/native` + **Etalon** GPU viewport + **Poet** workspace) from mounting the Construct & Manifold host directly without a WebView.

### Exact Fix Instructions for `WLD-04`
1. **Split `webizen-world-host` into Pure Rust `WorldCanvasCore` + Platform Adapters (`native` vs `wasm32`)**:
   - **`WorldCanvasCore` (Zero `web-sys` / `js-sys` / `wasm-bindgen` imports)**:
     - Owns the active `Construct`, the recursive tree of `ManifoldNode`s (`M0`..`M4`), `ContentContainer` bindings, `QualiaPortal`, `RegionalCorridorWorld`, `EcopunkSectorPhysicsWorld`, `ContinuumExplorationSession`, `VibeSession`, `.10d`/`.q42`/`.hmc`/`.emf`/`.m64` residency, `CampaignSimulation`, and a pure Rust UI state model (`Refract` lens store / `qualia-app-contract::AppAdapter`).
   - **Native Webizen / Aether + Etalon Adapter (`#[cfg(not(target_arch = "wasm32"))]`)**:
     - Mounts `WorldCanvasCore` directly inside an **Aether** native GPU viewport ([`C:\github\Aether\packages\native`](file:///c:/github/Aether/packages/native/Cargo.toml)) sharing the **Etalon** device/queue, exposes Poet's Tool Chest, Construct/Manifold navigator, Content Containers, and `IntentBus` (`poet_workspace/intents.rs`), and reads `.10d`/`.q42`/`.hmc`/`.qap` vaults via zero-copy `mmap`.
   - **Harmonised WASM Browser Projection Adapter (`#[cfg(target_arch = "wasm32")]`)**:
     - Compiles the exact same `WorldCanvasCore` to WebAssembly/WebGPU for `webizen-website`, projecting the Construct/Manifold navigator, Content Containers, and Tool Chest into the browser canvas and DOM.

---

## Issue `WLD-05`: Enable In-World Construct & Manifold Authoring (Live Spatial Building, Hypothesis Tweaking & Poet Content Containers)

### Root Cause
Because the Construct is intended to be **both used and built upon**—socially, personally, scientifically, or creatively—users and agents need to be able to modify Manifolds, spawn or edit assets, vary environmental/social parameters, and open Content Containers directly inside the Construct (`REQ-QUAL-011`, [`poet-comprehensive-authoring-review.md`](file:///c:/github/ecopunk/docs/planning/tech/poet-comprehensive-authoring-review.md#L137-L150)).

### Exact Fix Instructions for `WLD-05`
1. **Converge Human UI Gestures and Agent Vibe/MCP Intents on One Authoritative Construct/Manifold Mutation Bus (`IntentBus`)**:
   - Expose the Construct & Manifold Authoring API in `WorldCanvasCore` (usable in both Native Webizen/Poet and the WASM projection):
     - `construct_fork_or_vary(regime, overrides)` — create a Personal, Social, Hypothesis, or Fantasy Construct variation layer (`WLD-01`).
     - `manifold_spawn_submanifold(parent_manifold_id, package_uri, pose_motor, scale, iovr)` — place any of the 17 `poiesis/*` structures/vehicles, 30 `eco-intent/*` species, or custom fantasy/creative `.10d`/`.hmc` assets into a Manifold (`AREF`/`IOVR`/`INST`), snapping to the parent Manifold's surface field.
     - `manifold_edit_corridor_or_field(manifold_id, spline_or_field_edit)` — reshape `HermiteCorridorSegment` road/river splines (dynamically updating cut-and-fill roadbed batters and `build_engineered_road_and_furniture`), or vary climate/fire/space-weather/hydrology parameters to illustrate a hypothesis.
     - `container_open_for_subject(manifold_id, subject_id, container_kind)` — open the subject's associated **Content Container** (3D Anatomical/CAD Loupe, `.q42` Ontology & Rights Graph, `.vibe` Live Script Editor, or Poet Document/Grid/Media/Timeline container).
     - `construct_checkpoint_release()` — save the Construct layer and its nested Manifolds as a deterministic `.q42` / `.hmc` checkpoint (to OPFS `OpfsVfs` in standalone WASM, or committed to the local `QualiaDB` sanctuary vault in native mode).
2. **Implement the 3-Mode Native / WASM Capability Handshake ([`webizen-environment-framework.md` Section 3 & 5](file:///c:/github/ecopunk/docs/planning/tech/webizen-environment-framework.md#L68-L150))**:
   - Explicitly distinguish `NativeInProcess` (running inside native Webizen Desktop / Poet), `ConnectedAuthorizedLocalHost` (WASM tab paired with a running local Webizen/Synth/QualiaDB service), and `StandaloneWasmLocal` (browser-only operation with local WebGPU + OPFS persistence).

---

## Issue `WLD-06`: Package the Construct & Manifold Host as a `.qap` (`QAP\0` v1) via `qap-compiler`

### Exact Fix Instructions for `WLD-06`
1. Add a canonical `manifest/qap.q42.yaml` v2 descriptor to `c:\github\webizen-website` declaring:
   - The top-level Construct host package (`qualia://qap/webizen-construct-canvas`)
   - Its 7-Layer Multi-Scale Computational Hierarchy (`L0` Continuum, `L1` Rigid/Articulated PGA/XPBD/SKL2, `L2` Soft-Body/Fluid, `L3` Molecular/Chemical, `L4` Cellular/Biological, `L5` Ecological/Geomorphic/Planetary, and `L6` `L6QuantumPhysics`)
   - Its nested Manifolds (`M0`..`M4`), `.vibe` entrypoints, `.q42` ontology vaults, 17 `poiesis/*` made-world dependencies, and 30 `eco-intent/*` biosphere dependencies.
2. Verify that [`C:\github\qap-compiler`](file:///c:/github/qap-compiler/AGENTS.md) (`qapc`) compiles it cleanly into a 64-byte page-aligned native `.qap` container while `tooling/build_pages.py` builds the harmonised WASM browser projection.
