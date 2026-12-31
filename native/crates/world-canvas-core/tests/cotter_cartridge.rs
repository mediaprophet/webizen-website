// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native x86_64 integration tests against real Cotter cartridge files in `data/ewm/`.

use anvil_core::AnvilHwProfile;
use std::fs;
use std::path::{Path, PathBuf};
use qualia_core_db::bundle::{BundleWriter, BUNDLE_HEADER_SIZE};
use qualia_core_db::container_10d::holographic_phase_section::{
    encode_holographic_phase_section, HolographicPhaseHeader, HOLOGRAPHIC_PHASE_TAG,
    HOLOGRAPHIC_PHASE_VERSION,
};
use qualia_core_db::container_10d::{
    encode_container_with_manifold_identity, AlignmentTier, Container10dHeader,
    ManifoldIdentityV2, SectionInput, SectionType, StableEntityId, TypedFieldRecord,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
};
use vibe::Value as VibeValue;
use world_canvas_core::{
    CivicsSimHook, ConstructRuntimeCore, CoreError, LocalQ42jJournal, SimTickSummary,
    HOLOGRAPHIC_FIELD_KIND,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repo root")
}

fn build_holo_10d_v2_bytes() -> Vec<u8> {
    let mut holo_payload = [0u8; 64];
    let holo_hdr = HolographicPhaseHeader {
        magic: HOLOGRAPHIC_PHASE_TAG,
        version: HOLOGRAPHIC_PHASE_VERSION,
        flags: 0,
        holo_segment_count: 0,
        wavefield_count: 0,
        max_harmonic_order: 4,
        max_raymarch_steps: 32,
        primary_constituent_lut_idx: 0,
        proxy_lens_kind: 0,
        proxy_aabb_min: [-1.0, -2.0, -3.0],
        proxy_aabb_max: [1.0, 2.0, 3.0],
        sdf_smooth_union_radius: 0.0,
        reference_sigma: 0.5,
        nquin_subject_hash: 42,
        payload_crc32c: 0,
        header_crc32c: 0,
    };
    let holo_len = encode_holographic_phase_section(holo_hdr, &[], &[], &mut holo_payload)
        .expect("encode HOLO section");

    let other_sections = [SectionInput {
        section_type: SectionType::FieldSidecar,
        alignment_tier: AlignmentTier::Page,
        stride: 0,
        element_count: 0,
        payload: &holo_payload[..holo_len],
    }];
    let identity = ManifoldIdentityV2 {
        entity_id: StableEntityId([1u8; 16]),
        profile_id: 1,
        domain_id: 1,
        coordinate_convention_id: 1,
        coordinates: [0.0; 10],
        external_digest: None,
    };
    let fields = [TypedFieldRecord {
        field_id: 1,
        kind: FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
        flags: 0,
        unit_id: 0,
        payload_section_id: SectionType::FieldSidecar as u32,
        payload_offset: 0,
        payload_length: holo_len as u64,
    }];
    let header = Container10dHeader::proposed();
    let mut manifest_scratch = vec![0u8; 1024];
    let mut section_scratch = [
        SectionInput {
            section_type: SectionType::Undefined,
            alignment_tier: AlignmentTier::Byte,
            stride: 0,
            element_count: 0,
            payload: &[],
        },
        SectionInput {
            section_type: SectionType::Undefined,
            alignment_tier: AlignmentTier::Byte,
            stride: 0,
            element_count: 0,
            payload: &[],
        },
    ];
    let mut out = vec![0u8; 4096];
    let written = encode_container_with_manifold_identity(
        &header,
        &other_sections,
        &identity,
        &fields,
        &mut manifest_scratch,
        &mut section_scratch,
        &mut out,
    )
    .expect("encode 10d v2 container");
    out.truncate(written);
    out
}

#[derive(Default)]
struct CountingCivicsHook {
    ticks: u64,
    events: u64,
}

impl CivicsSimHook for CountingCivicsHook {
    fn on_fixed_step(&mut self, tick: SimTickSummary) -> Result<usize, CoreError> {
        self.ticks += 1;
        let emitted = usize::from(tick.step_index % 4 == 0);
        self.events += emitted as u64;
        Ok(emitted)
    }

    fn event_count(&self) -> u64 {
        self.events
    }
}

