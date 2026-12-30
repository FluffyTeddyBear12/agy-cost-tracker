use crate::data::{format_time_label, format_tokens, format_usd, Scope, Summary};
use crate::theme::{accent_button, bold_font, card_frame, semibold_font, tint, Palette};
use crate::ui::ActiveTab;
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, RichText,
    Sense, Stroke,
};

#[derive(Debug, Clone, Default)]
pub struct HeaderActions {
    pub scope_changed: Option<Scope>,
    pub month_changed: Option<String>,
    pub tab_changed: Option<ActiveTab>,
    pub toggle_pin: bool,
    pub toggle_motion: bool,
    pub toggle_theme: bool,
    pub refresh: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BudgetAction {
    None,
    Save(f64),
    SaveResetDay(u32),
}

#[derive(Clone, Copy)]
enum UtilityIcon {
    Pin,
    Wave { live: bool },
    Sun,
    Moon,
    Refresh,
}

#[allow(clippy::too_many_arguments)]
pub fn render_header(
    ui: &mut egui::Ui,
    p: &Palette,
    active_tab: ActiveTab,
    scope: Scope,
    billing_reset_day: u32,
    selected_month: &str,
    period_label: &str,
    available_periods: &[(String, String)],
    updated_at: Option<&str>,
    pinned: bool,
    motion_enabled: bool,
    dark_mode: bool,
) -> HeaderActions {
    let mut actions = HeaderActions::default();
    let avail_w = ui.available_width();
    let updated_text = updated_at
        .filter(|s| !s.is_empty())
        .map(|s| format!("Updated {}", format_time_label(s, false)));
    let inline_timestamp = avail_w >= 575.0_f32;
    let stack_utilities = avail_w < 465.0_f32;

    // Row 1: Identity left, timestamp + compact utility buttons right.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0_f32;

        let (dot_rect, _) =
            ui.allocate_exact_size(egui::vec2(10.0_f32, 10.0_f32), Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 5.0_f32, tint(p.emerald, 46));
        ui.painter()
            .circle_filled(dot_rect.center(), 3.2_f32, p.emerald);

        ui.label(
            RichText::new("Token & Cost Dashboard")
                .font(semibold_font(16.5_f32))
                .color(p.text_primary),
        );

        if !stack_utilities {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0_f32;
                render_utility_buttons_rtl(ui, p, pinned, motion_enabled, dark_mode, &mut actions);

                if inline_timestamp {
                    if let Some(ref ts) = updated_text {
                        ui.add_space(4.0_f32);
                        ui.label(
                            RichText::new(ts)
                                .font(FontId::proportional(11.0_f32))
                                .color(p.text_muted),
                        );
                    }
                }
            });
        }
    });

    if stack_utilities {
        ui.add_space(4.0_f32);
        ui.horizontal(|ui| {
            if let Some(ref ts) = updated_text {
                ui.add_space(18.0_f32);
                ui.label(
                    RichText::new(ts)
                        .font(FontId::proportional(10.5_f32))
                        .color(p.text_muted),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0_f32;
                render_utility_buttons_rtl(ui, p, pinned, motion_enabled, dark_mode, &mut actions);
            });
        });
    } else if !inline_timestamp {
        if let Some(ref ts) = updated_text {
            ui.add_space(1.0_f32);
            ui.horizontal(|ui| {
                ui.add_space(18.0_f32);
                ui.label(
                    RichText::new(ts)
                        .font(FontId::proportional(10.5_f32))
                        .color(p.text_muted),
                );
            });
        }
    }

    ui.add_space(10.0_f32);

    // Row 2: Navigation tabs left, segmented Today/Month + Month dropdown right.
    let stack_row2 = avail_w < 465.0_f32;
    if stack_row2 {
        ui.horizontal(|ui| {
            render_tabs(ui, p, active_tab, &mut actions);
        });
        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            render_scope_controls(
                ui,
                p,
                scope,
                billing_reset_day,
                selected_month,
                period_label,
                available_periods,
                &mut actions,
            );
        });
    } else {
        ui.horizontal(|ui| {
            render_tabs(ui, p, active_tab, &mut actions);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                render_scope_controls_rtl(
                    ui,
                    p,
                    scope,
                    billing_reset_day,
                    selected_month,
                    period_label,
                    available_periods,
                    &mut actions,
                );
            });
        });
    }

    ui.add_space(10.0_f32);
    let line_y = ui.cursor().top();
    let x_range = ui.max_rect().x_range();
    ui.painter()
        .hline(x_range, line_y, Stroke::new(1.0_f32, p.border));
    ui.add_space(1.0_f32);

    actions
}

