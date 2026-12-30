pub mod activity_chart;
pub mod breakdown_bars;
pub mod model_donut;
pub mod top_chats_chart;

use crate::theme::{card_frame, semibold_font, tint, Palette};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect,
    RichText, Shadow, Stroke, UiBuilder,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityMetric {
    Usd,
    Tokens,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DonutMetric {
    Usd,
    Tokens,
}

pub fn chart_card(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    chart_card_inner(ui, p, title, subtitle, None::<fn(&mut egui::Ui)>, add_contents);
}

pub fn chart_card_with_header_right(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    header_right: impl FnOnce(&mut egui::Ui),
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    chart_card_inner(ui, p, title, subtitle, Some(header_right), add_contents);
}

fn chart_card_inner(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    subtitle: &str,
    header_right: Option<impl FnOnce(&mut egui::Ui)>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    card_frame(p)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            match header_right {
                None => {
                    render_card_title_stack(ui, p, title, subtitle);
                }
                Some(render_right) => {
                    let header_h = if subtitle.is_empty() {
                        24.0_f32
                    } else {
                        36.0_f32
                    };
                    let avail = ui.available_rect_before_wrap();
                    let row_rect = Rect::from_min_size(avail.min, vec2(avail.width(), header_h));
                    let right_w_id = ui.id().with(("chart_hdr_rw", title));
                    let prev_rw = ui
                        .ctx()
                        .data(|d| d.get_temp::<f32>(right_w_id))
                        .unwrap_or(0.0_f32);

                    let left_max_w = if prev_rw > 0.0_f32 {
                        (row_rect.width() - prev_rw - 12.0_f32).max(60.0_f32)
                    } else {
                        row_rect.width()
                    };
                    let left_rect = Rect::from_min_size(row_rect.min, vec2(left_max_w, header_h));
                    let left_res = ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(left_rect)
                            .layout(Layout::top_down(Align::Min)),
                        |ui| {
                            render_card_title_stack(ui, p, title, subtitle);
                        },
                    );

                    let right_min_x = if prev_rw > 0.0_f32 {
                        (row_rect.max.x - prev_rw).max(left_res.response.rect.max.x + 8.0_f32)
                    } else {
                        left_res.response.rect.max.x + 8.0_f32
                    };
                    let right_rect = Rect::from_min_max(
                        pos2(right_min_x.min(row_rect.max.x), row_rect.min.y),
                        row_rect.max,
                    );
                    let right_res = ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(right_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                        render_right,
                    );

                    let measured_rw = right_res.response.rect.width();
                    if measured_rw > 0.0_f32 && (measured_rw - prev_rw).abs() > 1.0_f32 {
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(right_w_id, measured_rw));
                        ui.ctx().request_repaint();
                    }

                    let final_rect = row_rect
                        .union(left_res.response.rect)
                        .union(right_res.response.rect);
                    ui.advance_cursor_after_rect(final_rect);
                }
            }

            ui.add_space(12.0_f32);
            add_contents(ui);
        });
}

fn render_card_title_stack(ui: &mut egui::Ui, p: &Palette, title: &str, subtitle: &str) {
    ui.spacing_mut().item_spacing.y = 2.0_f32;
    ui.add(
        egui::Label::new(
            RichText::new(title)
                .font(semibold_font(13.5_f32))
                .color(p.text_primary),
        )
        .truncate(),
    );
    if !subtitle.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(subtitle)
                    .font(FontId::proportional(11.0_f32))
                    .color(p.text_muted),
            )
            .truncate(),
        );
    }
}

