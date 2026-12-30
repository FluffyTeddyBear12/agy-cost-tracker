use std::f32::consts::{FRAC_PI_2, TAU};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2,
    Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};

use crate::analytics::ModelSlice;
use crate::charts::{
    chart_card_with_header_right, draw_tooltip, format_axis_tokens, format_axis_usd, DonutMetric,
};
use crate::data::{format_tokens, format_usd};
use crate::theme::{bold_font, semibold_font, tint, Palette};

const SIDE_BY_SIDE_MIN_W: f32 = 380.0_f32;
const TARGET_GAP_RAD: f32 = 0.032_f32;
const MIN_DRAW_SWEEP_RAD: f32 = 0.045_f32;

#[derive(Debug, Clone, Copy)]
struct ArcGeom {
    slice_idx: usize,
    start_rel: f32,
    end_rel: f32,
    color: Color32,
}

pub fn render_model_donut(
    ui: &mut egui::Ui,
    p: &Palette,
    slices: &[ModelSlice],
    total_usd: f64,
    total_tokens: u64,
    metric: &mut DonutMetric,
) {
    let current_metric = *metric;
    let subtitle = match current_metric {
        DonutMetric::Usd => "Exact parent & subagent spend",
        DonutMetric::Tokens => "Exact parent & subagent tokens",
    };

    chart_card_with_header_right(
        ui,
        p,
        "Model Mix",
        subtitle,
        |ui| {
            render_metric_toggle(ui, p, metric);
        },
        |ui| {
            let sum_vals: f64 = slices
                .iter()
                .map(|s| slice_value(s, current_metric))
                .filter(|v| v.is_finite() && *v > 0.0_f64)
                .sum();
            let raw_total = match current_metric {
                DonutMetric::Usd => {
                    if total_usd.is_finite() && total_usd > 0.0_f64 {
                        total_usd
                    } else {
                        sum_vals
                    }
                }
                DonutMetric::Tokens => {
                    if total_tokens > 0 {
                        total_tokens as f64
                    } else {
                        sum_vals
                    }
                }
            };

            let arcs = build_arcs(slices, p, current_metric);
            if arcs.is_empty() || raw_total <= 0.0_f64 {
                render_empty_state(ui, p);
                return;
            }

            let family_count = arcs.len();
            let avail_w = ui.available_width();
            let side_by_side = avail_w >= SIDE_BY_SIDE_MIN_W;
            let donut_size = if side_by_side {
                if avail_w >= 430.0_f32 {
                    156.0_f32
                } else {
                    142.0_f32
                }
            } else {
                148.0_f32.min(avail_w.max(112.0_f32))
            };
            let base_stroke = if donut_size >= 152.0_f32 {
                19.0_f32
            } else {
                17.0_f32
            };
            let hover_stroke = base_stroke + 5.0_f32;
            let gap_pad = if arcs.len() >= 2 {
                TARGET_GAP_RAD.min(TAU / (arcs.len() as f32 * 3.0_f32)) * 0.5_f32
            } else {
                0.0_f32
            };

            let hover_id = ui.id().with("model_donut_hovered_slice");
            let prev_hovered = ui.ctx().data(|d| d.get_temp::<Option<usize>>(hover_id)).flatten();
            let prev_hovered = prev_hovered.filter(|idx| *idx < slices.len());

            let center_primary = match current_metric {
                DonutMetric::Usd => {
                    if raw_total >= 10_000.0_f64 {
                        format_axis_usd(raw_total)
                    } else {
                        format_usd(raw_total)
                    }
                }
                DonutMetric::Tokens => format_axis_tokens(raw_total.round() as u64),
            };
            let center_secondary = if family_count == 1 {
                "1 family".to_owned()
            } else {
                format!("{family_count} families")
            };

            let mut next_hovered: Option<usize> = None;

            if side_by_side {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0_f32;
                    let (ring_rect, ring_resp) =
                        ui.allocate_exact_size(Vec2::splat(donut_size), Sense::hover());
                    if let Some(hit) =
                        detect_ring_hover(&ring_resp, ring_rect, base_stroke, hover_stroke, &arcs, gap_pad)
                    {
                        next_hovered = Some(hit);
                    }
                    let active_hover = next_hovered.or(prev_hovered);
                    paint_donut(
                        ui.painter(),
                        p,
                        ring_rect,
                        base_stroke,
                        hover_stroke,
                        &arcs,
                        active_hover,
                        &center_primary,
                        &center_secondary,
                    );

                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        let total_legend_h = arcs.len() as f32 * 24.0_f32
                            + arcs.len().saturating_sub(1) as f32 * 3.0_f32;
                        let top_pad = ((donut_size - total_legend_h) * 0.5_f32).max(0.0_f32);
                        if top_pad > 0.0_f32 {
                            ui.add_space(top_pad);
                        }
                        if let Some(lh) =
                            render_legend(ui, p, slices, &arcs, raw_total, current_metric, active_hover)
                        {
                            next_hovered = Some(lh);
                        }
                    });
                });
            } else {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 12.0_f32;
                    ui.with_layout(Layout::top_down(Align::Center), |ui| {
                        let (ring_rect, ring_resp) =
                            ui.allocate_exact_size(Vec2::splat(donut_size), Sense::hover());
                        if let Some(hit) = detect_ring_hover(
                            &ring_resp,
                            ring_rect,
                            base_stroke,
                            hover_stroke,
                            &arcs,
                            gap_pad,
                        ) {
                            next_hovered = Some(hit);
                        }
                        let active_hover = next_hovered.or(prev_hovered);
                        paint_donut(
                            ui.painter(),
                            p,
                            ring_rect,
                            base_stroke,
                            hover_stroke,
                            &arcs,
                            active_hover,
                            &center_primary,
                            &center_secondary,
                        );
                    });
                    let active_hover = next_hovered.or(prev_hovered);
                    if let Some(lh) =
                        render_legend(ui, p, slices, &arcs, raw_total, current_metric, active_hover)
                    {
                        next_hovered = Some(lh);
                    }
                });
            }

            if next_hovered != prev_hovered {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(hover_id, next_hovered));
                ui.ctx().request_repaint();
            }

            if let Some(idx) = next_hovered {
                if let Some(slice) = slices.get(idx) {
                    let pct = effective_share_pct(slice, raw_total, current_metric);
                    let chat_word = if slice.chat_count == 1 {
                        "chat"
                    } else {
                        "chats"
                    };
                    let lines = match current_metric {
                        DonutMetric::Usd => vec![
                            format!("Share: {} of spend", format_share_pct(pct)),
                            format!("Spend: {}", format_usd(slice.usd)),
                            format!("Tokens: {}", format_tokens(slice.tokens)),
                            format!("Chats: {} {chat_word}", slice.chat_count),
                        ],
                        DonutMetric::Tokens => vec![
                            format!("Share: {} of tokens", format_share_pct(pct)),
                            format!("Tokens: {}", format_tokens(slice.tokens)),
                            format!("Spend: {}", format_usd(slice.usd)),
                            format!("Chats: {} {chat_word}", slice.chat_count),
                        ],
                    };
                    draw_tooltip(ui, p, "model_donut", &slice.name, &lines);
                }
            }
        },
    );
}

