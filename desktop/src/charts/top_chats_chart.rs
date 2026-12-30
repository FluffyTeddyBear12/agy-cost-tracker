use crate::analytics::TopChatBar;
use crate::charts::{chart_card, draw_tooltip};
use crate::data::{format_tokens, format_usd};
use crate::theme::{bold_font, semibold_font, tint, Palette};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Rect, RichText,
    Sense, Stroke, StrokeKind,
};
use std::sync::Arc;

const MAX_ROWS: usize = 7;
const ROW_PAD_X: f32 = 6.0_f32;
const ROW_PAD_Y: f32 = 5.0_f32;
const TEXT_LINE_H: f32 = 18.0_f32;
const TEXT_TO_BAR_GAP: f32 = 5.0_f32;
const BAR_H: f32 = 10.0_f32;
const ROW_H: f32 = ROW_PAD_Y + TEXT_LINE_H + TEXT_TO_BAR_GAP + BAR_H + ROW_PAD_Y;
const ROW_GAP: f32 = 4.0_f32;
const BAR_RADIUS: u8 = 4;
const MIN_TOTAL_BAR_W: f32 = 4.0_f32;
const MIN_SPLIT_SEG_W: f32 = 3.0_f32;
const SPLIT_GAP_THRESHOLD: f32 = 12.0_f32;
const SPLIT_GAP_W: f32 = 2.0_f32;

