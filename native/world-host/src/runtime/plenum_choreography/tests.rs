//! Unit tests for `plenum_choreography` safety gate, topological stage, and pedagogy.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_world::WorldPos64;
use super::*;

#[test]
fn phase_e_manifold_gate_blocks_gpu_allocation_without_vc_and_clamps_sensory() {
    let locked_clinical = ManifoldGateHeader {
        manifold_uri: "urn:manifold:clinical:exposure-01".into(),
        manifold_class: ManifoldClass::Clinical,
        epistemic_track: EpistemicTrack::Empirical,
        minimum_age_years: Some(18),
        required_instrument_class: Some("wellfair:ClinicalCareCredential".into()),
        encrypted_payload: true,
        safety: SensorySafetyEnvelope {
            flash_hz_max: 6.0,
            acoustic_spl_db_max: 95.0,
            vestibular_comfort_mode: true,
            trigger_tags: vec!["distress".into()],
        },
    };
    let unverified = LocalObserverFiduciaryProfile::default_safe();
    let blocked = evaluate_manifold_gate(&locked_clinical, &unverified);
    assert!(!blocked.permitted);
    assert!(!blocked.gpu_slab_allocation_allowed);

    let mut verified = LocalObserverFiduciaryProfile::default_safe();
    verified.verified_age_years = Some(29);
    verified.abstraction_aura_preferred = true;
    verified
        .held_instrument_classes
        .push("wellfair:ClinicalCareCredential".into());
    let ok = evaluate_manifold_gate(&locked_clinical, &verified);
    assert!(ok.permitted);
    assert!(ok.gpu_slab_allocation_allowed);
    assert_eq!(ok.clamp_flash_hz_to, Some(MAX_SAFE_PHOTOSENSITIVE_HZ));
    assert_eq!(ok.clamp_acoustic_db_to, Some(80.0));
    assert!(ok.force_abstraction_aura);
    assert!(!EpistemicTrack::Fictional.may_enter_objective_context());
    assert!(EpistemicTrack::Empirical.may_enter_objective_context());
}

#[test]
fn phase_e_host_safe_exit_preempts_within_400ms_and_clamps_audio() {
    let mut sup = HostFiduciarySafetySupervisor::default();
    assert_eq!(sup.clamp_emf_flash_hz(12.0), 3.0);
    assert_eq!(sup.clamp_qac_spl_db(92.0, true), 72.0);
    sup.trigger_safe_exit(1200.0);
    assert!(sup.safe_exit_active);
    assert!(sup.safe_exit_fade_ms <= SAFE_EXIT_MAX_FADE_MS);
    assert_eq!(sup.active_safe_harbor, "wellfair:DefaultCalmClearing");
}

#[test]
fn phase_f_topological_stage_shacl_casting_pedagogy_and_civics_branch_reconcile() {
    let mark = TopologicalStageMark {
        role_iri: "role::ElderGuide".into(),
        required_capabilities: vec!["cap:Locomotion".into(), "cap:Vocalization".into()],
        relative_distance_m: 3.5,
        relative_bearing_rad: 0.0,
        requires_water_edge: true,
        requires_high_bank: true,
    };
    assert!(shacl_role_matches(
        &mark.required_capabilities,
        &[
            "cap:Locomotion".into(),
            "cap:Vocalization".into(),
            "cap:GazeIK".into()
        ]
    ));
    let p_cotter = resolve_topological_stage_mark(WorldPos64::new(0.0, 0.0, 0.0), 0.0, &mark);
    let p_murray =
        resolve_topological_stage_mark(WorldPos64::new(1000.0, 12.0, -400.0), 1.57, &mark);
    assert!((p_cotter.y - 1.8).abs() < 1e-6);
    assert!((p_murray.y - 13.8).abs() < 1e-6);

    let prox = solve_attention_and_proxemics(
        WorldPos64::new(0.0, 0.0, 0.0),
        WorldPos64::new(0.0, 0.0, 0.8),
        1.5,
        150.0,
    );
    assert!(prox.step_back_m > 0.6);
    assert!(prox.cue_next_speaker_gaze);

    let mut ped = PedagogicalAuraState::default();
    assert!(!ped.attempt_step("FastenerTorqued(bolt_A)", "diag:WobblePreview"));
    assert_eq!(
        ped.active_diagnostic_beat.as_deref(),
        Some("diag:WobblePreview")
    );
    ped.completed_preconditions
        .push("FastenerTorqued(bolt_A)".into());
    assert!(ped.attempt_step("FastenerTorqued(bolt_A)", "diag:WobblePreview"));

    let cmp = CivicsCounterfactualComparison::canonical_community_grounds_baseline(
        "https://ns.webcivics.net/au/act",
    );
    assert!(cmp.budgets_reconcile());
    assert!(cmp.branch_b_residual_community_equity_aud > cmp.branch_a_residual_community_equity_aud);
}