pub fn draw_tooltip(
    ui: &egui::Ui,
    p: &Palette,
    id_salt: &str,
    title: &str,
    lines: &[String],
) {
    let ctx = ui.ctx();
    let Some(pointer) = ctx.pointer_latest_pos() else {
        return;
    };
    let screen = ctx.screen_rect();
    let pos = pos2(pointer.x + 14.0_f32, pointer.y + 14.0_f32);
    let bg = if p.dark {
        tint(Color32::from_rgb(0x0D, 0x13, 0x1F), 246_u8)
    } else {
        tint(p.bg_card, 250_u8)
    };
    let shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: if p.dark {
            Color32::from_black_alpha(120)
        } else {
            Color32::from_black_alpha(32)
        },
    };
    let frame = Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
        .shadow(shadow);

    egui::Area::new(egui::Id::new(("chart_tooltip", id_salt)))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos)
        .constrain_to(screen.shrink(8.0_f32))
        .show(ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_max_width(260.0_f32);
                ui.spacing_mut().item_spacing.y = 2.0_f32;
                if !title.is_empty() {
                    ui.label(
                        RichText::new(title)
                            .font(semibold_font(12.0_f32))
                            .color(p.text_primary),
                    );
                }
                for line in lines {
                    ui.label(
                        RichText::new(line)
                            .font(FontId::proportional(11.5_f32))
                            .color(p.text_secondary),
                    );
                }
            });
        });
}

fn format_trimmed_decimal(val: f64, decimals: usize) -> String {
    let s = format!("{val:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

pub fn format_axis_usd(v: f64) -> String {
    let val = if v.is_finite() { v.max(0.0_f64) } else { 0.0_f64 };
    if val <= 0.0_f64 {
        "$0".to_owned()
    } else if val >= 1_000.0_f64 {
        format!("${}k", format_trimmed_decimal(val / 1_000.0_f64, 1))
    } else if val >= 10.0_f64 {
        format!("${}", format_trimmed_decimal(val, 0))
    } else if val >= 1.0_f64 {
        format!("${}", format_trimmed_decimal(val, 1))
    } else if val >= 0.01_f64 {
        format!("${val:.2}")
    } else {
        "<$0.01".to_owned()
    }
}

pub fn format_axis_tokens(v: u64) -> String {
    if v == 0 {
        "0".to_owned()
    } else if v >= 1_000_000_000 {
        format!("{}B", format_trimmed_decimal(v as f64 / 1_000_000_000.0_f64, 1))
    } else if v >= 1_000_000 {
        format!("{}M", format_trimmed_decimal(v as f64 / 1_000_000.0_f64, 1))
    } else if v >= 100_000 {
        format!("{:.0}k", v as f64 / 1_000.0_f64)
    } else if v >= 1_000 {
        format!("{}k", format_trimmed_decimal(v as f64 / 1_000.0_f64, 1))
    } else {
        v.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{format_axis_tokens, format_axis_usd};

    #[test]
    fn test_format_axis_usd() {
        assert_eq!(format_axis_usd(0.0_f64), "$0");
        assert_eq!(format_axis_usd(-3.5_f64), "$0");
        assert_eq!(format_axis_usd(f64::NAN), "$0");
        assert_eq!(format_axis_usd(0.002_f64), "<$0.01");
        assert_eq!(format_axis_usd(0.25_f64), "$0.25");
        assert_eq!(format_axis_usd(1.0_f64), "$1");
        assert_eq!(format_axis_usd(2.5_f64), "$2.5");
        assert_eq!(format_axis_usd(32.0_f64), "$32");
        assert_eq!(format_axis_usd(1_000.0_f64), "$1k");
        assert_eq!(format_axis_usd(1_250.0_f64), "$1.2k");
    }

    #[test]
    fn test_format_axis_tokens() {
        assert_eq!(format_axis_tokens(0), "0");
        assert_eq!(format_axis_tokens(850), "850");
        assert_eq!(format_axis_tokens(1_000), "1k");
        assert_eq!(format_axis_tokens(1_500), "1.5k");
        assert_eq!(format_axis_tokens(450_000), "450k");
        assert_eq!(format_axis_tokens(1_000_000), "1M");
        assert_eq!(format_axis_tokens(2_500_000), "2.5M");
        assert_eq!(format_axis_tokens(1_200_000_000), "1.2B");
    }
}
