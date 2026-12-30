use crate::data::{
    display_model_name, format_time_label, format_tokens, format_usd, ChatRow, Scope, SortBy,
};
use crate::theme::{badge_frame, bold_font, card_frame, semibold_font, subtle_card_frame, Palette};
use chrono::{DateTime, Local, NaiveDate};
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Pos2, Rect,
    RichText, Sense, Shape, Stroke, Vec2,
};
use std::collections::HashSet;

#[allow(clippy::too_many_arguments)]
pub fn render_chat_list(
    ui: &mut egui::Ui,
    p: &Palette,
    rows: &[&ChatRow],
    max_usd: f64,
    scope: Scope,
    local_today: &str,
    month: &str,
    month_count: usize,
    total_in_scope: usize,
    available_families: &[String],
    selected_family: &mut Option<String>,
    search: &mut String,
    sort_by: &mut SortBy,
    expanded: &mut HashSet<String>,
) -> bool {
    let mut view_full_month = false;

    render_filter_bar(ui, p, search, sort_by, rows.len(), total_in_scope);

    if !available_families.is_empty() {
        ui.add_space(8.0_f32);
        render_family_chips(ui, p, available_families, selected_family);
    }

    ui.add_space(10.0_f32);

    if rows.is_empty() {
        view_full_month = render_empty_state(
            ui,
            p,
            scope,
            local_today,
            month,
            month_count,
            total_in_scope,
            search,
            selected_family,
        );
    } else {
        for (idx, row) in rows.iter().enumerate() {
            render_chat_card(ui, p, row, max_usd, scope, local_today, expanded);
            if idx + 1 < rows.len() {
                ui.add_space(8.0_f32);
            }
        }
    }

    view_full_month
}

fn family_color(p: &Palette, family: &str) -> Color32 {
    match family {
        "Gemini Neon" => p.sky,
        "Gemini Helium" => p.indigo,
        "Gemini Hydrogen" => p.emerald,
        "Gemini Carbon" => p.amber,
        "Flash Lite" | "Gemini Flash" => p.coral,
        "Claude" => p.blue,
        _ => p.text_muted,
    }
}

fn sort_label(sort_by: SortBy) -> &'static str {
    match sort_by {
        SortBy::Cost => "Highest Cost",
        SortBy::Tokens => "Most Tokens",
        SortBy::Subagents => "Most Subagents",
        SortBy::Recent => "Most Recent",
    }
}

fn render_sort_combo(ui: &mut egui::Ui, sort_by: &mut SortBy, width: f32) {
    egui::ComboBox::from_id_salt("chat_sort_picker")
        .width(width)
        .selected_text(RichText::new(sort_label(*sort_by)).font(FontId::proportional(12.0_f32)))
        .show_ui(ui, |ui| {
            ui.selectable_value(sort_by, SortBy::Cost, "Highest Cost");
            ui.selectable_value(sort_by, SortBy::Tokens, "Most Tokens");
            ui.selectable_value(sort_by, SortBy::Recent, "Most Recent");
        });
}

fn render_count_label(ui: &mut egui::Ui, p: &Palette, shown: usize, total: usize) {
    ui.label(
        RichText::new(format!("{shown} of {total}"))
            .font(FontId::proportional(11.5_f32))
            .color(p.text_muted),
    );
}

fn render_search_input(
    ui: &mut egui::Ui,
    p: &Palette,
    search: &mut String,
    desired_width: f32,
) {
    ui.add(
        egui::TextEdit::singleline(search)
            .desired_width(desired_width.max(100.0_f32))
            .margin(Margin::symmetric(10, 6))
            .font(FontId::proportional(12.0_f32))
            .hint_text(
                RichText::new("Search chats, models, or IDs...")
                    .font(FontId::proportional(12.0_f32))
                    .color(p.text_muted),
            ),
    );
}

fn render_clear_button(ui: &mut egui::Ui, p: &Palette) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new("Clear")
                .font(FontId::proportional(11.0_f32))
                .color(p.text_secondary),
        )
        .fill(p.bg_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0_f32, 26.0_f32)),
    )
    .clicked()
}