fn render_metric_toggle(ui: &mut egui::Ui, p: &Palette, metric: &mut DonutMetric) {
    let frame = Frame::new()
        .fill(p.bg_track)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(2));

    frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0_f32;
        ui.horizontal(|ui| {
            for (target, label) in [
                (DonutMetric::Usd, "Spend"),
                (DonutMetric::Tokens, "Tokens"),
            ] {
                let active = *metric == target;
                let desired = vec2(if label == "Spend" { 44.0_f32 } else { 48.0_f32 }, 20.0_f32);
                let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

                let bg = if active {
                    p.sky
                } else if resp.hovered() {
                    p.bg_hover
                } else {
                    Color32::TRANSPARENT
                };
                let fg = if active {
                    p.on_accent
                } else if resp.hovered() {
                    p.text_primary
                } else {
                    p.text_secondary
                };

                if bg != Color32::TRANSPARENT {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(4), bg);
                }
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    semibold_font(11.0_f32),
                    fg,
                );

                if resp.clicked() {
                    *metric = target;
                }
            }
        });
    });
}

fn render_empty_state(ui: &mut egui::Ui, p: &Palette) {
    let min_h = 128.0_f32;
    let avail_w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(avail_w, min_h), Sense::hover());
    let painter = ui.painter();

    let center = pos2(rect.center().x, rect.top() + 44.0_f32);
    painter.circle_stroke(center, 26.0_f32, Stroke::new(10.0_f32, p.bg_track));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        "—",
        bold_font(13.0_f32),
        p.text_muted,
    );
    painter.text(
        pos2(rect.center().x, rect.top() + 92.0_f32),
        Align2::CENTER_CENTER,
        "No model usage in this view",
        semibold_font(12.5_f32),
        p.text_secondary,
    );
    painter.text(
        pos2(rect.center().x, rect.top() + 111.0_f32),
        Align2::CENTER_CENTER,
        "Switch to Month or start a chat",
        FontId::proportional(11.0_f32),
        p.text_muted,
    );
}

