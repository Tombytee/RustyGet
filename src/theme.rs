use crate::models::ThemeMode;
use crate::sysinfo::system_prefers_dark;
use egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Style, Visuals};
use std::sync::Arc;

/// Brand accent: Rust orange `#F46623`.
pub const RUST_ORANGE: Color32 = Color32::from_rgb(244, 102, 35);
pub const RUST_ORANGE_HOVER: Color32 = Color32::from_rgb(255, 122, 56);
pub const RUST_ORANGE_ACTIVE: Color32 = Color32::from_rgb(214, 82, 22);

/// Resolved color palette for the active theme.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub card: Color32,
    pub elevated: Color32,
    pub input_bg: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_subtle: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub error: Color32,
    pub error_soft: Color32,
    pub info: Color32,
    pub info_soft: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg: Color32::from_rgb(17, 18, 22),          // deep charcoal
            sidebar_bg: Color32::from_rgb(22, 24, 30),
            card: Color32::from_rgb(28, 31, 38),
            elevated: Color32::from_rgb(36, 40, 49),
            input_bg: Color32::from_rgb(20, 22, 28),
            border: Color32::from_rgb(45, 50, 62),
            border_strong: Color32::from_rgb(63, 70, 86),
            text: Color32::from_rgb(242, 244, 248),
            text_muted: Color32::from_rgb(160, 169, 186),
            text_subtle: Color32::from_rgb(112, 121, 138),
            accent: RUST_ORANGE,
            accent_hover: RUST_ORANGE_HOVER,
            accent_soft: Color32::from_rgba_unmultiplied(244, 102, 35, 34),
            accent_text: Color32::from_rgb(255, 146, 92),
            success: Color32::from_rgb(34, 197, 94),
            success_soft: Color32::from_rgba_unmultiplied(34, 197, 94, 30),
            warning: Color32::from_rgb(245, 158, 11),
            warning_soft: Color32::from_rgba_unmultiplied(245, 158, 11, 30),
            error: Color32::from_rgb(239, 68, 68),
            error_soft: Color32::from_rgba_unmultiplied(239, 68, 68, 32),
            info: Color32::from_rgb(59, 130, 246),
            info_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 30),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg: Color32::from_rgb(244, 245, 248),       // crisp clean light gray-white
            sidebar_bg: Color32::from_rgb(255, 255, 255),
            card: Color32::from_rgb(255, 255, 255),
            elevated: Color32::from_rgb(238, 240, 245),
            input_bg: Color32::from_rgb(249, 250, 252),
            border: Color32::from_rgb(225, 229, 237),
            border_strong: Color32::from_rgb(198, 205, 218),
            text: Color32::from_rgb(17, 24, 39),
            text_muted: Color32::from_rgb(88, 97, 114),
            text_subtle: Color32::from_rgb(130, 139, 156),
            accent: RUST_ORANGE,
            accent_hover: RUST_ORANGE_HOVER,
            accent_soft: Color32::from_rgba_unmultiplied(244, 102, 35, 24),
            accent_text: Color32::from_rgb(202, 74, 16),
            success: Color32::from_rgb(22, 163, 74),
            success_soft: Color32::from_rgba_unmultiplied(22, 163, 74, 22),
            warning: Color32::from_rgb(217, 119, 6),
            warning_soft: Color32::from_rgba_unmultiplied(217, 119, 6, 22),
            error: Color32::from_rgb(220, 38, 38),
            error_soft: Color32::from_rgba_unmultiplied(220, 38, 38, 20),
            info: Color32::from_rgb(37, 99, 235),
            info_soft: Color32::from_rgba_unmultiplied(37, 99, 235, 20),
        }
    }

    pub fn resolve(mode: ThemeMode) -> Self {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_prefers_dark(),
        };
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// Apply the resolved theme palette, rounded geometry, and clean spacing to the egui context.
pub fn apply_theme(ctx: &Context, palette: &Palette) {
    let mut visuals = if palette.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.card;
    visuals.extreme_bg_color = palette.input_bg;
    visuals.faint_bg_color = palette.elevated;
    visuals.code_bg_color = palette.input_bg;
    visuals.override_text_color = Some(palette.text);
    visuals.hyperlink_color = palette.accent_text;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(244, 102, 35, 90);
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border);

    // Subtle crisp rounding on buttons, inputs, and interactive controls
    let r8 = CornerRadius::same(8);
    visuals.widgets.noninteractive.bg_fill = palette.card;
    visuals.widgets.noninteractive.weak_bg_fill = palette.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.noninteractive.corner_radius = r8;

    visuals.widgets.inactive.bg_fill = palette.elevated;
    visuals.widgets.inactive.weak_bg_fill = palette.elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.corner_radius = r8;

    visuals.widgets.hovered.bg_fill = if palette.is_dark {
        Color32::from_rgb(47, 52, 64)
    } else {
        Color32::from_rgb(228, 232, 240)
    };
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.hovered.corner_radius = r8;

    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.accent_text);
    visuals.widgets.active.corner_radius = r8;

    visuals.widgets.open.bg_fill = palette.elevated;
    visuals.widgets.open.weak_bg_fill = palette.elevated;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.open.corner_radius = r8;

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size = egui::vec2(32.0, 30.0);
    style.spacing.indent = 16.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 2.0;

    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(20.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(11.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(12.0, FontFamily::Monospace),
    );

    ctx.set_style(style);
}

/// Configure crisp native Windows fonts (Segoe UI + Consolas) when available,
/// with automatic fallback to egui's built-in fonts on other systems.
pub fn configure_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    let proportional_candidates: &[(&str, &str)] = &[
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("segoe_ui_var", r"C:\Windows\Fonts\SegUIVar.ttf"),
        ("dejavu_sans", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ];
    for (name, path) in proportional_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert((*name).to_string(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, (*name).to_string());
            }
            break;
        }
    }

    let mono_candidates: &[(&str, &str)] = &[
        ("cascadia", r"C:\Windows\Fonts\CascadiaMono.ttf"),
        ("consolas", r"C:\Windows\Fonts\consola.ttf"),
        ("dejavu_mono", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"),
    ];
    for (name, path) in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert((*name).to_string(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, (*name).to_string());
            }
            break;
        }
    }

    ctx.set_fonts(fonts);
}