fn render_utility_buttons_rtl(
    ui: &mut egui::Ui,
    p: &Palette,
    pinned: bool,
    motion_enabled: bool,
    dark_mode: bool,
    actions: &mut HeaderActions,
) {
    if utility_button(
        ui,
        p,
        UtilityIcon::Refresh,
        "Refresh",
        None,
        "Refresh ledger data",
    ) {
        actions.refresh = true;
    }

    let (theme_icon, theme_label, theme_tip) = if dark_mode {
        (UtilityIcon::Sun, "Light", "Switch to Light theme")
    } else {
        (UtilityIcon::Moon, "Dark", "Switch to Midnight Slate theme")
    };
    if utility_button(ui, p, theme_icon, theme_label, None, theme_tip) {
        actions.toggle_theme = true;
    }

    let (motion_label, motion_accent, motion_tip) = if motion_enabled {
        ("Live", Some(p.emerald), "Pause living background animation")
    } else {
        ("Still", None, "Enable living background animation")
    };
    if utility_button(
        ui,
        p,
        UtilityIcon::Wave {
            live: motion_enabled,
        },
        motion_label,
        motion_accent,
        motion_tip,
    ) {
        actions.toggle_motion = true;
    }

    let pin_label = if pinned { "Pinned" } else { "Pin" };
    if utility_button(
        ui,
        p,
        UtilityIcon::Pin,
        pin_label,
        pinned.then_some(p.sky),
        "Keep window always on top",
    ) {
        actions.toggle_pin = true;
    }
}

