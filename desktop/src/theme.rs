use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    RichText, Shadow, Stroke,
};
use std::sync::Arc;

pub const FONT_SEMIBOLD: &str = "semibold";
pub const FONT_BOLD: &str = "bold";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,

    // Surfaces
    pub bg_canvas: Color32,
    pub bg_card: Color32,
    pub bg_subtle: Color32,
    pub bg_hover: Color32,
    pub bg_track: Color32,

    // Borders
    pub border: Color32,
    pub border_strong: Color32,

    // Text
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    // Accents
    pub sky: Color32,
    pub emerald: Color32,
    pub indigo: Color32,
    pub amber: Color32,
    pub coral: Color32,
    pub blue: Color32,
    pub danger: Color32,

    // Accessible foreground text on solid `sky` accent fills
    pub on_accent: Color32,
}

impl Palette {
    pub fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg_canvas: Color32::from_rgb(0x0E, 0x14, 0x20),
            bg_card: Color32::from_rgb(0x15, 0x1D, 0x2C),
            bg_subtle: Color32::from_rgb(0x11, 0x18, 0x26),
            bg_hover: Color32::from_rgb(0x1D, 0x27, 0x3B),
            bg_track: Color32::from_rgb(0x22, 0x2E, 0x44),

            border: Color32::from_rgb(0x27, 0x34, 0x4D),
            border_strong: Color32::from_rgb(0x64, 0x77, 0x96),

            text_primary: Color32::from_rgb(0xED, 0xF2, 0xF9),
            text_secondary: Color32::from_rgb(0xB0, 0xC0, 0xD6),
            // #94A6C0 keeps calm slate tone while meeting >= 4.5:1 on all solid and tinted surfaces
            text_muted: Color32::from_rgb(0x94, 0xA6, 0xC0),

            sky: Color32::from_rgb(0x38, 0xBD, 0xF8),
            emerald: Color32::from_rgb(0x34, 0xD3, 0x99),
            indigo: Color32::from_rgb(0x91, 0x9B, 0xF9),
            amber: Color32::from_rgb(0xFB, 0xBF, 0x24),
            coral: Color32::from_rgb(0xFC, 0x80, 0x93),
            blue: Color32::from_rgb(0x60, 0xA5, 0xFA),
            danger: Color32::from_rgb(0xFA, 0x80, 0x80),

            on_accent: Color32::from_rgb(0x0B, 0x12, 0x20),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg_canvas: Color32::from_rgb(0xF4, 0xF7, 0xFB),
            bg_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_subtle: Color32::from_rgb(0xF0, 0xF4, 0xFA),
            bg_hover: Color32::from_rgb(0xE8, 0xEE, 0xF6),
            bg_track: Color32::from_rgb(0xE2, 0xE9, 0xF3),

            border: Color32::from_rgb(0xD8, 0xE2, 0xEE),
            border_strong: Color32::from_rgb(0x75, 0x86, 0x9E),

            text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
            text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
            // #526277 meets >= 4.5:1 on all solid and tinted surfaces
            text_muted: Color32::from_rgb(0x52, 0x62, 0x77),

            sky: Color32::from_rgb(0x02, 0x5E, 0x92),
            emerald: Color32::from_rgb(0x04, 0x6C, 0x4E),
            indigo: Color32::from_rgb(0x4F, 0x46, 0xE5),
            amber: Color32::from_rgb(0x92, 0x40, 0x0E),
            coral: Color32::from_rgb(0xBE, 0x12, 0x3C),
            blue: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            danger: Color32::from_rgb(0xB9, 0x1C, 0x1C),

            on_accent: Color32::WHITE,
        }
    }

    /// Returns one of 6 harmonious chart series colors tuned for the active mode.
    pub fn chart_color(&self, idx: usize) -> Color32 {
        match idx % 6 {
            0 => self.sky,
            1 => self.indigo,
            2 => self.emerald,
            3 => self.amber,
            4 => self.coral,
            _ => self.blue,
        }
    }

    /// Subtle translucent background tint for badges, alerts, and hover highlights.
    pub fn soft_fill(&self, color: Color32) -> Color32 {
        let alpha = if self.dark { 26_u8 } else { 18_u8 };
        tint(color, alpha)
    }

    /// Subtle translucent stroke matching `soft_fill`.
    pub fn soft_border(&self, color: Color32) -> Color32 {
        let alpha = if self.dark { 96_u8 } else { 72_u8 };
        tint(color, alpha)
    }
}

/// Premultiplies `color` in gamma (sRGB) space to match `egui_glow`'s framebuffer blend.
pub fn tint(color: Color32, alpha: u8) -> Color32 {
    let a = u16::from(alpha);
    Color32::from_rgba_premultiplied(
        ((u16::from(color.r()) * a + 127) / 255) as u8,
        ((u16::from(color.g()) * a + 127) / 255) as u8,
        ((u16::from(color.b()) * a + 127) / 255) as u8,
        alpha,
    )
}