#[test]
fn mounts_real_cotter_cartridge_q42_vibe_vbc1_hmc_holo_and_steps_64hz() {
    let root = repo_root();
    let cart_dir = root.join("data/ewm/cartridges");
    let index_bytes = fs::read(cart_dir.join("index.q42.yaml")).expect("read index.q42.yaml");
    let index = webizen_cartridge::parse_index_bytes(&index_bytes).expect("parse index");
    webizen_cartridge::validate_index(&index).expect("validate index");
    let cotter_entry = index
        .available_cartridges
        .iter()
        .find(|e| e.id == "cotter-field-study")
        .expect("cotter-field-study entry");

    let mut core = ConstructRuntimeCore::with_hooks(
        AnvilHwProfile::H3,
        CountingCivicsHook::default(),
        LocalQ42jJournal::new(),
    );

    let cotter_bytes = fs::read(cart_dir.join("cotter-field-study.cartridge.q42.yaml"))
        .expect("read cotter manifest");
    let mount_receipt = core
        .mount_cartridge_bytes(&cotter_bytes, "boot:cotter", false, Some(&cotter_entry.sha256))
        .expect("mount cotter cartridge");
    assert_eq!(mount_receipt.id, "cotter-field-study");

    // Mount real pinned .q42 volumes from Cotter manifest
    let cotter_manifest = webizen_cartridge::parse_manifest_bytes(&cotter_bytes).expect("parse");
    let species_ref = cotter_manifest
        .q42_volumes
        .iter()
        .find(|v| v.id == "species-catalog")
        .expect("species-catalog pin");
    let species_bytes = fs::read(root.join(species_ref.url.trim_start_matches('/')))
        .expect("read species-catalog.q42");
    let quins = core
        .mount_q42_volume("species-catalog", &species_ref.url, &species_bytes, Some(&species_ref.sha256))
        .expect("admit real species-catalog.q42");
    assert!(quins > 0);

    // Mount real cotter-realism-rig.vibe and round-trip VBC1
    let rig_ref = cotter_manifest
        .vibe_scripts
        .iter()
        .find(|v| v.id == "cotter-realism-rig")
        .expect("cotter-realism-rig pin");
    let rig_src = fs::read_to_string(root.join(rig_ref.url.trim_start_matches('/')))
        .expect("read cotter-realism-rig.vibe");
    core.mount_vibe_source("cotter-realism-rig", &rig_src, Some(&rig_ref.sha256))
        .expect("compile cotter-realism-rig.vibe");
    let vbc1 = core.encode_controller_vbc1("cotter-realism-rig").expect("encode VBC1");
    core.mount_vbc1("cotter-realism-rig-vbc1", &vbc1, None)
        .expect("decode VBC1");
    let techniques = core
        .call_controller("cotter-realism-rig-vbc1", "techniques_active", &[], 1024)
        .expect("call techniques_active");
    assert_eq!(techniques, VibeValue::I64(36));

    // Probe real QBDL .hmc TOC and verify ranged entry digest (fail-closed on tamper)
    let holo_bytes = build_holo_10d_v2_bytes();
    let mut writer = BundleWriter::new();
    writer
        .add_file("outputs/cotter-holo.10d", "10d", holo_bytes.clone(), None)
        .expect("add 10d");
    writer
        .add_file("inputs/rig.vibe", "vibe", rig_src.as_bytes().to_vec(), None)
        .expect("add vibe");
    let bundle = writer.build().expect("build QBDL bundle");
    let hdr = &bundle[..BUNDLE_HEADER_SIZE];
    let probe = world_canvas_core::probe_hmc_header(hdr).expect("probe QBDL header");
    let idx = &bundle[probe.index_offset as usize..(probe.index_offset + probe.index_length) as usize];
    core.probe_hmc_toc("cotter-test-hmc", hdr, idx)
        .expect("probe hmc toc");
    let toc = core.hmc_toc("cotter-test-hmc").expect("toc handle");
    let range = toc
        .plan_ranges(|e| e.key == "outputs/cotter-holo.10d")
        .pop()
        .expect("range for holo 10d");
    let slice = &bundle[range.start as usize..=range.end_inclusive as usize];
    core.verify_ranged_hmc_entry("cotter-test-hmc", &range.entry_key, slice)
        .expect("valid ranged digest");
    let mut bad_slice = slice.to_vec();
    bad_slice[0] ^= 0xFF;
    assert!(matches!(
        core.verify_ranged_hmc_entry("cotter-test-hmc", &range.entry_key, &bad_slice),
        Err(CoreError::HmcEntryDigestMismatch { .. })
    ));

    // Mount and validate HOLO 0x0306 .10d v2 container + outward proxy lens winding
    let mounted = core
        .mount_10d_holo("cotter-holo", slice, None)
        .expect("mount HOLO 0x0306 container");
    assert_eq!(HOLOGRAPHIC_FIELD_KIND, 0x0306);
    assert_eq!(mounted.check_raymarch_steps(32), Ok(32));
    assert!(matches!(
        mounted.check_raymarch_steps(33),
        Err(CoreError::HoloRaymarchBudgetExceeded { requested: 33, max: 32 })
    ));
    for [a, b, c] in mounted.proxy_lens_triangles {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        assert!(n[0] * a[0] + n[1] * a[1] + n[2] * a[2] > 0.0);
    }

    // Step 64 Hz etalon-sim accumulator for 0.125 s (8 exact substeps -> 2 civics events)
    let report = core.step(0.125).expect("step 64 Hz");
    assert_eq!(report.substeps_executed, 8);
    assert_eq!(report.total_steps, 8);
    assert_eq!(report.civics_events_emitted, 2);
    assert_eq!(core.civics().ticks, 8);
    assert_eq!(core.civics().event_count(), 2);
    assert!(!core.journal().to_q42j_ndjson().expect("encode q42j").is_empty());
}
