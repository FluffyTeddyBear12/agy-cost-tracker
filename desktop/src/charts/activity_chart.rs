use crate::analytics::TimelineBucket;
use crate::charts::{
    chart_card_with_header_right, draw_tooltip, format_axis_tokens, format_axis_usd, ActivityMetric,
};
use crate::data::{format_tokens, format_usd, Scope};
use crate::theme::{semibold_font, tint, Palette};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Sense,
    Shape, Stroke,
};

const CANVAS_HEIGHT: f32 = 175.0_f32;
const MIN_NONZERO_BAR_PX: f32 = 3.0_f32;
const X_LABEL_MIN_GAP_PX: f32 = 10.0_f32;
const SPLINE_SAMPLES_PER_SEG: usize = 8;

pub fn render_activity_chart(
    ui: &mut egui::Ui,
    p: &Palette,
    buckets: &[TimelineBucket],
    scope: Scope,
    metric: &mut ActivityMetric,
) {
    let title = match scope {
        Scope::Today => "Hourly Activity",
        Scope::Month => "Daily Activity",
    };

    let current_metric = *metric;
    let subtitle = build_subtitle(buckets, scope, current_metric);

    chart_card_with_header_right(
        ui,
        p,
        title,
        &subtitle,
        |ui| {
            let prev = *metric;
            render_metric_toggle(ui, p, metric);
            if *metric != prev {
                ui.ctx().request_repaint();
            }
        },
        |ui| {
            let max_raw = buckets
                .iter()
                .map(|b| bucket_value(b, current_metric))
                .filter(|v| v.is_finite() && *v > 0.0_f64)
                .fold(0.0_f64, f64::max);

            if buckets.is_empty() || max_raw <= 0.0_f64 {
                render_empty_state(ui, p, scope, current_metric, !buckets.is_empty());
                return;
            }

            render_canvas(ui, p, buckets, current_metric, max_raw);
        },
    );
}

fn bucket_value(bucket: &TimelineBucket, metric: ActivityMetric) -> f64 {
    let raw = match metric {
        ActivityMetric::Usd => bucket.usd,
        ActivityMetric::Tokens => bucket.tokens as f64,
    };
    if raw.is_finite() {
        raw.max(0.0_f64)
    } else {
        0.0_f64
    }
}

fn format_metric_compact(value: f64, metric: ActivityMetric) -> String {
    match metric {
        ActivityMetric::Usd => format_usd(value),
        ActivityMetric::Tokens => format_axis_tokens(value.round().max(0.0_f64) as u64),
    }
}

fn format_axis_tick(value: f64, metric: ActivityMetric) -> String {
    match metric {
        ActivityMetric::Usd => format_axis_usd(value),
        ActivityMetric::Tokens => format_axis_tokens(value.round().max(0.0_f64) as u64),
    }
}