pub fn render_top_chats_chart(
    ui: &mut egui::Ui,
    p: &Palette,
    chats: &[TopChatBar],
) -> Option<String> {
    let visible = &chats[..chats.len().min(MAX_ROWS)];
    let subtitle = if visible.is_empty() {
        "Parent vs subagent spend"
    } else {
        "Parent vs subagent spend · click a row to inspect"
    };

    let mut clicked_id: Option<String> = None;

    chart_card(ui, p, "Top Chats", subtitle, |ui| {
        if visible.is_empty() {
            render_empty_state(ui, p);
            return;
        }

        let max_total = visible
            .iter()
            .map(effective_row_total)
            .fold(0.0_f64, f64::max);

        let avail_w = ui.available_width().max(120.0_f32);
        let list_h =
            visible.len() as f32 * ROW_H + (visible.len().saturating_sub(1)) as f32 * ROW_GAP;
        let (_, list_rect) = ui.allocate_space(vec2(avail_w, list_h));

        let mut row_rects = Vec::with_capacity(visible.len());
        let mut hovered_idx: Option<usize> = None;

        for (idx, chat) in visible.iter().enumerate() {
            let y = list_rect.min.y + idx as f32 * (ROW_H + ROW_GAP);
            let rect = Rect::from_min_size(pos2(list_rect.min.x, y), vec2(avail_w, ROW_H));
            let resp = ui.interact(rect, ui.id().with(("top_chat_row", idx, &chat.id)), Sense::click());
            if resp.hovered() {
                hovered_idx = Some(idx);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                clicked_id = Some(chat.id.clone());
            }
            row_rects.push(rect);
        }

        let painter = ui.painter();
        let usd_font = bold_font(12.5_f32);
        let tok_font = FontId::proportional(11.0_f32);
        let title_font = semibold_font(12.0_f32);
        let model_font = FontId::proportional(10.5_f32);
        let bar_corner = CornerRadius::same(BAR_RADIUS);
        let row_corner = CornerRadius::same(6);

        for (idx, (chat, row_rect)) in visible.iter().zip(row_rects.iter()).enumerate() {
            let is_hovered = hovered_idx == Some(idx);
            let other_hovered = hovered_idx.is_some() && !is_hovered;

            if is_hovered {
                painter.rect_filled(*row_rect, row_corner, p.bg_hover);
                painter.rect_stroke(
                    *row_rect,
                    row_corner,
                    Stroke::new(1.0_f32, p.soft_border(p.sky)),
                    StrokeKind::Inside,
                );
            }

            let inner_min_x = row_rect.min.x + ROW_PAD_X;
            let inner_max_x = row_rect.max.x - ROW_PAD_X;
            let inner_w = (inner_max_x - inner_min_x).max(0.0_f32);
            let text_center_y = row_rect.min.y + ROW_PAD_Y + TEXT_LINE_H * 0.5_f32;

            // Right-aligned bold USD total + muted token count to its left.
            let usd_str = format_usd(chat.total_usd);
            let usd_galley = painter.layout_no_wrap(usd_str, usd_font.clone(), p.text_primary);
            let usd_pos = pos2(
                inner_max_x - usd_galley.size().x,
                text_center_y - usd_galley.size().y * 0.5_f32,
            );
            painter.galley(usd_pos, usd_galley, p.text_primary);

            let mut left_limit_x = usd_pos.x - 10.0_f32;
            let tok_str = format_tokens(chat.total_tokens);
            let tok_galley = painter.layout_no_wrap(tok_str, tok_font.clone(), p.text_muted);
            let tok_x = usd_pos.x - 8.0_f32 - tok_galley.size().x;
            if tok_x >= inner_min_x + 90.0_f32 {
                let tok_pos = pos2(tok_x, text_center_y - tok_galley.size().y * 0.5_f32);
                painter.galley(tok_pos, tok_galley, p.text_muted);
                left_limit_x = tok_x - 10.0_f32;
            }

            // Left-aligned truncated title + subtle model label.
            let raw_title = display_title(&chat.title);
            let left_avail = (left_limit_x - inner_min_x).max(0.0_f32);
            let model_str = chat.model_label.trim();

            let mut shown_model: Option<Arc<Galley>> = None;
            let mut title_max_w = left_avail;

            if !model_str.is_empty() && left_avail >= 165.0_f32 {
                let model_gap = 7.0_f32;
                let max_model_w = (left_avail * 0.40_f32).min(150.0_f32);
                let model_galley = truncate_to_width(
                    painter,
                    model_str,
                    model_font.clone(),
                    p.text_muted,
                    max_model_w,
                );
                if model_galley.size().x > 0.0_f32 {
                    let candidate_title_w = left_avail - model_galley.size().x - model_gap;
                    if candidate_title_w >= 80.0_f32 {
                        title_max_w = candidate_title_w;
                        shown_model = Some(model_galley);
                    }
                }
            }

            let title_color = if is_hovered {
                p.text_primary
            } else if other_hovered {
                p.text_secondary
            } else {
                p.text_primary
            };
            let title_galley = truncate_to_width(
                painter,
                raw_title,
                title_font.clone(),
                title_color,
                title_max_w,
            );
            let title_w = title_galley.size().x;
            let title_pos = pos2(
                inner_min_x,
                text_center_y - title_galley.size().y * 0.5_f32,
            );
            painter.galley(title_pos, title_galley, title_color);

            if let Some(model_galley) = shown_model {
                let model_pos = pos2(
                    inner_min_x + title_w + 7.0_f32,
                    text_center_y - model_galley.size().y * 0.5_f32 + 0.5_f32,
                );
                painter.galley(model_pos, model_galley, p.text_muted);
            }

            // Stacked horizontal bar inside full-width rounded track.
            let bar_y = row_rect.min.y + ROW_PAD_Y + TEXT_LINE_H + TEXT_TO_BAR_GAP;
            let track_rect = Rect::from_min_size(pos2(inner_min_x, bar_y), vec2(inner_w, BAR_H));
            painter.rect_filled(track_rect, bar_corner, p.bg_track);

            let own = sanitize_usd(chat.own_usd);
            let sub = sanitize_usd(chat.subagent_usd);
            let (own_w, gap_w, sub_w) =
                compute_segment_widths(own, sub, chat.total_usd, max_total, inner_w);

            let seg_alpha = if other_hovered { 198_u8 } else { 255_u8 };
            let parent_color = if seg_alpha == 255_u8 {
                p.sky
            } else {
                tint(p.sky, seg_alpha)
            };
            let sub_color = if seg_alpha == 255_u8 {
                p.indigo
            } else {
                tint(p.indigo, seg_alpha)
            };

            if own_w > 0.0_f32 {
                let own_rect = Rect::from_min_size(track_rect.min, vec2(own_w, BAR_H));
                let radius = if sub_w > 0.0_f32 && gap_w == 0.0_f32 {
                    CornerRadius {
                        nw: BAR_RADIUS,
                        sw: BAR_RADIUS,
                        ne: 0,
                        se: 0,
                    }
                } else {
                    bar_corner
                };
                painter.rect_filled(own_rect, radius, parent_color);
            }

            if sub_w > 0.0_f32 {
                let sub_x = track_rect.min.x + own_w + gap_w;
                let sub_rect = Rect::from_min_size(pos2(sub_x, bar_y), vec2(sub_w, BAR_H));
                let radius = if own_w > 0.0_f32 && gap_w == 0.0_f32 {
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: BAR_RADIUS,
                        se: BAR_RADIUS,
                    }
                } else {
                    bar_corner
                };
                painter.rect_filled(sub_rect, radius, sub_color);
            }
        }

        ui.add_space(10.0_f32);
        render_legend(ui, p, max_total);

        if let Some(idx) = hovered_idx {
            let chat = &visible[idx];
            let own = sanitize_usd(chat.own_usd);
            let sub = sanitize_usd(chat.subagent_usd);
            let split_sum = own + sub;

            let mut lines = Vec::with_capacity(5);
            if !chat.model_label.trim().is_empty() {
                lines.push(format!("Model: {}", chat.model_label.trim()));
            }
            lines.push(format!(
                "Parent: {} ({:.0}%)",
                format_usd(own),
                safe_pct(own, split_sum)
            ));
            lines.push(format!(
                "Subagents: {} ({:.0}%)",
                format_usd(sub),
                safe_pct(sub, split_sum)
            ));
            lines.push(format!("Total: {}", format_usd(chat.total_usd)));
            lines.push(format!("Tokens: {}", format_tokens(chat.total_tokens)));

            draw_tooltip(
                ui,
                p,
                "top_chats_chart",
                display_title(&chat.title),
                &lines,
            );
        }
    });

    clicked_id
}