fn render_filter_bar(
    ui: &mut egui::Ui,
    p: &Palette,
    search: &mut String,
    sort_by: &mut SortBy,
    shown: usize,
    total: usize,
) {
    let avail = ui.available_width();
    let has_query = !search.is_empty();
    let mut clear_clicked = false;

    if avail >= 460.0_f32 {
        let sort_w = 124.0_f32;
        let clear_reserve = if has_query { 58.0_f32 } else { 0.0_f32 };
        let count_reserve = 68.0_f32;
        let spacing_reserve = if has_query { 28.0_f32 } else { 20.0_f32 };
        let search_w = (avail - sort_w - clear_reserve - count_reserve - spacing_reserve).max(120.0_f32);

        ui.horizontal(|ui| {
            render_search_input(ui, p, search, search_w);
            if has_query && render_clear_button(ui, p) {
                clear_clicked = true;
            }
            render_sort_combo(ui, sort_by, sort_w);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                render_count_label(ui, p, shown, total);
            });
        });
    } else {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let clear_reserve = if has_query { 58.0_f32 } else { 0.0_f32 };
                let search_w = (ui.available_width() - clear_reserve).max(120.0_f32);
                render_search_input(ui, p, search, search_w);
                if has_query && render_clear_button(ui, p) {
                    clear_clicked = true;
                }
            });
            ui.add_space(6.0_f32);
            ui.horizontal(|ui| {
                render_sort_combo(ui, sort_by, 128.0_f32);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    render_count_label(ui, p, shown, total);
                });
            });
        });
    }

    if clear_clicked {
        search.clear();
    }
}

fn render_family_chips(
    ui: &mut egui::Ui,
    p: &Palette,
    available_families: &[String],
    selected_family: &mut Option<String>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0_f32, 6.0_f32);

        if render_chip(ui, p, "all", "All", None, selected_family.is_none()) {
            *selected_family = None;
        }

        for fam in available_families {
            let is_active = selected_family.as_deref() == Some(fam.as_str());
            let dot = family_color(p, fam);
            if render_chip(ui, p, fam, fam, Some(dot), is_active) {
                if is_active {
                    *selected_family = None;
                } else {
                    *selected_family = Some(fam.clone());
                }
            }
        }
    });
}

