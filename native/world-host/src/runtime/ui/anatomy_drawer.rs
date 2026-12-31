// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Subject-aware anatomy and personal wellbeing dyad drawer (`#native-anatomy-drawer`).

use super::super::*;
use super::drawers::{set_active_top_drawer, set_atlas_drawer_open};
use super::events_sky::emit_custom_event;
use super::hud_sync::sync_dynamic_hud;
use super::state::{
    button, clean_label, is_element_open, read_js_bool, read_js_string, read_js_usize,
    read_window_global, sync_minimap_visibility, HUD_UI,
};

const AWAITING_VOLUME_MSG: &str = "Awaiting subterranean/anatomical volume mount";

fn has_resident_anatomy_volume() -> bool {
    let tel = read_window_global("__webizenAnatomyTelemetry");
    read_js_bool(&tel, "applied_to_portal").unwrap_or(false)
        && read_js_usize(&tel, "anatomy_active_vertices").unwrap_or(0) > 0
}

fn has_resident_rhizosphere_volume() -> bool {
    let tel = read_window_global("__webizenRhizosphereTelemetry");
    let slots_ok = read_js_usize(&tel, "rhizosphere_slots_mounted")
        .or_else(|| read_js_bool(&tel, "sha256_verified").map(|b| usize::from(b)))
        .unwrap_or(0)
        > 0;
    let tris = read_js_usize(&tel, "root_triangles").unwrap_or(0);
    let emf = read_js_usize(&tel, "emf_cells").unwrap_or(0);
    slots_ok && (tris > 0 || emf > 0)
}

const ANATOMY_DEFAULT_SUBJECT_ID: &str = "explorer-tim";
const ANATOMY_DEFAULT_SUBJECT_LABEL: &str = "Tim · Homo sapiens (Adult Male XY)";
const ANATOMY_DEFAULT_ORGAN: &str = "whole-body-ecorche";
const ANATOMY_ORGANS: [(&str, &str); 9] = [
    ("whole-body-ecorche", "Whole-Body Écorché"),
    ("heart", "Heart"),
    ("brain", "Brain"),
    ("lungs", "Lungs"),
    ("liver", "Liver"),
    ("kidneys", "Kidneys"),
    ("spine", "Spine"),
    ("ribcage", "Ribcage"),
    ("pelvis", "Pelvis"),
];

pub(super) fn current_anatomy_subject_id() -> String {
    HUD_UI.with(|h| {
        let s = h.borrow();
        if s.anatomy_subject_id.is_empty() {
            ANATOMY_DEFAULT_SUBJECT_ID.to_string()
        } else {
            s.anatomy_subject_id.clone()
        }
    })
}

pub(super) fn current_anatomy_organ() -> String {
    HUD_UI.with(|h| {
        let s = h.borrow();
        if s.anatomy_selected_organ.is_empty() {
            ANATOMY_DEFAULT_ORGAN.to_string()
        } else {
            s.anatomy_selected_organ.clone()
        }
    })
}

pub(super) fn set_anatomy_drawer_open(open: bool) {
    let d = doc();
    if open {
        #[cfg(target_arch = "wasm32")]
        super::super::explorer_ui::close_drawer();
        set_atlas_drawer_open(false);
        if is_element_open(&d, "native-dash-phone") {
            set_active_top_drawer(None, false);
        }
    }
    if let Some(drawer) = d.get_element_by_id("native-anatomy-drawer") {
        let _ = if open {
            drawer.remove_attribute("hidden")
        } else {
            drawer.set_attribute("hidden", "")
        };
    }
    if let Some(btn) = d.get_element_by_id("native-anatomy-toggle") {
        let _ = btn.set_attribute("aria-expanded", if open { "true" } else { "false" });
    }
    sync_minimap_visibility();
}

