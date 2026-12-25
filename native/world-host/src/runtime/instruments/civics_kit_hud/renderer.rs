//! Pure HTML renderer for `#webizen-civics-inspector`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::epochs::{default_noticeboard_entries, InspectorTab, TimeViewport};
use super::presets::CivicsArtefactCard;
use super::state::{esc_html, format_thermal_bus_kw, LAST_DECISION_SUMMARY};
use super::{ISO_SKID_BAY_COUNT, ISO_SKID_BAY_PITCH_M, PRICE_HONESTY_LABEL};
use std::fmt::Write as _;

/// Pure HTML renderer for `#webizen-civics-inspector`.
pub fn render_inspector_html(
    card: &CivicsArtefactCard,
    epoch: TimeViewport,
    tab: InspectorTab,
    copied_embed: Option<&(String, String)>,
) -> String {
    let show_noticeboard = tab == InspectorTab::Noticeboard || card.is_noticeboard();
    let class_badge_bg = if card.entity_class.contains("CivicAsset") {
        "rgba(182, 130, 56, 0.28)"
    } else {
        "rgba(74, 154, 102, 0.34)"
    };
    let class_note = if card.entity_class.contains("CivicAsset") {
        "Government-owned civic asset (`civics:CivicAsset`) — distinct from people-led civics."
    } else {
        "People-led civics infrastructure (`made:CivicsFacility` / made-world kit)."
    };

    let mut out = String::with_capacity(2048);
    let _ = write!(
        out,
        concat!(
            r#"<div style="display:flex;justify-content:space-between;align-items:flex-start;gap:8px;margin-bottom:8px;">"#,
            r#"<div><div style="font-size:11px;text-transform:uppercase;letter-spacing:0.06em;color:#a9bdb0;">Civics Kit Inspector</div>"#,
            r#"<h3 style="margin:2px 0 0 0;font-size:14px;line-height:1.25;color:#f4f7f2;">{}</h3></div>"#,
            r#"<button type="button" data-civics-act="close" style="border:1px solid rgba(255,255,255,0.22);background:transparent;color:#f4f7f2;border-radius:7px;padding:3px 8px;font-size:11px;cursor:pointer;">Close</button>"#,
            r#"</div>"#,
            r#"<div style="display:flex;gap:6px;margin-bottom:8px;">"#,
            r#"<button type="button" data-civics-tab="artefact" aria-selected="{}" style="flex:1;border:1px solid rgba(255,255,255,0.18);background:{};color:#f4f7f2;border-radius:7px;padding:5px 8px;font-size:11.5px;font-weight:600;cursor:pointer;">Artefact &amp; STEM</button>"#,
            r#"<button type="button" data-civics-tab="noticeboard" aria-selected="{}" style="flex:1;border:1px solid rgba(255,255,255,0.18);background:{};color:#f4f7f2;border-radius:7px;padding:5px 8px;font-size:11.5px;font-weight:600;cursor:pointer;">Noticeboard</button>"#,
            r#"</div>"#,
            r#"<div style="display:flex;flex-wrap:wrap;gap:5px;align-items:center;margin-bottom:8px;font-size:11px;">"#,
            r#"<span style="padding:2px 7px;border-radius:999px;background:{};border:1px solid rgba(154,232,179,0.45);font-weight:600;">{}</span>"#,
            r#"<span style="padding:2px 7px;border-radius:999px;background:rgba(255,255,255,0.08);border:1px solid rgba(255,255,255,0.16);">{}</span>"#,
            r#"<span style="color:#a9bdb0;">{}</span>"#,
            r#"</div>"#,
        ),
        esc_html(&card.title),
        if !show_noticeboard { "true" } else { "false" },
        if !show_noticeboard {
            "rgba(74, 154, 102, 0.42)"
        } else {
            "rgba(255, 255, 255, 0.06)"
        },
        if show_noticeboard { "true" } else { "false" },
        if show_noticeboard {
            "rgba(74, 154, 102, 0.42)"
        } else {
            "rgba(255, 255, 255, 0.06)"
        },
        class_badge_bg,
        esc_html(&card.entity_class),
        esc_html(epoch.short_label()),
        esc_html(&card.pathway),
    );

    let _ = write!(
        out,
        r#"<p style="margin:0 0 8px 0;font-size:11px;line-height:1.35;color:#b4c8ba;">{} {}</p>"#,
        esc_html(class_note),
        esc_html(epoch.epistemic_note()),
    );

    if show_noticeboard {
        let notices = default_noticeboard_entries();
        out.push_str(
            r#"<div style="display:flex;flex-direction:column;gap:6px;margin-bottom:8px;">"#,
        );
        for item in &notices {
            let _ = write!(
                out,
                concat!(
                    r#"<div style="border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04);border-radius:8px;padding:7px 9px;">"#,
                    r#"<div style="display:flex;justify-content:space-between;gap:6px;font-size:10.5px;color:#9edfb3;font-weight:600;"><span>{}</span><span>{}</span></div>"#,
                    r#"<div style="font-size:12.5px;font-weight:700;color:#f4f7f2;margin:2px 0;">{}</div>"#,
                    r#"<div style="font-size:11px;line-height:1.38;color:#c6d7cb;">{}</div>"#,
                    r#"</div>"#
                ),
                esc_html(&item.category),
                esc_html(&item.schedule),
                esc_html(&item.title),
                esc_html(&item.detail),
            );
        }
        out.push_str("</div>");
    } else {
        let _ = write!(
            out,
            concat!(
                r#"<div style="border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04);border-radius:8px;padding:8px 9px;margin-bottom:8px;font-size:11.5px;line-height:1.45;">"#,
                r#"<div><strong>Slug:</strong> <code>{}</code></div>"#,
                r#"<div><strong>DID:</strong> <code style="word-break:break-all;">{}</code></div>"#,
                r#"<div><strong>Placement:</strong> {} · <strong>Water:</strong> {} · <strong>Collision:</strong> {}</div>"#,
                r#"<div><strong>Dimensions:</strong> {:.2} × {:.2} × {:.2} m · <strong>Mass:</strong> {:.0} kg · <strong>Mount:</strong> {}</div>"#,
                r#"</div>"#,
            ),
            esc_html(&card.slug),
            esc_html(&card.did),
            esc_html(&card.substrate),
            esc_html(&card.water_relation),
            esc_html(&card.collision_response),
            card.dimensions_m[0],
            card.dimensions_m[1],
            card.dimensions_m[2],
            card.curb_mass_kg,
            esc_html(&card.mount),
        );

        if card.bay_info.is_some()
            || card.thermal_export_kw.is_some()
            || card.mount == "iso_skid"
            || card.mount == "skid_bay"
        {
            out.push_str(r#"<div style="border:1px solid rgba(154,232,179,0.28);background:rgba(45,108,66,0.18);border-radius:8px;padding:7px 9px;margin-bottom:8px;font-size:11.5px;line-height:1.4;">"#);
            let _ = write!(
                out,
                r#"<div><strong>BayBus Rack:</strong> {} bays @ {:.2} m pitch</div>"#,
                ISO_SKID_BAY_COUNT, ISO_SKID_BAY_PITCH_M
            );
            if let Some(ref info) = card.bay_info {
                let _ = write!(out, r#"<div>{}</div>"#, esc_html(info));
            }
            if let Some(kw) = card.thermal_export_kw {
                let _ = write!(
                    out,
                    r#"<div><strong>ThermalBus:</strong> {}</div>"#,
                    esc_html(&format_thermal_bus_kw(kw))
                );
            }
            out.push_str("</div>");
        }

        if card.capex_aud.is_some()
            || card.opex_aud_yr.is_some()
            || card.annual_energy_kwh.is_some()
        {
            out.push_str(r#"<div style="border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.04);border-radius:8px;padding:7px 9px;margin-bottom:8px;font-size:11.5px;line-height:1.4;">"#);
            if let Some(capex) = card.capex_aud {
                let _ = write!(out, r#"<div><strong>Capex:</strong> AUD ${:.0}</div>"#, capex);
            }
            if let Some(opex) = card.opex_aud_yr {
                let _ = write!(out, r#"<div><strong>Opex:</strong> AUD ${:.0} / yr</div>"#, opex);
            }
            if let Some(kwh) = card.annual_energy_kwh {
                let note = if kwh < 0.0 { " (net generation)" } else { "" };
                let _ = write!(
                    out,
                    r#"<div><strong>Annual Energy:</strong> {:.0} kWh/yr{}</div>"#,
                    kwh, note
                );
            }
            let _ = write!(
                out,
                r#"<div style="margin-top:3px;font-size:10.5px;color:#d6c79c;">{}</div>"#,
                esc_html(PRICE_HONESTY_LABEL)
            );
            out.push_str("</div>");
        }

        if !card.stem_factors.is_empty() || !card.stem_violations.is_empty() {
            out.push_str(r#"<div style="margin-bottom:8px;font-size:11px;">"#);
            if !card.stem_factors.is_empty() {
                let _ = write!(
                    out,
                    r#"<div class="civics-stem-ok" style="color:#a9bdb0;margin-bottom:3px;"><strong>STEM Factors:</strong> <code>{}</code></div>"#,
                    esc_html(&card.stem_factors.join(", "))
                );
            }
            if !card.stem_violations.is_empty() {
                let _ = write!(
                    out,
                    r#"<div class="civics-stem-warn" style="color:#ffb4a2;background:rgba(160,40,30,0.28);border:1px solid rgba(255,140,120,0.45);border-radius:6px;padding:4px 7px;"><strong>STEM Violations:</strong> <code>{}</code></div>"#,
                    esc_html(&card.stem_violations.join(", "))
                );
            }
            out.push_str("</div>");
        }

        let _ = write!(
            out,
            r#"<div style="font-size:11px;color:#b4c8ba;margin-bottom:8px;"><strong>Active Clip:</strong> <code>{}</code> ({} clips) · {}</div>"#,
            esc_html(if card.active_clip.is_empty() {
                "none"
            } else {
                &card.active_clip
            }),
            card.animation_clips.len(),
            esc_html(&card.hmc_range_summary),
        );
    }

    out.push_str(r#"<div class="civics-uri-row" style="display:flex;flex-wrap:wrap;gap:6px;">"#);
    if !show_noticeboard && !card.animation_clips.is_empty() {
        out.push_str(r#"<button type="button" data-civics-act="cycle-clip" style="flex:1;min-width:130px;border:1px solid rgba(255,255,255,0.22);background:rgba(255,255,255,0.08);color:#f4f7f2;border-radius:8px;padding:6px 9px;font-size:11.5px;font-weight:600;cursor:pointer;">Cycle Animation Clip</button>"#);
    }
    out.push_str(r#"<button type="button" data-civics-act="evaluate-proposal" style="flex:1;min-width:165px;border:1px solid rgba(243,210,133,0.55);background:rgba(210,168,102,0.22);color:#fff6dc;border-radius:8px;padding:6px 9px;font-size:11.5px;font-weight:600;cursor:pointer;">Evaluate Cooperative Proposal</button>"#);
    out.push_str(r#"<button type="button" data-civics-act="copy-place-uri" style="flex:1;min-width:140px;border:1px solid rgba(154,232,179,0.55);background:rgba(74,154,102,0.34);color:#ffffff;border-radius:8px;padding:6px 9px;font-size:11.5px;font-weight:600;cursor:pointer;">Copy Place Link / Embed</button>"#);
    out.push_str("</div>");

    if let Some(summary) = LAST_DECISION_SUMMARY.with(|s| s.borrow().clone()) {
        let _ = write!(
            out,
            r#"<div class="civics-decision-receipt" style="margin-top:8px;padding:7px 9px;border-radius:8px;border:1px solid rgba(154,232,179,0.38);background:rgba(22,58,42,0.45);font-size:11px;line-height:1.4;color:#dff6e7;"><strong>Cooperative Decision Receipt:</strong> {}</div>"#,
            esc_html(&summary),
        );
    }

    if let Some((uri, iframe)) = copied_embed {
        let _ = write!(
            out,
            concat!(
                r#"<div style="margin-top:8px;display:flex;flex-direction:column;gap:4px;font-size:10.5px;color:#a9bdb0;">"#,
                r#"<label>Place HTTP Link</label><input type="text" readonly value="{}" style="width:100%;box-sizing:border-box;border:1px solid rgba(255,255,255,0.18);background:rgba(8,13,11,0.9);color:#f4f7f2;border-radius:6px;padding:4px 6px;font-size:10.5px;">"#,
                r#"<label>dev.civics.au Embed</label><input type="text" readonly value="{}" style="width:100%;box-sizing:border-box;border:1px solid rgba(255,255,255,0.18);background:rgba(8,13,11,0.9);color:#f4f7f2;border-radius:6px;padding:4px 6px;font-size:10.5px;">"#,
                r#"</div>"#
            ),
            esc_html(uri),
            esc_html(iframe),
        );
    }

    out
}
