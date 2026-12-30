use crate::analytics::AnalyticsSnapshot;
use crate::charts::{chart_card, draw_tooltip};
use crate::data::{format_tokens, format_usd, Scope};
use crate::theme::{bold_font, semibold_font, Palette};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke,
    StrokeKind,
};

const BAR_HEIGHT: f32 = 10.0_f32;
const BAR_RADIUS: u8 = 5_u8;
const SEGMENT_GAP: f32 = 2.0_f32;
const MIN_VISIBLE_PX: f32 = 4.0_f32;
const STRIP_GAP: f32 = 14.0_f32;
const TWO_COL_LEGEND_MIN_W: f32 = 330.0_f32;

struct MeterLegendItem<'a> {
    color: Color32,
    label: &'a str,
    value: String,
    pct_text: String,
}

pub fn render_breakdown_bars(
    ui: &mut egui::Ui,
    p: &Palette,
    snap: &AnalyticsSnapshot,
    scope: Scope,
) {
    let subtitle = match scope {
        Scope::Today => "Today's mix & monthly pace",
        Scope::Month => "Token mix, delegation & break-even",
    };

    chart_card(ui, p, "Usage & Value Breakdown", subtitle, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0_f32;

        render_io_strip(ui, p, snap);
        ui.add_space(STRIP_GAP);
        render_agent_strip(ui, p, snap);
        ui.add_space(STRIP_GAP);
        render_breakeven_strip(ui, p, snap, scope);

        ui.add_space(14.0_f32);
        render_divider(ui, p);
        ui.add_space(10.0_f32);
        render_footer_stats(ui, p, snap);
    });
}

fn render_io_strip(ui: &mut egui::Ui, p: &Palette, snap: &AnalyticsSnapshot) {
    let io = &snap.io_split;
    let total_tokens = io.input_tokens.saturating_add(io.output_tokens);
    let right_note = if total_tokens > 0 {
        format!("{} total", format_tokens(total_tokens))
    } else {
        "No tokens".to_owned()
    };

    render_strip_header(ui, p, "Input vs Output Tokens", &right_note);
    ui.add_space(6.0_f32);

    let left_frac = if total_tokens > 0 {
        (io.input_tokens as f64 / total_tokens as f64).clamp(0.0_f64, 1.0_f64) as f32
    } else {
        0.0_f32
    };
    let response = paint_stacked_bar(
        ui,
        p,
        left_frac,
        io.input_tokens > 0,
        io.output_tokens > 0,
        p.sky,
        p.emerald,
    );

    if response.hovered() && total_tokens > 0 {
        let mut lines = vec![
            format!(
                "Input: {} ({:.1}%)",
                format_tokens(io.input_tokens),
                io.input_pct.clamp(0.0_f32, 100.0_f32)
            ),
            format!(
                "Output: {} ({:.1}%)",
                format_tokens(io.output_tokens),
                io.output_pct.clamp(0.0_f32, 100.0_f32)
            ),
            format!("Total: {}", format_tokens(total_tokens)),
        ];
        if io.output_tokens > 0 {
            let ratio = io.input_tokens as f64 / io.output_tokens as f64;
            lines.push(format!("Input / Output ratio: {ratio:.2}×"));
        }
        draw_tooltip(ui, p, "breakdown_io", "Input vs Output Tokens", &lines);
    }

    ui.add_space(6.0_f32);
    let input_pct = if total_tokens > 0 {
        io.input_pct.clamp(0.0_f32, 100.0_f32)
    } else {
        0.0_f32
    };
    let output_pct = if total_tokens > 0 {
        io.output_pct.clamp(0.0_f32, 100.0_f32)
    } else {
        0.0_f32
    };
    let left_item = MeterLegendItem {
        color: p.sky,
        label: "Input",
        value: format_tokens(io.input_tokens),
        pct_text: format!("{input_pct:.1}%"),
    };
    let right_item = MeterLegendItem {
        color: p.emerald,
        label: "Output",
        value: format_tokens(io.output_tokens),
        pct_text: format!("{output_pct:.1}%"),
    };
    render_legend_pair(ui, p, &left_item, &right_item);
}

