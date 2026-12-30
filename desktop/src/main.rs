#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod analytics;
mod background;
mod charts;
mod data;
mod theme;
mod ui;

use analytics::AnalyticsSnapshot;
use background::paint_living_background;
use charts::{
    activity_chart::render_activity_chart, breakdown_bars::render_breakdown_bars,
    model_donut::render_model_donut, top_chats_chart::render_top_chats_chart, ActivityMetric,
    DonutMetric,
};
use data::{
    config_path, file_mtime, format_tokens, format_usd, ledger_path, load_dashboard,
    save_billing_reset_day, save_monthly_sub_usd, tracker_dir, ChatRow, DashboardData, Scope,
    SortBy,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, RichText,
    ScrollArea, Stroke, Vec2, ViewportCommand, WindowLevel,
};
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use theme::{apply_visuals, semibold_font, setup_fonts, tint, Palette};
use ui::{
    chat_list::render_chat_list,
    header_kpis::{render_header, render_kpi_strip, BudgetAction},
    ActiveTab,
};

const BENTO_BREAKPOINT_W: f32 = 820.0_f32;
const SECTION_GAP: f32 = 14.0_f32;
const BENTO_GAP: f32 = 12.0_f32;

struct CostDashboardApp {
    dir: PathBuf,
    active_tab: ActiveTab,
    scope: Scope,
    selected_month: String,
    sort_by: SortBy,
    search: String,
    selected_family: Option<String>,
    expanded: HashSet<String>,
    dark_mode: bool,
    pinned: bool,
    motion_enabled: bool,
    editing_budget: bool,
    budget_draft: String,
    reset_day_draft: String,
    error_msg: Option<String>,
    activity_metric: ActivityMetric,
    donut_metric: DonutMetric,
    data: DashboardData,
    analytics: AnalyticsSnapshot,
    available_families: Vec<String>,
    max_chat_usd: f64,
    filtered_indices: Vec<usize>,
    last_filter_search: String,
    last_filter_family: Option<String>,
    last_filter_sort: SortBy,
    filter_dirty: bool,
    pending_scroll_chat: Option<(String, u8)>,
    last_poll: Instant,
}

impl CostDashboardApp {
    fn new(cc: &eframe::CreationContext<'_>, dir: PathBuf) -> Self {
        let data = load_dashboard(&dir, None, Scope::Month);
        let selected_month = data.month.clone();
        let reset_day_draft = data.billing_reset_day.to_string();
        let dark_mode = true;

        setup_fonts(&cc.egui_ctx);
        apply_visuals(&cc.egui_ctx, dark_mode);

        let mut app = Self {
            dir,
            active_tab: ActiveTab::Overview,
            scope: Scope::Month,
            selected_month,
            sort_by: SortBy::Cost,
            search: String::new(),
            selected_family: None,
            expanded: HashSet::new(),
            dark_mode,
            pinned: false,
            motion_enabled: true,
            editing_budget: false,
            budget_draft: String::new(),
            reset_day_draft,
            error_msg: None,
            activity_metric: ActivityMetric::Usd,
            donut_metric: DonutMetric::Usd,
            data,
            analytics: AnalyticsSnapshot::default(),
            available_families: Vec::new(),
            max_chat_usd: 0.0_f64,
            filtered_indices: Vec::new(),
            last_filter_search: String::new(),
            last_filter_family: None,
            last_filter_sort: SortBy::Cost,
            filter_dirty: true,
            pending_scroll_chat: None,
            last_poll: Instant::now(),
        };
        app.recompute_caches();
        app
    }

