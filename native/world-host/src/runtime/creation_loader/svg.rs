//! Creation Loader SVG wordmark, constellation ring, and historical mark rendering.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::state::{
    add_class, parse_path_bounds, prefers_reduced_motion, remove_class, LoaderArtBundle, LOADER_ID,
    SVG_NS,
};
use wasm_bindgen::JsCast;

pub(super) fn draw_wordmark(bundle: &LoaderArtBundle) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(root) = doc.get_element_by_id(LOADER_ID) else {
        return;
    };
    let Ok(Some(wm)) = root.query_selector(".cl-wordmark") else {
        return;
    };
    let Some(wm_art) = bundle.art.get("wordmark") else {
        return;
    };
    wm.set_text_content(Some(""));
    if let Some(ref vb) = wm_art.view_box {
        let _ = wm.set_attribute("viewBox", vb);
    }
    for d in &wm_art.d {
        if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
            let _ = p.set_attribute("d", d);
            let _ = p.set_attribute("style", "--len:680");
            let _ = wm.append_child(&p);
        }
    }
    add_class(&wm, "cl-live");
}

pub(super) fn constellate_mark(
    doc: &web_sys::Document,
    root: &web_sys::Element,
    bundle: &LoaderArtBundle,
    idx: usize,
) {
    let count = bundle.marks.len().saturating_sub(1);
    if count == 0 || idx >= count {
        return;
    }
    let Ok(Some(ring)) = root.query_selector(".cl-ring") else {
        return;
    };
    let k = &bundle.marks[idx].id;
    let Some(entry) = bundle.art.get(k) else {
        return;
    };
    let a = (idx as f64) / (count as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
    let r = 255.0_f64;
    if let Ok(g) = doc.create_element_ns(Some(SVG_NS), "g") {
        let _ = g.set_attribute("class", "cl-star");
        let _ = g.set_attribute(
            "transform",
            &format!("translate({:.1} {:.1})", a.cos() * r, a.sin() * r),
        );
        if let Ok(inner) = doc.create_element_ns(Some(SVG_NS), "g") {
            let tf = if k == "glyph" {
                "scale(.32) translate(-39 -75)"
            } else {
                "scale(.32)"
            };
            let _ = inner.set_attribute("transform", tf);
            for d in &entry.d {
                if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
                    let _ = p.set_attribute("d", d);
                    let _ = p.set_attribute("class", &format!("cl-{k}"));
                    let _ = inner.append_child(&p);
                }
            }
            let _ = g.append_child(&inner);
        }
        let _ = ring.append_child(&g);
    }
    if idx > 0 {
        let b =
            ((idx - 1) as f64) / (count as f64) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
        if let Ok(link) = doc.create_element_ns(Some(SVG_NS), "path") {
            let _ = link.set_attribute("class", "cl-link");
            let _ = link.set_attribute(
                "d",
                &format!(
                    "M{:.1} {:.1}A{r:.0} {r:.0} 0 0 1 {:.1} {:.1}",
                    b.cos() * r,
                    b.sin() * r,
                    a.cos() * r,
                    a.sin() * r
                ),
            );
            let _ = ring.append_child(&link);
        }
    }
}

pub(super) fn show_mark(
    doc: &web_sys::Document,
    root: &web_sys::Element,
    bundle: &LoaderArtBundle,
    idx: usize,
) {
    let Some(mark) = bundle.marks.get(idx) else {
        return;
    };
    if let Ok(Some(el)) = root.query_selector(".cl-era") {
        el.set_text_content(Some(&mark.era));
    }
    if let Ok(Some(el)) = root.query_selector(".cl-title") {
        el.set_text_content(Some(&mark.title));
    }
    if let Ok(Some(el)) = root.query_selector(".cl-line") {
        el.set_text_content(Some(&mark.line));
    }
    if let Ok(Some(cap)) = root.query_selector(".cl-caption") {
        add_class(&cap, "cl-in");
    }
    let Ok(Some(svg)) = root.query_selector(".cl-mark") else {
        return;
    };
    remove_class(&svg, "cl-live");
    svg.set_text_content(Some(""));

    let Ok(g) = doc.create_element_ns(Some(SVG_NS), "g") else {
        return;
    };
    let _ = g.set_attribute("class", &format!("cl-g cl-{}", mark.id));
    let reduced = prefers_reduced_motion();

    if mark.id == "world" {
        let order = ["hand", "wedges", "wave", "spiral", "glyph", "orbit", "helix", "network"];
        for (i, k) in order.iter().enumerate() {
            if let Some(ent) = bundle.art.get(*k) {
                let a = (i as f64) / (order.len() as f64) * std::f64::consts::TAU
                    - std::f64::consts::FRAC_PI_2;
                if let Ok(sub) = doc.create_element_ns(Some(SVG_NS), "g") {
                    let _ = sub.set_attribute(
                        "transform",
                        &format!(
                            "translate({:.1} {:.1}) scale(.28)",
                            a.cos() * 82.0,
                            a.sin() * 82.0
                        ),
                    );
                    for d in &ent.d {
                        if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
                            let _ = p.set_attribute("d", d);
                            let _ = p.set_attribute("class", &format!("cl-p cl-{k}"));
                            if *k == "glyph" {
                                let _ = p.set_attribute("transform", "translate(-39 -75)");
                            }
                            let _ = p.set_attribute("style", "--len:520");
                            let _ = sub.append_child(&p);
                        }
                    }
                    let _ = g.append_child(&sub);
                }
            }
        }
        if let Ok(c) = doc.create_element_ns(Some(SVG_NS), "circle") {
            let _ = c.set_attribute("r", "24");
            let _ = c.set_attribute("class", "cl-p cl-sun");
            let _ = c.set_attribute("style", "--len:180");
            let _ = g.append_child(&c);
        }
        let _ = svg.set_attribute("viewBox", "-130 -130 260 260");
    } else if let Some(entry) = bundle.art.get(&mark.id) {
        let total = entry.d.len().max(1);
        for (i, d) in entry.d.iter().enumerate() {
            if let Ok(p) = doc.create_element_ns(Some(SVG_NS), "path") {
                let _ = p.set_attribute("d", d);
                let _ = p.set_attribute("class", "cl-p");
                let delay_ms = if reduced { 0 } else { (i * 800) / total };
                let _ =
                    p.set_attribute("style", &format!("--len:640;animation-delay:{delay_ms}ms"));
                let _ = g.append_child(&p);
            }
        }
        if let Some(ref vb) = entry.view_box {
            let _ = svg.set_attribute("viewBox", vb);
        } else if let Some((x0, y0, x1, y1)) = parse_path_bounds(&entry.d) {
            let pad = (x1 - x0).max(y1 - y0) * 0.14;
            let _ = svg.set_attribute(
                "viewBox",
                &format!(
                    "{:.1} {:.1} {:.1} {:.1}",
                    x0 - pad,
                    y0 - pad,
                    (x1 - x0) + pad * 2.0,
                    (y1 - y0) + pad * 2.0
                ),
            );
        } else {
            let _ = svg.set_attribute("viewBox", "-110 -110 220 220");
        }
        if mark.id == "hand" {
            if let Ok(halo_node) = g.clone_node_with_deep(true) {
                if let Ok(halo_el) = halo_node.dyn_into::<web_sys::Element>() {
                    let _ = halo_el.set_attribute("class", "cl-halo");
                    let _ = svg.append_child(&halo_el);
                }
            }
        }
    }
    let _ = svg.append_child(&g);
    add_class(&svg, "cl-live");
}
