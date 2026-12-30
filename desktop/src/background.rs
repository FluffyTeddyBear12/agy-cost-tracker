use crate::theme::{tint, Palette};
use eframe::egui::{self, Color32, CornerRadius, LayerId, Mesh, Pos2, Rect, Shape, Stroke, Vec2};
use std::time::Duration;

const NODE_COUNT: usize = 32;
const SPARK_COUNT: usize = 6;
const SPARK_ANCHORS: [usize; SPARK_COUNT] = [1, 6, 12, 18, 24, 29];
const LINK_DIST: f32 = 135.0_f32;
const LINK_DIST_SQ: f32 = LINK_DIST * LINK_DIST;
const MAX_SPARK_DIST: f32 = 195.0_f32;
const MAX_SPARK_DIST_SQ: f32 = MAX_SPARK_DIST * MAX_SPARK_DIST;
const ORB_SEGMENTS: usize = 48;
const FRAME_INTERVAL_MS: u64 = 33;

#[derive(Clone, Copy)]
struct NodeSeed {
    base_x: f32,
    base_y: f32,
    amp_x: f32,
    amp_y: f32,
    speed_x: f32,
    speed_y: f32,
    phase_x: f32,
    phase_y: f32,
    radius: f32,
    color_slot: u8,
}

#[derive(Clone, Copy)]
struct AnchorLink {
    neighbor: usize,
    dist_sq: f32,
}

const fn node_seed(idx: usize) -> NodeSeed {
    // Stratified 8x4 grid with deterministic phase/offset scatter for even coverage at any aspect ratio.
    let col = idx % 8;
    let row = idx / 8;
    let h1 = ((idx * 37 + 13) % 100) as f32 / 100.0_f32;
    let h2 = ((idx * 53 + 29) % 100) as f32 / 100.0_f32;
    let h3 = ((idx * 71 + 7) % 100) as f32 / 100.0_f32;
    let h4 = ((idx * 41 + 19) % 100) as f32 / 100.0_f32;

    let cell_w = 1.0_f32 / 8.0_f32;
    let cell_h = 1.0_f32 / 4.0_f32;
    let base_x = (col as f32 + 0.16_f32 + h1 * 0.68_f32) * cell_w;
    let base_y = (row as f32 + 0.16_f32 + h2 * 0.68_f32) * cell_h;

    NodeSeed {
        base_x,
        base_y,
        amp_x: 0.018_f32 + h3 * 0.016_f32,
        amp_y: 0.014_f32 + h4 * 0.016_f32,
        speed_x: 0.16_f32 + h2 * 0.18_f32,
        speed_y: 0.14_f32 + h3 * 0.17_f32,
        phase_x: h1 * std::f32::consts::TAU,
        phase_y: h4 * std::f32::consts::TAU,
        radius: 1.5_f32 + h3 * 1.1_f32,
        color_slot: (idx % 4) as u8,
    }
}

const NODE_SEEDS: [NodeSeed; NODE_COUNT] = [
    node_seed(0),
    node_seed(1),
    node_seed(2),
    node_seed(3),
    node_seed(4),
    node_seed(5),
    node_seed(6),
    node_seed(7),
    node_seed(8),
    node_seed(9),
    node_seed(10),
    node_seed(11),
    node_seed(12),
    node_seed(13),
    node_seed(14),
    node_seed(15),
    node_seed(16),
    node_seed(17),
    node_seed(18),
    node_seed(19),
    node_seed(20),
    node_seed(21),
    node_seed(22),
    node_seed(23),
    node_seed(24),
    node_seed(25),
    node_seed(26),
    node_seed(27),
    node_seed(28),
    node_seed(29),
    node_seed(30),
    node_seed(31),
];

fn slot_color(p: &Palette, slot: u8) -> Color32 {
    match slot % 4 {
        0 => p.sky,
        1 => p.indigo,
        2 => p.emerald,
        _ => p.blue,
    }
}

