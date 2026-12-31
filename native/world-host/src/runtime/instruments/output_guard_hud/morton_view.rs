// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! OUT-06 Morton Z-Order 2D Atlas Explorer SVG & UV table renderer.

use super::*;
use crate::runtime::anvil_output_guard::{morton_decode_2d, morton_encode_2d, MortonAtlas2D};
use std::fmt::Write as _;

pub(super) fn render_morton_explorer(clamp_to_capacity: bool) -> Result<(), JsValue> {
    let view = doc()
        .get_element_by_id("native-output-morton-view")
        .ok_or(err("Missing Morton atlas container"))?;
    view.set_text_content(None);
    let side_log2: u32 = if select_value("native-output-morton-side") == "3" { 3 } else { 2 };
    let atlas = MortonAtlas2D::new(2048, 2048, side_log2).with_gutter_texels(0.5);
    let cap = atlas.tile_capacity();

    let mut tile_index: u32 = input_value("native-output-morton-tile")
        .trim()
        .parse()
        .map_err(|_| err("Enter an integer Morton tile index"))?;
    if clamp_to_capacity && tile_index >= cap {
        tile_index = cap - 1;
    }
    if let Some(tile_input) = doc()
        .get_element_by_id("native-output-morton-tile")
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
    {
        tile_input.set_max(&(cap - 1).to_string());
        if clamp_to_capacity {
            tile_input.set_value(&tile_index.to_string());
        }
    }
    if tile_index >= cap {
        return Err(err(format!("Tile index must be between 0 and {}", cap - 1)));
    }

    let coord = morton_decode_2d(tile_index);
    let morton_code = morton_encode_2d(coord.x, coord.y);
    let bounds = atlas.tile_uv_bounds(tile_index).ok_or(err("Tile index outside Morton atlas"))?;
    let tile_px = atlas.tile_pixel_size();
    let center_uv = atlas
        .try_atlas_uv_for_tile(tile_index, [0.5, 0.5])
        .unwrap_or_else(|| atlas.atlas_uv_for_tile(tile_index, [0.5, 0.5]));
    let sub0_uv = atlas.atlas_uv_for_subquadrant(tile_index, 0, [0.5, 0.5]);

    let (side, pad, grid_px) = (atlas.tiles_per_side(), 12.0f32, 296.0f32);
    let cell = grid_px / side as f32;
    let font_px = if side <= 4 { 11 } else { 9 };
    let (mut rects, mut curve_pts, mut labels) = (String::new(), String::new(), String::new());
    for idx in 0..cap {
        let c = morton_decode_2d(idx);
        let (x0, y0) = (pad + f32::from(c.x) * cell, pad + f32::from(c.y) * cell);
        let (cx, cy, sel) = (x0 + cell * 0.5, y0 + cell * 0.5, idx == tile_index);
        let (fill, stroke, sw) = if sel {
            ("#fde6c4", "#9a3412", "2.2")
        } else {
            ("#efe8d4", "#a99e82", "1")
        };
        let _ = write!(
            rects,
            "<rect x=\"{x0:.1}\" y=\"{y0:.1}\" width=\"{cell:.1}\" height=\"{cell:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>"
        );
        if sel {
            let g = 3.5f32.min(cell * 0.14);
            let gw = (cell - g * 2.0).max(2.0);
            let _ = write!(
                rects,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{gw:.1}\" height=\"{gw:.1}\" fill=\"none\" stroke=\"#c2410c\" stroke-dasharray=\"3 2\" stroke-width=\"1.2\"/>",
                x0 + g,
                y0 + g
            );
        }
        let _ = write!(curve_pts, "{cx:.1},{cy:.1} ");
        let _ = write!(
            labels,
            "<text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"{font_px}\" font-weight=\"{}\" fill=\"{}\">{idx}</text>",
            cy + 4.0,
            if sel { "700" } else { "500" },
            if sel { "#7c2d12" } else { "#24362e" }
        );
    }
    let (sel_cx, sel_cy) = (
        pad + (f32::from(coord.x) + 0.5) * cell,
        pad + (f32::from(coord.y) + 0.5) * cell,
    );
    let svg_wrap = add(&view, "div", "native-output-morton-svg", "")?;
    svg_wrap.set_inner_html(&format!(
        "<svg viewBox=\"0 0 320 320\" width=\"320\" height=\"320\" role=\"img\" aria-label=\"OUT-06 {side}x{side} Morton Z-order curve highlighting tile {tile_index}\" style=\"max-width:100%;height:auto;border:1px solid #d3c9ab;border-radius:8px;background:#f5f0e4;display:block;margin:8px 0;\">{rects}<polyline fill=\"none\" stroke=\"#1c5d46\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"0.78\" points=\"{curve_pts}\"/><circle cx=\"{sel_cx:.1}\" cy=\"{sel_cy:.1}\" r=\"4\" fill=\"#c2410c\"/>{labels}</svg>"
    ));

    let rows = vec![
        vec!["Selected tile / Morton code".into(), format!("Tile {tile_index} -> code {morton_code} (0x{morton_code:04X})")],
        vec!["Coordinates (tx, ty)".into(), format!("({}, {}) in {side}x{side} grid", coord.x, coord.y)],
        vec!["Atlas & tile resolution".into(), format!("2048x2048 px ({}x{} px per tile)", tile_px[0], tile_px[1])],
        vec!["Raw UV bounds".into(), format!("u=[{:.6}, {:.6}], v=[{:.6}, {:.6}]", bounds.raw_u0, bounds.raw_u1, bounds.raw_v0, bounds.raw_v1)],
        vec!["Half-texel gutter (0.5 px) UV bounds".into(), format!("u=[{:.6}, {:.6}], v=[{:.6}, {:.6}]", bounds.u_min, bounds.u_max, bounds.v_min, bounds.v_max)],
        vec!["Centre & sub-quadrant 0 UV".into(), format!("Tile centre [{:.6}, {:.6}] · Sub-quad 0 [{:.6}, {:.6}]", center_uv[0], center_uv[1], sub0_uv[0], sub0_uv[1])],
    ];
    table(&view, &["OUT-06 Morton atlas field", "Computed value"], &rows)
}