    fn recompute_caches(&mut self) {
        self.analytics = AnalyticsSnapshot::from_dashboard(&self.data, self.scope);

        let mut seen = HashSet::new();
        let mut families = Vec::with_capacity(self.analytics.models.len());
        for slice in &self.analytics.models {
            if !slice.name.is_empty() && seen.insert(slice.name.clone()) {
                families.push(slice.name.clone());
            }
        }
        let mut extras = BTreeSet::new();
        for row in &self.data.conversations {
            if !row.model_family.is_empty() && !seen.contains(&row.model_family) {
                extras.insert(row.model_family.clone());
            }
        }
        families.extend(extras);
        self.available_families = families;

        if let Some(ref active_fam) = self.selected_family {
            if !self.available_families.iter().any(|f| f == active_fam) {
                self.selected_family = None;
            }
        }

        self.max_chat_usd = self
            .data
            .conversations
            .iter()
            .map(|r| if r.total_usd.is_finite() { r.total_usd.max(0.0_f64) } else { 0.0_f64 })
            .fold(0.0_f64, f64::max);

        self.filter_dirty = true;
    }

    fn reload(&mut self) {
        self.data = load_dashboard(&self.dir, Some(&self.selected_month), self.scope);
        self.selected_month = self.data.month.clone();
        self.recompute_caches();
        self.last_poll = Instant::now();
    }

    fn maybe_auto_reload(&mut self) {
        if self.last_poll.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_poll = Instant::now();
        let next_ls: Vec<_> = self
            .data
            .ledger_months
            .iter()
            .map(|m| file_mtime(&ledger_path(&self.dir, m)))
            .collect();
        let next_c = file_mtime(&config_path(&self.dir));
        if next_ls != self.data.ledger_mtimes || next_c != self.data.config_mtime {
            self.reload();
        }
    }