fn render_empty_state(ui: &mut egui::Ui, p: &Palette) {
    let w = ui.available_width().max(120.0_f32);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 84.0_f32), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(6), p.bg_subtle);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "No chat spend recorded for this scope.",
        FontId::proportional(12.0_f32),
        p.text_muted,
    );
}

fn render_legend(ui: &mut egui::Ui, p: &Palette, max_total: f64) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0_f32;
        draw_swatch(ui, p.sky);
        ui.label(
            RichText::new("Parent")
                .font(FontId::proportional(11.0_f32))
                .color(p.text_secondary),
        );
        ui.add_space(10.0_f32);
        draw_swatch(ui, p.indigo);
        ui.label(
            RichText::new("Subagents")
                .font(FontId::proportional(11.0_f32))
                .color(p.text_secondary),
        );
        if max_total > 0.0_f64 && ui.available_width() >= 92.0_f32 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Scale: {}", format_usd(max_total)))
                        .font(FontId::proportional(11.0_f32))
                        .color(p.text_muted),
                );
            });
        }
    });
}

fn draw_swatch(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0_f32, 8.0_f32), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2), color);
}

fn display_title(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "Untitled chat"
    } else {
        trimmed
    }
}

fn sanitize_usd(v: f64) -> f64 {
    if v.is_finite() && v > 0.0_f64 {
        v
    } else {
        0.0_f64
    }
}

fn effective_row_total(chat: &TopChatBar) -> f64 {
    let parts = sanitize_usd(chat.own_usd) + sanitize_usd(chat.subagent_usd);
    sanitize_usd(chat.total_usd).max(parts)
}

fn safe_pct(part: f64, whole: f64) -> f64 {
    if whole > 0.0_f64 {
        (part / whole * 100.0_f64).clamp(0.0_f64, 100.0_f64)
    } else {
        0.0_f64
    }
}