#[test]
fn phase_f_same_topological_story_executes_on_two_zones_across_all_three_modalities() {
    let beat = PortableStoryBeat {
        beat_id: "beat:aermp-assembly-01".into(),
        stage_mark: TopologicalStageMark {
            role_iri: "role::ElderGuide".into(),
            required_capabilities: vec!["cap:Locomotion".into(), "cap:Vocalization".into()],
            relative_distance_m: 4.0,
            relative_bearing_rad: 0.0,
            requires_water_edge: true,
            requires_high_bank: true,
        },
        required_precondition: Some("FastenerTorqued(bolt_A)".into()),
        diagnostic_beat_id: Some("diag:WobblePreview".into()),
        fork_branch_id: Some("branch:CommunityGrounds".into()),
    };

    let zone_cotter = TerrainZoneContext {
        zone_id: "zone:cotter-riverbank".into(),
        stage_origin: WorldPos64::new(0.0, 480.0, 0.0),
        observer_yaw_rad: 0.0,
        water_edge_anchor: Some(WorldPos64::new(10.0, 478.0, 20.0)),
        high_bank_elevation_m: 2.2,
    };
    let zone_murray = TerrainZoneContext {
        zone_id: "zone:murray-floodplain".into(),
        stage_origin: WorldPos64::new(12_000.0, 140.0, -4_500.0),
        observer_yaw_rad: std::f64::consts::FRAC_PI_2,
        water_edge_anchor: Some(WorldPos64::new(12_050.0, 138.0, -4_480.0)),
        high_bank_elevation_m: 3.5,
    };
    let entity_caps = vec![
        "cap:Locomotion".into(),
        "cap:Vocalization".into(),
        "cap:VisualSignaling".into(),
    ];

    for zone in [&zone_cotter, &zone_murray] {
        let expected_actor = resolve_stage_mark_in_zone(zone, &beat.stage_mark);
        let close_observer =
            WorldPos64::new(expected_actor.x, expected_actor.y, expected_actor.z + 0.7);

        // 1. GhostWitness: unseen, no step-back, free clock scrub, no narrative fork
        let mut ped_ghost = PedagogicalAuraState::default();
        ped_ghost.complete_precondition("FastenerTorqued(bolt_A)");
        let ghost_res = execute_portable_story_beat(
            &beat,
            zone,
            &entity_caps,
            close_observer,
            1.5,
            150.0,
            ObserverModality::GhostWitness,
            &mut ped_ghost,
        );
        assert!(ghost_res.cast_matched);
        assert_eq!(ghost_res.resolved_actor_pos, expected_actor);
        assert_eq!(ghost_res.proxemics.step_back_m, 0.0);
        assert!(!ghost_res.paused_for_observer);
        assert_eq!(ghost_res.forked_branch, None);
        assert!(ghost_res.proxemics.cue_next_speaker_gaze);

        let mut clocks = ChronotopeClocks::default();
        assert!(clocks.scrub_story_clock(42.0, ObserverModality::GhostWitness));
        assert_eq!(clocks.story_clock_s, 42.0);
        assert!(!clocks.scrub_story_clock(10.0, ObserverModality::Addressee));
        assert!(!clocks.scrub_story_clock(10.0, ObserverModality::CoActor));

        // 2. Addressee: acknowledged, yields personal space, pauses for cues, cannot fork
        let mut ped_addr = PedagogicalAuraState::default();
        ped_addr.complete_precondition("FastenerTorqued(bolt_A)");
        let addr_res = execute_portable_story_beat(
            &beat,
            zone,
            &entity_caps,
            close_observer,
            1.5,
            150.0,
            ObserverModality::Addressee,
            &mut ped_addr,
        );
        assert!(addr_res.proxemics.step_back_m > 0.7);
        assert!(addr_res.paused_for_observer);
        assert_eq!(addr_res.forked_branch, None);

        // 3. CoActor: missing precondition triggers diagnostic fallback; satisfied precondition forks
        let mut ped_co = PedagogicalAuraState::default();
        let co_diag = execute_portable_story_beat(
            &beat,
            zone,
            &entity_caps,
            close_observer,
            1.5,
            150.0,
            ObserverModality::CoActor,
            &mut ped_co,
        );
        assert_eq!(
            co_diag.diagnostic_fallback.as_deref(),
            Some("diag:WobblePreview")
        );
        assert_eq!(co_diag.forked_branch, None);

        ped_co.complete_precondition("FastenerTorqued(bolt_A)");
        let co_ok = execute_portable_story_beat(
            &beat,
            zone,
            &entity_caps,
            close_observer,
            1.5,
            150.0,
            ObserverModality::CoActor,
            &mut ped_co,
        );
        assert_eq!(co_ok.diagnostic_fallback, None);
        assert_eq!(
            co_ok.forked_branch.as_deref(),
            Some("branch:CommunityGrounds")
        );
        assert!(co_ok.paused_for_observer);
    }

    // Verify the two zones resolved to distinct terrain-anchored world coordinates
    let p_cotter = resolve_stage_mark_in_zone(&zone_cotter, &beat.stage_mark);
    let p_murray = resolve_stage_mark_in_zone(&zone_murray, &beat.stage_mark);
    assert!((p_cotter.y - 480.2).abs() < 1e-6);
    assert!((p_murray.y - 141.5).abs() < 1e-6);
    assert!((p_cotter.x - 10.0).abs() < 1e-6);
    assert!((p_murray.x - 12_054.0).abs() < 1e-6);
}

