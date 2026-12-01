//! Sistema visual dinámico (Claro / Oscuro / Sistema + color de acento) para `mixtape-gui`.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Vec2,
};
use mixtape_core::theme::ResolvedTheme;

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

/// Paleta completa calculada a partir del tema resuelto (`Light` / `Dark`) y color de acento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub is_dark: bool,
    pub bg_sidebar: Color32,
    pub bg_canvas: Color32,
    pub bg_card: Color32,
    pub bg_control: Color32,
    pub bg_control_hover: Color32,
    pub border_subtle: Color32,
    pub border_active: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_on_fill: Color32,
    pub accent_text: Color32,
    pub semantic_ok: Color32,
    pub semantic_warn: Color32,
    pub semantic_err: Color32,
    pub semantic_info: Color32,
}

impl Palette {
    /// Construye la paleta para el tema (`Light` o `Dark`) y el RGB de acento indicado.
    pub fn for_theme(theme: ResolvedTheme, accent_rgb: [u8; 3]) -> Self {
        let accent = Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
        let luma = relative_luma(accent_rgb);
        let accent_on_fill = if luma >= 155.0 {
            Color32::from_rgb(0x11, 0x12, 0x14)
        } else {
            Color32::from_rgb(0xFA, 0xFB, 0xFD)
        };

        match theme {
            ResolvedTheme::Dark => {
                let accent_text = if luma < 85.0 {
                    mix_color(accent, Color32::WHITE, 0.32)
                } else {
                    accent
                };
                Self {
                    is_dark: true,
                    bg_sidebar: Color32::from_rgb(0x11, 0x12, 0x14),
                    bg_canvas: Color32::from_rgb(0x16, 0x17, 0x1A),
                    bg_card: Color32::from_rgb(0x1D, 0x1F, 0x23),
                    bg_control: Color32::from_rgb(0x26, 0x29, 0x2F),
                    bg_control_hover: Color32::from_rgb(0x30, 0x34, 0x3C),
                    border_subtle: Color32::from_rgb(0x2E, 0x31, 0x38),
                    border_active: Color32::from_rgb(0x47, 0x4C, 0x58),
                    text_primary: Color32::from_rgb(0xEC, 0xEE, 0xF2),
                    text_secondary: Color32::from_rgb(0xA4, 0xA8, 0xB3),
                    text_muted: Color32::from_rgb(0x7B, 0x80, 0x8C),
                    accent,
                    accent_on_fill,
                    accent_text,
                    semantic_ok: Color32::from_rgb(0x4C, 0xC3, 0x8A),
                    semantic_warn: Color32::from_rgb(0xE5, 0x9A, 0x3C),
                    semantic_err: Color32::from_rgb(0xE5, 0x53, 0x4B),
                    semantic_info: Color32::from_rgb(0x5C, 0xA4, 0xDE),
                }
            }
            ResolvedTheme::Light => {
                let accent_text = if luma > 135.0 {
                    scale_color(accent, 0.68)
                } else {
                    accent
                };
                Self {
                    is_dark: false,
                    bg_sidebar: Color32::from_rgb(0xEF, 0xEC, 0xE6),
                    bg_canvas: Color32::from_rgb(0xF6, 0xF4, 0xF0),
                    bg_card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                    bg_control: Color32::from_rgb(0xEA, 0xE7, 0xE0),
                    bg_control_hover: Color32::from_rgb(0xE0, 0xDC, 0xD3),
                    border_subtle: Color32::from_rgb(0xDC, 0xD8, 0xCE),
                    border_active: Color32::from_rgb(0xBE, 0xB8, 0xAA),
                    text_primary: Color32::from_rgb(0x1A, 0x1C, 0x20),
                    text_secondary: Color32::from_rgb(0x4C, 0x51, 0x5C),
                    text_muted: Color32::from_rgb(0x6E, 0x74, 0x82),
                    accent,
                    accent_on_fill,
                    accent_text,
                    semantic_ok: Color32::from_rgb(0x1E, 0x87, 0x55),
                    semantic_warn: Color32::from_rgb(0xB5, 0x6A, 0x14),
                    semantic_err: Color32::from_rgb(0xC9, 0x36, 0x2F),
                    semantic_info: Color32::from_rgb(0x23, 0x6D, 0xB0),
                }
            }
        }
    }

    /// Contenedor estándar de tarjeta.
    pub fn card_frame(&self) -> Frame {
        Frame::new()
            .fill(self.bg_card)
            .stroke(Stroke::new(1.0, self.border_subtle))
            .corner_radius(RADIUS_CARD)
            .inner_margin(Margin::same(16))
    }

    /// Título de sección consistente.
    pub fn section_heading(&self, ui: &mut egui::Ui, title: &str) {
        ui.label(
            RichText::new(title)
                .size(15.0)
                .strong()
                .color(self.text_primary),
        );
    }