/// Proportional semibold font (`seguisb.ttf` when installed, else regular/default proportional).
pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(FONT_SEMIBOLD)))
}

/// Proportional bold font (`segoeuib.ttf` when installed; default tabular digits for KPIs/amounts).
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(FONT_BOLD)))
}

/// Installs native proportional system fonts with cross-platform fallbacks
/// (Windows Segoe UI -> macOS SF/Helvetica/Arial -> Linux Ubuntu/DejaVu/Liberation -> egui built-in).
/// Falls back cleanly without panicking if any font file is absent.
pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let default_fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let first_loaded = |paths: &[&str]| -> Option<Arc<FontData>> {
        for path in paths {
            if let Ok(bytes) = std::fs::read(path) {
                if bytes.len() > 1024 {
                    return Some(Arc::new(FontData::from_owned(bytes)));
                }
            }
        }
        None
    };

    let regular_paths = [
        r"C:\Windows\Fonts\segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    let semibold_paths = [
        r"C:\Windows\Fonts\seguisb.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-M.ttf",
    ];
    let bold_paths = [
        r"C:\Windows\Fonts\segoeuib.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ];

    if let Some(regular) = first_loaded(&regular_paths) {
        fonts.font_data.insert("ui-regular".to_owned(), regular);
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "ui-regular".to_owned());
        }
    }

    let has_regular = fonts.font_data.contains_key("ui-regular");
    for (key, family_name, paths) in [
        ("ui-semibold", FONT_SEMIBOLD, semibold_paths.as_slice()),
        ("ui-bold", FONT_BOLD, bold_paths.as_slice()),
    ] {
        let mut chain = Vec::new();
        if let Some(data) = first_loaded(paths) {
            fonts.font_data.insert(key.to_owned(), data);
            chain.push(key.to_owned());
        }
        if has_regular {
            chain.push("ui-regular".to_owned());
        }
        chain.extend(default_fallbacks.iter().cloned());
        fonts
            .families
            .insert(FontFamily::Name(Arc::from(family_name)), chain);
    }

    ctx.set_fonts(fonts);
}

pub fn apply_visuals(ctx: &egui::Context, dark_mode: bool) {
    let p = Palette::for_mode(dark_mode);
    let mut visuals = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.bg_canvas;
    visuals.window_fill = p.bg_card;
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.extreme_bg_color = p.bg_subtle;
    visuals.faint_bg_color = p.bg_subtle;
    visuals.hyperlink_color = p.sky;
    visuals.warn_fg_color = p.amber;
    visuals.error_fg_color = p.danger;

    let subtle_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: if dark_mode {
            Color32::from_black_alpha(96)
        } else {
            Color32::from_black_alpha(22)
        },
    };
    visuals.popup_shadow = subtle_shadow;
    visuals.window_shadow = subtle_shadow;

    visuals.widgets.noninteractive.bg_fill = p.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.widgets.inactive.bg_fill = p.bg_card;
    visuals.widgets.inactive.weak_bg_fill = p.bg_card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.widgets.hovered.bg_fill = p.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.widgets.active.bg_fill = p.sky;
    visuals.widgets.active.weak_bg_fill = p.sky;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.sky);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.on_accent);

    visuals.widgets.open.bg_fill = p.bg_hover;
    visuals.widgets.open.weak_bg_fill = p.bg_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.sky);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);

    visuals.selection.bg_fill = p.soft_fill(p.sky);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.sky);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0_f32, 8.0_f32);
        style.spacing.button_padding = egui::vec2(10.0_f32, 5.0_f32);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.combo_width = 112.0_f32;
        style.spacing.scroll.bar_width = 6.0_f32;
        style.spacing.scroll.floating = true;
        style.interaction.tooltip_delay = 0.25_f32;
        style.visuals = visuals;
    });
}

pub fn card_frame(p: &Palette) -> Frame {
    let fill = tint(p.bg_card, if p.dark { 238_u8 } else { 244_u8 });
    let mut frame = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 12));
    if !p.dark {
        frame = frame.shadow(Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: Color32::from_black_alpha(12),
        });
    }
    frame
}

pub fn subtle_card_frame(p: &Palette) -> Frame {
    let fill = tint(p.bg_subtle, if p.dark { 230_u8 } else { 238_u8 });
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
}

pub fn badge_frame(bg: Color32, border: Color32) -> Frame {
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
}

pub fn accent_button(text: &str, p: &Palette, active: bool) -> egui::Button<'static> {
    let fg = if active {
        p.on_accent
    } else {
        p.text_secondary
    };
    let bg = if active { p.sky } else { p.bg_card };
    let border = if active { p.sky } else { p.border };
    egui::Button::new(
        RichText::new(text)
            .font(semibold_font(12.0_f32))
            .color(fg),
    )
    .fill(bg)
    .stroke(Stroke::new(1.0_f32, border))
    .corner_radius(CornerRadius::same(6))
    .min_size(egui::vec2(0.0_f32, 26.0_f32))
}
