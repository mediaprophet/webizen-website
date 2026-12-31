/* tslint:disable */
/* eslint-disable */

/**
 * Browser canvas HUD. Place its transparent canvas above the Portal canvas.
 * Coordinates are in canvas pixels, independent of CSS scaling.
 */
export class QualiaHud {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Move focus between enabled buttons and return the focused action ID.
     */
    focus_next(reverse: boolean): string;
    /**
     * Focused HUD action.
     */
    focused_action(): string;
    /**
     * Return an action ID for a button under the pointer, in canvas pixels.
     */
    hit_test(x: number, y: number): string;
    layout_items_flex(viewport_w: number, viewport_h: number): void;
    /**
     * Creates `QualiaHud` with the given state.
     */
    constructor(canvas: HTMLCanvasElement);
    /**
     * Repaint the current document. Uses no Rust heap allocations.
     */
    paint(): void;
    /**
     * Sets `camera_near_plane`.
     */
    set_camera_near_plane(near: number): void;
    /**
     * Use the same orbit camera as Portal to project world markers into HUD pixels.
     */
    set_camera_target(yaw: number, pitch: number, zoom: number, x: number, y: number, z: number): void;
    /**
     * Solves flex layout for all HUD items using the Etalon 2D vector HUD layout engine.
     * Updates position and dimensions for auto-sized items (`w == 0.0` or `h == 0.0`).
     * Replace the presentation document directly from binary W3C CBOR-LD (`0xD9 0x0501`).
     */
    set_document_cbor_ld(bytes: Uint8Array): void;
    /**
     * Replace the presentation document. Bounds and size are checked before adoption.
     */
    set_document_json(json: string): void;
}

/**
 * Portal tier: 0 = CPU canvas2d fallback, 1 = tensor projection, 2 = WebGPU ambient.
 */