fn render_agent_strip(ui: &mut egui::Ui, p: &Palette, snap: &AnalyticsSnapshot) {
    let agent = &snap.agent_split;
    let own_usd = sanitize_non_negative(agent.own_usd);
    let sub_usd = sanitize_non_negative(agent.subagent_usd);
    let total_usd = own_usd + sub_usd;
    let right_note = if total_usd > 0.0_f64 {
        format!("{} total", format_usd(total_usd))
    } else {
        "$0.00".to_owned()
    };

    render_strip_header(ui, p, "Parent vs Subagent Cost", &right_note);
    ui.add_space(6.0_f32);

    let left_frac = if total_usd > 0.0_f64 {
        (own_usd / total_usd).clamp(0.0_f64, 1.0_f64) as f32
    } else {
        0.0_f32
    };
    let response = paint_stacked_bar(
        ui,
        p,
        left_frac,
        own_usd > 0.0_f64,
        sub_usd > 0.0_f64,
        p.sky,
        p.indigo,
    );

    if response.hovered() && total_usd > 0.0_f64 {
        let mut lines = vec![
            format!(
                "Parent: {} ({:.1}%)",
                format_usd(own_usd),
                agent.own_pct.clamp(0.0_f32, 100.0_f32)
            ),
            format!(
                "Subagents: {} ({:.1}%)",
                format_usd(sub_usd),
                agent.subagent_pct.clamp(0.0_f32, 100.0_f32)
            ),
            format!("Total: {}", format_usd(total_usd)),
        ];
        if own_usd > 0.0_f64 && sub_usd > 0.0_f64 {
            let mult = sub_usd / own_usd;
            lines.push(format!("Subagents are {mult:.2}× parent spend"));
        }
        draw_tooltip(ui, p, "breakdown_agent", "Parent vs Subagent Cost", &lines);
    }

    ui.add_space(6.0_f32);
    let own_pct = if total_usd > 0.0_f64 {
        agent.own_pct.clamp(0.0_f32, 100.0_f32)
    } else {
        0.0_f32
    };
    let sub_pct = if total_usd > 0.0_f64 {
        agent.subagent_pct.clamp(0.0_f32, 100.0_f32)
    } else {
        0.0_f32
    };
    let left_item = MeterLegendItem {
        color: p.sky,
        label: "Parent",
        value: format_usd(own_usd),
        pct_text: format!("{own_pct:.1}%"),
    };
    let right_item = MeterLegendItem {
        color: p.indigo,
        label: "Subagents",
        value: format_usd(sub_usd),
        pct_text: format!("{sub_pct:.1}%"),
    };
    render_legend_pair(ui, p, &left_item, &right_item);
}