    /// Insignia compacta de estado.
    pub fn status_badge(&self, ui: &mut egui::Ui, text: &str, color: Color32) {
        let fill_alpha = if self.is_dark { 34 } else { 26 };
        let stroke_alpha = if self.is_dark { 110 } else { 95 };
        let bg = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fill_alpha);
        Frame::new()
            .fill(bg)
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), stroke_alpha),
            ))
            .corner_radius(RADIUS_BADGE)
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(text).size(11.5).strong().color(color));
            });
    }

    /// Botón sólido con el color de acento actual y contraste automático.
    pub fn accent_button(&self, ui: &mut egui::Ui, text: &str) -> Response {
        let btn = egui::Button::new(
            RichText::new(text)
                .strong()
                .color(self.accent_on_fill),
        )
        .fill(self.accent)
        .stroke(Stroke::NONE)
        .corner_radius(RADIUS_CONTROL)
        .min_size(Vec2::new(0.0, 30.0));
        ui.add(btn)
    }

    /// Barra de capacidad de disco con segmento proyectado (delta de dry-run).
    pub fn storage_bar(&self, ui: &mut egui::Ui, used_ratio: f32, delta_ratio: f32, label: &str) {
        let desired = Vec2::new(ui.available_width().max(120.0), 22.0);
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());

        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(5), self.bg_control);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, self.border_subtle),
            StrokeKind::Inside,
        );

        let used_clamped = used_ratio.clamp(0.0, 1.0);
        let delta_clamped = delta_ratio.clamp(0.0, 1.0 - used_clamped);

        let used_color = if used_clamped > 0.90 {
            self.semantic_err
        } else if used_clamped > 0.78 {
            self.semantic_warn
        } else {
            self.semantic_ok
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
                self.semantic_err
            } else {
                self.accent
            };
            painter.rect_filled(delta_rect, CornerRadius::ZERO, delta_color);
        }

        let label_color = if !self.is_dark && (used_clamped + delta_clamped) > 0.55 {
            Color32::WHITE
        } else {
            self.text_primary
        };

        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.5),
            label_color,
        );
    }
}

/// Chip seleccionable con círculo de color y etiqueta para presets de acento.
pub fn accent_chip(
    ui: &mut egui::Ui,
    color: Color32,
    label: &str,
    selected: bool,
    palette: &Palette,
) -> Response {
    let desired = Vec2::new(108.0, 32.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let painter = ui.painter();

    let fill = if selected || response.hovered() {
        palette.bg_control_hover
    } else {
        palette.bg_control
    };
    let stroke = if selected {
        Stroke::new(1.5, palette.accent)
    } else if response.hovered() {
        Stroke::new(1.0, palette.border_active)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };

    painter.rect_filled(rect, RADIUS_CONTROL, fill);
    painter.rect_stroke(rect, RADIUS_CONTROL, stroke, StrokeKind::Inside);

    let dot_center = Pos2::new(rect.left() + 16.0, rect.center().y);
    painter.circle_filled(dot_center, 7.0, color);
    if selected {
        painter.circle_stroke(dot_center, 8.5, Stroke::new(1.2, palette.text_primary));
    }

    painter.text(
        Pos2::new(rect.left() + 31.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        if selected {
            palette.text_primary
        } else {
            palette.text_secondary
        },
    );

    response
}

/// Instala las fuentes proporcional y monoespaciada del sistema una sola vez al arrancar.
pub fn install_fonts(ctx: &egui::Context) {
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
}

/// Aplica dinámicamente la paleta (`Light`/`Dark` + acento) al contexto `egui`.
pub fn apply_palette(ctx: &egui::Context, palette: &Palette) {
    ctx.set_theme(if palette.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size = Vec2::new(36.0, 28.0);

        let mut visuals = if palette.is_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.window_fill = palette.bg_canvas;
        visuals.panel_fill = palette.bg_canvas;
        visuals.faint_bg_color = palette.bg_card;
        visuals.extreme_bg_color = palette.bg_control;
        visuals.code_bg_color = palette.bg_control;
        visuals.override_text_color = Some(palette.text_primary);
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
            palette.accent.r(),
            palette.accent.g(),
            palette.accent.b(),
            if palette.is_dark { 58 } else { 48 },
        );
        visuals.selection.stroke = Stroke::new(1.0, palette.accent);

        visuals.widgets.noninteractive.bg_fill = palette.bg_card;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_secondary);
        visuals.widgets.noninteractive.corner_radius = RADIUS_CONTROL;

        visuals.widgets.inactive.bg_fill = palette.bg_control;
        visuals.widgets.inactive.weak_bg_fill = palette.bg_control;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
        visuals.widgets.inactive.corner_radius = RADIUS_CONTROL;

        visuals.widgets.hovered.bg_fill = palette.bg_control_hover;
        visuals.widgets.hovered.weak_bg_fill = palette.bg_control_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border_active);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);
        visuals.widgets.hovered.corner_radius = RADIUS_CONTROL;

        visuals.widgets.active.bg_fill = palette.bg_control_hover;
        visuals.widgets.active.weak_bg_fill = palette.bg_control_hover;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text_primary);
        visuals.widgets.active.corner_radius = RADIUS_CONTROL;

        style.visuals = visuals;
    });
}

fn relative_luma(rgb: [u8; 3]) -> f32 {
    0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32
}

fn scale_color(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgb(
        ((c.r() as f32 * factor).clamp(0.0, 255.0)) as u8,
        ((c.g() as f32 * factor).clamp(0.0, 255.0)) as u8,
        ((c.b() as f32 * factor).clamp(0.0, 255.0)) as u8,
    )
}

fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let inv = 1.0 - t;
    Color32::from_rgb(
        (a.r() as f32 * inv + b.r() as f32 * t).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * t).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * t).round() as u8,
    )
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