fn render_chip(
    ui: &mut egui::Ui,
    p: &Palette,
    id_key: &str,
    label: &str,
    dot_color: Option<Color32>,
    active: bool,
) -> bool {
    let id = Id::new(("family_chip", id_key));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());

    let fill = if active {
        p.soft_fill(p.sky)
    } else if hovered {
        p.bg_hover
    } else {
        p.bg_card
    };
    let border = if active {
        p.sky
    } else if hovered {
        p.border_strong
    } else {
        p.border
    };
    let text_color = if active {
        p.sky
    } else if hovered {
        p.text_primary
    } else {
        p.text_secondary
    };
    let font = if active {
        semibold_font(11.5_f32)
    } else {
        FontId::proportional(11.5_f32)
    };

    let frame_resp = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0_f32;
                if let Some(color) = dot_color {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::new(6.0_f32, 6.0_f32), Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.0_f32, color);
                }
                ui.add(
                    egui::Label::new(RichText::new(label).font(font).color(text_color))
                        .selectable(false),
                );
            });
        });

    let resp = ui.interact(frame_resp.response.rect, id, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn render_empty_state(
    ui: &mut egui::Ui,
    p: &Palette,
    scope: Scope,
    local_today: &str,
    month: &str,
    month_count: usize,
    total_in_scope: usize,
    search: &mut String,
    selected_family: &mut Option<String>,
) -> bool {
    let mut view_full_month = false;
    let has_filters = !search.trim().is_empty() || selected_family.is_some();

    card_frame(p)
        .inner_margin(Margin::same(22))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if scope == Scope::Today && month_count > 0 && !has_filters {
                ui.label(
                    RichText::new(format!("No chats recorded for {local_today} yet"))
                        .font(semibold_font(14.0_f32))
                        .color(p.text_primary),
                );
                ui.add_space(4.0_f32);
                ui.label(
                    RichText::new(format!(
                        "{month_count} chats recorded in {month}. Switch scope to view the full month."
                    ))
                    .font(FontId::proportional(12.0_f32))
                    .color(p.text_secondary),
                );
                ui.add_space(12.0_f32);
                let cta_label = if month.contains('–') {
                    "View Full Cycle"
                } else {
                    "View Full Month"
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(cta_label)
                                .font(semibold_font(12.0_f32))
                                .color(p.on_accent),
                        )
                        .fill(p.sky)
                        .stroke(Stroke::new(1.0_f32, p.sky))
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0_f32, 30.0_f32)),
                    )
                    .clicked()
                {
                    view_full_month = true;
                }
            } else if total_in_scope > 0 && has_filters {
                ui.label(
                    RichText::new("No matching conversations")
                        .font(semibold_font(13.5_f32))
                        .color(p.text_primary),
                );
                ui.add_space(4.0_f32);
                ui.label(
                    RichText::new("Try adjusting your search query or clearing the model filter.")
                        .font(FontId::proportional(12.0_f32))
                        .color(p.text_secondary),
                );
                ui.add_space(10.0_f32);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Reset Filters")
                                .font(semibold_font(12.0_f32))
                                .color(p.text_primary),
                        )
                        .fill(p.bg_subtle)
                        .stroke(Stroke::new(1.0_f32, p.border_strong))
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0_f32, 28.0_f32)),
                    )
                    .clicked()
                {
                    search.clear();
                    *selected_family = None;
                }
            } else {
                ui.label(
                    RichText::new("No conversations recorded yet")
                        .font(semibold_font(13.5_f32))
                        .color(p.text_primary),
                );
                ui.add_space(4.0_f32);
                ui.label(
                    RichText::new(format!(
                        "Activity logged to {month} will appear here automatically."
                    ))
                    .font(FontId::proportional(12.0_f32))
                    .color(p.text_secondary),
                );
            }
        });

    view_full_month
}

fn draw_chevron(painter: &egui::Painter, rect: Rect, expanded: bool, color: Color32) {
    let cx = rect.center().x;
    let cy = rect.center().y;
    let stroke = Stroke::new(1.5_f32, color);
    let points = if expanded {
        vec![
            Pos2::new(cx - 3.5_f32, cy - 1.8_f32),
            Pos2::new(cx, cy + 2.0_f32),
            Pos2::new(cx + 3.5_f32, cy - 1.8_f32),
        ]
    } else {
        vec![
            Pos2::new(cx - 1.8_f32, cy - 3.5_f32),
            Pos2::new(cx + 2.0_f32, cy),
            Pos2::new(cx - 1.8_f32, cy + 3.5_f32),
        ]
    };
    painter.add(Shape::line(points, stroke));
}

fn draw_relative_spend_bar(
    ui: &mut egui::Ui,
    p: &Palette,
    own_usd: f64,
    subagent_usd: f64,
    total_usd: f64,
    max_usd: f64,
) {
    let width = ui.available_width().max(1.0_f32);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 2.5_f32), Sense::hover());
    let radius = CornerRadius::same(2);
    ui.painter().rect_filled(rect, radius, p.bg_track);

    if !max_usd.is_finite() || max_usd <= 0.0 || !total_usd.is_finite() || total_usd <= 0.0 {
        return;
    }

    let total_ratio = (total_usd / max_usd).clamp(0.0, 1.0) as f32;
    let total_w = (rect.width() * total_ratio).max(2.0_f32).min(rect.width());
    let own_safe = if own_usd.is_finite() {
        own_usd.max(0.0)
    } else {
        0.0
    };
    let sub_safe = if subagent_usd.is_finite() {
        subagent_usd.max(0.0)
    } else {
        0.0
    };
    let sum_parts = own_safe + sub_safe;

    if sum_parts <= 0.0 || sub_safe <= 0.0 {
        let fill = Rect::from_min_size(rect.min, Vec2::new(total_w, rect.height()));
        ui.painter().rect_filled(fill, radius, p.sky);
        return;
    }

    let own_frac = (own_safe / sum_parts).clamp(0.0, 1.0) as f32;
    let own_w = if own_safe > 0.0 {
        (total_w * own_frac).max(1.5_f32).min(total_w)
    } else {
        0.0_f32
    };
    let sub_w = (total_w - own_w).max(0.0_f32);

    if own_w > 0.0_f32 {
        let own_radius = if sub_w > 0.0_f32 {
            CornerRadius {
                nw: 2,
                sw: 2,
                ne: 0,
                se: 0,
            }
        } else {
            radius
        };
        let own_rect = Rect::from_min_size(rect.min, Vec2::new(own_w, rect.height()));
        ui.painter().rect_filled(own_rect, own_radius, p.sky);
    }
    if sub_w > 0.0_f32 {
        let sub_radius = if own_w > 0.0_f32 {
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: 2,
                se: 2,
            }
        } else {
            radius
        };
        let sub_start = Pos2::new(rect.min.x + own_w, rect.min.y);
        let sub_rect = Rect::from_min_size(sub_start, Vec2::new(sub_w, rect.height()));
        ui.painter().rect_filled(sub_rect, sub_radius, p.indigo);
    }
}