export class QualiaPortal {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Whether the U3 AcousticPlane is effectively on — user flag AND
     * the operational-mode gate (off in Reserve).
     */
    acoustic_enabled(): boolean;
    /**
     * SharedArrayBuffer byte length for zero-copy U3 handoff (requires COOP/COEP).
     */
    acoustic_sab_byte_length(): number;
    /**
     * Serialized `AcousticUniform` bytes for AudioWorklet `SharedArrayBuffer` handoff.
     */
    acoustic_uniform_bytes(): Uint8Array;
    /**
     * Phenomenal U3 float uniform count (18 scalars + 64 preview bins).
     */
    acoustic_uniform_float_count(): number;
    /**
     * Flat `f32` uniform for AudioWorklet message port (18 scalars + 64 preview bins).
     */
    acoustic_uniform_floats(): Float32Array;
    /**
     * JS-facing incremental slot admission over a sealed `.10d` asset payload.
     */
    add_asset_slot_js(slot_id: string, encoded_10d: Uint8Array, r: number, g: number, b: number, a: number, lod_level: number): any;
    /**
     * Ambient light intensity.
     */
    ambient_intensity(): number;
    /**
     * Phase 2 — drive the loaded mesh artefact with a kinematic joint (visible physics). `kind` is
     * `"prismatic"` (slide) or anything else = `"revolute"` (spin); `(ax,ay,az)` is the axis
     * (normalised here; defaults to +Y if zero); `rate` is rad/s (revolute) or units/s (prismatic).
     */
    animate_artefact(kind: string, ax: number, ay: number, az: number, rate: number): void;
    /**
     * Serializes current animation state to JSON.
     */
    animation_snapshot_json(): string;
    /**
     * Atomically apply an Anvil `H0..=H6MultiDisplay` (`0..=6`) runtime profile on `PortalGpu`,
     * governing SVT atlas budgets, meshlet error thresholds, GI ladder (`H0H1IblOnly` vs `DDGI` vs
     * `SurfelBvh`), SSR, CSM shadow cascade count, AO, 3D froxel volumetric fog (`None` on `H0`/`H1`),
     * and TAA/CAS. Returns `true` when applied on an active `PortalGpu` backend.
     */
    apply_anvil_runtime_tier(tier_u8: number): boolean;
    /**
     * Phase 2 — whether the artefact's proposed motion is currently being refused (clamped).
     */
    artefact_refused(): boolean;
    /**
     * Bind an admitted branch to its Etalon aeroelastic wind oscillator.
     */
    bind_hmc_aeroelastic_wind(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Bind a Q42/M64 serial hinge chain rooted at `actor_group_iri` on the
     * resident skin's first frame, whose chain pose must agree with bind.
     * Joint IRIs are JSON strings in Q42 slot order.
     * The solver waits for a base-frame metre target before its first step.
     */
    bind_hmc_dca_chain(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string, joint_iris_json: string): number;
    /**
     * Run one Q42 `MuscleRecruitment` track targeting the admitted FEMC cage.
     * An optional verified N3 source derives the track's keyframes at setup.
     */
    bind_hmc_femc_macro(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string, rule_source?: string | null): void;
    /**
     * Bind a standalone quantized mesh's FEMC surface to an EONT-authorized
     * Q42 cage and its verified M64 rest vertices.
     */
    bind_hmc_femc_motion(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Bind fitted hydraulic nodes to resident skin joints or assembly leaves.
     * The node and edge arguments are JSON string arrays in Q42 slot order.
     */
    bind_hmc_hydraulic_motion(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string, node_iris_json: string, edge_iris_json: string): number;
    /**
     * Bind an admitted six-DOF hull to a single unit-scale IOVR leaf whose
     * authored rest pose agrees with the Q42 world pose in metres.
     */
    bind_hmc_marine_vehicle(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Start one Q42 and M64 torsional controller on the mounted actor.
     */
    bind_hmc_semantic_feedback(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Start an EONT-authorized public kinematic macro on the mounted actor.
     * Returns the number of bound rotation, morph-weight and blend-axis tracks.
     */
    bind_hmc_semantic_macro(hmc: Uint8Array, asset_key: string, action_iri: string, context_iri: string, actor_group_iri: string): number;
    /**
     * Execute one strict N3 keyframe rule already present in the mounted Q42
     * semantic model's rule sources for `context_iri`.
     */
    bind_hmc_semantic_rule_macro(hmc: Uint8Array, asset_key: string, action_iri: string, context_iri: string, actor_group_iri: string, rule_source: string): number;
    /**
     * Cold-path Scene / Anatomy lifecycle receipt. Success requires a retained upload
     * and at least one presented renderer frame.
     */
    body_render_receipt(): any;
    /**
     * Phase 5 (affordability rail) — whether a device tier (`0`=Full, `1`=Eco, `2`=Reserve)
     * collapses a qapp's 3D scene to its 2D pane under the budget rule. Pure (no state change);
     * the qapp planner (`render::authoring`) uses the same `OperationalMode::supports_3d` source.
     */
    budget_collapses_3d(mode_code: number): boolean;
    /**
     * Camera orbit pitch (radians).
     */
    camera_pitch(): number;
    /**
     * Returns `9` `f32`s `[eye_x, eye_y, eye_z, fwd_x, fwd_y, fwd_z, up_x, up_y, up_z]`
     * reflecting the active 6-DOF quaternion pose (`pose_6dof`) or spherical orbit pose.
     */
    camera_pose_vectors(): Float32Array;
    /**
     * X of the camera look-at target.
     */
    camera_target_x(): number;
    /**
     * Y of the camera look-at target.
     */
    camera_target_y(): number;
    /**
     * Z of the camera look-at target.
     */
    camera_target_z(): number;
    /**
     * Camera orbit yaw (radians).
     */
    camera_yaw(): number;
    /**
     * Camera zoom (eye distance in world units).
     */
    camera_zoom(): number;
    /**
     * Clear the retained `.emf` companion field and restore the uncoloured appearance
     * of any currently mounted anatomy surface or cutaway.
     */
    clear_emf(): void;
    clear_hmc_semantic_motion(): void;
    clear_qac(): void;
    /**
     * Clears scene activities idle since `idle`.
     */
    clear_scene_activities(idle: bigint): void;
    /**
     * Clears all active clustered local/spot scene lights.
     */
    clear_scene_lights(): void;
    /**
     * Wavefunction collapse — set node `q` to 0 in the resident session manifold.
     */
    collapse_node_q(index: number): void;
    /**
     * Compact ABI-v2 records by stable visible indices into caller-owned bytes, preserving IDs.
     */
    compact_mesh_instance_records(source_records: Uint8Array, visible_indices: Uint32Array, compacted_output: Uint8Array): number;
    /**
     * Complete a host recovery attempt. The host reports `webgpu`, `webgl2`,
     * or `canvas2d`; recovered GPU backends re-upload the retained reduced
     * mesh and full semantic tensor on the next frame.
     */
    complete_graphics_recovery(backend: string): void;
    configure_correlated_wind(dir_x: number, dir_z: number, speed_mps: number, gust_strength: number, time_s: number): void;
    configure_meshlet_dag_lod(enabled: boolean, max_error_px: number): void;
    configure_structural_cohort_deform(enabled: boolean): void;
    configure_volumetric_fog(density: number, height_falloff: number, scattering_albedo: number, anisotropy_g: number): void;
    /**
     * Pending ICP commands in the SPSC ring.
     */
    control_pending(): number;
    /**
     * Allocate zeroed acoustic SAB with Q3AS header.
     */
    create_acoustic_sab(): SharedArrayBuffer;
    /**
     * Select visible source instances without allocating. Bounds use three floats per record,
     * transforms use 16 column-major floats, and the view-projection matrix uses 16 floats.
     * Invalid bounds fail open; returned indices preserve source order.
     */
    cull_mesh_instance_indices(bounds_min: Float32Array, bounds_max: Float32Array, transforms_column_major: Float32Array, view_projection_column_major: Float32Array, visible_indices: Uint32Array): number;
    /**
     * Observable sky / water / mesh occupancy and GLES unpack counters.
     * Cold diagnostic path only (host receipt cadence). HAL counters on the
     * render submit path are atomics.
     */
    debug_scene_snapshot(): any;
    /**
     * Phase 2 — visible **deterministic refusal**: slide the artefact along +X (prismatic joint)
     * into a world bound; the admission gate refuses poses that would leave the bound, so the
     * artefact deterministically halts at the wall instead of passing through.
     */
    demo_artefact_refusal(): void;
    /**
     * Drain up to `max` control commands and apply to this portal. Returns count applied.
     */
    drain_control_commands(max: number): number;
    /**
     * Drain pending sonic tokens into a JS `BigUint64Array` or `Array` of token raw values.
     */
    drain_sonic_tokens(max: number): any;
    /**
     * Field residency: 0 empty, 1 pending WebGPU, 2 uploaded, 3 unavailable.
     * Upload is not a claim that a browser frame has presented field pixels.
     */
    emf_display_state(): number;
    /**
     * Spatially encode a JSON scene, upload the resulting tensor
     * buffer, and return the parsed scene record.
     */
    encode_geometry(json: string): any;
    /**
     * Standpoint epistemic-quality scalar ∈ [0, 1].
     */
    epistemic_q(): number;
    /**
     * Dedicated GPU worker recovery session generation.
     */
    etalon_session_generation(): number;
    /**
     * Operational transport mode for dedicated WebWorker IPC.
     */
    etalon_transport_mode(): string;
    /**
     * Dedicated GPU worker steward lifecycle state (0=Initializing, 1=Ready, 2=Running, 3=Suspended, 4=Terminated).
     */
    etalon_worker_state(): number;
    /**
     * Evicts unpinned LRU slots until at least `target_bytes` are freed, physically dropping
     * their GPU/WebGL2 buffers; returns real bytes freed (`ENF-08`).
     */
    evict_lru_slots(target_bytes: bigint): bigint;
    /**
     * JS-facing LRU eviction accepting `f64` byte target and returning evicted slot count (`u32`).
     */
    evict_lru_slots_js(target_bytes: number): number;
    /**
     * Evicts all resident GPU textures matching `sha256_hex` (`64`-char hex digest) from WebGPU
     * and/or WebGL2 and releases their VRAM reservations. Returns `true` if at least one resident
     * texture was evicted.
     */
    evict_texture(sha256_hex: string): boolean;
    /**
     * Configured compensation in stops (EV), including while GPU rendering is unavailable.
     */
    exposure_compensation(): number;
    /**
     * True while an active WebGPU or WebGL2 path applies scene exposure and the SDR transform.
     */
    exposure_transform_available(): boolean;
    /**
     * Poll completed GPU timestamps without blocking. Call at diagnostic cadence, not per frame.
     */
    gpu_pass_timings(): any;
    /**
     * The last hardware backend refused even reduced geometry. The host must
     * replace the context-bound canvas and settle on Canvas2D for this scene.
     */
    graphics_recovery_canvas_only(): boolean;
    /**
     * True when the browser host must replace the context-bound canvas and
     * recreate a renderer before ticking this portal again.
     */
    graphics_recovery_requested(): boolean;
    /**
     * True only while the HDR bloom composite path is active.
     */
    hdr_exposure_available(): boolean;
    /**
     * Compatibility alias for hosts using the original HDR-specific API name.
     */
    hdr_exposure_compensation(): number;
    /**
     * True when the active WebGPU or WebGL2 scene target preserves radiance above SDR white.
     */
    hdr_scene_available(): boolean;
    /**
     * Metre residuals from the last solved frame for the current pair,
     * ordered as primary IK, primary tracking, secondary IK, secondary tracking.
     * Returns an empty array until a paired frame is solved.
     */
    hmc_dca_pair_residuals(): Float64Array;
    /**
     * Packed `[angle radians, angular velocity rad/s]` pairs in joint slot order.
     */
    hmc_dca_state(): Float64Array;
    /**
     * Last solved `[minimum determinant, maximum determinant, enthesis drift in m]`.
     * Returns an empty array before the first solved frame.
     */
    hmc_femc_frame(): Float64Array;
    /**
     * Packed `[flow m³/s, wall shear Pa, conductance fraction]` triples in
     * Q42 edge slot order. Returns an empty array until the first solved frame.
     */
    hmc_hydraulic_edges(): Float64Array;
    /**
     * Pressure readings in Pa, in the supplied Q42 node slot order.
     */
    hmc_hydraulic_pressures(): Float64Array;
    /**
     * Last solved sample in order: time, wxyz rotor, xyz metres, xyz m/s,
     * body-local xyz rad/s, submerged m³, buoyancy N, propulsive W.
     * Returns an empty array until the first solved frame.
     */
    hmc_marine_state(): Float64Array;
    /**
     * Screen-space name chips for in-field labels. Ingest/JS receipt may allocate.
     */
    holograph_label_overlays(canvas_w: number, canvas_h: number): any;
    /**
     * Inspect physical interpretation and original PCM without applying a
     * display or listening conversion. Exact clock integers remain in metadata_tlv_le.
     */
    inspect_emf(bytes: Uint8Array): any;
    inspect_qac(bytes: Uint8Array): any;
    /**
     * Drop accumulated temporal history (e.g. after a camera cut or
     * scene swap) so the next frame isn't ghosted.
     */
    invalidate_temporal_history(): void;
    /**
     * Returns `true` strictly when Reverse-Z infinite far-plane projection is genuinely active on
     * the bound hardware backend (WebGPU, or WebGL2 with `EXT_clip_control` `ZERO_TO_ONE_EXT`).
     * Never returns `true` when `EXT_clip_control` is absent or no hardware backend is bound.
     */
    is_reverse_z_infinite(): boolean;
    /**
     * The most recently parsed scene payload, if any.
     */
    last_parsed(): any | undefined;
    /**
     * P9.2 — Load a `.10d` container asset: parse the section table, extract
     * the QuantizedMesh, optional SurfaceReading (per-vertex colour), optional
     * UV01, optional MAT3/MAT4, Tensor10DNodes (provenance), and mesh frames;
     * upload to the GPU. Texture bytes stay in HMC/deps (`load_texture_encoded`).
     *
     * **Governance fail-closed:** if the header carries
     * `FLAG_DEFAULT_DISPOSITION_REFUSE` (bit 0) and no attestation section is
     * present, the mesh is loaded for display but `description` marks it as
     * governance-refused — not citable as provenance until attested.
     *
     * Returns a JS object `{ vertex_count, triangle_count, provenance_mu, tier }`.
     * Pass `true` for a registered authored exterior. Section planes always
     * evaluate the signed-distance field from the same bytes.
     */
    load_10d(bytes: Uint8Array, prefer_authored_exterior?: boolean | null): any;
    /**
     * S5.1 colour-by-load — like [`load_10d`] but paints the whole organ mesh a single uniform linear
     * RGBA. The host resolves each organ's body-system percept
     * (`qualia-client-core … AnatomyViewReport::paint_organs`) and passes that system's σ-derived colour
     * (`OrganPercept.percept.rgba`) here, so the 3D body is coloured by accumulated burden. Same
     * governance fail-closed as `load_10d`. (Deliberately parallels `load_10d` rather than sharing a
     * refactored helper: the portal path is wasm+GPU-only and not runtime-testable here, so the proven
     * `load_10d` is left untouched — unify them in the browser-test pass when the anatomy GLBs land.)
     */
    load_10d_colored(bytes: Uint8Array, r: number, g: number, b: number, a: number): any;
    /**
     * Load a multi-asset scene: `Array<{bytes: .10d, r,g,b,a, id?}>` (QG-20).
     * General scene asset loader for environment/game scenes, town layouts,
     * vehicles, and user props.
     */
    load_assets_colored(assets: Array<any>): any;
    /**
     * S5.8 (web) — load the whole body directly from a `.hmc` **anatomy pack**
     * bundle (see [`crate::bundle`]). Parses the bundle with the *shared* Rust
     * reader (the same code the native host uses — "one reader, both channels"),
     * reads each organ's sealed `.10d` plus its
     * [`AnatomyOrganMeta`](crate::render::anatomy_pack::AnatomyOrganMeta) (system
     * colour + anatomical position), and hands them to
     * [`Self::load_body_organs_colored`]. This is the pure-web render path — no
     * Tauri host / `webizen://` needed: the browser fetches one `.hmc` file and
     * renders the real body. Returns the same `{organs_loaded, organs_refused,
     * total_triangles}` summary.
     */
    load_body_from_qualia_bundle(bytes: Uint8Array): any;
    /**
     * Like [`Self::load_body_from_qualia_bundle`] but honours the **mixer's per-body-system
     * channels**: `system_levels` is a JS object `{ <system_id>: <level 0..1> }`. An organ whose
     * system level is ≤ 0 is omitted (muted); levels in `(0, 1)` promote the layer's materials to
     * `OpacityMode::Blend` so both WebGPU (`mesh_pipeline_blend`) and WebGL2 render translucent
     * outer layers (such as skin) in a read-only-depth alpha pass over opaque internal organs.
     * An absent/empty map shows every system at full opacity.
     *
     * Decodes organs **in Rust** from the pack buffer — no per-organ JS `Uint8Array` materialisation.
     * That cut peak heap by ~1–2× pack size and is the phone-safe path.
     */
    load_body_from_qualia_bundle_mixed(bytes: Uint8Array, system_levels: any, disabled_parts: any): any;
    /**
     * Loads per-organ `.10d` meshes in one shared body coordinate space with zero asset-specific colour overrides.
     */
    load_body_organs_colored(organs: Array<any>): any;
    /**
     * Load a current typed field, retaining original bytes independently of display.
     * Rendering is a declared electric-field-magnitude derivative in local grid coordinates.
     */
    load_emf(bytes: Uint8Array): any;
    /**
     * Select a field explicitly when a recording contains several grids or streams.
     */
    load_emf_selected(bytes: Uint8Array, descriptor_id: number, frame_id: number, clock_id: number, stream_id: number): any;
    /**
     * Load a verified `.10d` asset or native leaf assembly from an HMC bundle.
     * Replaying the resident digest returns its receipt without another upload.
     */
    load_hmc_mesh(hmc_bytes: Uint8Array, asset_key: string): any;
    /**
     * Slice a verified HMC assembly in its authored metre frame. An empty
     * mask selects all SDFB leaves. Slots use terminal occurrence order and
     * the response includes their authored paths through the assembly.
     */
    load_hmc_section_cutaway(hmc: Uint8Array, assembly_key: string, plane_abcd: Float64Array, slab_thickness_m: number, leaf_slots: Uint32Array): any;
    /**
     * Parse a JSON scene payload, stash it as `last_parsed`, and
     * return the parsed record.
     */
    load_json_scene(json: string): any;
    /**
     * Parse a `.q42` (CBOR-LD) payload, stash it as `last_parsed`,
     * and return the parsed record.
     */
    load_q42(bytes: Uint8Array): any;
    /**
     * Admit and retain an explicitly selected actual PCM/STFT entry; no autoplay.
     */
    load_qac(bytes: Uint8Array, selected_entry: number): any;
    /**
     * Layout an RDF document as a holographic semantic graph and upload it to
     * the active theatre: WebGL2 (RGBA32F, required on mobile) or WebGPU (SSBO).
     *
     * `content_type` is a media type (`text/turtle`) or Qualia format id (`turtle`).
     * Scene construction uses the bundled cinema-graph.vibe (Qualia host Scene.*).
     * Returns `{ node_count, triple_count, truncated, backend, labels, layout }`.
     */
    load_rdf_graph(payload: Uint8Array, content_type: string): any;
    /**
     * UTF-8 RDF document helper for `load_rdf_graph`.
     */
    load_rdf_graph_text(payload: string, content_type: string): any;
    /**
     * Hot-edit theatre: evaluate `vibe_src` (`construct_theatre`) then pack GPU nodes.
     * Empty `vibe_src` uses the bundled cinema-graph.vibe.
     */
    load_rdf_graph_vibe(payload: string, content_type: string, vibe_src: string): any;
    /**
     * Generic scene asset alias for [`Self::load_assets_colored`] (QG-20).
     */
    load_scene_assets(assets: Array<any>): any;
    /**
     * Admit one content-addressed encoded texture for subsequent PBR mesh uploads.
     *
     * `role`: `0` = sRGB colour, `1` = linear tangent normal (`Rgba8Unorm`),
     * `2` = linear packed ORM (`Rgba8Unorm`), `3` = alpha-masked sRGB.
     * Never silently drops `role=1`/`role=2` or returns `Ok(false)` on unsupported KTX2.
     */
    load_texture_encoded(digest: Uint8Array, mime: string, role: number, cutoff: number, encoded: Uint8Array): boolean;
    /**
     * Returns the configured maximum texture dimension.
     */
    max_texture_dimension(): number;
    /**
     * Byte stride of the packed mesh-instance record ABI exposed by `set_mesh_instances`.
     */
    mesh_instance_record_stride(): number;
    /**
     * Version of the packed ABI accepted by `set_mesh_instances`.
     */
    mesh_instance_record_version(): number;
    /**
     * Mount a minimal qapp document into the DOM element `root_id`:
     * clears it, emits a header with the description line, and appends
     * the parsed scene (or a "load a scene first" hint).
     */
    mount_qapp(root_id: string): void;
    /**
     * Frame the camera on a tensor node (`Maps_to_node`).
     */
    navigate_to_node(index: number): void;
    constructor(canvas: HTMLCanvasElement);
    /**
     * Lightweight paint-free QAC container reader: no DOM canvas, WebGPU, or paint loop.
     */
    static new_qac_reader(): QualiaPortal;
    /**
     * Notify the portal that the browser fired `webglcontextlost` (or an external
     * surface teardown) on the active canvas so `PortalGpu` is dropped and rebuilt.
     */
    notify_graphics_context_lost(): boolean;
    /**
     * Select at pixel; returns index immediately on CPU fallback, else `-1` until next `tick`.
     */
    observe_node_at(x: number, y: number, canvas_w: number, canvas_h: number): number;
    /**
     * VRAM-ledger operational mode as its `u8` code
     * (0 = Full, 1 = Eco, 2 = Reserve).
     */
    operational_mode(): number;
    /**
     * Read a `.hmc` pack's **manifest** without rendering — the list of parts the UI builds its
     * dynamic system + part selectors from. Returns a JS array of `{ key, label, system, systems }`
     * (one per `.10d` entry), so the demo can offer per-system *and* per-part select/deselect driven by
     * what is actually in the loaded pack, not a hardcoded list. Read-only.
     */
    pack_manifest(bytes: Uint8Array): any;
    /**
     * Build the packed ABI from caller-owned column-major transforms and low/high ID words.
     * Output must hold `instance_count * mesh_instance_record_stride()` bytes.
     */
    pack_mesh_instance_records(transforms_column_major: Float32Array, semantic_id_words: Uint32Array, packed_output: Uint8Array): number;
    /**
     * Pick the nearest resource crystal at canvas pixels. `-1` on miss.
     */
    pick_holograph_at(x: number, y: number, canvas_w: number, canvas_h: number): number;
    /**
     * Returns selected tensor index, or `-1` if none / pick still pending.
     */
    poll_selected_node(): number;
    /**
     * A timed presentation cue from an accepted game event. This changes no
     * campaign facts; completed and pending cues survive scene replacement.
     */
    present_scene_activity(token: bigint, joint: bigint, clip: bigint, idle: bigint, duration: number, fade: number): number;
    /**
     * Phase 1.4 — the **2D view** of the resident manifold: each tensor node's `project(.., Plane2D)`
     * shadow as a flat `[x0,y0,x1,y1,...]` array (world units, ~[-1,1]). The 3D scene draws the same
     * nodes through the GPU projector (the `Volume3D` view); both are the *one* manifold projection
     * seen two ways (see `manifold_project`). JS paints this on the 2D companion canvas.
     */
    project_resident_plane2d(time: number): Float32Array;
    /**
     * Publish phenomenal uniform + pending sonic tokens into SAB.
     */
    publish_acoustic_sab(sab: SharedArrayBuffer): void;
    /**
     * Push a packed Interface Control Plane command (`PortalControlCommand` raw `u64`).
     */
    push_control_command(raw: bigint): boolean;
    /**
     * Push a raw `u64` sonic token onto the acoustic ring; `false`
     * when the ring is full.
     */
    push_sonic_token_raw(raw: bigint): boolean;
    /**
     * Integer Hz sample rate of the admitted `.qac` stream (`0` when no source is admitted).
     */
    qac_sample_rate_hz(): number;
    /**
     * Direct zero-JSON extraction of `f32` PCM samples (`Float32Array` across `wasm-bindgen`)
     * from the admitted `.qac` stream for WebAudio `AudioBuffer` playback.
     */
    qac_samples_f32(channel_id: string, max_samples: number, offset: number): Float32Array;
    /**
     * Exact little-endian bytes plus layout; decimal index avoids JS Number rounding.
     */
    qac_window(start_record_decimal: string, records: number, channel: number): any;
    /**
     * Non-blocking async GPU `16x16` (`1,024 B`) RGBA8 Harding flash-regulation readback poll.
     * Returns `None` cleanly when no GPU compute/readback frame is ready yet.
     */
    readback_harding_16x16_rgba8(): Uint8Array | undefined;
    /**
     * Returns truthful JSON reflecting applied realism-rig state and live GPU subsystem telemetry.
     */
    realism_rig_receipt_json(): string;
    register_svt_texture_slot(slot_id: string, width: number, height: number, mip_count: number): boolean;
    /**
     * JS-facing single-slot eviction with real GPU buffer drop.
     */
    remove_asset_slot_js(slot_id: string): boolean;
    /**
     * Draw the current EMF slice on a portal GPU canvas no larger than 1024²,
     * preserving the uploaded field's projection mode (`0` volumetric spectral +
     * Stokes when optical carrier/sigma data is present, `1` electric-magnitude
     * grayscale diagnostic when static). The receipt reports submission, the
     * actual active backend, applied projection mode, and selected field/frame/time.
     */
    render_emf_preview(amplitude_gain: number): any;
    /**
     * Draw the current EMF slice with an explicit projection mode (`0` volumetric
     * spectral + Stokes, `1` electric-magnitude grayscale diagnostic).
     */
    render_emf_preview_with_mode(amplitude_gain: number, projection_mode: number): any;
    /**
     * Returns structured `ResidencyMetrics` telemetry (`slots_added`, `slots_swapped`, `slots_evicted`, `resident_bytes`, `last_op_bytes_uploaded`).
     */
    residency_metrics_js(): any;
    /**
     * Resize the canvas backing store (and the GPU surface when
     * active), then repaint.
     */
    resize(canvas: HTMLCanvasElement, width: number, height: number): void;
    /**
     * Restores animation state from `json`.
     */
    restore_animation_snapshot_json(json: string): void;
    /**
     * Sample browser ambient telemetry (perf/memory probes) as JS.
     */
    sample_telemetry(): any;
    /**
     * Returns an attestation receipt of current animation state.
     */
    scene_animation_receipt(): any;
    /**
     * Generic scene alias for [`Self::body_render_receipt`] (QG-20).
     */
    scene_render_receipt(): any;
    /**
     * Unprojects viewport pixel `(px_x, px_y)` in `[0..width] x [0..height]` into a 6-float
     * world-space ray `[ox, oy, oz, dx, dy, dz]` using the active `Hor+` / 6-DOF `view_projection`.
     */
    screen_ray(px_x: number, px_y: number, width: number, height: number): Float32Array;
    /**
     * Whether the backend supports the SSAO pass at all.
     */
    screen_space_ao_available(): boolean;
    /**
     * Whether SSAO is currently enabled on the GPU backend
     * (`false` without an active GPU).
     */
    screen_space_ao_enabled(): boolean;
    /**
     * SSAO target height (0 without an active GPU pass).
     */
    screen_space_ao_height(): number;
    /**
     * SSAO target width (0 without an active GPU pass).
     */
    screen_space_ao_width(): number;
    /**
     * Resolve a canonical RDF IRI for the exact currently resident section tuple.
     * Returns an empty string if the tuple is outside the resident section.
     */
    section_iri_for_pick(instance_slot: number, semantic_id_hex: string, surface_region: number): string;
    /**
     * Invert an admitted IRI to one or more stable section pick tuples.
     */
    section_picks_for_iri(iri: string): any;
    /**
     * Seeks scene animation to `time`.
     */
    seek_scene_animation(time: number): void;
    /**
     * Spotlight a holographic resource (`-1` recedes the query light).
     */
    select_holograph_index(index: number): void;
    /**
     * Queue GPU picking at canvas pixel `(x, y)`. Result available after the next `tick`.
     */
    select_node_at(x: number, y: number, canvas_w: number, canvas_h: number): void;
    /**
     * Selects a skeletal clip on every actor matching `target_hash` by either root/skeleton
     * joint hash (`actor.root_joint_hash == target_hash` / `attachment` / `has_joint`) OR
     * asset/organ identifier hash (`actor.organ_id_hash == target_hash`).
     */
    select_scene_animation_clip(target_hash: bigint, clip_id: bigint, fade_seconds: number): number;
    /**
     * Queue the nearest visible pixel within a radius of 0 to 3 canvas pixels.
     * Region codes are 0 for uncut surface, 1 for cut tissue, and 2 for lumen.
     * Selection completes on a later tick and uses the existing pick accessors.
     */
    select_section_at(x: number, y: number, radius_px: number, surface_region: number): void;
    /**
     * Selected tensor-node index, or `-1` while none/pick pending.
     */
    selected_node_index(): number;
    /**
     * Canonical RDF IRI of the latest admitted section pick.
     */
    selected_section_pick_iri(): string;
    /**
     * Selected mesh semantic identity as hexadecimal, or an empty string while absent/pending.
     */
    selected_semantic_id(): string;
    /**
     * The latest mesh pick, including its source slot and two-bit surface region.
     * The semantic ID remains hexadecimal so JavaScript never truncates a u64.
     */
    selected_semantic_pick(): any;
    set_aces_filmic_enabled(enabled: boolean): void;
    /**
     * Enable or mute U3 AcousticPlane (automatically off in Reserve mode).
     */
    set_acoustic_enabled(enabled: boolean): void;
    /**
     * Enable/disable the **ambient particle field** — the mixer's "ambient" channel. Off by
     * default and opt-in: a plain mesh/anatomy view (or a game scene) keeps it off, and a
     * Tensor10D upload never forces it on. Hosts that want the tensor-node particle view
     * enable it explicitly.
     */
    set_ambient_enabled(on: boolean): void;
    /**
     * Sets reduced-motion accessibility flag.
     */
    set_animation_reduced_motion(reduced: boolean): void;
    /**
     * Toggle auto temporal smoothing; a change invalidates the
     * temporal history so the first frame isn't blended from stale data.
     */
    set_auto_temporal_enabled(enabled: boolean): void;
    /**
     * Replace the person-authored body fit. Pass JSON matching wellfare `BodyFit`.
     * Applied on the next `load_body_*` upload. Empty / invalid JSON resets to identity.
     */
    set_body_fit_json(json: string): void;
    /**
     * Orbit camera IPC from the UI shell (yaw/pitch in radians, zoom = eye distance).
     */
    set_camera(yaw: number, pitch: number, zoom: number): void;
    /**
     * Sets the camera far clip plane in metres (`>= 10.0`, default `250_000.0`).
     */
    set_camera_far_plane(far_m: number): void;
    /**
     * Sets vertical field-of-view in degrees (`Hor+` automatically enforces `>= 52°` horizontal
     * FOV whenever `aspect < 1.0`).
     */
    set_camera_fov(fov_y_deg: number): void;
    /**
     * Clamps `near_m` to `[0.01, 100_000.0]` metres and updates `CameraState.near_plane` and
     * `ExtendedCameraSettings` on both WebGPU and WebGL2.
     */
    set_camera_near_plane(near_m: number): void;
    /**
     * RTS camera pan IPC (moves look-at center point in world space).
     */
    set_camera_pan(target_x: number, target_y: number, target_z: number): void;
    /**
     * Sets an explicit 6-DOF camera pose `(eye, quat_xyzw)` with full roll/bank, vertical
     * `fov_y_deg`, and `near_m`. Cleared automatically if legacy `set_camera` / `set_camera_pan`
     * / `set_camera_target` is subsequently called.
     */
    set_camera_pose_6dof(eye_x: number, eye_y: number, eye_z: number, qx: number, qy: number, qz: number, qw: number, fov_y_deg: number, near_m: number): void;
    /**
     * Full camera placement (yaw, pitch, zoom, and world-space target center).
     */
    set_camera_target(yaw: number, pitch: number, zoom: number, target_x: number, target_y: number, target_z: number): void;
    /**
     * Configure viewport background / sky clear color (r, g, b, a in 0.0..1.0).
     */
    set_clear_color(r: number, g: number, b: number, a: number): void;
    /**
     * Set the display mode by name (`DisplayMode::from_str`;
     * unrecognised names fall back to its default).
     */
    set_display_mode(mode: string): void;
    set_emissive_bloom_strength(strength: number): void;
    /**
     * Upload packed IBL probe coefficients plus a fallback radiance
     * colour; `false`/error when the GPU backend can't take them.
     */
    set_environment_probe_data(packed_probes: Float32Array, fallback_radiance: Float32Array): boolean;
    /**
     * Configure manual exposure compensation in stops (EV), clamped to -8…+8.
     * The configured value is retained while the GPU output path is unavailable.
     */
    set_exposure_compensation(ev: number): boolean;
    set_gpu_pass_timing_enabled(enabled: boolean): void;
    /**
     * Modulates base terrain organ (`0 .. base_organ_index_end`) opacity (`[0.15, 1.0]`,
     * semi-translucent when `< 0.99`) for live Rhizosphere X-Ray ground cutaway on WebGPU & WebGL2.
     */
    set_ground_cutaway_opacity(opacity: number): void;
    /**
     * Compatibility alias for hosts using the original HDR-specific API name.
     */
    set_hdr_exposure_compensation(ev: number): boolean;
    /**
     * Select a single base-frame target in metres on the next playback frame.
     */
    set_hmc_dca_target(x_m: number, y_m: number, z_m: number): void;
    /**
     * Select two base-frame target points in metres, with the three primary
     * coordinates followed by the three secondary coordinates. The second
     * point must match the Q42-authored marker separation.
     */
    set_hmc_dca_target_pair(targets_m: Float64Array): void;
    /**
     * Set the persistent muscle activation fraction for the resident cage.
     */
    set_hmc_femc_activation(fraction: number): void;
    /**
     * Set persistent signed source flows in m³/s, one per admitted node.
     */
    set_hmc_hydraulic_sources(sources: Float64Array): void;
    /**
     * Set signed throttle and rudder fractions, each in `[-1,1]`.
     */
    set_hmc_marine_control(throttle: number, rudder: number): void;
    set_hmc_semantic_feedback_goal(radians: number): void;
    /**
     * Configure directional sun lighting (direction vector, sun intensity, and ambient intensity).
     */
    set_lighting(sun_x: number, sun_y: number, sun_z: number, sun_intensity: number, ambient_intensity: number): void;
    /**
     * Sets the maximum decoded/uploaded texture dimension for subsequent texture loads
     * (e.g. `4096` H6, `2048` H4–H5, `1024` H1–H3, `512` H0; default `4096`).
     */
    set_max_texture_dimension(max_dim: number): void;
    /**
     * Bind exact prototype triangle spans to disjoint native instance-record spans on WebGPU
     * (`PortalGpu`) or WebGL2 (`AnatomyWebGl2` hardware `drawElementsInstanced`).
     */
    set_mesh_instance_groups(abi_version: number, descriptors: Uint32Array, packed_records: Uint8Array): any;
    /**
     * Replace the current WebGPU mesh instance stream from caller-owned packed records.
     * Each 128-byte record is the native `GpuInstanceRecord` ABI: column-major world transform,
     * inverse-transpose normal frame, low/high `u32` semantic identity words, orientation sign,
     * and zero padding. Callers may compact by CPU visibility indices before passing this slice.
     */
    set_mesh_instances(abi_version: number, packed_records: Uint8Array): number;
    set_planar_reflection_enabled(enabled: boolean): void;
    /**
     * Apply an authored atmospheric sky preset:
     * - 0: Cyber-Dark / Deep Void
     * - 1: Daylight (clear sky, high warm sun, balanced ambient)
     * - 2: Sunset / Golden Hour (warm orange sky, low golden sun)
     * - 3: Night / Moonlight (dark indigo sky, cold moonlight)
     * Keep the next `load_body_*` upload in authored coordinates.
     * Anatomy stays false (orbit frame). A town scene sets this so the
     * camera and the mesh share one frame.
     */
    set_preserve_authored_frame(on: boolean): void;
    set_realism_techniques_active(count: number): void;
    /**
     * Enables or disables Reverse-Z infinite far-plane projection (`near -> 1.0`, `inf -> 0.0`,
     * `GreaterEqual` depth test, `0.0` depth clear) on WebGPU and on WebGL2 when `EXT_clip_control`
     * (`ZERO_TO_ONE_EXT`) is active.
     */
    set_reverse_z_infinite(enabled: boolean): void;
    /**
     * Uploads packed 12-float clustered local/spot lights (`[pos_x, pos_y, pos_z, range_m,
     * color_r, color_g, color_b, intensity, dir_x, dir_y, dir_z, cone_cos]`) for `cluster_light.wgsl`.
     */
    set_scene_lights_packed(lights_f32: Float32Array): void;
    /**
     * Tune SSAO kernel parameters (world-space radius, strength,
     * depth bias); forwarded to the GPU when active.
     */
    set_screen_space_ao(radius: number, strength: number, bias: number): void;
    /**
     * Enable the budgeted half-resolution screen-space AO pass when available.
     */
    set_screen_space_ao_enabled(enabled: boolean): void;
    /**
     * Set the SSAO per-pixel sample count.
     */
    set_screen_space_ao_sample_count(samples: number): void;
    /**
     * Cut a sealed SDFB .10d in authored metres. The first three values form
     * the normal; the fourth is the offset. A zero slab retains the negative
     * half-space, and a positive slab retains its centered finite thickness.
     */
    set_section_plane(sdfb_10d: Uint8Array, plane_abcd: Float64Array, slab_thickness_m: number, authored_tissue?: boolean | null): any;
    /**
     * Toggle the shadow pass on the GPU renderer when present.
     */
    set_shadows_enabled(enabled: boolean): void;
    /**
     * Select an authored sky preset index
     * (0 = deep void, 1 = daylight, 2 = sunset, 3 = moonlight).
     */
    set_sky_preset(preset: number): void;
    /**
     * JS-facing per-slot instance transform upload (JSON array of `SlotTransform`).
     */
    set_slot_instances_json(slot_id: string, transforms_json: string): void;
    set_spherical_cluster_normals(enabled: boolean): void;
    /**
     * Human-Centric observer standpoint IPC (independent of camera lens).
     *
     * `standpoint_class`: 0=spectator, 1=ephemeral, 2=identifier (DID), 3=vault.
     * `identifier_did`: empty for spectator/ephemeral; supply DID IRI to bind a verified
     * identifier. Vault standpoints require a sealed local data plane (not exposed here).
     */
    set_standpoint(standpoint_class: number, epistemic_q: number, t_slice: number, t_window: number, identifier_did: string): void;
    /**
     * Apply a flat `f32` telemetry sample block to the HUD model.
     */
    set_telemetry(floats: Float32Array): void;
    /**
     * Replace the standpoint temporal slice/window and push it to the
     * GPU when active.
     */
    set_temporal_slice(t_slice: number, t_window: number): void;
    /**
     * Show or hide semantic tensor nodes while retaining uploaded data for picking.
     */
    set_tensor_projection_enabled(on: boolean): void;
    set_two_sided_foliage_cutout(enabled: boolean): void;
    set_txvr_mip_hints_enabled(enabled: boolean): void;
    set_volumetric_fog_density(density: number): void;
    /**
     * Configures slope-driven cascade/waterfall acceleration and plunge-pool boil parameters.
     */
    set_water_cascade(cascade_gain: number, plunge_pool_y: number, plunge_pool_radius_m: number): void;
    set_water_caustics_enabled(enabled: boolean): void;
    /**
     * Sets explicit CASE-2 bio-geo-optical water constituents (`CDOM` tannin g/m³,
     * tripton clay/silt g/m³, chlorophyll mg/m³, dissolved air `[0..1]`, water
     * temperature °C, salinity PSU, and biogenic surface thin-film thickness nm).
     */
    set_water_constituents(cdom_tannin_g_m3: number, tripton_clay_g_m3: number, chlorophyll_mg_m3: number, dissolved_air: number, water_temp_c: number, salinity_psu: number, thin_film_nm: number): void;
    /**
     * Configures the EMF observer spectrum band (`0=PhotopicVisible`,
     * `1=RadioMicrowave`, `2=ThermalInfrared`, `3=UltravioletFluorescence`) and
     * Maxwell-Fresnel Stokes linear polarization analyzer on the water surface.
     */
    set_water_emf_band(band_id: number, stokes_polarizer_gain: number, analyzer_angle_rad: number): void;
    /**
     * Admits a canonical `Q42EMF64` v4 `.emf` water-optics field envelope (`fields/water-optics.emf`
     * inside `.hmc` water containers), verifying CRC-32C, `QUALIA-FIELD-INDEX-v1` BLAKE3 digest,
     * and brick payload integrity before coupling physical permittivity/conductivity into `water.wgsl`.
     */
    set_water_emf_envelope(emf_bytes: Uint8Array): number;
    /**
     * Replace the water surface mesh using world-space XYZ triples and triangle indices.
     */
    set_water_geometry(positions_xyz: Float32Array, indices: Uint32Array): boolean;
    /**
     * Replaces the bounded analytic river/coastal obstacle list (`<= 8` records of
     * `[center_x, crown_y, center_z, half_width_m, half_length_m, axis_x, axis_z, kind_id]`).
     */
    set_water_obstacles_packed(packed_f32x8: Float32Array): number;
    /**
     * Applies a named CASE-2 bio-geo-optical water environment profile
     * (`"eucalyptus_blackwater"`, `"alluvial_clay_flood"`, `"intact_armored_stream"`,
     * `"bioluminescent_surf"`, `"alpine_border_ice"`, `"monsoon_storm"`, or any
     * `AquaRegime` name) and returns the active `AquaRegime` id.
     */
    set_water_profile(profile: string): number;
    /**
     * Applies an `AquaRegime` preset by numeric id (`0=Auto`, `1=Creek`, `2=River`,
     * `3=RunningWater`, `4=RushingWater`, `5=Rapids`, `6=Waves`, `7=Ocean`,
     * `8=Surf`, `9=Underwater`) with an optional flow direction angle in radians.
     */
    set_water_regime(regime_id: number, flow_angle_rad?: number | null): void;
    /**
     * Applies an `AquaRegime` preset by canonical name (`"river"`, `"creek"`,
     * `"rapids"`, `"surf"`, `"ocean"`, `"underwater"`, etc.) and returns its `u32` id.
     */
    set_water_regime_named(regime: string, flow_angle_rad?: number | null): number;
    /**
     * Set water-surface appearance — RGBA colour, wave amplitude and
     * frequency, and mesh `quality` tier.
     */
    set_water_surface(r: number, g: number, b: number, alpha: number, wave_amplitude: number, wave_frequency: number, quality: number): void;
    /**
     * Replaces the bounded dynamic entity wake & radial splash emitters (`<= 7` records of
     * `[origin_x, origin_z, start_time_s, radius_m, vel_x, vel_z, amplitude_m, kind_id]`).
     */
    set_water_wakes_packed(packed_f32x8: Float32Array): number;
    /**
     * Configures raindrop capillary impact ripples and travelling wind-gust catspaws.
     */
    set_water_weather(rain_intensity: number, wind_speed_m_s: number, wind_gustiness: number, wind_angle_rad: number): void;
    /**
     * Set linear-light temperature/tint biases in stops, each bounded to -1…+1.
     * Temperature warms red while cooling blue; positive tint favours green.
     * The value is retained and replayed when a renderer is initialized or recovered.
     */
    set_white_balance(temperature_ev: number, tint_ev: number): boolean;
    set_wind_vertex_animation(enabled: boolean): void;
    /**
     * Returns a truthful JSON-compatible JS object describing the active Etalon WGSL
     * render passes (`mesh.wgsl` + botanical PROSPECT-D EMF/SGGX/wind, `water.wgsl` + Q42EMF64,
     * `sky.wgsl`, `sun_shadow.wgsl`, `ao_prepass.wgsl`, `temporal_resolve.wgsl`, `output_transform.wgsl`).
     */
    shader_pipeline_receipt(): any;
    /**
     * Whether the active backend supports the shadow pass.
     */
    shadows_available(): boolean;
    /**
     * Returns live JSON telemetry for GPU `SKL2` skinning reflecting actual active GPU uploads:
     * `{ "active": bool, "backend": "webgpu_ssbo" | "webgl2_rgba32f_texture", "palette_tex_dims": [u32; 2], "joint_count": usize, "cpu_fallback": bool }`.
     */
    skl2_gpu_skinning_telemetry_json(): string;
    /**
     * Number of sonic tokens currently queued in the SPSC ring.
     */
    sonic_token_pending(): number;
    /**
     * Spatially encode a JSON scene without uploading —
     * [`spatial_encode_wasm`] passthrough.
     */
    spatial_encode(json: string): any;
    /**
     * Current standpoint class (observer role code).
     */
    standpoint_class(): number;
    /**
     * Phase 2 — freeze the artefact (joint → identity, no world clamp).
     */
    stop_artefact_animation(): void;
    /**
     * Directional (sun) light intensity.
     */
    sun_intensity(): number;
    /**
     * JS-facing incremental LOD replacement for one slot.
     */
    swap_asset_lod_js(slot_id: string, encoded_10d: Uint8Array, r: number, g: number, b: number, a: number, lod_level: number): void;
    /**
     * Standpoint temporal-slice position ∈ [0, 1].
     */
    t_slice(): number;
    /**
     * Standpoint temporal-window width ∈ (0, 1].
     */
    t_window(): number;
    /**
     * Temporal-graphics execution receipt for honesty reporting.
     */
    temporal_graphics_receipt(): any;
    /**
     * Per-frame advance: device-loss check, scene animation, ICP
     * control drain (≤16), time/telemetry/acoustic updates, camera-fly
     * interpolation, then paint.
     */
    tick(canvas: HTMLCanvasElement, dt_ms: number): void;
    /**
     * Device tier — 0 = Canvas2D, 1 = WebGPU-capable, 2 = phenomenal
     * viewport (tensor upload confirmed).
     */
    tier(): number;
    /**
     * Updates sub-slice `[first_instance .. first_instance + count]` of the resident mesh instance
     * stream on WebGPU (`PortalGpu`) or WebGL2 (`AnatomyWebGl2`) without re-sending static
     * instances across WASM FFI.
     */
    update_mesh_instance_slice(first_instance: number, packed_records: Uint8Array): void;
    /**
     * Import a 3D mesh asset (OBJ / STL / GLB bytes) and render it as a solid surface (Phase 1.2).
     * The mesh is centred on its bounding-box centroid and scaled so its largest extent is ~1.6
     * units — fitting the orbit camera's default frame (eye at distance 3.5, looking at the origin)
     * — then uploaded to the GPU. `hint` is an optional lowercase extension ("obj"/"stl"/"glb");
     * empty = sniff from the bytes. Returns the triangle count (0 if the GPU path isn't active).
     */
    upload_mesh_asset(bytes: Uint8Array, hint: string): number;
    /**
     * Upload a packed tensor buffer: stores it, feeds the resident
     * substrate and VRAM ledger, forwards to the GPU (promoting the
     * tier to 2 on success), and updates the description line.
     */
    upload_tensor_buffer(bytes: Uint8Array): void;
    /**
     * Configured temperature/tint bias in stops, including while graphics is unavailable.
     */
    white_balance(): Float32Array;
    /**
     * Write posed XYZ triples into an authored scene span. Compact backends
     * receive the replay mesh's mapped positions, never original offsets.
     */
    write_part_vertices(start: number, xyz: Float32Array): void;
}

/**
 * Legacy alias — prefer `QualiaPortal`.
 */
export class WebEngine {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Last parsed document handle.
     */
    last_parsed(): any | undefined;
    /**
     * Loads a JSON scene document.
     */
    load_json_scene(json: string): any;
    /**
     * Loads a `.q42` volume from bytes.
     */
    load_q42(bytes: Uint8Array): any;
    /**
     * Mounts a QApp under DOM `root_id`.
     */
    mount_qapp(root_id: string): void;
    /**
     * Creates `WebEngine` with the given state.
     */
    constructor();
    /**
     * Renders the loaded scene to the bound canvas.
     */
    render_to_canvas(): void;
}

/**
 * Creates `canvas`.
 */
export function create_canvas(width: number, height: number): HTMLCanvasElement;

/**
 * WASM: encodes a design.
 */
export function design_encode_wasm(json: string): any;

export function eject_cartridge(cartridge_id: string): string;

/**
 * WASM: exports a tensor buffer.
 */
export function export_tensor_buffer_wasm(json: string): any;

/**
 * WASM: exports a tensor slice.
 */
export function export_tensor_slice_wasm(max_nodes: number): any;

/**
 * WASM: runs a GeoSPARQL op.
 */
export function geosparql_operation_wasm(json: string): any;

/**
 * Initializes `panic-hook`.
 */
export function init_panic_hook(): void;

export function list_mounted_cartridges_json(): string;

export function mount_cartridge_bytes(name: string, bytes: Uint8Array): string;

export function mount_cartridge_url(url: string): Promise<string>;

/**
 * WASM bridge: parse-cbor-ld.
 */
export function parse_cbor_ld_wasm(payload: Uint8Array): any;

/**
 * WASM bridge: parse-json.
 */
export function parse_json_wasm(payload: string): any;

/**
 * Page-side timeout. Stops a late surface from being adopted. If the canvas
 * was already claimed, [`portal_webgpu_canvas_claimed`] is true and the page
 * must replace that element before the proof tick.
 */
export function portal_abort_webgpu(): void;

/**
 * Live backend of the pending or last adopted `PortalGpu`.
 *
 * Reads `gpu_timing_adapter_info()`. Returns `"webgpu"` for
 * `Backend::BrowserWebGpu` / `Backend::Vulkan`, `"webgl2"` for `Backend::Gl`,
 * or `None` if no device is armed. Does not consult `navigator.gpu`.
 */
export function portal_gpu_backend(): string | undefined;

/**
 * Bind a hardware WebGL2 Anatomy renderer before `QualiaPortal` construction.
 * This is selected only after capability probing proves that WebGPU has no
 * usable adapter and WebGL2 context creation succeeds.
 */
export function portal_init_webgl2(canvas: HTMLCanvasElement): boolean;

/**
 * Create the WebGPU device + surface asynchronously and stash it for the render loop to adopt.
 * JS awaits this before constructing the portal and starting the render loop.
 * The canvas must still be context-free (no 2d context yet) so the WebGPU surface
 * can bind to it. Returns `true` if the GPU path is now armed; on `false`/throw the portal keeps
 * the canvas2d fallback. The armed backend is `portal_gpu_backend`, not this boolean.
 */
export function portal_init_webgpu(canvas: HTMLCanvasElement): Promise<boolean>;

/**
 * Create the portal GPU device + surface asynchronously with an explicit backend preference.
 *
 * When `prefer_webgl2` is `true`, forces `Backends::GL` (WebGL2) directly without attempting
 * `Backends::BROWSER_WEBGPU`, even on WebGPU-capable browsers. When `false`, behaves identically
 * to [`portal_init_webgpu`] (prefers WebGPU and retries WebGL2 once on failure).
 * The armed backend is reported by [`portal_gpu_backend`].
 */
export function portal_init_with_backend(canvas: HTMLCanvasElement, prefer_webgl2: boolean): Promise<boolean>;

/**
 * True once WebGPU has called `getContext("webgpu")` on the init canvas.
 * A 2d tick on that same element cannot paint; replace it.
 */
export function portal_webgpu_canvas_claimed(): boolean;

/**
 * Probe browser graphics APIs without claiming the page's presentation canvas.
 *
 * `recommended_backend` is a recommendation from API/adapter availability only;
 * actual initialization can still fail because of surface compatibility,
 * memory pressure, or device loss. `portal_init_webgpu` remains a boolean so
 * existing JS callers compile. The live backend receipt is `portal_gpu_backend`
 * after a successful init (pending or adopted `PortalGpu` adapter info).
 */
export function probe_portal_graphics(): Promise<any>;

/**
 * Select the next recovery backend using the shared VibeScript policy.
 */
export function recommend_graphics_recovery(webgpu_retry_allowed: boolean, webgl2_allowed: boolean): string;

export function reconcile_port_4242_state_json(base_url: string, health_json?: string | null, qdnf_json?: string | null, pair_json?: string | null, probe_json?: string | null): string;

/**
 * WASM: samples browser telemetry.
 */
export function sample_browser_telemetry_wasm(): any;

export function select_accelerator_plan_json(probe_json: string): string;

/**
 * WASM: encodes a spatial payload.
 */
export function spatial_encode_wasm(json: string): any;

export function start(): void;

/**
 * WASM bridge: convex-hull-2d.
 */
export function wasm_convex_hull_2d(points_flat: Float64Array): Uint32Array;

/**
 * WASM bridge: delaunay-triangulation-2d.
 */
export function wasm_delaunay_triangulation_2d(points_flat: Float64Array): Uint32Array;

export function webizen_gis_decode_jpeg2000(raw: Uint8Array, max_res_level?: number | null): Promise<any>;

export function webizen_gis_decode_lidar(raw: Uint8Array): Promise<any>;

export function webizen_gis_decode_pmtiles(pmtiles_bytes: Uint8Array, z: number, x: number, y: number): Promise<any>;

export function webizen_gis_inspect_cog(raw: Uint8Array): Promise<any>;

export function webizen_gis_inspect_jpeg2000(raw: Uint8Array): Promise<any>;

export function webizen_gis_solve_dem_hydrology(heights_f32: Float32Array, width: number, height: number, water_floor_m: number): Promise<any>;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_qualiahud_free: (a: number, b: number) => void;
    readonly __wbg_qualiaportal_free: (a: number, b: number) => void;
    readonly __wbg_webengine_free: (a: number, b: number) => void;
    readonly create_canvas: (a: number, b: number) => [number, number, number];
    readonly design_encode_wasm: (a: number, b: number) => [number, number, number];
    readonly eject_cartridge: (a: number, b: number) => [number, number, number, number];
    readonly export_tensor_buffer_wasm: (a: number, b: number) => [number, number, number];
    readonly export_tensor_slice_wasm: (a: number) => [number, number, number];
    readonly geosparql_operation_wasm: (a: number, b: number) => [number, number, number];
    readonly init_panic_hook: () => void;
    readonly list_mounted_cartridges_json: () => [number, number];
    readonly mount_cartridge_bytes: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly mount_cartridge_url: (a: number, b: number) => any;
    readonly parse_cbor_ld_wasm: (a: number, b: number) => any;
    readonly parse_json_wasm: (a: number, b: number) => any;
    readonly portal_abort_webgpu: () => void;
    readonly portal_gpu_backend: () => [number, number];
    readonly portal_init_webgl2: (a: any) => [number, number, number];
    readonly portal_init_webgpu: (a: any) => any;
    readonly portal_init_with_backend: (a: any, b: number) => any;
    readonly portal_webgpu_canvas_claimed: () => number;
    readonly probe_portal_graphics: () => any;
    readonly qualiahud_focus_next: (a: number, b: number) => [number, number];
    readonly qualiahud_focused_action: (a: number) => [number, number];
    readonly qualiahud_hit_test: (a: number, b: number, c: number) => [number, number];
    readonly qualiahud_layout_items_flex: (a: number, b: number, c: number) => void;
    readonly qualiahud_new: (a: any) => [number, number, number];
    readonly qualiahud_paint: (a: number) => void;
    readonly qualiahud_set_camera_near_plane: (a: number, b: number) => [number, number];
    readonly qualiahud_set_camera_target: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly qualiahud_set_document_cbor_ld: (a: number, b: number, c: number) => [number, number];
    readonly qualiahud_set_document_json: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_acoustic_enabled: (a: number) => number;
    readonly qualiaportal_acoustic_sab_byte_length: (a: number) => number;
    readonly qualiaportal_acoustic_uniform_bytes: (a: number) => [number, number, number];
    readonly qualiaportal_acoustic_uniform_float_count: (a: number) => number;
    readonly qualiaportal_acoustic_uniform_floats: (a: number) => [number, number, number];
    readonly qualiaportal_add_asset_slot_js: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number, number];
    readonly qualiaportal_ambient_intensity: (a: number) => number;
    readonly qualiaportal_animate_artefact: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly qualiaportal_animation_snapshot_json: (a: number) => [number, number, number, number];
    readonly qualiaportal_apply_anvil_runtime_tier: (a: number, b: number) => number;
    readonly qualiaportal_artefact_refused: (a: number) => number;
    readonly qualiaportal_bind_hmc_aeroelastic_wind: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_dca_chain: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number) => [number, number, number];
    readonly qualiaportal_bind_hmc_femc_macro: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number) => [number, number];
    readonly qualiaportal_bind_hmc_femc_motion: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_hydraulic_motion: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number, p: number, q: number) => [number, number, number];
    readonly qualiaportal_bind_hmc_marine_vehicle: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_semantic_feedback: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_semantic_macro: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number) => [number, number, number];
    readonly qualiaportal_bind_hmc_semantic_rule_macro: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number, number];
    readonly qualiaportal_body_render_receipt: (a: number) => [number, number, number];
    readonly qualiaportal_budget_collapses_3d: (a: number, b: number) => number;
    readonly qualiaportal_camera_pitch: (a: number) => number;
    readonly qualiaportal_camera_pose_vectors: (a: number) => [number, number];
    readonly qualiaportal_camera_target_x: (a: number) => number;
    readonly qualiaportal_camera_target_y: (a: number) => number;
    readonly qualiaportal_camera_target_z: (a: number) => number;
    readonly qualiaportal_camera_yaw: (a: number) => number;
    readonly qualiaportal_camera_zoom: (a: number) => number;
    readonly qualiaportal_clear_emf: (a: number) => [number, number];
    readonly qualiaportal_clear_hmc_semantic_motion: (a: number) => [number, number];
    readonly qualiaportal_clear_qac: (a: number) => void;
    readonly qualiaportal_clear_scene_activities: (a: number, b: bigint) => [number, number];
    readonly qualiaportal_clear_scene_lights: (a: number) => void;
    readonly qualiaportal_collapse_node_q: (a: number, b: number) => [number, number];
    readonly qualiaportal_compact_mesh_instance_records: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any) => [number, number, number];
    readonly qualiaportal_complete_graphics_recovery: (a: number, b: number, c: number) => void;
    readonly qualiaportal_configure_correlated_wind: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly qualiaportal_configure_meshlet_dag_lod: (a: number, b: number, c: number) => void;
    readonly qualiaportal_configure_structural_cohort_deform: (a: number, b: number) => void;
    readonly qualiaportal_configure_volumetric_fog: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly qualiaportal_control_pending: (a: number) => number;
    readonly qualiaportal_create_acoustic_sab: (a: number) => [number, number, number];
    readonly qualiaportal_cull_mesh_instance_indices: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: any) => [number, number, number];
    readonly qualiaportal_debug_scene_snapshot: (a: number) => [number, number, number];
    readonly qualiaportal_demo_artefact_refusal: (a: number) => void;
    readonly qualiaportal_drain_control_commands: (a: number, b: number) => number;
    readonly qualiaportal_drain_sonic_tokens: (a: number, b: number) => [number, number, number];
    readonly qualiaportal_emf_display_state: (a: number) => number;
    readonly qualiaportal_encode_geometry: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_epistemic_q: (a: number) => number;
    readonly qualiaportal_etalon_session_generation: (a: number) => number;
    readonly qualiaportal_etalon_transport_mode: (a: number) => [number, number];
    readonly qualiaportal_etalon_worker_state: (a: number) => number;
    readonly qualiaportal_evict_lru_slots: (a: number, b: bigint) => bigint;
    readonly qualiaportal_evict_lru_slots_js: (a: number, b: number) => number;
    readonly qualiaportal_evict_texture: (a: number, b: number, c: number) => number;
    readonly qualiaportal_exposure_compensation: (a: number) => number;
    readonly qualiaportal_exposure_transform_available: (a: number) => number;
    readonly qualiaportal_gpu_pass_timings: (a: number) => [number, number, number];
    readonly qualiaportal_graphics_recovery_canvas_only: (a: number) => number;
    readonly qualiaportal_graphics_recovery_requested: (a: number) => number;
    readonly qualiaportal_hdr_exposure_available: (a: number) => number;
    readonly qualiaportal_hdr_exposure_compensation: (a: number) => number;
    readonly qualiaportal_hdr_scene_available: (a: number) => number;
    readonly qualiaportal_hmc_dca_pair_residuals: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_dca_state: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_femc_frame: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_hydraulic_edges: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_hydraulic_pressures: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_marine_state: (a: number) => [number, number, number, number];
    readonly qualiaportal_holograph_label_overlays: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_inspect_emf: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_inspect_qac: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_invalidate_temporal_history: (a: number) => void;
    readonly qualiaportal_is_reverse_z_infinite: (a: number) => number;
    readonly qualiaportal_last_parsed: (a: number) => any;
    readonly qualiaportal_load_10d: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_load_10d_colored: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_load_assets_colored: (a: number, b: any) => [number, number, number];
    readonly qualiaportal_load_body_from_qualia_bundle: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_body_from_qualia_bundle_mixed: (a: number, b: number, c: number, d: any, e: any) => [number, number, number];
    readonly qualiaportal_load_body_organs_colored: (a: number, b: any) => [number, number, number];
    readonly qualiaportal_load_emf: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_emf_selected: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_load_hmc_mesh: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_load_hmc_section_cutaway: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number, number];
    readonly qualiaportal_load_json_scene: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_q42: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_qac: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_load_rdf_graph: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_load_rdf_graph_text: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_load_rdf_graph_vibe: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_load_scene_assets: (a: number, b: any) => [number, number, number];
    readonly qualiaportal_load_texture_encoded: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number, number];
    readonly qualiaportal_max_texture_dimension: (a: number) => number;
    readonly qualiaportal_mesh_instance_record_stride: (a: number) => number;
    readonly qualiaportal_mesh_instance_record_version: (a: number) => number;
    readonly qualiaportal_mount_qapp: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_navigate_to_node: (a: number, b: number) => [number, number];
    readonly qualiaportal_new: (a: any) => [number, number, number];
    readonly qualiaportal_new_qac_reader: () => number;
    readonly qualiaportal_notify_graphics_context_lost: (a: number) => number;
    readonly qualiaportal_observe_node_at: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_operational_mode: (a: number) => number;
    readonly qualiaportal_pack_manifest: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_pack_mesh_instance_records: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any) => [number, number, number];
    readonly qualiaportal_pick_holograph_at: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly qualiaportal_poll_selected_node: (a: number) => number;
    readonly qualiaportal_present_scene_activity: (a: number, b: bigint, c: bigint, d: bigint, e: bigint, f: number, g: number) => [number, number, number];
    readonly qualiaportal_project_resident_plane2d: (a: number, b: number) => [number, number];
    readonly qualiaportal_publish_acoustic_sab: (a: number, b: any) => [number, number];
    readonly qualiaportal_push_control_command: (a: number, b: bigint) => number;
    readonly qualiaportal_push_sonic_token_raw: (a: number, b: bigint) => number;
    readonly qualiaportal_qac_sample_rate_hz: (a: number) => number;
    readonly qualiaportal_qac_samples_f32: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly qualiaportal_qac_window: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_readback_harding_16x16_rgba8: (a: number) => [number, number];
    readonly qualiaportal_realism_rig_receipt_json: (a: number) => [number, number];
    readonly qualiaportal_register_svt_texture_slot: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly qualiaportal_remove_asset_slot_js: (a: number, b: number, c: number) => number;
    readonly qualiaportal_render_emf_preview: (a: number, b: number) => [number, number, number];
    readonly qualiaportal_render_emf_preview_with_mode: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_residency_metrics_js: (a: number) => [number, number, number];
    readonly qualiaportal_resize: (a: number, b: any, c: number, d: number) => [number, number];
    readonly qualiaportal_restore_animation_snapshot_json: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_sample_telemetry: (a: number) => [number, number, number];
    readonly qualiaportal_scene_animation_receipt: (a: number) => [number, number, number];
    readonly qualiaportal_scene_render_receipt: (a: number) => [number, number, number];
    readonly qualiaportal_screen_ray: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_screen_space_ao_available: (a: number) => number;
    readonly qualiaportal_screen_space_ao_enabled: (a: number) => number;
    readonly qualiaportal_screen_space_ao_height: (a: number) => number;
    readonly qualiaportal_screen_space_ao_width: (a: number) => number;
    readonly qualiaportal_section_iri_for_pick: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly qualiaportal_section_picks_for_iri: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_seek_scene_animation: (a: number, b: number) => [number, number];
    readonly qualiaportal_select_holograph_index: (a: number, b: number) => void;
    readonly qualiaportal_select_node_at: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_select_scene_animation_clip: (a: number, b: bigint, c: bigint, d: number) => [number, number, number];
    readonly qualiaportal_select_section_at: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_selected_node_index: (a: number) => number;
    readonly qualiaportal_selected_section_pick_iri: (a: number) => [number, number];
    readonly qualiaportal_selected_semantic_id: (a: number) => [number, number];
    readonly qualiaportal_selected_semantic_pick: (a: number) => [number, number, number];
    readonly qualiaportal_set_aces_filmic_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_acoustic_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_ambient_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_animation_reduced_motion: (a: number, b: number) => void;
    readonly qualiaportal_set_auto_temporal_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_body_fit_json: (a: number, b: number, c: number) => void;
    readonly qualiaportal_set_camera: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_camera_far_plane: (a: number, b: number) => void;
    readonly qualiaportal_set_camera_fov: (a: number, b: number) => void;
    readonly qualiaportal_set_camera_near_plane: (a: number, b: number) => void;
    readonly qualiaportal_set_camera_pan: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_camera_pose_6dof: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly qualiaportal_set_camera_target: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly qualiaportal_set_clear_color: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly qualiaportal_set_display_mode: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_emissive_bloom_strength: (a: number, b: number) => void;
    readonly qualiaportal_set_environment_probe_data: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_set_exposure_compensation: (a: number, b: number) => number;
    readonly qualiaportal_set_gpu_pass_timing_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_ground_cutaway_opacity: (a: number, b: number) => void;
    readonly qualiaportal_set_hdr_exposure_compensation: (a: number, b: number) => number;
    readonly qualiaportal_set_hmc_dca_target: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_hmc_dca_target_pair: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_hmc_femc_activation: (a: number, b: number) => [number, number];
    readonly qualiaportal_set_hmc_hydraulic_sources: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_hmc_marine_control: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_hmc_semantic_feedback_goal: (a: number, b: number) => [number, number];
    readonly qualiaportal_set_lighting: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly qualiaportal_set_max_texture_dimension: (a: number, b: number) => void;
    readonly qualiaportal_set_mesh_instance_groups: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly qualiaportal_set_mesh_instances: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_set_planar_reflection_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_preserve_authored_frame: (a: number, b: number) => void;
    readonly qualiaportal_set_realism_techniques_active: (a: number, b: number) => void;
    readonly qualiaportal_set_reverse_z_infinite: (a: number, b: number) => void;
    readonly qualiaportal_set_scene_lights_packed: (a: number, b: number, c: number) => void;
    readonly qualiaportal_set_screen_space_ao: (a: number, b: number, c: number, d: number) => void;
    readonly qualiaportal_set_screen_space_ao_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_screen_space_ao_sample_count: (a: number, b: number) => void;
    readonly qualiaportal_set_section_plane: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_set_shadows_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_sky_preset: (a: number, b: number) => void;
    readonly qualiaportal_set_slot_instances_json: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_set_spherical_cluster_normals: (a: number, b: number) => void;
    readonly qualiaportal_set_standpoint: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly qualiaportal_set_telemetry: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_temporal_slice: (a: number, b: number, c: number) => void;
    readonly qualiaportal_set_tensor_projection_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_two_sided_foliage_cutout: (a: number, b: number) => void;
    readonly qualiaportal_set_txvr_mip_hints_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_volumetric_fog_density: (a: number, b: number) => void;
    readonly qualiaportal_set_water_cascade: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_water_caustics_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_water_constituents: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly qualiaportal_set_water_emf_band: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_water_emf_envelope: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_set_water_geometry: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_set_water_obstacles_packed: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_set_water_profile: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_set_water_regime: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_water_regime_named: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_set_water_surface: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly qualiaportal_set_water_wakes_packed: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_set_water_weather: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_set_white_balance: (a: number, b: number, c: number) => number;
    readonly qualiaportal_set_wind_vertex_animation: (a: number, b: number) => void;
    readonly qualiaportal_shader_pipeline_receipt: (a: number) => any;
    readonly qualiaportal_shadows_available: (a: number) => number;
    readonly qualiaportal_skl2_gpu_skinning_telemetry_json: (a: number) => [number, number];
    readonly qualiaportal_sonic_token_pending: (a: number) => number;
    readonly qualiaportal_spatial_encode: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_standpoint_class: (a: number) => number;
    readonly qualiaportal_stop_artefact_animation: (a: number) => void;
    readonly qualiaportal_sun_intensity: (a: number) => number;
    readonly qualiaportal_swap_asset_lod_js: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number];
    readonly qualiaportal_t_slice: (a: number) => number;
    readonly qualiaportal_t_window: (a: number) => number;
    readonly qualiaportal_temporal_graphics_receipt: (a: number) => any;
    readonly qualiaportal_tick: (a: number, b: any, c: number) => [number, number];
    readonly qualiaportal_tier: (a: number) => number;
    readonly qualiaportal_update_mesh_instance_slice: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_upload_mesh_asset: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_upload_tensor_buffer: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_white_balance: (a: number) => [number, number];
    readonly qualiaportal_write_part_vertices: (a: number, b: number, c: number, d: number) => void;
    readonly recommend_graphics_recovery: (a: number, b: number) => [number, number];
    readonly reconcile_port_4242_state_json: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number, number, number];
    readonly sample_browser_telemetry_wasm: () => [number, number, number];
    readonly select_accelerator_plan_json: (a: number, b: number) => [number, number, number, number];
    readonly spatial_encode_wasm: (a: number, b: number) => [number, number, number];
    readonly start: () => void;
    readonly wasm_convex_hull_2d: (a: number, b: number) => [number, number, number];
    readonly wasm_delaunay_triangulation_2d: (a: number, b: number) => [number, number, number];
    readonly webengine_last_parsed: (a: number) => any;
    readonly webengine_load_json_scene: (a: number, b: number, c: number) => [number, number, number];
    readonly webengine_load_q42: (a: number, b: number, c: number) => [number, number, number];
    readonly webengine_mount_qapp: (a: number, b: number, c: number) => [number, number];
    readonly webengine_new: () => [number, number, number];
    readonly webengine_render_to_canvas: (a: number) => [number, number];
    readonly webizen_gis_decode_jpeg2000: (a: number, b: number, c: number) => any;
    readonly webizen_gis_decode_lidar: (a: number, b: number) => any;
    readonly webizen_gis_decode_pmtiles: (a: number, b: number, c: number, d: number, e: number) => any;
    readonly webizen_gis_inspect_cog: (a: number, b: number) => any;
    readonly webizen_gis_inspect_jpeg2000: (a: number, b: number) => any;
    readonly webizen_gis_solve_dem_hydrology: (a: number, b: number, c: number, d: number, e: number) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64__f64__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: number, e: any, f: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64__f64__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: number, e: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64__f64__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: number) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64__wasm_bindgen_6bce06086706f258___JsValue______true_: (a: number, b: number, c: number, d: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___f64______true_: (a: number, b: number, c: number) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String__f64__f64__alloc_42d2b33bd937efdb___string__String__js_sys_6f080fd2989a5ffc___Promise__true_: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: number, e: any, f: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: any, d: any, e: any, f: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___alloc_42d2b33bd937efdb___string__String__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: number) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___bool__wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: number, d: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___js_sys_6f080fd2989a5ffc___Function_fn_wasm_bindgen_6bce06086706f258___JsValue_____wasm_bindgen_6bce06086706f258___sys__Undefined___js_sys_6f080fd2989a5ffc___Function_fn_wasm_bindgen_6bce06086706f258___JsValue_____wasm_bindgen_6bce06086706f258___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_6bce06086706f258___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___sys__JsNullable_etalon_6678035e761223e4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_6bce06086706f258___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___sys__JsNullable_etalon_6678035e761223e4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_6bce06086706f258___JsError___true__299: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___sys__JsNullable_etalon_6678035e761223e4___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_6bce06086706f258___JsError___true__300: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue__wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number, c: any) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___etalon_6678035e761223e4___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue______true__292: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue______true__297: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___web_sys_e1e7b11310eb0900___features__gen_ErrorEvent__ErrorEvent______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___web_sys_e1e7b11310eb0900___features__gen_ErrorEvent__ErrorEvent______true__298: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___web_sys_e1e7b11310eb0900___features__gen_Event__Event______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke___wasm_bindgen_6bce06086706f258___JsValue__true_: (a: number, b: number) => any;
    readonly wasm_bindgen_6bce06086706f258___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