fn utility_button(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: UtilityIcon,
    label: &str,
    active_accent: Option<Color32>,
    tooltip: &str,
) -> bool {
    let font = semibold_font(11.5_f32);
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        font,
        active_accent.unwrap_or(p.text_secondary),
    );
    let icon_w = 12.0_f32;
    let icon_gap = 4.0_f32;
    let pad_x = 7.0_f32;
    let btn_w = pad_x + icon_w + icon_gap + galley.size().x + pad_x;
    let btn_h = 26.0_f32;

    let (rect, resp) = ui.allocate_exact_size(egui::vec2(btn_w, btn_h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let bg = if let Some(accent) = active_accent {
        p.soft_fill(accent)
    } else if resp.hovered() {
        p.bg_hover
    } else {
        p.bg_card
    };
    let border = if let Some(accent) = active_accent {
        p.soft_border(accent)
    } else if resp.hovered() {
        p.border_strong
    } else {
        p.border
    };
    let fg = if let Some(accent) = active_accent {
        accent
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(6),
        bg,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    let icon_center = egui::pos2(rect.left() + pad_x + icon_w * 0.5_f32, rect.center().y);
    draw_utility_icon(painter, icon, icon_center, fg, bg);

    let text_pos = egui::pos2(
        rect.left() + pad_x + icon_w + icon_gap,
        rect.center().y - galley.size().y * 0.5_f32,
    );
    painter.galley_with_override_text_color(text_pos, galley, fg);

    resp.on_hover_text(tooltip).clicked()
}

fn draw_utility_icon(
    painter: &egui::Painter,
    icon: UtilityIcon,
    c: egui::Pos2,
    fg: Color32,
    bg: Color32,
) {
    let s = Stroke::new(1.3_f32, fg);
    match icon {
        UtilityIcon::Pin => {
            // Simple crisp pushpin head, stem, and needle.
            painter.circle_stroke(egui::pos2(c.x, c.y - 2.2_f32), 2.5_f32, s);
            painter.line_segment(
                [
                    egui::pos2(c.x, c.y + 0.3_f32),
                    egui::pos2(c.x, c.y + 4.8_f32),
                ],
                s,
            );
            painter.line_segment(
                [
                    egui::pos2(c.x - 3.0_f32, c.y + 0.3_f32),
                    egui::pos2(c.x + 3.0_f32, c.y + 0.3_f32),
                ],
                Stroke::new(1.2_f32, fg),
            );
        }
        UtilityIcon::Wave { live } => {
            if live {
                let segments = 10_usize;
                let mut pts = Vec::with_capacity(segments + 1);
                for i in 0..=segments {
                    let t = (i as f32) / (segments as f32);
                    let x = c.x - 4.8_f32 + t * 9.6_f32;
                    let y = c.y - (t * std::f32::consts::TAU).sin() * 2.8_f32;
                    pts.push(egui::pos2(x, y));
                }
                painter.add(egui::Shape::line(pts, s));
                painter.circle_filled(egui::pos2(c.x + 4.8_f32, c.y), 1.3_f32, fg);
            } else {
                painter.line_segment(
                    [
                        egui::pos2(c.x - 4.8_f32, c.y),
                        egui::pos2(c.x + 4.8_f32, c.y),
                    ],
                    s,
                );
                painter.circle_filled(c, 1.5_f32, fg);
            }
        }
        UtilityIcon::Sun => {
            painter.circle_stroke(c, 2.6_f32, s);
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = egui::vec2(angle.cos(), angle.sin());
                painter.line_segment([c + dir * 4.0_f32, c + dir * 5.4_f32], Stroke::new(1.1_f32, fg));
            }
        }
        UtilityIcon::Moon => {
            painter.circle_filled(c, 4.4_f32, fg);
            painter.circle_filled(egui::pos2(c.x + 2.0_f32, c.y - 1.5_f32), 3.6_f32, bg);
        }
        UtilityIcon::Refresh => {
            let r = 4.2_f32;
            let segments = 14_usize;
            let start = -0.3_f32;
            let end = std::f32::consts::TAU - 1.15_f32;
            let mut pts = Vec::with_capacity(segments + 1);
            for i in 0..=segments {
                let t = (i as f32) / (segments as f32);
                let a = start + (end - start) * t;
                pts.push(c + egui::vec2(a.cos(), a.sin()) * r);
            }
            painter.add(egui::Shape::line(pts, s));
            // Arrow head near arc end.
            let tip = c + egui::vec2(start.cos(), start.sin()) * r;
            painter.line_segment([tip, tip + egui::vec2(-3.0_f32, -0.6_f32)], Stroke::new(1.2_f32, fg));
            painter.line_segment([tip, tip + egui::vec2(-0.2_f32, -3.2_f32)], Stroke::new(1.2_f32, fg));
        }
    }
}

fn render_tabs(
    ui: &mut egui::Ui,
    p: &Palette,
    active_tab: ActiveTab,
    actions: &mut HeaderActions,
) {
    ui.spacing_mut().item_spacing.x = 4.0_f32;
    for (tab, label) in [
        (ActiveTab::Overview, "Overview"),
        (ActiveTab::Charts, "Charts"),
        (ActiveTab::Chats, "Chats"),
    ] {
        let is_active = active_tab == tab;
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            semibold_font(12.5_f32),
            p.text_primary,
        );
        let size = egui::vec2(galley.size().x + 20.0_f32, 28.0_f32);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        if is_active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), p.bg_hover);
            let bar_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 8.0_f32, rect.bottom() - 2.5_f32),
                egui::pos2(rect.right() - 8.0_f32, rect.bottom() - 0.5_f32),
            );
            ui.painter()
                .rect_filled(bar_rect, CornerRadius::same(2), p.sky);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), tint(p.bg_hover, 170));
        }

        let fg = if is_active || resp.hovered() {
            p.text_primary
        } else {
            p.text_secondary
        };
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5_f32,
            rect.center().y - galley.size().y * 0.5_f32 - 0.5_f32,
        );
        ui.painter()
            .galley_with_override_text_color(text_pos, galley, fg);

        if resp.clicked() && !is_active {
            actions.tab_changed = Some(tab);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_scope_controls(
    ui: &mut egui::Ui,
    p: &Palette,
    scope: Scope,
    billing_reset_day: u32,
    selected_month: &str,
    period_label: &str,
    available_periods: &[(String, String)],
    actions: &mut HeaderActions,
) {
    ui.spacing_mut().item_spacing.x = 8.0_f32;
    render_segmented_scope(ui, p, scope, billing_reset_day, actions);
    render_month_picker(ui, billing_reset_day, selected_month, period_label, available_periods, actions);
}

#[allow(clippy::too_many_arguments)]
fn render_scope_controls_rtl(
    ui: &mut egui::Ui,
    p: &Palette,
    scope: Scope,
    billing_reset_day: u32,
    selected_month: &str,
    period_label: &str,
    available_periods: &[(String, String)],
    actions: &mut HeaderActions,
) {
    ui.spacing_mut().item_spacing.x = 8.0_f32;
    render_month_picker(ui, billing_reset_day, selected_month, period_label, available_periods, actions);
    render_segmented_scope(ui, p, scope, billing_reset_day, actions);
}

fn render_segmented_scope(
    ui: &mut egui::Ui,
    p: &Palette,
    scope: Scope,
    billing_reset_day: u32,
    actions: &mut HeaderActions,
) {
    let second_label = if billing_reset_day > 1 {
        "Cycle"
    } else {
        "Month"
    };
    let font = semibold_font(11.5_f32);
    let today_galley = ui
        .painter()
        .layout_no_wrap("Today".to_owned(), font.clone(), p.text_primary);
    let month_galley = ui
        .painter()
        .layout_no_wrap(second_label.to_owned(), font, p.text_primary);

    let pad_x = 8.0_f32;
    let outer_pad = 3.0_f32;
    let inner_gap = 2.0_f32;
    let seg_h = 22.0_f32;
    let outer_h = seg_h + outer_pad * 2.0_f32;

    let today_w = today_galley.size().x + pad_x * 2.0_f32;
    let month_w = month_galley.size().x + pad_x * 2.0_f32;
    let outer_w = outer_pad + today_w + inner_gap + month_w + outer_pad;

    let (outer_rect, _) = ui.allocate_exact_size(egui::vec2(outer_w, outer_h), Sense::hover());
    ui.painter().rect(
        outer_rect,
        CornerRadius::same(6),
        p.bg_subtle,
        Stroke::new(1.0_f32, p.border),
        egui::StrokeKind::Inside,
    );

    let today_rect = egui::Rect::from_min_size(
        egui::pos2(outer_rect.left() + outer_pad, outer_rect.top() + outer_pad),
        egui::vec2(today_w, seg_h),
    );
    let month_rect = egui::Rect::from_min_size(
        egui::pos2(today_rect.right() + inner_gap, outer_rect.top() + outer_pad),
        egui::vec2(month_w, seg_h),
    );

    for (target, seg_rect, galley, id_salt) in [
        (Scope::Today, today_rect, today_galley, "seg_today"),
        (Scope::Month, month_rect, month_galley, "seg_month"),
    ] {
        let resp = ui.interact(seg_rect, ui.make_persistent_id(id_salt), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let active = scope == target;
        if active {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(4), p.sky);
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(4), p.bg_hover);
        }
        let fg = if active {
            p.on_accent
        } else if resp.hovered() {
            p.text_primary
        } else {
            p.text_secondary
        };
        let pos = egui::pos2(
            seg_rect.center().x - galley.size().x * 0.5_f32,
            seg_rect.center().y - galley.size().y * 0.5_f32,
        );
        ui.painter()
            .galley_with_override_text_color(pos, galley, fg);
        if resp.clicked() && !active {
            actions.scope_changed = Some(target);
        }
    }
}

