# 08 — The Webizen OS-Shell as a Manifold Host: Concurrent & Nested Manifolds Across Constructs, Poet Content Containers & Sandboxed Old-Web (WWW) Projections

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)

---

## Executive Summary: Not "Tabs" in a "Browser App" — The OS-Shell Hosts Concurrent & Nested **Manifolds**

A "web browser" as a separate application—and the 1990s metaphor of flat file-folder **"tabs"**—only existed because legacy operating systems and the Old Web (WWW) treated every view as an isolated, flat 2D document page.

In the **Webizen** and **Poet** architecture (built on **Aether** at [`C:\github\Aether`](file:///c:/github/Aether/AGENTS.md), **`webizen-os-shell`**, **Etalon** GPU rendering, **QualiaDB**, and **VibeScript**), **what the user opens, switches between, splits side-by-side, or dives inside of in the OS-Shell are not "tabs"—they are *Manifolds*** (within an active **Construct**, and carrying **Content Containers**):

1. **Why *Manifolds* (Not "Tabs", and Not Fixed Singleton "Types") Is the Exact Right Canonical Term**:
   - In [`poet-comprehensive-authoring-review.md`](file:///c:/github/ecopunk/docs/planning/tech/poet-comprehensive-authoring-review.md#L8-L35) and [`poet-craft-consolidation.md`](file:///c:/github/ecopunk/docs/planning/tech/poet-craft-consolidation.md#L50-L55), **Poet** already established the primary architectural triad:
     - **`Construct`**: The top-level coherent world/environment scope and epistemic regime (*Empirical Baseline*, *Hypothesis/Counterfactual*, *Social Cooperative Commons*, *Personal Sanctuary*, or *Creative/Fantasy*). In category theory, a **Construct** is the **ambient category / topos ($\mathcal{C}$)** equipped with its ontological schema, physical laws, and deontic rules.
     - **`Manifold` (with *Manifolds in Manifolds* AND *Containers in Manifolds*)**: The **objects and structured spatial/scale sub-categories ($\mathcal{M} \hookrightarrow \mathcal{C}$)** inside a Construct.
       1. **Manifolds in Manifolds (`Manifold` $\supset$ `Sub-Manifold`)**: A Manifold recursively contains child Manifolds across scales and coordinate frames via smooth inclusion functors (`M0 Cosmos & Space Weather` $\supset$ `M1 GIS Catchment Corridor` $\supset$ `M2 Clearing / Moving Vehicle` $\supset$ `M3 Organism Cavity SDF` $\supset$ `M4 Cellular Stomata / L6QuantumPhysics`). You can traverse into a child Manifold in-place, **or unfurl any child Manifold out into the OS-Shell's active Manifold Strip** so multiple Manifolds are open in parallel or tiled side-by-side!
       2. **Containers in Manifolds (`Manifold` $\supset$ `Container`s)**: Every Manifold can hold and display one or more **`Containers`** directly inside itself (or docked within the Manifold's surface)—whether a `.10d` Holographic/CAD 3D Container, a `.q42` Ontology & GIS/BioPortal Graph Container, a `.vibe` Live Script REPL Container, a `.emf` Spectral/Acoustic Field Container, a Civics/SHACL Agreement Container, a Poet Document/Spreadsheet/Audio/Timeline Container, **or an isolated Old-Web (`https://` WWW) Container**!
     - **`Activity` (and Nested `Activities` — The Temporal, Teleological & Morphism Layer)**:
       - Without **Activities**, `Constructs`, `Manifolds`, and `Containers` would only describe *spatial and structural objects* (the nouns), missing the **temporal, purposeful, and processual dimension** (the arrows / morphisms and coalgebraic trajectories over time $t$).
       - In category theory and ontology (reconciling W3C `PROV-O` `prov:Activity`, BFO `Occurrent` / process profiles, Linear Temporal Logic `LTL` traces, and Hamiltonian stationary-action trajectories $\delta S = 0$), an **`Activity`** is a **time-bounded, goal-directed composition of morphisms ($f: A \xrightarrow{t_0..t_1} B$) across one or more Manifolds and Containers**:
         - **Human & Cooperative Activities**: A field-ecology botanical survey, servicing a touring rig in the `commons-rig-workshop`, running a community harvest (`fruit-harvest`), authoring a 3D anatomical specimen in Poet, or testing a 10-year fire-ecology hypothesis.
         - **Agent & Workflow Activities**: A scheduled background `.vibe` or Synth compilation job (`synth_jobs`), a BioPortal ontology ingestion pipeline, or a multi-agent verification pass.
         - **Ecological & Physical Activities (Processes)**: Seasonal anthesis/flowering (`EONT1`), diurnal wildlife foraging corridors, catchment rainfall-runoff pulses, or solar-terrestrial storm events.
       - Every **`Activity`** binds directly to the **6-column `NQuin48` (`[S, P, O, G, T, M]`)** bitemporal spine: it has a temporal interval $T = [t_{\text{start}}, t_{\text{end}}]$, participating agents/natural persons (**Accords / Roles**), input/output **Containers** and **Manifolds**, deontic SHACL preconditions/postconditions, and a resumable, event-sourced `.qar` / `session_journal` provenance trail!
     - **`Pane` (and Sub-Categories of `Panes`, Including `Instrument Pane` — Reconciling TimBL's Tabulator / Solid *Panes* With Category-Theoretic Projections)**:
       - You are spot-on: Tim Berners-Lee introduced the term **`Pane`** (and **`Panes`**) in the **Tabulator** and **Solid (`solid-panes` / `pane-registry`)** data-browser architecture! In TimBL's design, a **Pane** is *not* a hardcoded page or an app—it is a **shape/ontology-driven lens** registered against RDF classes, predicates, and SHACL/ShEx shapes that dynamically projects and interacts with an underlying semantic subject (`canHandle(subject, graph)` $\to$ `render(subject, context)`).
       - In category theory, if a **`Construct`** is the ambient category ($\mathcal{C}$), **`Manifolds`** are the structured spatial/scale subcategories ($\mathcal{M} \hookrightarrow \mathcal{C}$), **`Containers`** are the typed state/resource bundles over $\mathcal{M}$, and **`Activities`** are the temporal morphisms ($f: A \xrightarrow{t_0..t_1} B$), then a **`Pane`** is a **Viewing & Interaction Functor ($\Pi: \mathcal{M} \times \mathcal{A} \to \mathcal{V}$)** that projects any selected subject, Container, Manifold, or Activity into a human-perceivable, interactive surface!
       - By making **`Pane`** the top-level UI projection concept—and making **`Instrument Pane`** a primary sub-category of `Pane`—we can cleanly define a complete, extensible taxonomy of **`Pane` sub-categories** matched by `.q42` (`NQuin48`) / `ShEx` / `SHACL` shape matching:
         1. **`Pane::Instrument` (`Instrument Pane` — Replacing Legacy "Dashboards")**:
            - Houses live measurement, telemetry, control, and executable jural/semantic instruments:
              - *Scientific & Optical Instruments*: 5-scale anatomical dissection loupe controls (`SpecimenLoupeSession`), `.emf` spectral/electromagnetic/acoustic meters, 6-layer SLGA soil stratigraphy probes, hydrology/space-weather sensors.
              - *Navigational & Mechanical Instruments*: Vehicle thermal/coolant/grade gauges (`drive-simulation.vibe`), rear-view mirror occlusion & traffic-queue indicators, geodetic/corridor compass, and workshop service readiness (`rig_workshop.rs`).
              - *Poet Creative & Authoring Instruments*: Tool Chest brushes, CAD boolean/loft operators, timeline scrubbers, spectral audio mixers.
              - *Semantic & Jural Instruments (`qualia-core-db/src/semantic_instruments`)*: Executable human-rights agreements, Permissive Commons license deeds, SHACL *"Why?"* deontic gates, and bilateral micro-commons vs. personal wallet controls.
         2. **`Pane::OntologyAndGraph` (`Knowledge & Provenance Pane` — TimBL Tabulator Heritage)**:
            - Projects the selected subject's `.q42` (`NQuin48`) RDF/N3/SPARQL graph, taxonomic lineage (GBIF/ALA/BioPortal `PO:`/`UBERON:`/`FMA:`/`DOID:`), multi-identifier mappings, and contributor attribution chains (`REQ-CIVICS-001`..`005`).
         3. **`Pane::Chronicle` (`Bitemporal Chronicle & Replay Pane` — `.qar` + `session_journal`)**:
            - Projects the temporal history ($t_{\text{valid}}$ vs. $t_{\text{transaction}}$) of the active Construct, Manifold, or Activity—allowing time-scrubbing, event-sourced replay, *Evidence Act* `.qar` chain-of-custody verification, and branching a new Construct from any historical state.
         4. **`Pane::ActivityAndWorkflow` (`Activity & Quest/Task Pane`)**:
            - Projects ongoing, paused, and scheduled **`Activities`** (human field surveys, cooperative civics scenarios like `fruit-harvest` or `workshop-repair`, hypothesis runs, and background AI agent / `synth_jobs` workflows) as an interactive morphism DAG.
         5. **`Pane::CodeAndRepl` (`VibeScript & N3Logic Live REPL Pane`)**:
            - Projects the live `.vibe` script and `.n3` rule source governing the selected entity, Manifold, or Activity for immediate zero-rebuild hot evaluation (`vibe::Engine`).
         6. **`Pane::MediaAndDocument` (`Poet Multi-Modal Content Pane`)**:
            - Projects Poet's rich document (`wordcraft`), spreadsheet/formula grid (`gridcraft`), vector diagram (`vectorcraft`), photographic/RAW (`photocraft`/`lightcraft`), audio/spectral (`soundcraft`), and sequence/film (`filmcraft`) views for the selected Container.
         7. **`Pane::DialogueAndCommons` (`Social, Cooperative & Agent Cooperation Pane`)**:
            - Projects people-led civics yarns (`community-conversation`), cooperative project deliberation, peer/agent messaging (`mcp_cooperate`), and shared stewardship annotations.
         8. **`Pane::DatasetsAndStrata` (`Dataset, Terrain Strata & Socioeconomic Layer Selector Pane`)**:
            - Controls **which empirical, statistical, geospatial, socioeconomic, and environmental datasets/layers are actively pulled, mounted, and projected** into the current Construct and Manifold (or compared across split Manifolds):
              - *Terrain, Geological & Soil Strata Layers (`.m64` / `geospatial_strata`)*: Toggle or blend DEM elevation contours, geological lithology/karst layers, 6-layer SLGA soil horizons (`0–5 cm` down to `100–200 cm`), catchment hydrology/watershed basins, and fire-history/fuel-load rasters.
              - *Socioeconomic, Demographic & Civics Statistical Datasets (`.q42` / CSV / SDMX / ABS / WellFair / SDG indicators)*: Select and overlay socioeconomic statistics, household/community wellbeing indicators (`C:\github\wellfair`), regional infrastructure access, cooperative project economics, land-use/tenure boundaries, and historical funding/contribution distributions (`REQ-CIVICS-001`..`005`).
              - *Biosphere, Phenology & Ecological Datasets*: Toggle GBIF/ALA species occurrence distributions, seasonal phenology layers (`EONT1` month `1..12`), habitat corridors, and BioPortal ontology mappings.
              - *Atmospheric, Spectral & Space-Weather Datasets (`.emf`)*: Select solar irradiance, geomagnetic/ionospheric forcing (`qualia-sim::space_weather`), wind/microclimate vectors, and acoustic propagation layers.
              - *Bookmark & Live Ingestion Selector (`synth_bookmarks` / `synth_jobs`)*: Allows the user to select from admitted local `.q42`/`.m64` vaults or pull/ingest bookmarked external SPARQL, GIS, REST, and CSV datasets (`kind=gis|rdf|sparql|csv|rest`) into the active Construct with explicit source provenance, uncertainty, and bitemporal validity timestamps!
         9. **`Pane::SocialWebAndBookmarks` (`Social Web / Linked-Data Bookmarks & Semantically Gated Group Layers Pane` — Historical W3C Web 3.0 "Social Web of Data")**:
            - Embodies the authentic W3C **Social Web / Web of Data** (the original pre-crypto meaning of Web 3.0: FOAF, WebID, Solid, WAC/ACP, Linked Data Notifications, and semantic social graphs), backed directly by `QualiaDB`'s **`shacl_credential_gate`**, **`deontic_govern`**, **`jural_correlate`**, **`values_check`**, and **`synth_bookmarks`**:
              - *Geospatial & Multi-Scale Semantic Bookmarks*: Bookmarks are not flat browser URL strings—they are **6-column `NQuin48` (`[S, P, O, G, T, M]`) semantic records** anchored to a specific **Construct**, **Manifold coordinate / 3D pose** (or geospatial bounding box / Hilbert key), **scale (`M0`..`M4`)**, **temporal validity window $T$**, and **ontological topic** (`kind=gis|rdf|sparql|csv|rest|place|specimen|activity`). Clicking a semantic bookmark flies directly to that Manifold coordinate/scale and mounts its linked dataset layers!
              - *Semantically Scoped Social-Group Visibility & Deontic Access Control (`shacl_credential_gate` + `deontic_govern`)*: In a shared or layered Construct, specific data layers, geospatial bookmarks, annotations, and sub-manifolds can be **semantically scoped to particular social groups, communities, roles, or relationships** via N3Logic and SHACL credential shapes—for example:
                - **Personal Sanctuary Scope**: Visible only to the natural person's own sanctuary identity (`get_did_info`).
                - **Family, Neighbourhood, or Local Field-Study Crew Scope**: Shared geospatial bookmarks (e.g., campsite caches, local harvest notes, rig maintenance logs) visible only to members holding the group's semantic relationship credential.
                - **Scientific / Ecological Custodian Scope**: Sensitive threatened-species nesting coordinates (e.g., *Corroboree Frog* or *Platypus* burrow sites) or sacred Indigenous cultural-heritage sanctuary layers (`CulturalHeritageSanctuary` in `specimen/loupe.rs`) that are automatically redacted or coarsened for general public visitors and revealed at full resolution **only** when `shacl_credential_gate` verifies an authorized ecological researcher or Traditional Custodian credential!
                - **Cooperative Project & Civics Committee Scope**: Shared treasury, work-packet, and community deliberation layers (`C:\github\cooperative-projects` / `C:\github\wellfair`) governed by explicit deontic rules and Permissive Commons agreements.

2. **How Legacy Old-Web (`https://` WWW) Fits Into This Without a Separate "Browser App" or Licensing Pollution**:
   - In this architecture, the Old Web (`https://` / `http://` HTML/CSS/JS) is simply a **2D Legacy-Web Projection Manifold (`OldWebManifold`)** opened directly in `webizen-os-shell`'s Manifold Strip whenever needed!
   - **Zero Licensing Pollution (`CC BY-NC-ND 4.0` vs. `MPL-2.0`)**:
     - The `webizen-os-shell` process itself is **100% `CC BY-NC-ND 4.0`** (Aether Native + Etalon + QualiaDB + VibeScript). Every native **Construct Manifold**, **Nested Scale Manifold**, **Poet Content Container Manifold**, and **Civics/Commons Manifold** runs **directly in-process** on the shared Etalon GPU device with **zero Servo / MPL-2.0 code linked**.
     - When the user opens an **`OldWebManifold` (`https://...`)** in the OS-Shell Manifold Strip, `webizen-os-shell` uses Aether's **`aether-chora-client`** ([`C:\github\Aether\packages\chora-client`](file:///c:/github/Aether/packages/chora-client/src/lib.rs), `CC BY-NC-ND 4.0`) and **`aether-chora-bridge-protocol`** ([`C:\github\Aether\packages\chora-bridge-protocol`](file:///c:/github/Aether/packages/chora-bridge-protocol/src/lib.rs), `CC BY-NC-ND 4.0`) to spawn the separate **`webizen-www-engine` worker binary** (built from `C:\github\chora` under `MPL-2.0`) as an **isolated child process over a parent-owned pipe**, streaming copied `RGBA8` frames (`FrameMailbox`) into that Manifold's viewport and forwarding route-stamped input (`WirePointerEvent`).

---

## Architecture: The `webizen-os-shell` Manifold Host

```mermaid
flowchart TB
  subgraph Shell["webizen-os-shell Process (CC BY-NC-ND 4.0 — Aether Native + Etalon + QualiaDB + VibeScript)"]
    TopBar["OS-Shell Construct Bar & Active Manifold Strip (Not Browser 'Tabs')\n[Construct: Cotter Biosphere ▾]  |  ◈ M1/M2: Catchment Clearing  |  ◈ M4: Spotted Gum Stomatal Manifold  |  ◈ Poet: Workshop Containers  |  ◈ WWW: BioPortal (Sandboxed)  |  [+ Unfurl Manifold]"]
    
    subgraph ManifoldHost["OS-Shell Manifold Host (Single, Split-Docked, or Nested Manifolds)"]
      direction LR
      subgraph M_World["Active Manifold 1: Spatial World Manifold (qualia://construct/.../manifold/M2)"]
        WCC["WorldCanvasCore + QualiaPortal (Direct Etalon GPU Surface)\nRecursively Traversable: M0 Cosmos <-> M1 GIS Catchment <-> M2 Clearing/Vehicle <-> M3 Organism <-> M4 Cellular/L6"]
      end

      subgraph M_Sub["Active Manifold 2: Unfurled Sub-Manifold or Hypothesis Comparison Manifold"]
        Loupe["Parallel Coupled Manifold Viewport\n(e.g. M4 Cellular Histology Loupe OR Counterfactual Fire/Hydrology Hypothesis Construct)"]
      end

      subgraph M_Poet["Active Manifold 3: Poet Content Container Manifold (qualia://poet/...)"]
        Poet["Poet Tool Chest & Content Containers (IntentBus)\n(3D/CAD • .q42 Ontology Graph • .vibe REPL • Document/Grid/Audio/Timeline)"]
      end

      subgraph M_Www["Active Manifold 4: Old-Web (WWW) Projection Manifold (https://...)"]
        Client["OldWebManifold (aether-chora-client + FrameMailbox — CC BY-NC-ND 4.0)\nPaints Sandboxed 2D RGBA8 Surface Inside the OS-Shell Manifold Host"]
      end
    end

    QDB[("QualiaDB Foundation & Sanctuary Vault\n(.q42 NQuin48 • .10d HOLO • .hmc • .m64 • .emf • .qap • .qar)")]
    TopBar --> ManifoldHost
    M_World & M_Sub & M_Poet <--> QDB
  end

  subgraph Worker["Isolated Child Process (MPL-2.0 — Built from C:\\github\\chora / webizen-WWW-engine)"]
    Servo["webizen-www-engine Worker\n(Servo HTML/CSS Layout + SpiderMonkey JS + Etalon WebGPU Backend)"]
  end

  Client <==>|"Parent-Owned Pipe (aether-chora-bridge-protocol)\nControlEnvelope / WirePointerEvent / Copied RGBA8 Frame"| Servo
```

---

## Why *Manifolds* Are Far More Powerful Than Either "Type Buttons" or Legacy "Browser Tabs"

1. **From Fixed Singleton "Types" to Unfurling Parallel & Nested *Manifolds***:
   - Right now, `webizen-website` and `webizen-os-shell` navigate primarily by **singleton Type/Mode buttons** (*Place*, *Species*, *Anatomy*, *Tour*, *Drive*, *Character*): clicking one mode replaces the viewport, so you cannot keep multiple contexts open or compare across scales and hypotheses.
   - When the OS-Shell organizes navigation around **Manifolds**:
     - **In-Place Nested Traversal (`Manifold` $\to$ `Sub-Manifold`)**: You can dive from the Regional Catchment Manifold (`M1`) into the Campsite Clearing (`M2`), step out of your vehicle (`E`), inspect a *Corymbia maculata* tree (`M3`), and peel open its 6-layer vascular bark wedge or stomatal guard-cell cavity (`M4`) along a continuous **Manifold Breadcrumb Chain**.
     - **Unfurling a Sub-Manifold into the OS-Shell Manifold Strip**: At any node in the breadcrumb chain (or on any 3D entity in the world), clicking **"Unfurl as Parallel Manifold"** branches that sub-manifold into the OS-Shell's top **Manifold Strip** (or docks it side-by-side). Now you can keep *Manifold A* parked at the `M2` Catchment Clearing while *Manifold B* orbits the `M4` Foliar Stomatal Cellular Manifold, *Manifold C* runs a counterfactual *Fire Ecology Hypothesis* over the valley, and *Manifold D* opens the subject's **Poet Content Containers** (`.vibe` script, `.q42` ontology graph, CAD assembly, or research document)!
2. **Legacy WWW Pages Treated as Sandboxed 2D Projection Manifolds (`OldWebManifold`)**:
   - Instead of launching a separate "Web Browser App", typing or following an `https://` link in `webizen-os-shell` opens an **`OldWebManifold`** right in the Manifold Strip, badged as **`2D Legacy WWW (Sandboxed Worker)`**.
   - Because it is isolated across `aether-chora-bridge-protocol` in the separate `webizen-www-engine` (`MPL-2.0`) child process:
     - **`webizen-os-shell` stays 100% `CC BY-NC-ND 4.0`** (zero MPL-2.0 dependencies).
     - The user can view an external scientific paper, BioPortal ontology, or public GIS portal in an `OldWebManifold` docked right beside their 3D Construct Manifold, and click **"Ingest into Construct / Sanctuary"** to validate licensing (`source-asset-licensing.n3`), stamp `.qar` bitemporal provenance, compile `.q42` / `.10d` (`HOLO` `0x0306`), and immediately project that knowledge or 3D asset into their active Construct Manifold!

---

## Specific Engineering Tasks for Grok (`NAV-APP-01`..`03`)

### Task `NAV-APP-01`: Close the `E0` Licensing Leak by Moving `chora-worker` Into `C:\github\chora` (`webizen-WWW-engine`)
- **Problem**: As noted in [`Aether/AGENTS.md`](file:///c:/github/Aether/AGENTS.md), [`C:\github\Aether\packages\chora-worker`](file:///c:/github/Aether/packages/chora-worker/Cargo.toml) currently sits inside the `CC BY-NC-ND 4.0` Aether repository while declaring a Cargo path dependency on `C:\github\chora` (`servo`, `MPL-2.0`).
- **Fix**:
  1. Move the worker binary target (`chora-worker` / `webizen-www-worker`) into the `C:\github\chora` (`webizen-WWW-engine`) workspace under `MPL-2.0`.
  2. Keep [`packages/chora-bridge-protocol`](file:///c:/github/Aether/packages/chora-bridge-protocol/src/lib.rs) and [`packages/chora-client`](file:///c:/github/Aether/packages/chora-client/src/lib.rs) in `C:\github\Aether` under `CC BY-NC-ND 4.0`.
  3. Verify with `cargo tree` in `Aether`, `webizen-os-shell`, `QualiaDB`, `Poet`, `Ecopunk`, and `webizen-website` that **zero crates in any `CC BY-NC-ND 4.0` workspace depend on `servo` or any `MPL-2.0` crate from `C:\github\chora`**.

### Task `NAV-APP-02`: Upgrade `webizen-os-shell` Into a Multi-Manifold Host (Replacing Singleton Stage-Type Switching)
- In `webizen-os-shell` (built on [`C:\github\Aether\packages\native`](file:///c:/github/Aether/packages/native/Cargo.toml), `qualia-app-contract`, and [`packages/chora-client`](file:///c:/github/Aether/packages/chora-client/src/lib.rs)):
  1. Replace singleton Stage-Type switching in `stage_host.rs` with a **`ManifoldHost`** that manages multiple concurrent, nestable, and split-dockable **`ShellManifold`** instances across the top **OS-Shell Construct & Manifold Bar**:
     - **Construct Selector & Fork Control**: Select or fork the active top-level `Construct` (*Empirical Baseline*, *Hypothesis Simulation*, *Social Commons*, *Personal Sanctuary*, *Creative/Fantasy*).
     - **Active Manifold Strip**: Displays all currently open parallel Manifolds (`◈ M1/M2: Catchment Clearing`, `◈ M4: Foliar Stomata`, `◈ Poet: Workshop Containers`, `◈ WWW: External Source`), plus an **`[+ Unfurl Manifold]`** action.
     - **Nested Manifold Breadcrumb Trail**: Shows the recursive nesting path (`M0 Cosmos` $\to$ `M1 GIS Catchment` $\to$ `M2 Place/Vehicle` $\to$ `M3 Organism` $\to$ `M4 Cellular/L6`) inside the focused Manifold, allowing any node in the chain to be traversed in-place or unfurled into a parallel Manifold in the strip.
  2. Support four native Manifold projections inside `ManifoldHost`:
     - `ShellManifold::SpatialConstruct(WorldCanvasCore)` — mounts any nested scale manifold (`M0`..`M4`) of a Construct directly on the Etalon GPU surface (`QualiaPortal`).
     - `ShellManifold::PoetContainerHost(PoetWorkspaceSession)` — mounts Poet's Tool Chest and **Content Containers** (`.10d` CAD/anatomy, `.q42` ontology graph, `.vibe` script REPL, documents, spreadsheets/grids, audio, timelines) coupled to the Construct via `IntentBus`.
     - `ShellManifold::CivicsAndQap(QapSession)` — mounts cooperative civics scenarios (`CampaignSimulation`), SHACL *"Why?"* agreement gates, contribution ledgers, and `.qap` packages.
     - `ShellManifold::OldWebProjection(ChoraWorkerClient)` — mounts a legacy 2D WWW (`https://` / `http://`) surface directly inside the OS-Shell Manifold Host by communicating over `aether-chora-bridge-protocol` with the out-of-process `webizen-www-engine` (`MPL-2.0`) worker and painting its `FrameMailbox` `RGBA8` buffer.

### Task `NAV-APP-03`: Project the Exact Same `webizen-os-shell` Construct, Manifold, Activity & Instrument Pane Chrome in `webizen-website` (WASM)
- In `c:\github\webizen-website` (the harmonised WASM browser projection):
  1. Replace the competing singleton mode bars in [`index.html`](file:///c:/github/webizen-website/index.html) (`NAV-03`) with the unified **Webizen OS-Shell Bar & Instrument Pane**:
     - **Top-Level `Construct` Switcher** (*Empirical Baseline*, *Hypothesis Simulation*, *Social Commons*, *Personal Sanctuary*, *Creative/Fantasy*)
     - **Active `Manifold` Strip** (allowing visitors to unfurl and switch between parallel Manifolds—or dock them side-by-side—with nested **Manifolds in Manifolds** and **Containers in Manifolds**)
     - **Active `Activity` & `Chronicle` Tracker** (showing the current temporal task/workflow, its constituent steps/morphisms, and a bitemporal timeline scrubber)
     - **Contextual `Instrument Pane`** (replacing legacy "dashboards": houses the active scientific/GIS/spectral/vehicle instruments, scale/loupe controls, and `qualia-core-db::semantic_instruments` SHACL *"Why?"* agreement & provenance instruments)

### Task `NAV-APP-04`: Model `Activities` and the Shape-Driven `Pane` Registry (`Pane::Instrument`, `Pane::OntologyAndGraph`, `Pane::Chronicle`, `Pane::ActivityAndWorkflow`, `Pane::CodeAndRepl`, `Pane::MediaAndDocument`, `Pane::DialogueAndCommons`) in `WorldCanvasCore` & `webizen-os-shell`
- To make the category-theoretic and ontological structure complete across both `webizen-os-shell` and the `webizen-website` WASM projection:
  1. **`Activity` Engine (`ActivityDescriptor`, `ActivityState`, `ActivityGraph`)**:
     - Represent every task, mission, scientific workflow, field survey, civics scenario (`community-conversation`, `fruit-harvest`, `workshop-repair`, `shared-meal`, `housekeeping-practice`), and Poet authoring session as a composable **`Activity`** (and sub-activities) with explicit temporal bounds $T = [t_{\text{start}}, t_{\text{end}}]$, domain/codomain **Manifolds & Containers**, active **Morphisms** (`capability.invoke` / `.vibe` transitions), and SHACL precondition/postcondition gates.
     - Allow the user to pause, resume, fork, or inspect any **Activity** across multiple Manifolds.
  2. **Shape-Driven `Pane` Registry (`PaneRegistry`, `PaneKind`, with `Pane::Instrument` as a First-Class Sub-Category)**:
     - Follow TimBL's Solid/Tabulator **Panes** architecture upgraded to `.q42` (`NQuin48`) + `ShEx` / `SHACL` shapes: when any subject, Container, Manifold, or Activity is focused, the **`PaneRegistry`** queries its ontological types/shapes and offers all matching **`Panes`**:
       - **`Pane::Instrument`** (*Instrument Pane* — replacing legacy "dashboards": mounts scientific/optical/`.emf`/GIS/vehicle telemetry instruments, Poet creative instruments, and `qualia-core-db/src/semantic_instruments` jural/SHACL agreement instruments)
       - **`Pane::OntologyAndGraph`** (`.q42` `NQuin48` knowledge, BioPortal taxonomy, and contributor provenance graph)
       - **`Pane::Chronicle`** (bitemporal `.qar` + `session_journal` timeline scrubber & replay)
       - **`Pane::ActivityAndWorkflow`** (temporal task/morphism DAG & step progression)
       - **`Pane::CodeAndRepl`** (live `.vibe` and `.n3` hot-reload editor)
       - **`Pane::MediaAndDocument`** (Poet document, spreadsheet grid, vector, photo/RAW, audio, and sequence surfaces)
       - **`Pane::DialogueAndCommons`** (cooperative civics conversation, stewardship notes, and agent cooperation)
       - **`Pane::DatasetsAndStrata`** (multi-layer dataset selector & blending controller for pulling and toggling socioeconomic stats, WellFair/SDG indicators, terrain/geology/6-layer SLGA soil strata `.m64`, hydrology, biosphere occurrence datasets, `.emf` space-weather/climate layers, and `synth_bookmarks` GIS/SPARQL/CSV sources)
       - **`Pane::SocialWebAndBookmarks`** (authentic W3C Social Web / Web of Data layer: geospatial & multi-scale **Semantic Bookmarks** plus **semantically gated social-group layers** enforced by `shacl_credential_gate`, `deontic_govern`, and `values_check`—scoping visibility across Personal Sanctuary, Local Group/Crew, Ecological/Cultural-Heritage Custodians, Cooperative Committees, and the Public Commons)