fn compute_segment_widths(
    own_usd: f64,
    sub_usd: f64,
    total_usd: f64,
    max_total_usd: f64,
    track_w: f32,
) -> (f32, f32, f32) {
    if track_w <= 0.0_f32 || max_total_usd <= 0.0_f64 {
        return (0.0_f32, 0.0_f32, 0.0_f32);
    }

    let own = sanitize_usd(own_usd);
    let sub = sanitize_usd(sub_usd);
    let part_sum = own + sub;
    let row_total = sanitize_usd(total_usd).max(part_sum);
    if row_total <= 0.0_f64 {
        return (0.0_f32, 0.0_f32, 0.0_f32);
    }

    let mut fill_w = ((row_total / max_total_usd) as f32 * track_w).clamp(0.0_f32, track_w);
    let min_fill = MIN_TOTAL_BAR_W.min(track_w);
    if fill_w < min_fill {
        fill_w = min_fill;
    }

    if own > 0.0_f64 && sub > 0.0_f64 {
        let gap_w = if fill_w >= SPLIT_GAP_THRESHOLD {
            SPLIT_GAP_W
        } else {
            0.0_f32
        };
        let usable_w = (fill_w - gap_w).max(0.0_f32);
        let ratio = (own / part_sum) as f32;
        let mut own_w = usable_w * ratio;
        if usable_w >= MIN_SPLIT_SEG_W * 2.0_f32 + 2.0_f32 {
            own_w = own_w.clamp(MIN_SPLIT_SEG_W, usable_w - MIN_SPLIT_SEG_W);
        }
        let sub_w = (usable_w - own_w).max(0.0_f32);
        (own_w, gap_w, sub_w)
    } else if own > 0.0_f64 {
        (fill_w, 0.0_f32, 0.0_f32)
    } else if sub > 0.0_f64 {
        (0.0_f32, 0.0_f32, fill_w)
    } else {
        (fill_w, 0.0_f32, 0.0_f32)
    }
}

fn truncate_to_width(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    if max_width <= 0.0_f32 || text.is_empty() {
        return painter.layout_no_wrap(String::new(), font, color);
    }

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
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::{compute_segment_widths, safe_pct, sanitize_usd};

    #[test]
    fn test_sanitize_and_pct() {
        assert_eq!(sanitize_usd(-5.0_f64), 0.0_f64);
        assert_eq!(sanitize_usd(f64::NAN), 0.0_f64);
        assert_eq!(sanitize_usd(12.5_f64), 12.5_f64);
        assert_eq!(safe_pct(1.0_f64, 0.0_f64), 0.0_f64);
        assert!((safe_pct(4.0_f64, 16.0_f64) - 25.0_f64).abs() < 1e-6_f64);
    }

    #[test]
    fn test_segment_widths_cases() {
        assert_eq!(
            compute_segment_widths(0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 200.0_f32),
            (0.0_f32, 0.0_f32, 0.0_f32)
        );
        assert_eq!(
            compute_segment_widths(10.0_f64, 0.0_f64, 10.0_f64, 20.0_f64, 200.0_f32),
            (100.0_f32, 0.0_f32, 0.0_f32)
        );
        assert_eq!(
            compute_segment_widths(0.0_f64, 20.0_f64, 20.0_f64, 20.0_f64, 200.0_f32),
            (0.0_f32, 0.0_f32, 200.0_f32)
        );
        let (own, gap, sub) =
            compute_segment_widths(5.0_f64, 15.0_f64, 20.0_f64, 20.0_f64, 200.0_f32);
        assert_eq!(gap, 2.0_f32);
        assert!((own + gap + sub - 200.0_f32).abs() < 1e-4_f32);
        assert!(sub > own);
        // Tiny non-zero total gets minimum visible width
        let (tiny_own, _, tiny_sub) =
            compute_segment_widths(0.01_f64, 0.0_f64, 0.01_f64, 100.0_f64, 200.0_f32);
        assert!(tiny_own >= 4.0_f32 && tiny_sub == 0.0_f32);
    }
}