    fn ensure_filtered_cache(&mut self) {
        let unchanged = !self.filter_dirty
            && self.last_filter_search == self.search
            && self.last_filter_family == self.selected_family
            && self.last_filter_sort == self.sort_by;
        if unchanged {
            return;
        }

        let q = self.search.trim().to_lowercase();
        let fam_filter = self.selected_family.as_deref();
        let mut indices: Vec<usize> = self
            .data
            .conversations
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                if let Some(fam) = fam_filter {
                    if row.model_family != fam {
                        return false;
                    }
                }
                if q.is_empty() {
                    true
                } else {
                    row.title.to_lowercase().contains(&q)
                        || row.model.to_lowercase().contains(&q)
                        || row.model_family.to_lowercase().contains(&q)
                        || row.id.to_lowercase().contains(&q)
                }
            })
            .map(|(idx, _)| idx)
            .collect();

        let convs = &self.data.conversations;
        match self.sort_by {
            SortBy::Cost => indices.sort_by(|&ia, &ib| {
                let a = &convs[ia];
                let b = &convs[ib];
                b.total_usd
                    .partial_cmp(&a.total_usd)
                    .unwrap_or(Ordering::Equal)
                    .then_with(|| b.total_tokens.cmp(&a.total_tokens))
                    .then_with(|| b.updated_at.cmp(&a.updated_at))
            }),
            SortBy::Tokens => indices.sort_by(|&ia, &ib| {
                let a = &convs[ia];
                let b = &convs[ib];
                b.total_tokens.cmp(&a.total_tokens).then_with(|| {
                    b.total_usd
                        .partial_cmp(&a.total_usd)
                        .unwrap_or(Ordering::Equal)
                })
            }),
            SortBy::Subagents => indices.sort_by(|&ia, &ib| {
                let a = &convs[ia];
                let b = &convs[ib];
                b.subagents.len().cmp(&a.subagents.len()).then_with(|| {
                    b.total_usd
                        .partial_cmp(&a.total_usd)
                        .unwrap_or(Ordering::Equal)
                })
            }),
            SortBy::Recent => indices.sort_by(|&ia, &ib| {
                convs[ib].updated_at.cmp(&convs[ia].updated_at)
            }),
        }

        self.filtered_indices = indices;
        self.last_filter_search.clone_from(&self.search);
        self.last_filter_family.clone_from(&self.selected_family);
        self.last_filter_sort = self.sort_by;
        self.filter_dirty = false;
    }

    fn save_budget_value(&mut self, value: f64) {
        match save_monthly_sub_usd(&self.dir, value) {
            Ok(()) => {
                self.error_msg = None;
                self.editing_budget = false;
                self.budget_draft.clear();
                self.reload();
            }
            Err(err) => {
                self.error_msg = Some(err);
            }
        }
    }

    fn save_reset_day_value(&mut self, day: u32) {
        match save_billing_reset_day(&self.dir, day) {
            Ok(()) => {
                self.error_msg = None;
                self.reset_day_draft = day.to_string();
                self.reload();
            }
            Err(err) => {
                self.error_msg = Some(err);
            }
        }
    }

    fn jump_to_chat(&mut self, chat_id: String, ctx: &egui::Context) {
        self.active_tab = ActiveTab::Chats;
        self.search.clear();
        self.selected_family = None;
        self.filter_dirty = true;
        self.expanded.insert(chat_id.clone());
        self.pending_scroll_chat = Some((chat_id, 3));
        ctx.request_repaint();
    }

    fn render_footer(&self, ui: &mut egui::Ui, p: &Palette) {
        let scope_text = if self.scope == Scope::Today {
            format!("Today ({})", self.data.local_today)
        } else if self.data.billing_reset_day > 1 {
            format!("Cycle ({})", self.data.period_label)
        } else {
            format!("Full Month ({})", self.data.period_label)
        };
        let hint = match self.active_tab {
            ActiveTab::Overview | ActiveTab::Charts => "Click any top chat bar to inspect",
            ActiveTab::Chats => "Click any chat header to expand subagents",
        };
        ui.add_space(12.0_f32);
        ui.label(
            RichText::new(format!("Scope: {scope_text} · {hint} · Auto-refreshes every 2s"))
                .font(FontId::proportional(10.5_f32))
                .color(p.text_muted),
        );
        ui.add_space(4.0_f32);
    }

    fn render_bento_pair(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let avail_w = ui.available_width();
        if avail_w >= BENTO_BREAKPOINT_W {
            let col_w = ((avail_w - BENTO_GAP) * 0.5_f32).max(160.0_f32);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0_f32;
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0_f32),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(col_w);
                        render_model_donut(
                            ui,
                            p,
                            &self.analytics.models,
                            self.data.summary.total_usd,
                            self.data.summary.total_tokens,
                            &mut self.donut_metric,
                        );
                    },
                );
                ui.add_space(BENTO_GAP);
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0_f32),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(col_w);
                        render_breakdown_bars(ui, p, &self.analytics, self.scope);
                    },
                );
            });
        } else {
            render_model_donut(
                ui,
                p,
                &self.analytics.models,
                self.data.summary.total_usd,
                self.data.summary.total_tokens,
                &mut self.donut_metric,
            );
            ui.add_space(SECTION_GAP);
            render_breakdown_bars(ui, p, &self.analytics, self.scope);
        }
    }

    fn render_error_banner(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let Some(err) = self.error_msg.clone() else {
            return;
        };
        let mut dismiss = false;
        Frame::new()
            .fill(tint(p.danger, if p.dark { 28 } else { 18 }))
            .stroke(Stroke::new(1.0_f32, p.danger))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(err)
                            .font(FontId::proportional(11.5_f32))
                            .color(p.danger),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let resp = ui.add(
                            egui::Button::new(
                                RichText::new("Dismiss")
                                    .font(semibold_font(11.0_f32))
                                    .color(p.danger),
                            )
                            .frame(false),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            self.error_msg = None;
        }
    }
}