fn render_breakeven_strip(
    ui: &mut egui::Ui,
    p: &Palette,
    snap: &AnalyticsSnapshot,
    scope: Scope,
) {
    let pace = &snap.pace;
    let target = if pace.monthly_sub_usd.is_finite() && pace.monthly_sub_usd > 0.0_f64 {
        pace.monthly_sub_usd
    } else {
        200.0_f64
    };
    let month_usd = sanitize_non_negative(pace.month_usd);
    let scope_usd = sanitize_non_negative(pace.scope_usd);
    let month_mult = if pace.month_multiple.is_finite() && pace.month_multiple >= 0.0_f64 {
        pace.month_multiple
    } else {
        month_usd / target
    };
    let scope_mult = if pace.scope_multiple.is_finite() && pace.scope_multiple >= 0.0_f64 {
        pace.scope_multiple
    } else {
        scope_usd / target
    };

    let reached = month_mult >= 1.0_f64;
    let title = match scope {
        Scope::Today => "Monthly Sub vs Break-Even",
        Scope::Month => "Subscription vs Break-Even",
    };
    let right_note = format!("{month_mult:.2}× of {}", format_target_usd(target));

    render_strip_header(ui, p, title, &right_note);
    ui.add_space(4.0_f32);

    // Extra vertical headroom so the 1.0x target tick can extend slightly above/below the bar.
    let slot_h = BAR_HEIGHT + 6.0_f32;
    let width = ui.available_width().max(40.0_f32);
    let (slot_rect, response) = ui.allocate_exact_size(vec2(width, slot_h), Sense::hover());
    let bar_rect = Rect::from_min_size(
        pos2(slot_rect.min.x, slot_rect.center().y - BAR_HEIGHT * 0.5_f32),
        vec2(slot_rect.width(), BAR_HEIGHT),
    );

    let painter = ui.painter();
    painter.rect_filled(bar_rect, CornerRadius::same(BAR_RADIUS), p.bg_track);

    let scale_max = if reached {
        month_mult.max(1.25_f64)
    } else {
        1.0_f64
    };
    let fill_frac = (month_mult / scale_max).clamp(0.0_f64, 1.0_f64) as f32;
    let tick_frac = (1.0_f64 / scale_max).clamp(0.0_f64, 1.0_f64) as f32;

    if month_usd > 0.0_f64 {
        let raw_fill_w = bar_rect.width() * fill_frac;
        let fill_w = raw_fill_w.max(MIN_VISIBLE_PX).min(bar_rect.width());
        let fill_rect = Rect::from_min_size(bar_rect.min, vec2(fill_w, bar_rect.height()));
        let fill_color = if reached { p.emerald } else { p.sky };
        painter.rect_filled(fill_rect, CornerRadius::same(BAR_RADIUS), fill_color);
        if response.hovered() {
            painter.rect_stroke(
                bar_rect,
                CornerRadius::same(BAR_RADIUS),
                Stroke::new(1.0_f32, p.border_strong),
                StrokeKind::Outside,
            );
        }
    }

    // Crisp vertical break-even target tick mark.
    let tick_x = if reached {
        (bar_rect.min.x + bar_rect.width() * tick_frac)
            .clamp(bar_rect.min.x + 1.0_f32, bar_rect.max.x - 1.0_f32)
    } else {
        bar_rect.max.x - 1.0_f32
    };
    let tick_inner_color = if reached {
        p.on_accent
    } else {
        p.text_muted
    };
    let tick_outer_color = if reached {
        p.text_primary
    } else {
        p.text_muted
    };
    painter.line_segment(
        [
            pos2(tick_x, bar_rect.min.y),
            pos2(tick_x, bar_rect.max.y),
        ],
        Stroke::new(1.5_f32, tick_inner_color),
    );
    painter.line_segment(
        [
            pos2(tick_x, bar_rect.min.y - 2.0_f32),
            pos2(tick_x, bar_rect.min.y),
        ],
        Stroke::new(1.5_f32, tick_outer_color),
    );
    painter.line_segment(
        [
            pos2(tick_x, bar_rect.max.y),
            pos2(tick_x, bar_rect.max.y + 2.0_f32),
        ],
        Stroke::new(1.5_f32, tick_outer_color),
    );

    let remaining = sanitize_non_negative(pace.remaining_to_even_usd);
    let excess = (month_usd - target).max(0.0_f64);
    let (status_text, status_color) = if reached {
        if excess < 0.005_f64 {
            ("Break-even reached".to_owned(), p.emerald)
        } else {
            (
                format!("Break-even exceeded by +{}", format_usd(excess)),
                p.emerald,
            )
        }
    } else {
        (
            format!("{} to break even", format_usd(remaining)),
            p.text_secondary,
        )
    };
    let target_label = format!("1.0× target ({})", format_target_usd(target));

    if response.hovered() {
        let mut lines = vec![
            format!("Month value: {} ({month_mult:.2}×)", format_usd(month_usd)),
        ];
        if scope == Scope::Today {
            lines.push(format!("Today value: {} ({scope_mult:.2}×)", format_usd(scope_usd)));
        }
        lines.push(format!("Monthly target: {}", format_usd(target)));
        lines.push(status_text.clone());
        draw_tooltip(
            ui,
            p,
            "breakdown_breakeven",
            "Subscription Value vs Break-Even",
            &lines,
        );
    }

    ui.add_space(4.0_f32);
    render_status_and_target_row(ui, p, &status_text, status_color, &target_label);
}

fn render_strip_header(ui: &mut egui::Ui, p: &Palette, title: &str, right_note: &str) {
    let w = ui.available_width().max(40.0_f32);
    let row_h = 16.0_f32;
    let (row_rect, _) = ui.allocate_exact_size(vec2(w, row_h), Sense::hover());
    let painter = ui.painter();

    painter.text(
        pos2(row_rect.min.x, row_rect.center().y),
        Align2::LEFT_CENTER,
        title,
        semibold_font(12.0_f32),
        p.text_primary,
    );
    painter.text(
        pos2(row_rect.max.x, row_rect.center().y),
        Align2::RIGHT_CENTER,
        right_note,
        FontId::proportional(11.0_f32),
        p.text_muted,
    );
}