fn build_subtitle(buckets: &[TimelineBucket], scope: Scope, metric: ActivityMetric) -> String {
    let active_count = buckets
        .iter()
        .filter(|b| bucket_value(b, metric) > 0.0_f64)
        .count();

    if active_count == 0 {
        return match scope {
            Scope::Today => "Spend and tokens by local hour".to_owned(),
            Scope::Month => "Spend and tokens by day".to_owned(),
        };
    }

    let peak = buckets.iter().max_by(|a, b| {
        bucket_value(a, metric)
            .partial_cmp(&bucket_value(b, metric))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let unit_label = match (scope, active_count) {
        (Scope::Today, 1) => "1 active hr".to_owned(),
        (Scope::Today, n) => format!("{n} active hrs"),
        (Scope::Month, 1) => "1 active day".to_owned(),
        (Scope::Month, n) => format!("{n} active days"),
    };

    if let Some(pk) = peak {
        let pk_val = bucket_value(pk, metric);
        format!(
            "Peak {} ({})  ·  {}",
            format_metric_compact(pk_val, metric),
            pk.label,
            unit_label
        )
    } else {
        unit_label
    }
}

fn render_metric_toggle(ui: &mut egui::Ui, p: &Palette, metric: &mut ActivityMetric) {
    Frame::new()
        .fill(p.bg_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0_f32;
            ui.horizontal(|ui| {
                for (candidate, label) in [
                    (ActivityMetric::Usd, "USD"),
                    (ActivityMetric::Tokens, "Tokens"),
                ] {
                    let active = *metric == candidate;
                    let fg = if active {
                        p.on_accent
                    } else {
                        p.text_secondary
                    };
                    let galley = ui.painter().layout_no_wrap(
                        label.to_owned(),
                        semibold_font(11.0_f32),
                        fg,
                    );
                    let btn_size = vec2(galley.size().x + 16.0_f32, 20.0_f32);
                    let (rect, resp) = ui.allocate_exact_size(btn_size, Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        *metric = candidate;
                    }
                    let bg = if active {
                        p.sky
                    } else if resp.hovered() {
                        p.bg_hover
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_color = if active {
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
                        text_color,
                    );
                }
            });
        });
}

fn render_empty_state(
    ui: &mut egui::Ui,
    p: &Palette,
    scope: Scope,
    metric: ActivityMetric,
    has_buckets: bool,
) {
    let width = ui.available_width().max(180.0_f32);
    let (rect, _) = ui.allocate_exact_size(vec2(width, CANVAS_HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect(
        rect,
        CornerRadius::same(6),
        p.bg_subtle,
        Stroke::new(1.0_f32, p.border),
        egui::StrokeKind::Inside,
    );

    let title = if has_buckets {
        match metric {
            ActivityMetric::Usd => "No spend recorded in this range",
            ActivityMetric::Tokens => "No token activity in this range",
        }
    } else {
        "No activity recorded yet"
    };

    let hint = match scope {
        Scope::Today => "Hourly bars appear automatically as chats run today.",
        Scope::Month => "Daily bars appear once this month's ledger has activity.",
    };

    let center = rect.center();
    painter.text(
        pos2(center.x, center.y - 9.0_f32),
        Align2::CENTER_CENTER,
        title,
        semibold_font(12.5_f32),
        p.text_secondary,
    );
    painter.text(
        pos2(center.x, center.y + 11.0_f32),
        Align2::CENTER_CENTER,
        hint,
        FontId::proportional(11.0_f32),
        p.text_muted,
    );
}

fn nice_axis_ceiling(raw_max: f64, is_tokens: bool) -> (f64, usize) {
    if !raw_max.is_finite() || raw_max <= 0.0_f64 {
        return (1.0_f64, 4);
    }
    if is_tokens && raw_max <= 3.0_f64 {
        return (3.0_f64, 3);
    }
    if is_tokens && raw_max < 4.0_f64 {
        return (4.0_f64, 4);
    }

    let exp = raw_max.log10().floor();
    let base = 10.0_f64.powf(exp);
    let frac = raw_max / base;

    let (mult, steps) = if frac <= 1.0_f64 {
        (1.0_f64, 4)
    } else if frac <= 1.2_f64 {
        (1.2_f64, 3)
    } else if frac <= 1.5_f64 {
        (1.5_f64, 3)
    } else if frac <= 2.0_f64 {
        (2.0_f64, 4)
    } else if frac <= 3.0_f64 {
        (3.0_f64, 3)
    } else if frac <= 4.0_f64 {
        (4.0_f64, 4)
    } else if frac <= 6.0_f64 {
        (6.0_f64, 3)
    } else if frac <= 8.0_f64 {
        (8.0_f64, 4)
    } else {
        (10.0_f64, 4)
    };

    (mult * base, steps)
}

fn select_x_ticks(
    label_widths: &[f32],
    slot_w: f32,
    plot_left: f32,
    canvas_left: f32,
    canvas_right: f32,
) -> Vec<(usize, f32)> {
    let n = label_widths.len();
    if n == 0 || slot_w <= 0.0_f32 {
        return Vec::new();
    }

    let max_w = label_widths.iter().copied().fold(0.0_f32, f32::max);
    let min_pitch = max_w + X_LABEL_MIN_GAP_PX;
    let step = (min_pitch / slot_w).ceil().max(1.0_f32) as usize;

    let clamp_span = |idx: usize| -> (f32, f32, f32) {
        let half = label_widths[idx] * 0.5_f32;
        let ideal_cx = plot_left + (idx as f32 + 0.5_f32) * slot_w;
        let min_cx = canvas_left + 2.0_f32 + half;
        let max_cx = (canvas_right - 2.0_f32 - half).max(min_cx);
        let draw_cx = ideal_cx.clamp(min_cx, max_cx);
        (draw_cx - half, draw_cx + half, draw_cx)
    };

    let mut selected: Vec<(usize, f32, f32, f32)> = Vec::with_capacity(n / step + 1);
    let mut i = 0;
    while i < n {
        let (left, right, draw_cx) = clamp_span(i);
        let fits = selected
            .last()
            .map(|&(_, _, prev_right, _)| left >= prev_right + X_LABEL_MIN_GAP_PX)
            .unwrap_or(true);
        if fits {
            selected.push((i, left, right, draw_cx));
        }
        i = i.saturating_add(step);
    }

    selected
        .into_iter()
        .map(|(idx, _, _, draw_cx)| (idx, draw_cx))
        .collect()
}

/// Fritsch-Carlson monotone cubic interpolation between consecutive points.
/// Guarantees zero vertical overshoot outside `[min_y, max_y]`.
fn monotone_spline_points(points: &[Pos2], min_y: f32, max_y: f32) -> Vec<Pos2> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    if n == 2 {
        return vec![points[0], points[1]];
    }

    let mut dx = Vec::with_capacity(n - 1);
    let mut slopes = Vec::with_capacity(n - 1);
    for i in 0..(n - 1) {
        let d = (points[i + 1].x - points[i].x).max(0.001_f32);
        dx.push(d);
        slopes.push((points[i + 1].y - points[i].y) / d);
    }

    let mut tangents = vec![0.0_f32; n];
    tangents[0] = slopes[0];
    tangents[n - 1] = slopes[n - 2];
    for i in 1..(n - 1) {
        if slopes[i - 1] * slopes[i] <= 0.0_f32 {
            tangents[i] = 0.0_f32;
        } else {
            tangents[i] = (slopes[i - 1] + slopes[i]) * 0.5_f32;
        }
    }

    for i in 0..(n - 1) {
        if slopes[i].abs() < 1e-6_f32 {
            tangents[i] = 0.0_f32;
            tangents[i + 1] = 0.0_f32;
        } else {
            let a = tangents[i] / slopes[i];
            let b = tangents[i + 1] / slopes[i];
            let norm = a * a + b * b;
            if norm > 9.0_f32 {
                let scale = 3.0_f32 / norm.sqrt();
                tangents[i] = scale * a * slopes[i];
                tangents[i + 1] = scale * b * slopes[i];
            }
        }
    }

    let mut out = Vec::with_capacity((n - 1) * SPLINE_SAMPLES_PER_SEG + 1);
    out.push(points[0]);
    for i in 0..(n - 1) {
        let p0 = points[i];
        let p1 = points[i + 1];
        let h = dx[i];
        let m0 = tangents[i];
        let m1 = tangents[i + 1];

        for s in 1..=SPLINE_SAMPLES_PER_SEG {
            let t = s as f32 / SPLINE_SAMPLES_PER_SEG as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0_f32 * t3 - 3.0_f32 * t2 + 1.0_f32;
            let h10 = t3 - 2.0_f32 * t2 + t;
            let h01 = -2.0_f32 * t3 + 3.0_f32 * t2;
            let h11 = t3 - t2;

            let x = p0.x + (p1.x - p0.x) * t;
            let y = (h00 * p0.y + h10 * h * m0 + h01 * p1.y + h11 * h * m1).clamp(min_y, max_y);
            out.push(pos2(x, y));
        }
    }
    out
}

fn render_canvas(
    ui: &mut egui::Ui,
    p: &Palette,
    buckets: &[TimelineBucket],
    metric: ActivityMetric,
    max_raw: f64,
) {
    let is_tokens = matches!(metric, ActivityMetric::Tokens);
    let (axis_max, grid_steps) = nice_axis_ceiling(max_raw, is_tokens);

    let width = ui.available_width().max(180.0_f32);
    let (canvas_rect, response) = ui.allocate_exact_size(vec2(width, CANVAS_HEIGHT), Sense::hover());
    let painter = ui.painter_at(canvas_rect);

    let axis_font = FontId::proportional(10.5_f32);
    let tick_labels: Vec<(f64, String, f32)> = (0..=grid_steps)
        .map(|i| {
            let frac = i as f64 / grid_steps as f64;
            let val = axis_max * frac;
            let text = format_axis_tick(val, metric);
            let w = painter
                .layout_no_wrap(text.clone(), axis_font.clone(), p.text_muted)
                .size()
                .x;
            (frac, text, w)
        })
        .collect();

    let max_y_w = tick_labels
        .iter()
        .map(|(_, _, w)| *w)
        .fold(0.0_f32, f32::max);
    let left_pad = (max_y_w + 10.0_f32).max(38.0_f32);
    let right_pad = 10.0_f32;
    let top_pad = 10.0_f32;
    let bottom_pad = 22.0_f32;

    let plot_rect = Rect::from_min_max(
        pos2(canvas_rect.left() + left_pad, canvas_rect.top() + top_pad),
        pos2(
            (canvas_rect.right() - right_pad).max(canvas_rect.left() + left_pad + 20.0_f32),
            canvas_rect.bottom() - bottom_pad,
        ),
    );
    let plot_h = plot_rect.height().max(20.0_f32);
    let n = buckets.len();
    let slot_w = plot_rect.width() / n as f32;

    // 1. Subtle horizontal gridlines + left Y-axis tick labels
    let grid_stroke = Stroke::new(
        1.0_f32,
        if p.dark {
            tint(p.border, 150_u8)
        } else {
            tint(p.border, 185_u8)
        },
    );
    let base_stroke = Stroke::new(1.0_f32, p.border_strong);

    for (i, (frac, label, _)) in tick_labels.iter().enumerate() {
        let y = (plot_rect.bottom() - (*frac as f32) * plot_h).round();
        let stroke = if i == 0 { base_stroke } else { grid_stroke };
        painter.line_segment(
            [pos2(plot_rect.left(), y), pos2(plot_rect.right(), y)],
            stroke,
        );
        painter.text(
            pos2(plot_rect.left() - 8.0_f32, y),
            Align2::RIGHT_CENTER,
            label,
            axis_font.clone(),
            p.text_muted,
        );
    }

    // 2. Peak index + hover detection
    let mut peak_idx: Option<usize> = None;
    let mut peak_val = 0.0_f64;
    let mut non_zero_count = 0usize;
    for (i, b) in buckets.iter().enumerate() {
        let v = bucket_value(b, metric);
        if v > 0.0_f64 {
            non_zero_count += 1;
            if v > peak_val {
                peak_val = v;
                peak_idx = Some(i);
            }
        }
    }

    let hovered_idx = response.hover_pos().and_then(|pos| {
        if pos.x >= plot_rect.left()
            && pos.x <= plot_rect.right()
            && pos.y >= plot_rect.top() - 6.0_f32
            && pos.y <= canvas_rect.bottom()
        {
            let raw_idx = ((pos.x - plot_rect.left()) / slot_w).floor() as isize;
            Some(raw_idx.clamp(0, (n - 1) as isize) as usize)
        } else {
            None
        }
    });

    // 3. Soft vertical band highlight behind hovered column
    if let Some(hi) = hovered_idx {
        let slot_left = plot_rect.left() + hi as f32 * slot_w;
        let band_rect = Rect::from_min_max(
            pos2(slot_left + 1.0_f32, plot_rect.top() - 2.0_f32),
            pos2((slot_left + slot_w - 1.0_f32).max(slot_left + 2.0_f32), plot_rect.bottom()),
        );
        let band_fill = if p.dark {
            tint(p.sky, 22_u8)
        } else {
            tint(p.sky, 16_u8)
        };
        painter.rect_filled(band_rect, CornerRadius::same(4), band_fill);
    }

    // 4. Rounded-top vertical bars with soft alpha scaling + vivid peak highlight
    let bar_w = (slot_w * 0.62_f32).clamp(4.0_f32, 42.0_f32);
    let curve_floor_y = (plot_rect.bottom() - 0.8_f32).max(plot_rect.top());
    let curve_ceil_y = (plot_rect.top() + 0.8_f32).min(curve_floor_y);
    let mut curve_points: Vec<Pos2> = Vec::with_capacity(n);
    let mut dot_points: Vec<(usize, Pos2)> = Vec::with_capacity(non_zero_count);

    for (i, b) in buckets.iter().enumerate() {
        let val = bucket_value(b, metric);
        let cx = plot_rect.left() + (i as f32 + 0.5_f32) * slot_w;

        if val <= 0.0_f64 {
            curve_points.push(pos2(cx, curve_floor_y));
            continue;
        }

        let norm = (val / axis_max).clamp(0.0_f64, 1.0_f64) as f32;
        let bar_h = (norm * plot_h).max(MIN_NONZERO_BAR_PX).min(plot_h);
        let top_y = plot_rect.bottom() - bar_h;
        let bar_rect = Rect::from_min_max(
            pos2(cx - bar_w * 0.5_f32, top_y),
            pos2(cx + bar_w * 0.5_f32, plot_rect.bottom()),
        );

        let is_peak = peak_idx == Some(i);
        let is_hovered = hovered_idx == Some(i);

        let r = (bar_w * 0.35_f32)
            .min(5.0_f32)
            .min(bar_h * 0.5_f32)
            .round()
            .max(1.0_f32) as u8;
        let cr = CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        };

        let rel_strength = (val / max_raw).clamp(0.0_f64, 1.0_f64).sqrt() as f32;
        let bar_color = if is_hovered {
            p.sky
        } else if is_peak {
            tint(p.sky, if p.dark { 248_u8 } else { 245_u8 })
        } else if p.dark {
            let alpha = (145.0_f32 + rel_strength * 65.0_f32).round() as u8;
            tint(p.sky, alpha)
        } else {
            let alpha = (168.0_f32 + rel_strength * 54.0_f32).round() as u8;
            tint(p.sky, alpha)
        };

        if is_peak && !is_hovered {
            let glow_rect = bar_rect.expand2(vec2(2.0_f32, 1.0_f32));
            painter.rect_filled(
                glow_rect,
                cr,
                tint(p.sky, if p.dark { 28_u8 } else { 20_u8 }),
            );
        }

        painter.rect_filled(bar_rect, cr, bar_color);

        // Crisp subtle top cap accent for depth on taller bars
        if bar_h >= 6.0_f32 {
            let cap_h = 2.0_f32;
            let cap_rect = Rect::from_min_size(bar_rect.min, vec2(bar_rect.width(), cap_h));
            let cap_color = if p.dark {
                tint(Color32::from_rgb(0xBA, 0xE6, 0xFD), if is_hovered || is_peak { 185_u8 } else { 95_u8 })
            } else {
                tint(Color32::WHITE, if is_hovered || is_peak { 120_u8 } else { 75_u8 })
            };
            let cap_r = r.min(2);
            painter.rect_filled(
                cap_rect,
                CornerRadius {
                    nw: cap_r,
                    ne: cap_r,
                    sw: 0,
                    se: 0,
                },
                cap_color,
            );
        }

        if is_hovered {
            painter.rect_stroke(
                bar_rect,
                cr,
                Stroke::new(
                    1.0_f32,
                    if p.dark {
                        tint(p.text_primary, 130_u8)
                    } else {
                        p.sky
                    },
                ),
                egui::StrokeKind::Outside,
            );
        }

        curve_points.push(pos2(cx, top_y.min(curve_floor_y)));
        dot_points.push((i, pos2(cx, top_y)));
    }

    // 5. Smooth monotone trend polyline overlay + subtle dots on non-zero points
    if non_zero_count >= 2 && curve_points.len() >= 2 {
        let sampled = monotone_spline_points(&curve_points, curve_ceil_y, curve_floor_y);
        let line_color = if p.dark {
            tint(Color32::from_rgb(0xBA, 0xE6, 0xFD), 140_u8)
        } else {
            tint(p.sky, 165_u8)
        };
        painter.add(Shape::line(sampled, Stroke::new(1.5_f32, line_color)));
    }

    for (i, pt) in dot_points {
        let is_hovered = hovered_idx == Some(i);
        let is_peak = peak_idx == Some(i);
        let radius = if is_hovered {
            4.0_f32
        } else if is_peak {
            3.2_f32
        } else {
            2.4_f32
        };
        painter.circle(
            pt,
            radius,
            if is_hovered || is_peak { p.sky } else { p.bg_card },
            Stroke::new(1.5_f32, p.sky),
        );
    }

    // 6. Auto-skipped bottom X-axis labels (guaranteed non-overlapping)
    let x_widths: Vec<f32> = buckets
        .iter()
        .map(|b| {
            painter
                .layout_no_wrap(b.label.clone(), axis_font.clone(), p.text_muted)
                .size()
                .x
        })
        .collect();
    let ticks = select_x_ticks(
        &x_widths,
        slot_w,
        plot_rect.left(),
        canvas_rect.left(),
        canvas_rect.right(),
    );

    let x_label_y = plot_rect.bottom() + 6.0_f32;
    for (idx, draw_cx) in ticks {
        let is_hovered = hovered_idx == Some(idx);
        let font = if is_hovered {
            semibold_font(10.5_f32)
        } else {
            axis_font.clone()
        };
        let color = if is_hovered {
            p.text_primary
        } else {
            p.text_muted
        };
        painter.text(
            pos2(draw_cx, x_label_y),
            Align2::CENTER_TOP,
            &buckets[idx].label,
            font,
            color,
        );
    }

    // Subtle notch directly under the hovered bucket bar
    if let Some(hi) = hovered_idx {
        let cx = plot_rect.left() + (hi as f32 + 0.5_f32) * slot_w;
        painter.line_segment(
            [pos2(cx, plot_rect.bottom()), pos2(cx, plot_rect.bottom() + 3.5_f32)],
            Stroke::new(1.5_f32, p.sky),
        );
    }

    // 7. Crisp floating tooltip on hover
    if let Some(hi) = hovered_idx {
        let b = &buckets[hi];
        let is_peak = peak_idx == Some(hi) && peak_val > 0.0_f64;
        let title = if is_peak {
            format!("{}  ·  Peak", b.tooltip_title)
        } else {
            b.tooltip_title.clone()
        };
        let chats_line = if b.chat_count == 1 {
            "Active chats: 1".to_owned()
        } else {
            format!("Active chats: {}", b.chat_count)
        };
        let lines = vec![
            format!("Cost: {}", format_usd(b.usd)),
            format!("Tokens: {}", format_tokens(b.tokens)),
            chats_line,
        ];
        draw_tooltip(ui, p, "activity_timeline", &title, &lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nice_axis_ceiling_bounds() {
        let (max_usd, steps) = nice_axis_ceiling(30.72_f64, false);
        assert!(max_usd >= 30.72_f64);
        assert!((3..=4).contains(&steps));

        let (max_zero, steps_zero) = nice_axis_ceiling(0.0_f64, false);
        assert_eq!(max_zero, 1.0_f64);
        assert_eq!(steps_zero, 4);

        let (max_tok, tok_steps) = nice_axis_ceiling(2.0_f64, true);
        assert_eq!(max_tok, 3.0_f64);
        assert_eq!(tok_steps, 3);

        let (max_big, big_steps) = nice_axis_ceiling(6_917_723.0_f64, true);
        assert!(max_big >= 6_917_723.0_f64);
        assert_eq!(max_big, 8_000_000.0_f64);
        assert_eq!(big_steps, 4);
    }

    #[test]
    fn test_select_x_ticks_never_overlaps() {
        let widths = vec![24.0_f32; 24];
        let slot_w = 500.0_f32 / 24.0_f32;
        let ticks = select_x_ticks(&widths, slot_w, 40.0_f32, 0.0_f32, 550.0_f32);
        assert!(!ticks.is_empty());
        assert_eq!(ticks.first().map(|t| t.0), Some(0));

        // Verify uniform stride (24 slots @ ~20.8px, min_pitch 34px -> step 2: 0, 2, ..., 22)
        let stride = ticks[1].0 - ticks[0].0;
        for pair in ticks.windows(2) {
            assert_eq!(pair[1].0 - pair[0].0, stride);
            let left_end = pair[0].1 + widths[pair[0].0] * 0.5_f32;
            let right_start = pair[1].1 - widths[pair[1].0] * 0.5_f32;
            assert!(
                right_start >= left_end + X_LABEL_MIN_GAP_PX - 0.01_f32,
                "Overlap between {:?} and {:?}",
                pair[0],
                pair[1]
            );
        }
        assert_eq!(ticks.last().map(|t| t.0), Some(22));
    }

    #[test]
    fn test_monotone_spline_clamps_bounds() {
        let pts = vec![
            pos2(0.0_f32, 100.0_f32),
            pos2(20.0_f32, 100.0_f32),
            pos2(40.0_f32, 10.0_f32),
            pos2(60.0_f32, 100.0_f32),
            pos2(80.0_f32, 100.0_f32),
        ];
        let sampled = monotone_spline_points(&pts, 0.0_f32, 100.0_f32);
        assert!(sampled.len() > pts.len());
        for pt in sampled {
            assert!(pt.y >= 0.0_f32 && pt.y <= 100.0_f32);
        }
    }
}
