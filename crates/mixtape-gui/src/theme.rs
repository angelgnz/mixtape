//! Sistema visual "Cassette Studio" para `mixtape-gui` (`eframe`/`egui` 0.37).

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

// Superficies
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x11, 0x12, 0x14);
pub const BG_CANVAS: Color32 = Color32::from_rgb(0x16, 0x17, 0x1A);
pub const BG_CARD: Color32 = Color32::from_rgb(0x1D, 0x1F, 0x23);
pub const BG_CONTROL: Color32 = Color32::from_rgb(0x26, 0x29, 0x2F);
pub const BG_CONTROL_HOVER: Color32 = Color32::from_rgb(0x30, 0x34, 0x3C);

// Bordes
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x2E, 0x31, 0x38);
pub const BORDER_ACTIVE: Color32 = Color32::from_rgb(0x47, 0x4C, 0x58);

// Texto
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF2);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xA4, 0xA8, 0xB3);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x7B, 0x80, 0x8C);

// Acentos y semántica
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(0xE5, 0x9A, 0x3C);
pub const SEMANTIC_MINT: Color32 = Color32::from_rgb(0x4C, 0xC3, 0x8A);
pub const SEMANTIC_CORAL: Color32 = Color32::from_rgb(0xE5, 0x53, 0x4B);
pub const SEMANTIC_SKY: Color32 = Color32::from_rgb(0x5C, 0xA4, 0xDE);

// Radios
pub const RADIUS_CARD: CornerRadius = CornerRadius::same(10);
pub const RADIUS_CONTROL: CornerRadius = CornerRadius::same(6);
pub const RADIUS_BADGE: CornerRadius = CornerRadius::same(5);

const SANS_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/TTF/Inter-Regular.ttf",
    "/usr/share/fonts/inter/Inter-Regular.ttf",
    "/usr/share/fonts/TTF/IBMPlexSans-Regular.ttf",
    "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
    "/usr/share/fonts/TTF/FiraSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
];

const MONO_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/TTF/IBMPlexMono-Regular.ttf",
    "/usr/share/fonts/TTF/FiraCode-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
];

/// Aplica la paleta oscura, bordes sutiles y fuentes del sistema si existen.
pub fn apply_theme(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Some(sans_bytes) = load_first_font(SANS_CANDIDATES) {
        fonts
            .font_data
            .insert("sys_sans".to_owned(), Arc::new(FontData::from_owned(sans_bytes)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "sys_sans".to_owned());
        }
    }
    if let Some(mono_bytes) = load_first_font(MONO_CANDIDATES) {
        fonts
            .font_data
            .insert("sys_mono".to_owned(), Arc::new(FontData::from_owned(mono_bytes)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.insert(0, "sys_mono".to_owned());
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size = Vec2::new(36.0, 28.0);

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = BG_CANVAS;
        visuals.panel_fill = BG_CANVAS;
        visuals.faint_bg_color = BG_CARD;
        visuals.extreme_bg_color = BG_SIDEBAR;
        visuals.code_bg_color = BG_CONTROL;
        visuals.override_text_color = Some(TEXT_PRIMARY);
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0xE5, 0x9A, 0x3C, 55);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT_AMBER);

        visuals.widgets.noninteractive.bg_fill = BG_CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
        visuals.widgets.noninteractive.corner_radius = RADIUS_CONTROL;

        visuals.widgets.inactive.bg_fill = BG_CONTROL;
        visuals.widgets.inactive.weak_bg_fill = BG_CONTROL;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        visuals.widgets.inactive.corner_radius = RADIUS_CONTROL;

        visuals.widgets.hovered.bg_fill = BG_CONTROL_HOVER;
        visuals.widgets.hovered.weak_bg_fill = BG_CONTROL_HOVER;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_ACTIVE);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        visuals.widgets.hovered.corner_radius = RADIUS_CONTROL;

        visuals.widgets.active.bg_fill = BG_CONTROL_HOVER;
        visuals.widgets.active.weak_bg_fill = BG_CONTROL_HOVER;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_AMBER);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
        visuals.widgets.active.corner_radius = RADIUS_CONTROL;

        style.visuals = visuals;
    });
}

fn load_first_font(candidates: &[&str]) -> Option<Vec<u8>> {
    for path in candidates {
        if Path::new(path).is_file()
            && let Ok(bytes) = std::fs::read(path)
        {
            return Some(bytes);
        }
    }
    None
}

/// Contenedor estándar de tarjeta.
pub fn card_frame() -> Frame {
    Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(RADIUS_CARD)
        .inner_margin(Margin::same(16))
}

/// Título de sección consistente.
pub fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(15.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
}

/// Insignia compacta de estado.
pub fn status_badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 34);
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110)))
        .corner_radius(RADIUS_BADGE)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(color));
        });
}

/// Botón sólido con color de acento.
pub fn accent_button(ui: &mut egui::Ui, text: &str, fill: Color32) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(text)
            .strong()
            .color(Color32::from_rgb(0x11, 0x12, 0x14)),
    )
    .fill(fill)
    .stroke(Stroke::NONE)
    .corner_radius(RADIUS_CONTROL)
    .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
}

/// Barra de capacidad de disco con segmento proyectado (delta de dry-run).
pub fn storage_bar(ui: &mut egui::Ui, used_ratio: f32, delta_ratio: f32, label: &str) {
    let desired = Vec2::new(ui.available_width().max(120.0), 22.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());

    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(5), BG_CONTROL);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0, BORDER_SUBTLE),
        StrokeKind::Inside,
    );

    let used_clamped = used_ratio.clamp(0.0, 1.0);
    let delta_clamped = delta_ratio.clamp(0.0, 1.0 - used_clamped);

    let used_color = if used_clamped > 0.90 {
        SEMANTIC_CORAL
    } else if used_clamped > 0.78 {
        ACCENT_AMBER
    } else {
        SEMANTIC_MINT
    };

    if used_clamped > 0.0 {
        let used_rect = Rect::from_min_size(
            rect.min,
            Vec2::new(rect.width() * used_clamped, rect.height()),
        );
        painter.rect_filled(used_rect, CornerRadius::same(5), used_color);
    }

    if delta_clamped > 0.0 {
        let start_x = rect.left() + rect.width() * used_clamped;
        let delta_rect = Rect::from_min_size(
            Pos2::new(start_x, rect.top()),
            Vec2::new(rect.width() * delta_clamped, rect.height()),
        );
        let delta_color = if used_clamped + delta_clamped > 0.95 {
            SEMANTIC_CORAL
        } else {
            ACCENT_AMBER
        };
        painter.rect_filled(delta_rect, CornerRadius::ZERO, delta_color);
    }

    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        TEXT_PRIMARY,
    );
}