fn paint_stacked_bar(
    ui: &mut egui::Ui,
    p: &Palette,
    left_frac: f32,
    has_left: bool,
    has_right: bool,
    left_color: Color32,
    right_color: Color32,
) -> egui::Response {
    let width = ui.available_width().max(40.0_f32);
    let (rect, response) = ui.allocate_exact_size(vec2(width, BAR_HEIGHT), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, CornerRadius::same(BAR_RADIUS), p.bg_track);

    let (left_w, gap_w, right_w) = stacked_widths(rect.width(), left_frac, has_left, has_right);
    if left_w > 0.0_f32 {
        let left_radius = if right_w > 0.0_f32 {
            CornerRadius {
                nw: BAR_RADIUS,
                sw: BAR_RADIUS,
                ne: 2_u8,
                se: 2_u8,
            }
        } else {
            CornerRadius::same(BAR_RADIUS)
        };
        let left_rect = Rect::from_min_size(rect.min, vec2(left_w, rect.height()));
        painter.rect_filled(left_rect, left_radius, left_color);
    }

    if right_w > 0.0_f32 {
        let right_radius = if left_w > 0.0_f32 {
            CornerRadius {
                nw: 2_u8,
                sw: 2_u8,
                ne: BAR_RADIUS,
                se: BAR_RADIUS,
            }
        } else {
            CornerRadius::same(BAR_RADIUS)
        };
        let right_x = rect.min.x + left_w + gap_w;
        let right_rect = Rect::from_min_size(pos2(right_x, rect.min.y), vec2(right_w, rect.height()));
        painter.rect_filled(right_rect, right_radius, right_color);
    }

    if response.hovered() && (has_left || has_right) {
        painter.rect_stroke(
            rect,
            CornerRadius::same(BAR_RADIUS),
            Stroke::new(1.0_f32, p.border_strong),
            StrokeKind::Outside,
        );
    }

    response
}

fn render_legend_pair(
    ui: &mut egui::Ui,
    p: &Palette,
    left: &MeterLegendItem<'_>,
    right: &MeterLegendItem<'_>,
) {
    let w = ui.available_width();
    if w >= TWO_COL_LEGEND_MIN_W {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0_f32;
            render_legend_item(ui, p, left);
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0_f32;
                ui.label(
                    RichText::new(&right.pct_text)
                        .font(FontId::proportional(11.0_f32))
                        .color(p.text_muted),
                );
                ui.label(
                    RichText::new(&right.value)
                        .font(FontId::proportional(11.5_f32))
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(right.label)
                        .font(FontId::proportional(11.5_f32))
                        .color(p.text_secondary),
                );
                paint_swatch(ui, right.color);
            });
        });
    } else {
        ui.spacing_mut().item_spacing.y = 3.0_f32;
        render_legend_item(ui, p, left);
        render_legend_item(ui, p, right);
    }
}

fn render_legend_item(ui: &mut egui::Ui, p: &Palette, item: &MeterLegendItem<'_>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0_f32;
        paint_swatch(ui, item.color);
        ui.label(
            RichText::new(item.label)
                .font(FontId::proportional(11.5_f32))
                .color(p.text_secondary),
        );
        ui.label(
            RichText::new(&item.value)
                .font(FontId::proportional(11.5_f32))
                .color(p.text_primary),
        );
        ui.label(
            RichText::new(&item.pct_text)
                .font(FontId::proportional(11.0_f32))
                .color(p.text_muted),
        );
    });
}

fn paint_swatch(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0_f32, 8.0_f32), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(2_u8), color);
}

fn render_status_and_target_row(
    ui: &mut egui::Ui,
    p: &Palette,
    status_text: &str,
    status_color: Color32,
    target_label: &str,
) {
    let w = ui.available_width();
    if w >= TWO_COL_LEGEND_MIN_W {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0_f32;
            ui.label(
                RichText::new(status_text)
                    .font(FontId::proportional(11.5_f32))
                    .color(status_color),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(target_label)
                        .font(FontId::proportional(11.0_f32))
                        .color(p.text_muted),
                );
            });
        });
    } else {
        ui.spacing_mut().item_spacing.y = 2.0_f32;
        ui.label(
            RichText::new(status_text)
                .font(FontId::proportional(11.5_f32))
                .color(status_color),
        );
        ui.label(
            RichText::new(target_label)
                .font(FontId::proportional(11.0_f32))
                .color(p.text_muted),
        );
    }
}

fn render_divider(ui: &mut egui::Ui, p: &Palette) {
    let w = ui.available_width().max(20.0_f32);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 1.0_f32), Sense::hover());
    let y = rect.center().y;
    ui.painter()
        .line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], Stroke::new(1.0_f32, p.border));
}