#[test]
fn phase_f_attention_proxemics_boundaries_and_turn_taking_gaze() {
    let actor = WorldPos64::new(0.0, 0.0, 0.0);

    // Outside personal space -> 0.0 step back; > 200 ms -> no turn-taking gaze yet
    let far = solve_attention_and_proxemics(actor, WorldPos64::new(0.0, 0.0, 3.0), 1.5, 250.0);
    assert_eq!(far.step_back_m, 0.0);
    assert!(!far.cue_next_speaker_gaze);

    // Coincident observer -> clamped to max 1.5 m step back; exact 200 ms boundary -> cues gaze
    let coincident = solve_attention_and_proxemics(actor, actor, 3.0, GAZE_TURN_TAKING_LEAD_MS);
    assert_eq!(coincident.step_back_m, 1.5);
    assert!(coincident.cue_next_speaker_gaze);

    // 0.0 ms remaining -> phrase already finished, no lookahead cue
    let finished = solve_attention_and_proxemics(actor, WorldPos64::new(1.0, 0.0, 0.0), 1.5, 0.0);
    assert!(!finished.cue_next_speaker_gaze);
    assert!((finished.head_look_yaw_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-6);

    // GhostWitness keeps actor's default yaw and does not yield personal space
    let ghost = solve_attention_and_proxemics_for_modality(
        actor,
        1.25,
        WorldPos64::new(0.2, 0.0, 0.2),
        1.5,
        120.0,
        ObserverModality::GhostWitness,
    );
    assert_eq!(ghost.step_back_m, 0.0);
    assert_eq!(ghost.head_look_yaw_rad, 1.25);
    assert!(ghost.cue_next_speaker_gaze);
}

#[test]
fn phase_f_inspect_structure_instructional_ghost_and_chronotope_clocks() {
    let mut ped = PedagogicalAuraState::default();
    ped.set_instructional_ghost(true);
    assert!(ped.instructional_ghost_active);

    ped.trigger_inspect_structure(1.75, Some(1.25));
    assert_eq!(ped.explode_structure_factor_01, 1.0);
    assert_eq!(ped.cross_section_plane_y, Some(1.25));

    ped.trigger_inspect_structure(f64::NAN, Some(f64::INFINITY));
    assert_eq!(ped.explode_structure_factor_01, 0.0);
    assert_eq!(ped.cross_section_plane_y, None);

    ped.trigger_inspect_structure(0.6, Some(0.9));
    ped.exit_inspect_structure();
    assert_eq!(ped.explode_structure_factor_01, 0.0);
    assert_eq!(ped.cross_section_plane_y, None);

    ped.complete_precondition("ValveClosed");
    ped.complete_precondition("ValveClosed");
    assert_eq!(ped.completed_preconditions.len(), 1);

    let mut clocks = ChronotopeClocks {
        story_clock_s: 12.0,
        story_paused: true,
        diurnal_hour: 23.5,
        historical_epoch_year: 1820,
    };
    clocks.advance(10.0, 0.1);
    assert_eq!(clocks.story_clock_s, 12.0);
    assert!((clocks.diurnal_hour - 0.5).abs() < 1e-6);
    assert_eq!(clocks.historical_epoch_year, 1820);

    clocks.story_paused = false;
    clocks.advance(5.0, 0.0);
    assert_eq!(clocks.story_clock_s, 17.0);
}