impl eframe::App for CostDashboardApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.maybe_auto_reload();
        let animate = self.motion_enabled
            && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if !animate {
            ctx.request_repaint_after(Duration::from_secs(2));
        }

        let p = Palette::for_mode(self.dark_mode);
        paint_living_background(ctx, &p, animate);

        let h_margin: i8 = if ctx.screen_rect().width() < 500.0_f32 {
            12
        } else {
            16
        };

        let header_actions = egui::TopBottomPanel::top("app_header")
            .frame(Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin {
                left: h_margin,
                right: h_margin,
                top: 14,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                render_header(
                    ui,
                    &p,
                    self.active_tab,
                    self.scope,
                    self.data.billing_reset_day,
                    &self.selected_month,
                    &self.data.period_label,
                    &self.data.available_period_labels,
                    self.data.updated_at.as_deref(),
                    self.pinned,
                    self.motion_enabled,
                    self.dark_mode,
                )
            })
            .inner;

        if let Some(next_tab) = header_actions.tab_changed {
            self.active_tab = next_tab;
        }
        if let Some(next_scope) = header_actions.scope_changed {
            if self.scope != next_scope {
                self.scope = next_scope;
                self.reload();
            }
        }
        if let Some(next_month) = header_actions.month_changed {
            if self.selected_month != next_month {
                self.selected_month = next_month;
                self.reload();
            }
        }
        if header_actions.toggle_pin {
            self.pinned = !self.pinned;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.pinned {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            }));
        }
        if header_actions.toggle_motion {
            self.motion_enabled = !self.motion_enabled;
            ctx.request_repaint();
        }
        if header_actions.toggle_theme {
            self.dark_mode = !self.dark_mode;
            apply_visuals(ctx, self.dark_mode);
            ctx.request_repaint();
        }
        if header_actions.refresh {
            self.reload();
        }

        let p = Palette::for_mode(self.dark_mode);
        let mut pending_budget: Option<f64> = None;
        let mut pending_reset_day: Option<u32> = None;
        let mut clicked_chat: Option<String> = None;
        let mut view_full_month = false;

        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin {
                left: h_margin,
                right: h_margin,
                top: 12,
                bottom: 10,
            }))
            .show(ctx, |ui| {
                if self.error_msg.is_some()
                    && (!self.editing_budget || self.active_tab != ActiveTab::Overview)
                {
                    self.render_error_banner(ui, &p);
                    ui.add_space(10.0_f32);
                }

                let scroll_id = match self.active_tab {
                    ActiveTab::Overview => "scroll_overview",
                    ActiveTab::Charts => "scroll_charts",
                    ActiveTab::Chats => "scroll_chats",
                };
                ScrollArea::vertical()
                    .id_salt(scroll_id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.active_tab {
                        ActiveTab::Overview => {
                            let budget_action = render_kpi_strip(
                                ui,
                                &p,
                                &self.data.summary,
                                self.scope,
                                self.data.billing_reset_day,
                                &mut self.editing_budget,
                                &mut self.budget_draft,
                                &mut self.reset_day_draft,
                                &mut self.error_msg,
                            );
                            match budget_action {
                                BudgetAction::None => {}
                                BudgetAction::Save(val) => pending_budget = Some(val),
                                BudgetAction::SaveResetDay(day) => pending_reset_day = Some(day),
                            }

                            ui.add_space(SECTION_GAP);
                            render_activity_chart(
                                ui,
                                &p,
                                &self.analytics.timeline,
                                self.scope,
                                &mut self.activity_metric,
                            );

                            ui.add_space(SECTION_GAP);
                            self.render_bento_pair(ui, &p);

                            ui.add_space(SECTION_GAP);
                            if let Some(chat_id) =
                                render_top_chats_chart(ui, &p, &self.analytics.top_chats)
                            {
                                clicked_chat = Some(chat_id);
                            }

                            self.render_footer(ui, &p);
                        }
                        ActiveTab::Charts => {
                            render_activity_chart(
                                ui,
                                &p,
                                &self.analytics.timeline,
                                self.scope,
                                &mut self.activity_metric,
                            );

                            ui.add_space(SECTION_GAP);
                            self.render_bento_pair(ui, &p);

                            ui.add_space(SECTION_GAP);
                            if let Some(chat_id) =
                                render_top_chats_chart(ui, &p, &self.analytics.top_chats)
                            {
                                clicked_chat = Some(chat_id);
                            }

                            self.render_footer(ui, &p);
                        }
                        ActiveTab::Chats => {
                            self.ensure_filtered_cache();
                            let row_refs: Vec<&ChatRow> = self
                                .filtered_indices
                                .iter()
                                .map(|&idx| &self.data.conversations[idx])
                                .collect();

                            view_full_month = render_chat_list(
                                ui,
                                &p,
                                &row_refs,
                                self.max_chat_usd,
                                self.scope,
                                &self.data.local_today,
                                &self.data.period_label,
                                self.data.summary.month_count,
                                self.data.summary.root_chats,
                                &self.available_families,
                                &mut self.selected_family,
                                &mut self.search,
                                &mut self.sort_by,
                                &mut self.expanded,
                            );

                            if let Some((ref target_id, remaining)) = self.pending_scroll_chat {
                                let toggle_id = Id::new(("chat_card_toggle", target_id));
                                if let Some(resp) = ctx.read_response(toggle_id) {
                                    ui.scroll_to_rect(
                                        resp.rect.expand2(Vec2::new(0.0_f32, 8.0_f32)),
                                        Some(Align::TOP),
                                    );
                                    self.pending_scroll_chat = None;
                                } else if remaining <= 1 {
                                    self.pending_scroll_chat = None;
                                } else {
                                    self.pending_scroll_chat = Some((target_id.clone(), remaining - 1));
                                    ctx.request_repaint();
                                }
                            }

                            self.render_footer(ui, &p);
                        }
                    });
            });

        if let Some(val) = pending_budget {
            self.save_budget_value(val);
        }
        if let Some(day) = pending_reset_day {
            self.save_reset_day_value(day);
        }
        if let Some(chat_id) = clicked_chat {
            self.jump_to_chat(chat_id, ctx);
        }
        if view_full_month {
            self.scope = Scope::Month;
            self.reload();
        }
    }
}

