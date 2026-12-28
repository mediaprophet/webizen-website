//! Unit tests for `civics_kit_hud`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn time_viewport_slugs_labels_and_epistemic_notes() {
    assert_eq!(TimeViewport::from_slug("palaeo"), Some(TimeViewport::Palaeo));
    assert_eq!(TimeViewport::from_slug("pastoral"), Some(TimeViewport::Pastoral));
    assert_eq!(TimeViewport::from_slug("recent"), Some(TimeViewport::Recent));
    assert_eq!(TimeViewport::from_slug("present"), Some(TimeViewport::Present));
    assert_eq!(
        TimeViewport::from_slug("nearFuture"),
        Some(TimeViewport::NearFuture)
    );
    assert_eq!(
        TimeViewport::from_slug("near-future"),
        Some(TimeViewport::NearFuture)
    );
    assert_eq!(TimeViewport::from_slug("unknown-epoch"), None);

    assert_eq!(TimeViewport::Palaeo.as_slug(), "palaeo");
    assert_eq!(TimeViewport::Pastoral.as_slug(), "pastoral");
    assert_eq!(TimeViewport::Recent.as_slug(), "recent");
    assert_eq!(TimeViewport::Present.as_slug(), "present");
    assert_eq!(TimeViewport::NearFuture.as_slug(), "nearFuture");

    assert_eq!(TimeViewport::Palaeo.short_label(), "~10 kya Country");
    assert_eq!(TimeViewport::Pastoral.short_label(), "~1926 Pastoral");
    assert_eq!(TimeViewport::Recent.short_label(), "~2016 Recent");
    assert_eq!(TimeViewport::Present.short_label(), "2026 Present");
    assert_eq!(TimeViewport::NearFuture.short_label(), "~2031 Civics Kit");

    for vp in TimeViewport::ALL {
        assert!(!vp.epistemic_note().is_empty());
    }

    set_epoch(TimeViewport::NearFuture);
    assert_eq!(current_epoch(), TimeViewport::NearFuture);
    set_epoch(TimeViewport::Present);
    assert_eq!(current_epoch(), TimeViewport::Present);
}

#[test]
fn stem_rules_flag_water_surface_and_bay_span_violations() {
    let mut pontoon = CivicsArtefactCard::preset("river-pontoon").expect("pontoon preset");
    assert!(pontoon.stem_violations.is_empty());
    assert!(pontoon
        .stem_factors
        .iter()
        .any(|f| f == "kit:factorAfloatOnWater"));

    pontoon.water_relation = "above_grade".into();
    pontoon.evaluate_stem_rules();
    assert!(pontoon
        .stem_violations
        .iter()
        .any(|v| v == "afloat_required_on_water_surface"));

    let mut compute = CivicsArtefactCard::preset("skid-mod-compute").expect("compute preset");
    assert!(compute.stem_violations.is_empty());
    compute.bay_info = Some("3-bay module oversize".into());
    compute.evaluate_stem_rules();
    assert!(compute
        .stem_violations
        .iter()
        .any(|v| v == "bay_span_exceeds_two"));

    assert_eq!(validate_bay_span(1), Ok(()));
    assert_eq!(validate_bay_span(2), Ok(()));
    assert_eq!(validate_bay_span(3), Err("bay_span_exceeds_two"));
}

#[test]
fn bay_bus_thermal_net_and_clip_cycling_work() {
    let compute = CivicsArtefactCard::preset("skid-mod-compute").unwrap();
    let plant = CivicsArtefactCard::preset("skid-iso-20-plant").unwrap();
    let synfuel = CivicsArtefactCard::preset("skid-iso-20-synfuel").unwrap();
    let net = bay_bus_net_thermal_kw(&[compute.clone(), synfuel]);
    assert!((net - (-10.0)).abs() < 1e-6);
    assert!(format_thermal_bus_kw(12.0).contains("export waste heat"));
    assert!(format_thermal_bus_kw(-22.0).contains("import heat"));
    assert!(plant.bay_info.as_deref().unwrap_or("").contains("0.90 m"));

    let mut card = compute;
    assert_eq!(card.active_clip, "rack_fans");
    assert_eq!(card.cycle_clip(), Some("heat_recovery_loop"));
    assert_eq!(card.cycle_clip(), Some("rack_fans"));
}