fn compute_nodes(rect: Rect, time_sec: f32) -> [Pos2; NODE_COUNT] {
    let mut positions = [Pos2::ZERO; NODE_COUNT];
    let w = rect.width().max(1.0_f32);
    let h = rect.height().max(1.0_f32);
    let mut i = 0;
    while i < NODE_COUNT {
        let s = NODE_SEEDS[i];
        let nx = (s.base_x + (time_sec * s.speed_x + s.phase_x).sin() * s.amp_x)
            .clamp(0.02_f32, 0.98_f32);
        let ny = (s.base_y + (time_sec * s.speed_y + s.phase_y).cos() * s.amp_y)
            .clamp(0.02_f32, 0.98_f32);
        positions[i] = Pos2::new(rect.left() + nx * w, rect.top() + ny * h);
        i += 1;
    }
    positions
}

fn premul(color: Color32, alpha: f32) -> Color32 {
    color.gamma_multiply(alpha.clamp(0.0_f32, 1.0_f32))
}

fn paint_aurora_orb(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, peak_alpha: f32) {
    // Two-ring Gaussian-like radial triangle fan using gamma-space premultiplied alpha
    // matching egui_glow's vertex/fragment blending (zero concentric banding).
    let mut mesh = Mesh::default();
    let vert_count = 1 + ORB_SEGMENTS * 2;
    mesh.vertices.reserve(vert_count);
    mesh.indices.reserve(ORB_SEGMENTS * 9);

    let center_col = premul(color, peak_alpha);
    let mid_col = premul(color, peak_alpha * 0.36_f32);
    let mid_radius = radius * 0.48_f32;

    mesh.colored_vertex(center, center_col);
    let mut s = 0;
    while s < ORB_SEGMENTS {
        let angle = (s as f32 / ORB_SEGMENTS as f32) * std::f32::consts::TAU;
        let (sin_a, cos_a) = angle.sin_cos();
        mesh.colored_vertex(
            Pos2::new(center.x + cos_a * mid_radius, center.y + sin_a * mid_radius),
            mid_col,
        );
        mesh.colored_vertex(
            Pos2::new(center.x + cos_a * radius, center.y + sin_a * radius),
            Color32::TRANSPARENT,
        );
        s += 1;
    }

    let mut s: u32 = 0;
    let seg_count = ORB_SEGMENTS as u32;
    while s < seg_count {
        let next = (s + 1) % seg_count;
        let mid_a = 1 + s * 2;
        let out_a = mid_a + 1;
        let mid_b = 1 + next * 2;
        let out_b = mid_b + 1;
        mesh.add_triangle(0, mid_a, mid_b);
        mesh.add_triangle(mid_a, out_a, out_b);
        mesh.add_triangle(mid_a, out_b, mid_b);
        s += 1;
    }

    painter.add(Shape::mesh(mesh));
}

fn spark_anchor_slot(node_idx: usize) -> Option<usize> {
    let mut k = 0;
    while k < SPARK_COUNT {
        if SPARK_ANCHORS[k] == node_idx {
            return Some(k);
        }
        k += 1;
    }
    None
}