fn render_footer_stats(ui: &mut egui::Ui, p: &Palette, snap: &AnalyticsSnapshot) {
    let w = ui.available_width().max(80.0_f32);
    let row_h = 34.0_f32;
    let (rect, _) = ui.allocate_exact_size(vec2(w, row_h), Sense::hover());
    let painter = ui.painter();
    let mid_x = rect.center().x;

    painter.line_segment(
        [
            pos2(mid_x, rect.min.y + 3.0_f32),
            pos2(mid_x, rect.max.y - 3.0_f32),
        ],
        Stroke::new(1.0_f32, p.border),
    );

    let avg_usd = sanitize_non_negative(snap.avg_chat_usd);
    let median_usd = sanitize_non_negative(snap.median_chat_usd);

    paint_footer_cell(
        painter,
        p,
        rect.min.x,
        rect.min.y,
        "Avg chat cost",
        &format_usd(avg_usd),
    );
    paint_footer_cell(
        painter,
        p,
        mid_x + 14.0_f32,
        rect.min.y,
        "Median chat cost",
        &format_usd(median_usd),
    );
}

fn paint_footer_cell(
    painter: &egui::Painter,
    p: &Palette,
    x: f32,
    y: f32,
    label: &str,
    value: &str,
) {
    painter.text(
        pos2(x, y),
        Align2::LEFT_TOP,
        label,
        FontId::proportional(11.0_f32),
        p.text_muted,
    );
    painter.text(
        pos2(x, y + 15.0_f32),
        Align2::LEFT_TOP,
        value,
        bold_font(13.0_f32),
        p.text_primary,
    );
}

fn sanitize_non_negative(v: f64) -> f64 {
    if v.is_finite() {
        v.max(0.0_f64)
    } else {
        0.0_f64
    }
}

fn format_target_usd(amount: f64) -> String {
    let val = sanitize_non_negative(amount);
    if (val.round() - val).abs() < 0.005_f64 {
        let whole = val.round() as u64;
        let s = whole.to_string();
        let mut with_commas = String::with_capacity(s.len() + 4);
        for (idx, ch) in s.chars().rev().enumerate() {
            if idx > 0 && idx % 3 == 0 {
                with_commas.push(',');
            }
            with_commas.push(ch);
        }
        let formatted: String = with_commas.chars().rev().collect();
        format!("${formatted}")
    } else {
        format_usd(val)
    }
}

fn stacked_widths(total_w: f32, left_frac: f32, has_left: bool, has_right: bool) -> (f32, f32, f32) {
    if total_w <= 0.0_f32 {
        return (0.0_f32, 0.0_f32, 0.0_f32);
    }
    match (has_left, has_right) {
        (false, false) => (0.0_f32, 0.0_f32, 0.0_f32),
        (true, false) => (total_w, 0.0_f32, 0.0_f32),
        (false, true) => (0.0_f32, 0.0_f32, total_w),
        (true, true) => {
            let gap = if total_w >= 12.0_f32 {
                SEGMENT_GAP
            } else {
                0.0_f32
            };
            let usable = (total_w - gap).max(0.0_f32);
            let frac = if left_frac.is_finite() {
                left_frac.clamp(0.0_f32, 1.0_f32)
            } else {
                0.5_f32
            };
            let mut left_w = usable * frac;
            if usable >= MIN_VISIBLE_PX * 2.0_f32 {
                left_w = left_w.clamp(MIN_VISIBLE_PX, usable - MIN_VISIBLE_PX);
            }
            let right_w = (usable - left_w).max(0.0_f32);
            (left_w, gap, right_w)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{format_target_usd, stacked_widths};

    #[test]
    fn test_format_target_usd() {
        assert_eq!(format_target_usd(200.0_f64), "$200");
        assert_eq!(format_target_usd(1_200.0_f64), "$1,200");
        assert_eq!(format_target_usd(150.25_f64), "$150.25");
        assert_eq!(format_target_usd(-5.0_f64), "$0");
        assert_eq!(format_target_usd(f64::NAN), "$0");
    }

    #[test]
    fn test_stacked_widths_invariants() {
        assert_eq!(stacked_widths(200.0_f32, 0.5_f32, false, false), (0.0_f32, 0.0_f32, 0.0_f32));
        assert_eq!(stacked_widths(200.0_f32, 0.2_f32, true, false), (200.0_f32, 0.0_f32, 0.0_f32));
        assert_eq!(stacked_widths(200.0_f32, 0.8_f32, false, true), (0.0_f32, 0.0_f32, 200.0_f32));

        let (l, g, r) = stacked_widths(200.0_f32, 0.001_f32, true, true);
        assert!((l + g + r - 200.0_f32).abs() < 1e-4_f32);
        assert!(l >= 4.0_f32);
        assert!(r >= 4.0_f32);

        let (l2, g2, r2) = stacked_widths(300.0_f32, 0.839_f32, true, true);
        assert!((l2 + g2 + r2 - 300.0_f32).abs() < 1e-4_f32);
        assert!(l2 > r2);
    }
}