#[test]
fn noticeboard_and_price_honesty_render_cleanly() {
    let board = CivicsArtefactCard::noticeboard();
    assert!(board.is_noticeboard());
    let html = render_inspector_html(&board, TimeViewport::NearFuture, InspectorTab::Noticeboard, None);
    assert!(html.contains("Shared Kitchen Meal Roster"));
    assert!(html.contains("Solar Shower &amp; Laundry Bays Open"));
    assert!(html.contains("Workshop Tool-Roll Lend"));
    assert!(html.contains("Reed-Bed &amp; Orchard Working Bee"));
    assert!(html.contains("Project Connect Mesh Node Status"));

    let ablution = CivicsArtefactCard::preset("ablution").unwrap();
    let artefact_html =
        render_inspector_html(&ablution, TimeViewport::Present, InspectorTab::Artefact, None);
    assert!(artefact_html.contains(&esc_html(PRICE_HONESTY_LABEL)));
    assert!(artefact_html.contains("made:CivicsFacility"));
    assert!(artefact_html.contains(DEFAULT_UNSTREAMED_HMC_SUMMARY));
    assert!(artefact_html.contains("Evaluate Cooperative Proposal"));
    assert!(artefact_html.contains("data-civics-act=\"evaluate-proposal\""));
    assert_eq!(
        format_hmc_stream_summary(0, 39_531_315),
        DEFAULT_UNSTREAMED_HMC_SUMMARY
    );
    assert!(format_hmc_stream_summary(145_408, 39_531_315).contains("142.0 KiB"));
    assert!(format_hmc_stream_summary(145_408, 39_531_315).contains("HTTP 206"));

    #[cfg(any(target_arch = "wasm32", feature = "qualia-runtime"))]
    {
        let empty_receipt = serde_json::json!({});
        assert_eq!(
            hmc_range_summary_from_world_receipt(&empty_receipt, "community-ablution-block"),
            DEFAULT_UNSTREAMED_HMC_SUMMARY
        );
        let live_receipt = serde_json::json!({
            "hmc_zone_loader": {
                "packages": {
                    "community-ablution-block": {
                        "transferred_bytes": 145_408,
                        "total_bundle_bytes": 39_531_315
                    }
                }
            }
        });
        let live_summary =
            hmc_range_summary_from_world_receipt(&live_receipt, "community-ablution-block");
        assert!(live_summary.contains("142.0 KiB"));
        assert!(live_summary.contains("HTTP 206"));
    }
}

#[test]
fn place_uri_embed_builder_and_query_parser() {
    assert_eq!(
        parse_query_param("?embed=1&epoch=nearFuture", "embed").as_deref(),
        Some("1")
    );
    assert_eq!(
        parse_query_param("?embed=1&epoch=nearFuture", "epoch").as_deref(),
        Some("nearFuture")
    );
    assert_eq!(parse_query_param("?embed=10", "embed").as_deref(), Some("10"));

    let uri = build_place_uri("M1", "community-grounds", TimeViewport::NearFuture);
    assert_eq!(
        uri,
        "qualia://spatial/webizen/m1/community-grounds?epoch=nearFuture"
    );
    let http_url = build_place_http_url(
        "https://webizen.au/",
        "cotter-corridor",
        "community-grounds",
        TimeViewport::NearFuture,
    );
    assert_eq!(
        http_url,
        "https://webizen.au/cotter/?zone=community-grounds&epoch=nearFuture"
    );
    let local_http_url = build_place_http_url(
        "http://localhost:8787",
        "field-studio",
        "riparian-creek",
        TimeViewport::Present,
    );
    assert_eq!(
        local_http_url,
        "http://localhost:8787/?realm=field-studio-camp&zone=riparian-creek&epoch=present"
    );
    let iframe = build_embed_iframe_html(
        "https://webizen.au/",
        "M1",
        "community-grounds",
        TimeViewport::NearFuture,
    );
    assert!(iframe.contains("https://webizen.au/cotter/?zone=community-grounds&amp;epoch=nearFuture&amp;embed=1"));
    assert!(iframe.contains("credentialless"));
    assert!(iframe.contains(r#"allow="fullscreen""#));
}

#[test]
fn policy_no_banned_tokens_or_wage_sermons_in_civics_kit_hud() {
    let banned_vocab = [
        concat!("tes", "la"),
        concat!("space", "x"),
        concat!("el", "on"),
        concat!("sover", "eign"),
        concat!("wages", "remainnecessary"),
    ];
    let mut corpus = String::new();
    corpus.push_str(PRICE_HONESTY_LABEL);
    for vp in TimeViewport::ALL {
        corpus.push(' ');
        corpus.push_str(vp.short_label());
        corpus.push(' ');
        corpus.push_str(vp.epistemic_note());
    }
    for n in default_noticeboard_entries() {
        corpus.push(' ');
        corpus.push_str(&n.title);
        corpus.push(' ');
        corpus.push_str(&n.detail);
    }
    for slug in [
        "noticeboard",
        "ablution",
        "laundry",
        "kitchen",
        "powered-site-bay",
        "skid-iso-20-plant",
        "skid-mod-compute",
        "skid-iso-20-synfuel",
        "skid-iso-20-materials",
        "project-connect-node",
        "river-pontoon",
        "reed-bed-wetland",
        "orchard-fruit-tree",
    ] {
        let card = CivicsArtefactCard::preset(slug).unwrap();
        corpus.push_str(&render_inspector_html(
            &card,
            TimeViewport::NearFuture,
            InspectorTab::Artefact,
            None,
        ));
    }
    let low = corpus.to_ascii_lowercase();
    for needle in banned_vocab {
        assert!(!low.contains(needle), "banned token {needle} found");
    }
}