fn render_month_picker(
    ui: &mut egui::Ui,
    billing_reset_day: u32,
    selected_month: &str,
    period_label: &str,
    available_periods: &[(String, String)],
    actions: &mut HeaderActions,
) {
    let mut picked = selected_month.to_owned();
    let width = if billing_reset_day > 1 {
        126.0_f32
    } else {
        88.0_f32
    };
    egui::ComboBox::from_id_salt("header_month_picker")
        .width(width)
        .height(220.0_f32)
        .selected_text(RichText::new(period_label).font(FontId::proportional(11.5_f32)))
        .show_ui(ui, |ui| {
            for (key, label) in available_periods {
                ui.selectable_value(
                    &mut picked,
                    key.clone(),
                    RichText::new(label).font(FontId::proportional(12.0_f32)),
                );
            }
        });
    if picked != selected_month {
        actions.month_changed = Some(picked);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_kpi_strip(
    ui: &mut egui::Ui,
    p: &Palette,
    summary: &Summary,
    scope: Scope,
    billing_reset_day: u32,
    editing_budget: &mut bool,
    budget_draft: &mut String,
    reset_day_draft: &mut String,
    error_msg: &mut Option<String>,
) -> BudgetAction {
    let avail_w = ui.available_width();
    let cols = if avail_w >= 760.0_f32 { 4_usize } else { 2_usize };
    let gap = 12.0_f32;
    let col_w = ((avail_w - gap * (cols as f32 - 1.0_f32)) / (cols as f32)).max(120.0_f32);

    let sub_pct = if summary.total_usd > 0.0_f64 {
        ((summary.subagent_usd / summary.total_usd) * 100.0_f64).round() as u32
    } else {
        0_u32
    };
    let tokens_val = format_tokens(summary.total_tokens);
    let tokens_sub = format!(
        "In {} · Out {}",
        format_tokens(summary.input_tokens),
        format_tokens(summary.output_tokens)
    );
    let value_val = format_usd(summary.total_usd);
    let value_sub = format!("Subagents {} ({sub_pct}%)", format_usd(summary.subagent_usd));
    let threads_val = summary.root_chats.to_string();
    let threads_sub = format!(
        "{} subagent {}",
        summary.subagent_threads,
        if summary.subagent_threads == 1 {
            "thread"
        } else {
            "threads"
        }
    );

    let mut budget_action = BudgetAction::None;

    if cols == 4 {
        ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0_f32;
            kpi_slot(ui, col_w, |ui| {
                render_kpi_card(
                    ui,
                    p,
                    p.sky,
                    "Total Tokens",
                    &tokens_val,
                    p.text_primary,
                    &tokens_sub,
                );
            });
            ui.add_space(gap);
            kpi_slot(ui, col_w, |ui| {
                render_kpi_card(
                    ui,
                    p,
                    p.indigo,
                    "Est. Value",
                    &value_val,
                    p.text_primary,
                    &value_sub,
                );
            });
            ui.add_space(gap);
            kpi_slot(ui, col_w, |ui| {
                budget_action = render_budget_card(
                    ui,
                    p,
                    summary,
                    scope,
                    billing_reset_day,
                    editing_budget,
                    budget_draft,
                    reset_day_draft,
                    error_msg,
                );
            });
            ui.add_space(gap);
            kpi_slot(ui, col_w, |ui| {
                render_kpi_card(
                    ui,
                    p,
                    p.coral,
                    "Threads",
                    &threads_val,
                    p.text_primary,
                    &threads_sub,
                );
            });
        });
    } else {
        ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0_f32;
            kpi_slot(ui, col_w, |ui| {
                render_kpi_card(
                    ui,
                    p,
                    p.sky,
                    "Total Tokens",
                    &tokens_val,
                    p.text_primary,
                    &tokens_sub,
                );
            });
            ui.add_space(gap);
            kpi_slot(ui, col_w, |ui| {
                render_kpi_card(
                    ui,
                    p,
                    p.indigo,
                    "Est. Value",
                    &value_val,
                    p.text_primary,
                    &value_sub,
                );
            });
        });
        ui.add_space(gap);
        ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0_f32;
            kpi_slot(ui, col_w, |ui| {
                budget_action = render_budget_card(
                    ui,
                    p,
                    summary,
                    scope,
                    billing_reset_day,
                    editing_budget,
                    budget_draft,
                    reset_day_draft,
                    error_msg,
                );
            });
            ui.add_space(gap);
            kpi_slot(ui, col_w, |ui| {
                render_kpi_card(
                    ui,
                    p,
                    p.coral,
                    "Threads",
                    &threads_val,
                    p.text_primary,
                    &threads_sub,
                );
            });
        });
    }

    budget_action
}