/// Renders the calm twilight aurora and drifting neural mesh behind all panels.
/// When `animated` is `false`, renders a balanced static frame with zero idle repaints.
pub fn paint_living_background(ctx: &egui::Context, p: &Palette, animated: bool) {
    let rect = ctx.screen_rect();
    if rect.width() <= 1.0_f32 || rect.height() <= 1.0_f32 {
        return;
    }

    let time_sec = if animated {
        ctx.request_repaint_after(Duration::from_millis(FRAME_INTERVAL_MS));
        (ctx.input(|i| i.time) % 3600.0_f64) as f32
    } else {
        0.0_f32
    };

    let painter = ctx.layer_painter(LayerId::background()).with_clip_rect(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, p.bg_canvas);

    let min_dim = rect.width().min(rect.height());
    let (sky_alpha, indigo_alpha, emerald_alpha) = if p.dark {
        (0.11_f32, 0.10_f32, 0.08_f32)
    } else {
        (0.08_f32, 0.07_f32, 0.06_f32)
    };

    // Soft breathing twilight aurora orbs (sky, indigo, emerald).
    let sky_center = Pos2::new(
        rect.left() + rect.width() * (0.18_f32 + (time_sec * 0.11_f32).sin() * 0.05_f32),
        rect.top() + rect.height() * (0.16_f32 + (time_sec * 0.09_f32).cos() * 0.04_f32),
    );
    let indigo_center = Pos2::new(
        rect.left() + rect.width() * (0.84_f32 + (time_sec * 0.08_f32 + 1.4_f32).cos() * 0.05_f32),
        rect.top() + rect.height() * (0.34_f32 + (time_sec * 0.10_f32 + 0.7_f32).sin() * 0.05_f32),
    );
    let emerald_center = Pos2::new(
        rect.left() + rect.width() * (0.44_f32 + (time_sec * 0.07_f32 + 2.8_f32).sin() * 0.06_f32),
        rect.top() + rect.height() * (0.86_f32 + (time_sec * 0.09_f32 + 1.9_f32).cos() * 0.04_f32),
    );

    paint_aurora_orb(
        &painter,
        sky_center,
        min_dim * (0.58_f32 + (time_sec * 0.17_f32).sin() * 0.03_f32),
        p.sky,
        sky_alpha,
    );
    paint_aurora_orb(
        &painter,
        indigo_center,
        min_dim * (0.54_f32 + (time_sec * 0.13_f32 + 1.1_f32).cos() * 0.03_f32),
        p.indigo,
        indigo_alpha,
    );
    paint_aurora_orb(
        &painter,
        emerald_center,
        min_dim * (0.48_f32 + (time_sec * 0.15_f32 + 2.3_f32).sin() * 0.025_f32),
        p.emerald,
        emerald_alpha,
    );

    let nodes = compute_nodes(rect, time_sec);
    let mut best_links: [Option<AnchorLink>; SPARK_COUNT] = [None; SPARK_COUNT];

    let line_max_alpha: f32 = if p.dark { 72.0_f32 } else { 52.0_f32 };

    let mut i = 0;
    while i < NODE_COUNT {
        let a = nodes[i];
        let slot_i = spark_anchor_slot(i);
        let mut j = i + 1;
        while j < NODE_COUNT {
            let b = nodes[j];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let dist_sq = dx * dx + dy * dy;

            if dist_sq < LINK_DIST_SQ {
                let dist = dist_sq.sqrt();
                let fade = 1.0_f32 - dist / LINK_DIST;
                let alpha = (line_max_alpha * fade * fade).round().clamp(1.0_f32, 255.0_f32) as u8;
                let link_col = slot_color(p, ((i + j) % 4) as u8);
                painter.line_segment([a, b], Stroke::new(1.0_f32, tint(link_col, alpha)));
            }

            if dist_sq > 16.0_f32 && dist_sq < MAX_SPARK_DIST_SQ {
                if let Some(k) = slot_i {
                    if best_links[k].is_none_or(|prev| dist_sq < prev.dist_sq) {
                        best_links[k] = Some(AnchorLink {
                            neighbor: j,
                            dist_sq,
                        });
                    }
                }
                if let Some(k) = spark_anchor_slot(j) {
                    if best_links[k].is_none_or(|prev| dist_sq < prev.dist_sq) {
                        best_links[k] = Some(AnchorLink {
                            neighbor: i,
                            dist_sq,
                        });
                    }
                }
            }

            j += 1;
        }
        i += 1;
    }

    // Soft traveling data-pulse sparks gliding along active synapse links.
    let halo_alpha_base: f32 = if p.dark { 85.0_f32 } else { 60.0_f32 };
    let core_alpha_base: f32 = if p.dark { 215.0_f32 } else { 170.0_f32 };
    let mut k = 0;
    while k < SPARK_COUNT {
        if let Some(link) = best_links[k] {
            let from_idx = SPARK_ANCHORS[k];
            let a = nodes[from_idx];
            let b = nodes[link.neighbor];
            let dist = link.dist_sq.sqrt();
            let dist_fade = (1.0_f32 - dist / MAX_SPARK_DIST).clamp(0.0_f32, 1.0_f32);
            let spark_col = slot_color(p, k as u8);

            // Ensure the underlying link exists softly even on wide monitors where dist >= LINK_DIST.
            if link.dist_sq >= LINK_DIST_SQ {
                let faint_alpha = (dist_fade * 36.0_f32).round().clamp(1.0_f32, 255.0_f32) as u8;
                painter.line_segment([a, b], Stroke::new(1.0_f32, tint(spark_col, faint_alpha)));
            }

            let speed = 0.22_f32 + (k as f32) * 0.045_f32;
            let phase = (k as f32) * 0.19_f32 + 0.17_f32;
            let progress = (time_sec * speed + phase).rem_euclid(1.0_f32);
            let pulse_env = (progress * std::f32::consts::PI).sin().clamp(0.0_f32, 1.0_f32);
            let env = pulse_env * (0.35_f32 + 0.65_f32 * dist_fade);

            let pos = Pos2::new(a.x + (b.x - a.x) * progress, a.y + (b.y - a.y) * progress);
            let delta = Vec2::new(b.x - a.x, b.y - a.y);
            let trail_start = pos - delta * 0.11_f32.min(progress);
            let trail_alpha = (halo_alpha_base * 0.85_f32 * env).round().clamp(0.0_f32, 255.0_f32) as u8;
            let halo_alpha = (halo_alpha_base * env).round().clamp(0.0_f32, 255.0_f32) as u8;
            let core_alpha = (core_alpha_base * env).round().clamp(0.0_f32, 255.0_f32) as u8;

            if trail_alpha > 0 {
                painter.line_segment([trail_start, pos], Stroke::new(1.4_f32, tint(spark_col, trail_alpha)));
            }
            if halo_alpha > 0 {
                painter.circle_filled(pos, 5.2_f32, tint(spark_col, halo_alpha));
            }
            if core_alpha > 0 {
                painter.circle_filled(pos, 1.9_f32, tint(p.text_primary, core_alpha));
            }
        }
        k += 1;
    }

    // Drifting neural node halos and cores.
    let node_halo_alpha: u8 = if p.dark { 42 } else { 30 };
    let node_core_alpha: u8 = if p.dark { 145 } else { 115 };
    let mut n = 0;
    while n < NODE_COUNT {
        let s = NODE_SEEDS[n];
        let pos = nodes[n];
        let col = slot_color(p, s.color_slot);
        let breathe = 1.0_f32 + (time_sec * 0.9_f32 + s.phase_x).sin() * 0.14_f32;
        painter.circle_filled(pos, s.radius * 2.8_f32 * breathe, tint(col, node_halo_alpha));
        painter.circle_filled(pos, s.radius, tint(col, node_core_alpha));
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_stay_finite_and_inside_viewport() {
        let rect = Rect::from_min_size(Pos2::new(0.0_f32, 0.0_f32), Vec2::new(620.0_f32, 860.0_f32));
        let static_nodes = compute_nodes(rect, 0.0_f32);
        let moved_nodes = compute_nodes(rect, 4.2_f32);

        for (a, b) in static_nodes.iter().zip(moved_nodes.iter()) {
            assert!(a.x.is_finite() && a.y.is_finite());
            assert!(b.x.is_finite() && b.y.is_finite());
            assert!(rect.contains(*a));
            assert!(rect.contains(*b));
        }
        assert_ne!(static_nodes[0], moved_nodes[0]);
        assert_eq!(static_nodes, compute_nodes(rect, 0.0_f32));
    }
}