fn render_chat_card(
    ui: &mut egui::Ui,
    p: &Palette,
    row: &ChatRow,
    max_usd: f64,
    scope: Scope,
    local_today: &str,
    expanded: &mut HashSet<String>,
) {
    let is_open = expanded.contains(&row.id);
    let show_date = scope == Scope::Month && row.date_local != local_today;
    let time_label = format_time_label(&row.updated_at, show_date);

    let toggle_id = Id::new(("chat_card_toggle", &row.id));
    let is_hovered = ui.ctx().read_response(toggle_id).is_some_and(|r| r.hovered());

    let fill = if is_open {
        p.bg_card
    } else if is_hovered {
        p.bg_hover
    } else {
        p.bg_card
    };
    let border = if is_open {
        if is_hovered {
            p.sky
        } else {
            p.soft_border(p.sky)
        }
    } else if is_hovered {
        p.border_strong
    } else {
        p.border
    };

    let mut header_rect = Rect::NOTHING;
    let card_resp = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let inner_top = ui.cursor().min.y;
            let inner_left = ui.cursor().min.x;
            let inner_w = ui.available_width();

            // Line 1: chevron + truncated title + right-aligned bold USD
            let usd_text = format_usd(row.total_usd);
            let usd_galley = ui
                .painter()
                .layout_no_wrap(usd_text.clone(), bold_font(13.5_f32), p.text_primary);
            let usd_w = usd_galley.size().x;
            let chevron_w = 12.0_f32;
            let title_w = (inner_w - chevron_w - usd_w - 20.0_f32).max(40.0_f32);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0_f32;
                let (chev_rect, _) =
                    ui.allocate_exact_size(Vec2::new(chevron_w, 16.0_f32), Sense::hover());
                let chev_col = if is_open || is_hovered {
                    p.sky
                } else {
                    p.text_muted
                };
                draw_chevron(ui.painter(), chev_rect, is_open, chev_col);

                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 18.0_f32),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&row.title)
                                    .font(semibold_font(13.5_f32))
                                    .color(p.text_primary),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&usd_text)
                                .font(bold_font(13.5_f32))
                                .color(p.text_primary),
                        )
                        .selectable(false),
                    );
                });
            });

            // Line 2: badges + token split + local timestamp
            ui.add_space(5.0_f32);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0_f32, 4.0_f32);
                ui.add_space(12.0_f32);

                let fam_col = family_color(p, &row.model_family);
                let fam_rect = badge_frame(p.bg_subtle, p.border)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0_f32;
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::new(5.5_f32, 5.5_f32), Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 2.75_f32, fam_col);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&row.model_family)
                                        .font(semibold_font(10.5_f32))
                                        .color(p.text_secondary),
                                )
                                .selectable(false),
                            );
                        });
                    })
                    .response
                    .rect;
                let badge_hovered = is_hovered && ui.rect_contains_pointer(fam_rect);
                if badge_hovered {
                    if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                        egui::Area::new(Id::new(("fam_tip", &row.id)))
                            .order(egui::Order::Tooltip)
                            .fixed_pos(pos + Vec2::new(12.0_f32, 14.0_f32))
                            .constrain(true)
                            .interactable(false)
                            .show(ui.ctx(), |ui| {
                                Frame::new()
                                    .fill(p.bg_card)
                                    .stroke(Stroke::new(1.0_f32, p.border_strong))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(display_model_name(&row.model))
                                                .font(FontId::proportional(11.0_f32))
                                                .color(p.text_primary),
                                        );
                                    });
                            });
                    }
                }

                if !row.subagents.is_empty() {
                    badge_frame(p.soft_fill(p.indigo), p.soft_border(p.indigo)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0_f32;
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::new(5.0_f32, 5.0_f32), Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 2.5_f32, p.indigo);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("{} sub", row.subagents.len()))
                                        .font(semibold_font(10.5_f32))
                                        .color(p.text_primary),
                                )
                                .selectable(false),
                            );
                        });
                    });
                }

                if row.source_exact {
                    badge_frame(p.soft_fill(p.emerald), p.soft_border(p.emerald)).show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("exact")
                                    .font(semibold_font(10.5_f32))
                                    .color(p.emerald),
                            )
                            .selectable(false),
                        );
                    });
                } else {
                    badge_frame(p.bg_subtle, p.border).show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("est")
                                    .font(semibold_font(10.5_f32))
                                    .color(p.text_muted),
                            )
                            .selectable(false),
                        );
                    });
                }

                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "{} tok ({} in / {} out) · {}",
                            format_tokens(row.total_tokens),
                            format_tokens(row.input_tokens),
                            format_tokens(row.output_tokens),
                            time_label
                        ))
                        .font(FontId::proportional(11.0_f32))
                        .color(p.text_muted),
                    )
                    .selectable(false),
                );
            });

            // Line 3: sleek 2.5px relative spend bar (stacked parent sky + subagent indigo)
            ui.add_space(7.0_f32);
            draw_relative_spend_bar(
                ui,
                p,
                row.own_usd,
                row.subagent_usd,
                row.total_usd,
                max_usd,
            );

            let header_bottom = ui.min_rect().max.y;
            header_rect = Rect::from_min_max(
                Pos2::new(inner_left, inner_top),
                Pos2::new(inner_left + inner_w, header_bottom),
            );

            if is_open {
                render_subagent_drawer(ui, p, row, scope);
            }
        });

    let hit_rect = if is_open {
        Rect::from_min_max(
            Pos2::new(card_resp.response.rect.min.x, card_resp.response.rect.min.y),
            Pos2::new(card_resp.response.rect.max.x, header_rect.max.y + 6.0_f32),
        )
    } else {
        card_resp.response.rect
    };

    let click_resp = ui.interact(hit_rect, toggle_id, Sense::click());
    if click_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if click_resp.clicked() && !expanded.remove(&row.id) {
        expanded.insert(row.id.clone());
    }
}