fn slice_value(slice: &ModelSlice, metric: DonutMetric) -> f64 {
    match metric {
        DonutMetric::Usd => {
            if slice.usd.is_finite() {
                slice.usd.max(0.0_f64)
            } else {
                0.0_f64
            }
        }
        DonutMetric::Tokens => slice.tokens as f64,
    }
}

fn effective_share_pct(slice: &ModelSlice, raw_total: f64, metric: DonutMetric) -> f32 {
    let reported = match metric {
        DonutMetric::Usd => slice.share_pct,
        DonutMetric::Tokens => slice.token_share_pct,
    };
    if reported.is_finite() && reported > 0.0_f32 {
        reported.clamp(0.0_f32, 100.0_f32)
    } else if raw_total > 0.0_f64 {
        ((slice_value(slice, metric) / raw_total) * 100.0_f64).clamp(0.0_f64, 100.0_f64) as f32
    } else {
        0.0_f32
    }
}

fn build_arcs(slices: &[ModelSlice], p: &Palette, metric: DonutMetric) -> Vec<ArcGeom> {
    let entries: Vec<(usize, f64, Color32)> = slices
        .iter()
        .enumerate()
        .filter_map(|(idx, s)| {
            let v = slice_value(s, metric);
            if v > 0.0_f64 {
                Some((idx, v, p.chart_color(s.color_idx)))
            } else {
                None
            }
        })
        .collect();

    if entries.is_empty() {
        return Vec::new();
    }
    if entries.len() == 1 {
        let (idx, _, color) = entries[0];
        return vec![ArcGeom {
            slice_idx: idx,
            start_rel: 0.0_f32,
            end_rel: TAU,
            color,
        }];
    }

    let sum: f64 = entries.iter().map(|(_, v, _)| *v).sum();
    if sum <= 0.0_f64 {
        return Vec::new();
    }

    let count = entries.len();
    let gap = TARGET_GAP_RAD.min(TAU / (count as f32 * 3.0_f32));
    let budget = (TAU - gap * count as f32).max(TAU * 0.5_f32);
    let min_sweep = MIN_DRAW_SWEEP_RAD.min(budget / (count as f32 * 1.5_f32));

    let mut sweeps: Vec<f32> = entries
        .iter()
        .map(|(_, v, _)| ((*v / sum) as f32) * budget)
        .collect();

    // Ensure tiny non-zero slices stay visible & hoverable while keeping sum == budget
    let mut fixed = vec![false; count];
    loop {
        let mut changed = false;
        let mut fixed_sum = 0.0_f32;
        let mut flex_val_sum = 0.0_f64;

        for (i, &sw) in sweeps.iter().enumerate() {
            if fixed[i] {
                fixed_sum += sw;
            } else {
                flex_val_sum += entries[i].1;
            }
        }
        let remaining_budget = (budget - fixed_sum).max(0.0_f32);
        if flex_val_sum > 0.0_f64 {
            for (i, sw) in sweeps.iter_mut().enumerate() {
                if !fixed[i] {
                    let candidate = ((entries[i].1 / flex_val_sum) as f32) * remaining_budget;
                    if candidate < min_sweep {
                        *sw = min_sweep;
                        fixed[i] = true;
                        changed = true;
                    } else {
                        *sw = candidate;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut arcs = Vec::with_capacity(count);
    let mut cursor = 0.0_f32;
    for (i, (idx, _, color)) in entries.into_iter().enumerate() {
        let sweep = sweeps[i].max(0.0_f32);
        arcs.push(ArcGeom {
            slice_idx: idx,
            start_rel: cursor,
            end_rel: cursor + sweep,
            color,
        });
        cursor += sweep + gap;
    }
    arcs
}

fn detect_ring_hover(
    resp: &egui::Response,
    rect: Rect,
    base_stroke: f32,
    hover_stroke: f32,
    arcs: &[ArcGeom],
    gap_pad: f32,
) -> Option<usize> {
    let pointer = resp.hover_pos()?;
    let center = rect.center();
    let base_radius = rect.width() * 0.5_f32 - hover_stroke * 0.5_f32 - 3.5_f32;
    let delta = pointer - center;
    let dist = delta.length();
    let inner_hit = (base_radius - base_stroke * 0.5_f32 - 6.0_f32).max(0.0_f32);
    let outer_hit = base_radius + hover_stroke * 0.5_f32 + 6.0_f32;

    if dist < inner_hit || dist > outer_hit {
        return None;
    }
    if arcs.len() == 1 {
        return Some(arcs[0].slice_idx);
    }

    let raw = delta.y.atan2(delta.x);
    let mut rel = raw + FRAC_PI_2;
    while rel < 0.0_f32 {
        rel += TAU;
    }
    while rel >= TAU {
        rel -= TAU;
    }

    for arc in arcs {
        let lo = arc.start_rel - gap_pad;
        let hi = arc.end_rel + gap_pad;
        if rel >= lo && rel <= hi {
            return Some(arc.slice_idx);
        }
        if lo < 0.0_f32 && rel >= lo + TAU {
            return Some(arc.slice_idx);
        }
        if hi > TAU && rel <= hi - TAU {
            return Some(arc.slice_idx);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn paint_donut(
    painter: &egui::Painter,
    p: &Palette,
    rect: Rect,
    base_stroke: f32,
    hover_stroke: f32,
    arcs: &[ArcGeom],
    hovered: Option<usize>,
    center_primary: &str,
    center_secondary: &str,
) {
    let center = rect.center();
    let base_radius = rect.width() * 0.5_f32 - hover_stroke * 0.5_f32 - 3.5_f32;

    if arcs.len() == 1 {
        let arc = arcs[0];
        let is_hovered = hovered == Some(arc.slice_idx);
        let radius = if is_hovered {
            base_radius + 1.5_f32
        } else {
            base_radius
        };
        let stroke_w = if is_hovered {
            hover_stroke
        } else {
            base_stroke
        };
        painter.circle_stroke(center, radius, Stroke::new(stroke_w, arc.color));
    } else {
        let dim_alpha = if p.dark { 112_u8 } else { 102_u8 };
        for arc in arcs {
            let is_hovered = hovered == Some(arc.slice_idx);
            let dimmed = hovered.is_some() && !is_hovered;
            let color = if dimmed {
                tint(arc.color, dim_alpha)
            } else {
                arc.color
            };
            let radius = if is_hovered {
                base_radius + 1.5_f32
            } else {
                base_radius
            };
            let stroke_w = if is_hovered {
                hover_stroke
            } else {
                base_stroke
            };
            draw_arc_stroke(
                painter,
                center,
                radius,
                arc.start_rel - FRAC_PI_2,
                arc.end_rel - FRAC_PI_2,
                Stroke::new(stroke_w, color),
            );
        }
    }

    let primary_size = if center_primary.len() >= 9 {
        13.5_f32
    } else if center_primary.len() >= 7 {
        15.0_f32
    } else {
        16.5_f32
    };
    painter.text(
        center + vec2(0.0_f32, -7.0_f32),
        Align2::CENTER_CENTER,
        center_primary,
        bold_font(primary_size),
        p.text_primary,
    );
    painter.text(
        center + vec2(0.0_f32, 11.0_f32),
        Align2::CENTER_CENTER,
        center_secondary,
        FontId::proportional(11.0_f32),
        p.text_muted,
    );
}

fn draw_arc_stroke(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    stroke: Stroke,
) {
    let sweep = end_angle - start_angle;
    if sweep <= 0.0_f32 || radius <= 0.0_f32 {
        return;
    }
    let segments = ((sweep / 0.035_f32).ceil() as usize).clamp(8, 128);
    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = start_angle + sweep * t;
        points.push(pos2(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        ));
    }
    painter.add(Shape::line(points, stroke));
}

fn render_legend(
    ui: &mut egui::Ui,
    p: &Palette,
    slices: &[ModelSlice],
    arcs: &[ArcGeom],
    raw_total: f64,
    metric: DonutMetric,
    hovered: Option<usize>,
) -> Option<usize> {
    let mut hovered_row = None;
    let avail_w = ui.available_width().max(120.0_f32);
    let compact = avail_w < 245.0_f32;
    let pct_col_w = if compact { 34.0_f32 } else { 40.0_f32 };
    let val_col_w = if raw_total >= 1_000.0_f64 && matches!(metric, DonutMetric::Usd) {
        56.0_f32
    } else if compact {
        46.0_f32
    } else {
        54.0_f32
    };
    let text_size = if compact { 11.5_f32 } else { 12.0_f32 };
    let pct_size = if compact { 11.0_f32 } else { 11.5_f32 };
    let row_h = 24.0_f32;

    ui.spacing_mut().item_spacing.y = 3.0_f32;

    for arc in arcs {
        let Some(slice) = slices.get(arc.slice_idx) else {
            continue;
        };
        let is_hovered = hovered == Some(arc.slice_idx);
        let (row_rect, resp) = ui.allocate_exact_size(vec2(avail_w, row_h), Sense::hover());
        if resp.hovered() {
            hovered_row = Some(arc.slice_idx);
        }

        let painter = ui.painter();
        if is_hovered {
            painter.rect_filled(row_rect, CornerRadius::same(6), p.bg_hover);
            painter.rect_stroke(
                row_rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, p.border),
                StrokeKind::Inside,
            );
        }

        let cy = row_rect.center().y;
        let dot_x = row_rect.left() + 8.0_f32;
        let dot_r = if is_hovered { 4.5_f32 } else { 4.0_f32 };
        painter.circle_filled(pos2(dot_x, cy), dot_r, arc.color);

        let val_str = match metric {
            DonutMetric::Usd => {
                if slice.usd >= 10_000.0_f64 {
                    format_axis_usd(slice.usd)
                } else {
                    format_usd(slice.usd)
                }
            }
            DonutMetric::Tokens => format_axis_tokens(slice.tokens),
        };
        let pct_str = format_share_pct(effective_share_pct(slice, raw_total, metric));

        let val_right_x = row_rect.right() - 6.0_f32;
        let pct_right_x = val_right_x - val_col_w - 4.0_f32;
        let name_left_x = dot_x + 9.0_f32;
        let name_max_w = (pct_right_x - pct_col_w - 5.0_f32 - name_left_x).max(36.0_f32);

        let name_font = if is_hovered {
            semibold_font(text_size)
        } else {
            FontId::proportional(text_size)
        };
        let name_color = if hovered.is_some() && !is_hovered {
            p.text_secondary
        } else {
            p.text_primary
        };

        let name_galley = layout_truncated_text(painter, &slice.name, name_font, name_color, name_max_w);
        painter.galley(
            pos2(name_left_x, cy - name_galley.size().y * 0.5_f32),
            name_galley,
            name_color,
        );

        painter.text(
            pos2(pct_right_x, cy),
            Align2::RIGHT_CENTER,
            pct_str,
            FontId::proportional(pct_size),
            p.text_muted,
        );
        painter.text(
            pos2(val_right_x, cy),
            Align2::RIGHT_CENTER,
            val_str,
            if is_hovered {
                bold_font(text_size)
            } else {
                FontId::proportional(text_size)
            },
            if hovered.is_some() && !is_hovered {
                p.text_secondary
            } else {
                p.text_primary
            },
        );
    }

    hovered_row
}

fn layout_truncated_text(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::text::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

fn format_share_pct(pct: f32) -> String {
    let v = if pct.is_finite() {
        pct.clamp(0.0_f32, 100.0_f32)
    } else {
        0.0_f32
    };
    if v <= 0.0_f32 {
        "0.0%".to_owned()
    } else if v < 0.1_f32 {
        "<0.1%".to_owned()
    } else if v >= 99.95_f32 {
        "100%".to_owned()
    } else {
        format!("{v:.1}%")
    }
}

#[cfg(test)]
mod tests {
    use super::{build_arcs, format_share_pct, DonutMetric, MIN_DRAW_SWEEP_RAD, TARGET_GAP_RAD};
    use crate::analytics::ModelSlice;
    use crate::theme::Palette;
    use std::f32::consts::TAU;

    fn slice(name: &str, usd: f64, tokens: u64, color_idx: usize) -> ModelSlice {
        ModelSlice {
            name: name.to_owned(),
            usd,
            tokens,
            share_pct: 0.0_f32,
            token_share_pct: 0.0_f32,
            chat_count: 1,
            color_idx,
        }
    }

    #[test]
    fn test_build_arcs_empty_and_single() {
        let p = Palette::dark();
        assert!(build_arcs(&[], &p, DonutMetric::Usd).is_empty());
        assert!(build_arcs(&[slice("Empty", 0.0_f64, 0, 0)], &p, DonutMetric::Usd).is_empty());

        let one = build_arcs(&[slice("Solo", 12.5_f64, 500, 0)], &p, DonutMetric::Usd);
        assert_eq!(one.len(), 1);
        assert!((one[0].end_rel - one[0].start_rel - TAU).abs() < 1e-4_f32);
    }

    #[test]
    fn test_build_arcs_preserves_tiny_slice_and_fills_circle() {
        let p = Palette::dark();
        let data = vec![
            slice("Gemini Neon", 67.98_f64, 13_414_581, 0),
            slice("Gemini Helium", 45.37_f64, 9_731_069, 1),
            slice("Gemini Hydrogen", 9.53_f64, 2_101_973, 2),
            slice("Gemini Carbon", 5.31_f64, 817_135, 3),
            slice("Flash Lite", 0.05_f64, 9_259, 4),
        ];
        let arcs = build_arcs(&data, &p, DonutMetric::Usd);
        assert_eq!(arcs.len(), 5);

        let tiny = arcs.last().expect("tiny slice present");
        let tiny_sweep = tiny.end_rel - tiny.start_rel;
        assert!(tiny_sweep >= MIN_DRAW_SWEEP_RAD - 1e-4_f32);

        let total_sweep: f32 = arcs.iter().map(|a| a.end_rel - a.start_rel).sum();
        let expected_total = TAU - TARGET_GAP_RAD * 5.0_f32;
        assert!((total_sweep - expected_total).abs() < 1e-3_f32);
    }

    #[test]
    fn test_format_share_pct() {
        assert_eq!(format_share_pct(0.0_f32), "0.0%");
        assert_eq!(format_share_pct(0.04_f32), "<0.1%");
        assert_eq!(format_share_pct(38.5_f32), "38.5%");
        assert_eq!(format_share_pct(100.0_f32), "100%");
        assert_eq!(format_share_pct(f32::NAN), "0.0%");
    }
}