fn parse_data_dir_arg(args: &[String]) -> Option<PathBuf> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some(val) = arg.strip_prefix("--data-dir=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed));
            }
        } else if arg == "--data-dir" {
            if let Some(next) = iter.next() {
                let trimmed = next.trim();
                if !trimmed.is_empty() {
                    return Some(PathBuf::from(trimmed));
                }
            }
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let dir = parse_data_dir_arg(&args).unwrap_or_else(tracker_dir);

    if args.iter().any(|a| a == "--check") {
        let data = load_dashboard(&dir, None, Scope::Month);
        let snap = AnalyticsSnapshot::from_dashboard(&data, Scope::Month);
        let s = &data.summary;
        println!(
            "OK {} | today={} cycle={} | {} tok | {} exact/est ({} sub) | {:.2}x of {} | {} root ({} sub) | {} models ({} families)",
            data.period_label,
            s.today_count,
            s.month_count,
            format_tokens(s.total_tokens),
            format_usd(s.total_usd),
            format_usd(s.subagent_usd),
            s.value_multiple,
            format_usd(s.monthly_sub_usd),
            s.root_chats,
            s.subagent_threads,
            data.model_stats.len(),
            snap.models.len()
        );
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AGY Token & Cost Dashboard")
            .with_inner_size([620.0_f32, 860.0_f32])
            .with_min_inner_size([440.0_f32, 560.0_f32]),
        ..Default::default()
    };

    eframe::run_native(
        "AGY Token & Cost Dashboard",
        options,
        Box::new(move |cc| Ok(Box::new(CostDashboardApp::new(cc, dir)))),
    )
}

#[cfg(test)]
mod tests {
    use super::parse_data_dir_arg;
    use std::path::PathBuf;

    #[test]
    fn test_parse_data_dir_arg() {
        let args = vec!["app".to_owned(), "--data-dir".to_owned(), "C:\\demo".to_owned()];
        assert_eq!(parse_data_dir_arg(&args), Some(PathBuf::from("C:\\demo")));

        let eq_args = vec!["app".to_owned(), "--data-dir=/tmp/demo".to_owned()];
        assert_eq!(parse_data_dir_arg(&eq_args), Some(PathBuf::from("/tmp/demo")));

        let none_args = vec!["app".to_owned(), "--check".to_owned()];
        assert_eq!(parse_data_dir_arg(&none_args), None);
    }
}