fn kpi_slot(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0_f32),
        Layout::top_down(Align::LEFT),
        add,
    );
}

fn kpi_card_frame(p: &Palette) -> Frame {
    card_frame(p).inner_margin(Margin {
        left: 17,
        right: 14,
        top: 12,
        bottom: 12,
    })
}

fn draw_left_accent_strip(ui: &egui::Ui, card_rect: egui::Rect, accent: Color32) {
    let strip = egui::Rect::from_min_max(
        egui::pos2(card_rect.left() + 1.0_f32, card_rect.top() + 9.0_f32),
        egui::pos2(card_rect.left() + 4.0_f32, card_rect.bottom() - 9.0_f32),
    );
    ui.painter()
        .rect_filled(strip, CornerRadius::same(2), accent);
}

fn render_kpi_card(
    ui: &mut egui::Ui,
    p: &Palette,
    accent: Color32,
    label: &str,
    value: &str,
    value_color: Color32,
    caption: &str,
) {
    let resp = kpi_card_frame(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height(84.0_f32);
        ui.spacing_mut().item_spacing.y = 0.0_f32;

        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 16.0_f32),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(label.to_uppercase())
                        .font(semibold_font(10.5_f32))
                        .color(p.text_muted),
                );
            },
        );
        ui.add_space(5.0_f32);
        ui.label(
            RichText::new(value)
                .font(bold_font(23.0_f32))
                .color(value_color),
        );
        ui.add_space(4.0_f32);
        ui.add(
            egui::Label::new(
                RichText::new(caption)
                    .font(FontId::proportional(11.5_f32))
                    .color(p.text_secondary),
            )
            .wrap_mode(egui::TextWrapMode::Truncate),
        );
    });
    draw_left_accent_strip(ui, resp.response.rect, accent);
}