fn sync_anatomy_organ_buttons(selected_slug: &str) {
    let d = doc();
    let norm = selected_slug.trim().to_ascii_lowercase();
    let mut matched_label: Option<&str> = None;
    for (slug, label) in ANATOMY_ORGANS {
        let btn_id = format!("native-anatomy-organ-{slug}");
        let active = slug == norm.as_str();
        if active {
            matched_label = Some(label);
        }
        if let Some(btn) = d.get_element_by_id(&btn_id) {
            let _ = btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
    }
    if let Some(label) = matched_label {
        let msg = if has_resident_anatomy_volume() {
            format!("Active anatomical focus: {label} ({norm}).")
        } else {
            AWAITING_VOLUME_MSG.to_string()
        };
        text("native-anatomy-organ-status", &msg);
    }
}

fn select_anatomy_organ(slug: &str, label: &str) {
    set_anatomy_drawer_subject_view(
        false,
        ANATOMY_DEFAULT_SUBJECT_ID,
        ANATOMY_DEFAULT_SUBJECT_LABEL,
        None,
    );
    HUD_UI.with(|h| {
        let mut st = h.borrow_mut();
        st.anatomy_subject_id = ANATOMY_DEFAULT_SUBJECT_ID.to_string();
        st.anatomy_selected_organ = slug.to_string();
    });
    sync_anatomy_organ_buttons(slug);
    let msg = if has_resident_anatomy_volume() {
        format!("Active anatomical focus: {label} ({slug}).")
    } else {
        AWAITING_VOLUME_MSG.to_string()
    };
    text("native-anatomy-organ-status", &msg);
    emit_custom_event(
        "webizen:anatomy-select-organ",
        &json!({
            "organ": slug,
            "label": label,
            "subject": ANATOMY_DEFAULT_SUBJECT_ID,
        }),
    );
}

fn set_anatomy_drawer_subject_view(
    is_species: bool,
    subject_id: &str,
    subject_label: &str,
    species_status: Option<&str>,
) {
    let d = doc();
    HUD_UI.with(|h| {
        h.borrow_mut().anatomy_subject_id = subject_id.to_string();
    });
    text(
        "native-anatomy-subject-kind",
        if is_species {
            "Active Species Anatomy Target"
        } else {
            "Active Personal Dyad Target"
        },
    );
    text("native-anatomy-subject-name", subject_label);
    if let Some(tim_card) = d.get_element_by_id("native-anatomy-tim-card") {
        let _ = if is_species {
            tim_card.set_attribute("hidden", "")
        } else {
            tim_card.remove_attribute("hidden")
        };
    }
    if let Some(sp_card) = d.get_element_by_id("native-anatomy-species-card") {
        let _ = if is_species {
            sp_card.remove_attribute("hidden")
        } else {
            sp_card.set_attribute("hidden", "")
        };
    }
    if is_species {
        text("native-anatomy-species-uri", subject_id);
        let fallback = if has_resident_rhizosphere_volume() {
            "Anatomical & rhizosphere inspection active for selected intenteco species."
        } else {
            AWAITING_VOLUME_MSG
        };
        text(
            "native-anatomy-species-status",
            species_status
                .filter(|_| has_resident_rhizosphere_volume())
                .unwrap_or(fallback),
        );
    }
}

fn reset_anatomy_to_tim() {
    set_anatomy_drawer_subject_view(
        false,
        ANATOMY_DEFAULT_SUBJECT_ID,
        ANATOMY_DEFAULT_SUBJECT_LABEL,
        None,
    );
    select_anatomy_organ(ANATOMY_DEFAULT_ORGAN, "Whole-Body Écorché");
    emit_custom_event(
        "webizen:anatomy-toggle",
        &json!({
            "active": true,
            "subject": ANATOMY_DEFAULT_SUBJECT_ID,
            "organ": ANATOMY_DEFAULT_ORGAN,
        }),
    );
}

pub(super) fn apply_anatomy_state(detail: &JsValue) {
    let kind = read_js_string(detail, "kind");
    let species_class = read_js_string(detail, "species_class");
    let taxon_raw = read_js_string(detail, "taxon")
        .or_else(|| read_js_string(detail, "species"))
        .or_else(|| read_js_string(detail, "uri"))
        .or_else(|| read_js_string(detail, "subject_id"))
        .or_else(|| read_js_string(detail, "id"))
        .unwrap_or_default();
    let label_raw = read_js_string(detail, "subject_label")
        .or_else(|| read_js_string(detail, "label"))
        .or_else(|| read_js_string(detail, "name"))
        .or_else(|| read_js_string(detail, "subject"))
        .unwrap_or_default();
    let status_raw = read_js_string(detail, "status")
        .or_else(|| read_js_string(detail, "rhizosphere_status"))
        .or_else(|| read_js_string(detail, "summary"));
    let organ_raw = read_js_string(detail, "organ");
    let open_opt = read_js_bool(detail, "open").or_else(|| read_js_bool(detail, "active"));

    let taxon_norm = taxon_raw.trim().to_ascii_lowercase();
    let is_tim_subject = species_class
        .as_deref()
        .map(|s| s.eq_ignore_ascii_case("homo-sapiens-male"))
        .unwrap_or(false)
        || matches!(
            taxon_norm.as_str(),
            "explorer-tim"
                | "tim"
                | "tim-homo-sapiens"
                | "homo-sapiens"
                | "homo_sapiens"
                | "homo-sapiens-male"
                | "self"
        );

    let is_species = !is_tim_subject
        && (kind.as_deref() == Some("species")
            || species_class.as_deref() == Some("species")
            || taxon_raw.starts_with("intenteco/")
            || label_raw.starts_with("intenteco/")
            || !taxon_raw.is_empty());

    if is_species {
        let id = if !taxon_raw.is_empty() {
            taxon_raw
        } else {
            label_raw.clone()
        };
        let label = if !label_raw.is_empty() {
            clean_label(&label_raw).to_string()
        } else {
            id.clone()
        };
        set_anatomy_drawer_subject_view(true, &id, &label, status_raw.as_deref());
    } else if is_tim_subject || !taxon_raw.is_empty() || !label_raw.is_empty() {
        let label = if !label_raw.is_empty() {
            clean_label(&label_raw).to_string()
        } else {
            ANATOMY_DEFAULT_SUBJECT_LABEL.to_string()
        };
        set_anatomy_drawer_subject_view(false, ANATOMY_DEFAULT_SUBJECT_ID, &label, None);
    }

    if let Some(organ_slug) = organ_raw {
        if !organ_slug.is_empty() {
            HUD_UI.with(|h| h.borrow_mut().anatomy_selected_organ = organ_slug.clone());
            sync_anatomy_organ_buttons(&organ_slug);
        }
    }

    if let Some(open) = open_opt {
        set_anatomy_drawer_open(open);
    }
}

pub(super) fn install_anatomy_drawer(state: &Shared) -> Result<(), JsValue> {
    let drawer = element("native-anatomy-drawer", "aside")?;
    drawer.set_attribute("role", "region")?;
    drawer.set_attribute(
        "aria-label",
        "Subject-aware anatomy and personal health and wellbeing dyad reflection",
    )?;
    drawer.set_attribute("hidden", "")?;
    drawer.set_text_content(None);

    let head = doc().create_element("div")?;
    head.set_class_name("anat-head");
    let title = doc().create_element("h2")?;
    title.set_text_content(Some("Anatomy & Wellbeing Dyad"));
    head.append_child(&title)?;

    let close_btn = button(&head, "✕")?;
    close_btn.set_id("native-anatomy-close");
    close_btn.set_class_name("anat-close");
    close_btn.set_attribute("aria-label", "Close Anatomy and Wellbeing Dyad drawer")?;
    let s_close = state.clone();
    event(close_btn.unchecked_ref(), "click", move |_| {
        set_anatomy_drawer_open(false);
        if super::super::locomotion::anatomy_xray_active() {
            if let Ok(mut w) = s_close.try_borrow_mut() {
                let _ = super::super::locomotion::toggle_anatomy_xray(&mut w);
            }
            super::super::play::html_class(false, "anatomy-xray");
        }
        let subject = current_anatomy_subject_id();
        let organ = current_anatomy_organ();
        emit_custom_event(
            "webizen:anatomy-toggle",
            &json!({ "active": false, "subject": subject, "organ": organ }),
        );
        sync_dynamic_hud(&s_close);
    })?;
    drawer.append_child(&head)?;

    let subject_box = doc().create_element("div")?;
    subject_box.set_class_name("anat-subject");
    let subject_kind = doc().create_element("small")?;
    subject_kind.set_id("native-anatomy-subject-kind");
    subject_kind.set_text_content(Some("Active Personal Dyad Target"));
    let subject_name = doc().create_element("strong")?;
    subject_name.set_id("native-anatomy-subject-name");
    subject_name.set_text_content(Some(ANATOMY_DEFAULT_SUBJECT_LABEL));
    subject_box.append_child(&subject_kind)?;
    subject_box.append_child(&subject_name)?;
    drawer.append_child(&subject_box)?;

    let tim_card = doc().create_element("section")?;
    tim_card.set_id("native-anatomy-tim-card");
    tim_card.set_class_name("anat-card");
    tim_card.set_attribute("aria-label", "Personal Health and Wellbeing Reflection")?;

    let tim_heading = doc().create_element("h3")?;
    tim_heading.set_text_content(Some("Personal Health & Wellbeing Reflection"));
    tim_card.append_child(&tim_heading)?;

    let custody = doc().create_element("p")?;
    custody.set_class_name("anat-custody");
    custody.set_text_content(Some(
        "Private Sanctuary Custody · Zero-RGBA Q42EMF64 v4 · Non-Diagnostic Co-Inquiry · clinicalReleaseGate: held-pending-qualified-review",
    ));
    tim_card.append_child(&custody)?;

    let organ_grid = doc().create_element("div")?;
    organ_grid.set_id("native-anatomy-organ-grid");
    organ_grid.set_class_name("anat-organ-grid");
    organ_grid.set_attribute("role", "group")?;
    organ_grid.set_attribute("aria-label", "Anatomical focus selector")?;

    for (slug, label) in ANATOMY_ORGANS {
        let btn = button(&organ_grid, label)?;
        btn.set_id(&format!("native-anatomy-organ-{slug}"));
        btn.set_class_name("anat-organ-btn");
        btn.set_attribute("data-organ", slug)?;
        btn.set_attribute(
            "aria-pressed",
            if slug == ANATOMY_DEFAULT_ORGAN { "true" } else { "false" },
        )?;
        event(btn.unchecked_ref(), "click", move |_| {
            select_anatomy_organ(slug, label);
        })?;
    }
    tim_card.append_child(&organ_grid)?;

    let organ_status = doc().create_element("p")?;
    organ_status.set_id("native-anatomy-organ-status");
    organ_status.set_class_name("anat-status");
    organ_status.set_text_content(Some(AWAITING_VOLUME_MSG));
    tim_card.append_child(&organ_status)?;
    drawer.append_child(&tim_card)?;

    let species_card = doc().create_element("section")?;
    species_card.set_id("native-anatomy-species-card");
    species_card.set_class_name("anat-card");
    species_card.set_attribute("aria-label", "Species Anatomy and Rhizosphere Inspection")?;
    species_card.set_attribute("hidden", "")?;

    let sp_heading = doc().create_element("h3")?;
    sp_heading.set_text_content(Some("Species Anatomy & Rhizosphere Inspection"));
    species_card.append_child(&sp_heading)?;

    let sp_uri = doc().create_element("p")?;
    sp_uri.set_id("native-anatomy-species-uri");
    sp_uri.set_class_name("anat-custody");
    sp_uri.set_text_content(Some("intenteco/*"));
    species_card.append_child(&sp_uri)?;

    let sp_status = doc().create_element("p")?;
    sp_status.set_id("native-anatomy-species-status");
    sp_status.set_class_name("anat-status");
    sp_status.set_text_content(Some(AWAITING_VOLUME_MSG));
    species_card.append_child(&sp_status)?;

    let switch_tim = button(&species_card, "Inspect My Dyad (Tim)")?;
    switch_tim.set_id("native-anatomy-switch-tim");
    switch_tim.set_class_name("anat-switch-btn");
    event(switch_tim.unchecked_ref(), "click", move |_| {
        reset_anatomy_to_tim();
    })?;
    drawer.append_child(&species_card)?;

    Ok(())
}
