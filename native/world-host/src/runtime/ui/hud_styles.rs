//! Compass scale pill DOM installation; styling and responsive layout live in VibeScript (`site/world/hud-style.vibe` & `hud-layout.vibe`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;

pub(super) fn install_compass_scale() -> Result<(), JsValue> {
    let pill = element("native-compass-scale", "aside")?;
    pill.set_attribute("aria-label", "Heading compass, corridor zone, and OCS scale frame")?;
    pill.set_attribute("data-ocs-regime", "LocalEnu")?;
    pill.set_text_content(None);

    let heading = doc().create_element("span")?;
    heading.set_id("native-compass-heading");
    heading.set_class_name("compass-chip");
    heading.set_text_content(Some("N · 000°"));
    pill.append_child(&heading)?;

    let sep1 = doc().create_element("span")?;
    sep1.set_class_name("compass-sep");
    sep1.set_attribute("aria-hidden", "true")?;
    sep1.set_text_content(Some("·"));
    pill.append_child(&sep1)?;

    let zone = doc().create_element("span")?;
    zone.set_id("native-compass-zone");
    zone.set_class_name("compass-chip");
    zone.set_text_content(Some("Field Studio"));
    pill.append_child(&zone)?;

    let sep2 = doc().create_element("span")?;
    sep2.set_class_name("compass-sep");
    sep2.set_attribute("aria-hidden", "true")?;
    sep2.set_text_content(Some("·"));
    pill.append_child(&sep2)?;

    let ocs = doc().create_element("span")?;
    ocs.set_id("native-compass-ocs");
    ocs.set_class_name("compass-chip compass-ocs");
    ocs.set_text_content(Some("5 m"));
    pill.append_child(&ocs)?;

    let sep3 = doc().create_element("span")?;
    sep3.set_class_name("compass-sep");
    sep3.set_attribute("aria-hidden", "true")?;
    sep3.set_text_content(Some("·"));
    pill.append_child(&sep3)?;

    let ver = doc().create_element("span")?;
    ver.set_id("native-hud-ver");
    ver.set_class_name("hud-ver");
    ver.set_attribute("title", "Webizen environment version")?;
    ver.set_text_content(Some("v0.0.3.4+r7"));
    pill.append_child(&ver)?;

    super::vibe_hud::request_vibe_hud_refresh();
    Ok(())
}