fn format_sub_short(amount: f64) -> String {
    if (amount - amount.round()).abs() < 0.005_f64 {
        format!("${:.0}", amount)
    } else {
        format_usd(amount)
    }
}

#[allow(clippy::too_many_arguments)]
fn render_budget_card(
    ui: &mut egui::Ui,
    p: &Palette,
    summary: &Summary,
    scope: Scope,
    billing_reset_day: u32,
    editing_budget: &mut bool,
    budget_draft: &mut String,
    reset_day_draft: &mut String,
    error_msg: &mut Option<String>,
) -> BudgetAction {
    let reached = summary.value_multiple >= 1.0_f64;
    let accent = if reached { p.emerald } else { p.sky };
    let val_color = if reached { p.emerald } else { p.text_primary };
    let mut action = BudgetAction::None;

    let resp = kpi_card_frame(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.set_min_height(84.0_f32);
        ui.spacing_mut().item_spacing.y = 0.0_f32;

        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 16.0_f32),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new("SUB MULTIPLE")
                        .font(semibold_font(10.5_f32))
                        .color(p.text_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let toggle_label = if *editing_budget { "Close" } else { "Edit" };
                    let link_resp = ui.add(
                        egui::Label::new(
                            RichText::new(toggle_label)
                                .font(semibold_font(11.0_f32))
                                .color(p.sky),
                        )
                        .sense(Sense::click()),
                    );
                    if link_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if link_resp.clicked() {
                        *editing_budget = !*editing_budget;
                        if *editing_budget {
                            *budget_draft = format!("{:.0}", summary.monthly_sub_usd);
                            *reset_day_draft = billing_reset_day.to_string();
                        }
                        *error_msg = None;
                    }
                });
            },
        );

        ui.add_space(5.0_f32);
        ui.label(
            RichText::new(format!("{:.2}x", summary.value_multiple))
                .font(bold_font(23.0_f32))
                .color(val_color),
        );
        ui.add_space(4.0_f32);

        let period_word = if billing_reset_day > 1 {
            "Cycle"
        } else {
            "Month"
        };
        let sub_caption = if scope == Scope::Today {
            format!(
                "of {}/mo · {period_word} {:.2}x",
                format_sub_short(summary.monthly_sub_usd),
                summary.month_value_multiple
            )
        } else {
            format!("of {}/mo", format_sub_short(summary.monthly_sub_usd))
        };
        ui.add(
            egui::Label::new(
                RichText::new(sub_caption)
                    .font(FontId::proportional(11.5_f32))
                    .color(p.text_secondary),
            )
            .wrap_mode(egui::TextWrapMode::Truncate),
        );

        ui.add_space(7.0_f32);
        let frac = (summary.value_multiple as f32).clamp(0.0_f32, 1.0_f32);
        let (bar_rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 5.0_f32),
            Sense::hover(),
        );
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(3), p.bg_track);
        let fill_w = bar_rect.width() * frac;
        if fill_w > 0.0_f32 {
            let fill_rect =
                egui::Rect::from_min_size(bar_rect.min, egui::vec2(fill_w.max(4.0_f32), bar_rect.height()));
            ui.painter()
                .rect_filled(fill_rect, CornerRadius::same(3), accent);
        }

        if *editing_budget {
            ui.add_space(10.0_f32);
            let line_y = ui.cursor().top();
            ui.painter().hline(
                ui.max_rect().x_range(),
                line_y,
                Stroke::new(1.0_f32, p.border),
            );
            ui.add_space(8.0_f32);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0_f32, 6.0_f32);
                for preset in [20.0_f64, 100.0_f64, 200.0_f64] {
                    let active = (summary.monthly_sub_usd - preset).abs() < 0.01_f64;
                    let btn = egui::Button::new(
                        RichText::new(format!("${preset:.0}"))
                            .font(semibold_font(11.0_f32))
                            .color(if active {
                                p.on_accent
                            } else {
                                p.text_primary
                            }),
                    )
                    .fill(if active { p.sky } else { p.bg_subtle })
                    .stroke(Stroke::new(1.0_f32, if active { p.sky } else { p.border }))
                    .corner_radius(CornerRadius::same(6))
                    .min_size(egui::vec2(0.0_f32, 24.0_f32));
                    let preset_resp = ui.add(btn);
                    if preset_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if preset_resp.clicked() {
                        *error_msg = None;
                        action = BudgetAction::Save(preset);
                    }
                }
            });

            ui.add_space(6.0_f32);
            let mut submit_custom = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0_f32;
                let input_w = (ui.available_width() - 62.0_f32).clamp(64.0_f32, 104.0_f32);
                let input_resp = ui.add(
                    egui::TextEdit::singleline(budget_draft)
                        .desired_width(input_w)
                        .font(FontId::proportional(12.0_f32))
                        .hint_text("USD"),
                );
                if input_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit_custom = true;
                }
                let save_resp = ui.add(accent_button("Save", p, true));
                if save_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if save_resp.clicked() {
                    submit_custom = true;
                }
            });

            if submit_custom {
                let cleaned = budget_draft
                    .trim()
                    .trim_start_matches('$')
                    .replace(',', "");
                match cleaned.parse::<f64>() {
                    Ok(val) if val.is_finite() && val > 0.0_f64 && val <= 100_000.0_f64 => {
                        *error_msg = None;
                        action = BudgetAction::Save(val);
                    }
                    _ => {
                        *error_msg = Some("Enter a budget from $1 to $100,000.".to_owned());
                    }
                }
            }

            ui.add_space(8.0_f32);
            ui.label(
                RichText::new("Reset day (1–28)")
                    .font(FontId::proportional(11.0_f32))
                    .color(p.text_muted),
            );
            ui.add_space(4.0_f32);
            let mut submit_reset_day = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0_f32;
                let day_input_w = 52.0_f32;
                let day_resp = ui.add(
                    egui::TextEdit::singleline(reset_day_draft)
                        .desired_width(day_input_w)
                        .font(FontId::proportional(12.0_f32))
                        .hint_text("1-28"),
                );
                if day_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit_reset_day = true;
                }
                let set_resp = ui.add(accent_button("Set", p, false));
                if set_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if set_resp.clicked() {
                    submit_reset_day = true;
                }
            });

            if submit_reset_day {
                match reset_day_draft.trim().parse::<u32>() {
                    Ok(day) if (1..=28).contains(&day) => {
                        *error_msg = None;
                        action = BudgetAction::SaveResetDay(day);
                    }
                    _ => {
                        *error_msg = Some("Enter a reset day from 1 to 28.".to_owned());
                    }
                }
            }

            if let Some(err) = error_msg.as_deref() {
                ui.add_space(5.0_f32);
                ui.label(
                    RichText::new(err)
                        .font(FontId::proportional(11.0_f32))
                        .color(p.danger),
                );
            }
        }
    });

    draw_left_accent_strip(ui, resp.response.rect, accent);
    action
}