fn render_subagent_drawer(ui: &mut egui::Ui, p: &Palette, row: &ChatRow, scope: Scope) {
    ui.add_space(9.0_f32);
    let line_y = ui.cursor().min.y;
    let x_range = ui.max_rect().left()..=ui.max_rect().right();
    ui.painter()
        .hline(x_range, line_y, Stroke::new(1.0_f32, p.border));
    ui.add_space(8.0_f32);

    let own_tokens = row.own_input_tokens.saturating_add(row.own_output_tokens);
    let sub_in: u64 = row.subagents.iter().map(|s| s.input_tokens).sum();
    let sub_out: u64 = row.subagents.iter().map(|s| s.output_tokens).sum();
    let sub_tokens: u64 = row.subagents.iter().map(|s| s.total_tokens).sum();

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(12.0_f32, 4.0_f32);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0_f32;
            let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(7.0_f32, 7.0_f32), Sense::hover());
            ui.painter().circle_filled(dot_rect.center(), 3.5_f32, p.sky);
            ui.label(
                RichText::new(format!(
                    "Parent {} ({} tok: {} in / {} out)",
                    format_usd(row.own_usd),
                    format_tokens(own_tokens),
                    format_tokens(row.own_input_tokens),
                    format_tokens(row.own_output_tokens),
                ))
                .font(FontId::proportional(11.5_f32))
                .color(p.text_secondary),
            );
        });

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0_f32;
            let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(7.0_f32, 7.0_f32), Sense::hover());
            ui.painter()
                .circle_filled(dot_rect.center(), 3.5_f32, p.indigo);
            ui.label(
                RichText::new(format!(
                    "Subagents {} ({} tok: {} in / {} out)",
                    format_usd(row.subagent_usd),
                    format_tokens(sub_tokens),
                    format_tokens(sub_in),
                    format_tokens(sub_out),
                ))
                .font(FontId::proportional(11.5_f32))
                .color(p.text_secondary),
            );
        });
    });

    if row.subagents.is_empty() {
        ui.add_space(6.0_f32);
        ui.label(
            RichText::new("No subagent threads recorded for this conversation.")
                .font(FontId::proportional(11.0_f32))
                .color(p.text_muted),
        );
        return;
    }

    ui.add_space(7.0_f32);
    ui.label(
        RichText::new(format!(
            "{} subagent {} · sorted by cost",
            row.subagents.len(),
            if row.subagents.len() == 1 {
                "thread"
            } else {
                "threads"
            }
        ))
        .font(FontId::proportional(10.5_f32))
        .color(p.text_muted),
    );
    ui.add_space(5.0_f32);

    let row_date = if scope == Scope::Month {
        NaiveDate::parse_from_str(&row.date_local, "%Y-%m-%d").ok()
    } else {
        None
    };

    for (idx, sub) in row.subagents.iter().enumerate() {
        let short_id: String = sub.id.chars().take(8).collect();
        let model_label = display_model_name(&sub.model);
        let parsed_dt = if sub.updated_at.is_empty() {
            None
        } else {
            DateTime::parse_from_rfc3339(&sub.updated_at)
                .ok()
                .map(|dt| dt.with_timezone(&Local))
        };
        let active_time = match parsed_dt {
            Some(dt) => {
                if row_date.is_some_and(|d| dt.date_naive() != d) {
                    dt.format("%b %-d").to_string()
                } else {
                    dt.format("%-I:%M %p").to_string()
                }
            }
            None => "—".to_string(),
        };
        let usd_text = format_usd(sub.total_usd);

        subtle_card_frame(p)
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let avail_w = ui.available_width();

                let right_meta = format!("{active_time}  {usd_text}");
                let right_w = ui
                    .painter()
                    .layout_no_wrap(right_meta, bold_font(11.5_f32), p.text_primary)
                    .size()
                    .x;
                let left_w = (avail_w - right_w - 12.0_f32).max(60.0_f32);

                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 16.0_f32),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 7.0_f32;
                            ui.label(
                                RichText::new(&short_id)
                                    .font(FontId::proportional(11.0_f32))
                                    .color(p.text_muted),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&model_label)
                                        .font(semibold_font(11.5_f32))
                                        .color(p.text_secondary),
                                )
                                .truncate(),
                            );
                        },
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0_f32;
                        ui.label(
                            RichText::new(&usd_text)
                                .font(bold_font(11.5_f32))
                                .color(p.text_primary),
                        );
                        ui.label(
                            RichText::new(&active_time)
                                .font(FontId::proportional(11.0_f32))
                                .color(p.text_muted),
                        );
                    });
                });

                ui.add_space(2.0_f32);
                ui.label(
                    RichText::new(format!(
                        "In {} · Out {} ({} tok)",
                        format_tokens(sub.input_tokens),
                        format_tokens(sub.output_tokens),
                        format_tokens(sub.total_tokens),
                    ))
                    .font(FontId::proportional(11.0_f32))
                    .color(p.text_muted),
                );
            });

        if idx + 1 < row.subagents.len() {
            ui.add_space(5.0_f32);
        }
    }
}
