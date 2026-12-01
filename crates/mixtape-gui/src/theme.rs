//! Sistema visual dinámico (Claro / Oscuro / Sistema + color de acento) y componentes
//! accesibles con contraste WCAG AA para `mixtape-gui`.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin,
    Pos2, Rect, Response, RichText, Role, Sense, Shape, Stroke, StrokeKind, Vec2, WidgetInfo,
};
use mixtape_core::discovery::SpaceStatus;
use mixtape_core::theme::ResolvedTheme;

pub const RADIUS_CARD: CornerRadius = CornerRadius::same(8);
pub const RADIUS_CONTROL: CornerRadius = CornerRadius::same(6);
pub const RADIUS_BADGE: CornerRadius = CornerRadius::same(4);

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
    pub accent_fill: Color32,
    pub accent_on_fill: Color32,
    pub accent_text: Color32,
    pub semantic_ok: Color32,
    pub semantic_warn: Color32,
    pub semantic_err: Color32,
    pub semantic_info: Color32,
}

impl Palette {
    /// Construye la paleta para el tema (`Light` o `Dark`) y el RGB de acento indicado,
    /// garantizando contraste WCAG 2.1 AA (>= 4.5:1) en textos, botones, selecciones e insignias.
    pub fn for_theme(theme: ResolvedTheme, accent_rgb: [u8; 3]) -> Self {
        let accent = Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
        let dark_ink = Color32::from_rgb(0x11, 0x12, 0x14);
        let light_ink = Color32::WHITE;

        let (accent_on_fill, accent_fill) =
            if contrast_ratio(accent, dark_ink) >= contrast_ratio(accent, light_ink) {
                (
                    dark_ink,
                    ensure_contrast(accent, dark_ink, 4.55, light_ink),
                )
            } else {
                (
                    light_ink,
                    ensure_contrast(accent, light_ink, 4.55, Color32::BLACK),
                )
            };

        match theme {
            ResolvedTheme::Dark => {
                let bg_sidebar = Color32::from_rgb(0x11, 0x12, 0x14);
                let bg_canvas = Color32::from_rgb(0x16, 0x17, 0x1A);
                let bg_card = Color32::from_rgb(0x1D, 0x1F, 0x23);
                let bg_control = Color32::from_rgb(0x26, 0x29, 0x2F);
                let bg_control_hover = Color32::from_rgb(0x30, 0x34, 0x3C);
                // `bg_control_hover` es la superficie oscura más clara, asegurando >= 4.6:1 en todas.
                let accent_text = ensure_contrast(accent, bg_control_hover, 4.6, Color32::WHITE);

                Self {
                    is_dark: true,
                    bg_sidebar,
                    bg_canvas,
                    bg_card,
                    bg_control,
                    bg_control_hover,
                    border_subtle: Color32::from_rgb(0x2E, 0x31, 0x38),
                    border_active: Color32::from_rgb(0x4D, 0x53, 0x60),
                    text_primary: Color32::from_rgb(0xEC, 0xEE, 0xF2),
                    text_secondary: Color32::from_rgb(0xB4, 0xB9, 0xC4),
                    text_muted: Color32::from_rgb(0x9B, 0xA2, 0xB0),
                    accent,
                    accent_fill,
                    accent_on_fill,
                    accent_text,
                    semantic_ok: Color32::from_rgb(0x4C, 0xC3, 0x8A),
                    semantic_warn: Color32::from_rgb(0xE5, 0x9A, 0x3C),
                    semantic_err: Color32::from_rgb(0xF2, 0x74, 0x6D),
                    semantic_info: Color32::from_rgb(0x68, 0xB0, 0xE8),
                }
            }
            ResolvedTheme::Light => {
                let bg_sidebar = Color32::from_rgb(0xEF, 0xEC, 0xE6);
                let bg_canvas = Color32::from_rgb(0xF6, 0xF4, 0xF0);
                let bg_card = Color32::from_rgb(0xFF, 0xFF, 0xFF);
                let bg_control = Color32::from_rgb(0xEA, 0xE7, 0xE0);
                let bg_control_hover = Color32::from_rgb(0xDF, 0xDB, 0xD2);
                // `bg_control_hover` es la superficie clara más oscura, asegurando >= 4.6:1 en todas.
                let accent_text = ensure_contrast(accent, bg_control_hover, 4.6, Color32::BLACK);

                Self {
                    is_dark: false,
                    bg_sidebar,
                    bg_canvas,
                    bg_card,
                    bg_control,
                    bg_control_hover,
                    border_subtle: Color32::from_rgb(0xDA, 0xD5, 0xCA),
                    border_active: Color32::from_rgb(0xAC, 0xA5, 0x96),
                    text_primary: Color32::from_rgb(0x1A, 0x1C, 0x20),
                    text_secondary: Color32::from_rgb(0x41, 0x46, 0x52),
                    text_muted: Color32::from_rgb(0x57, 0x5D, 0x6B),
                    accent,
                    accent_fill,
                    accent_on_fill,
                    accent_text,
                    semantic_ok: Color32::from_rgb(0x16, 0x74, 0x47),
                    semantic_warn: Color32::from_rgb(0x9A, 0x55, 0x0B),
                    semantic_err: Color32::from_rgb(0xB8, 0x2A, 0x24),
                    semantic_info: Color32::from_rgb(0x1B, 0x5E, 0x9E),
                }
            }
        }
    }

    /// Superficie principal plana para una sección (no anidar dentro de otra `surface_frame`).
    pub fn surface_frame(&self) -> Frame {
        Frame::new()
            .fill(self.bg_card)
            .stroke(Stroke::new(1.0, self.border_subtle))
            .corner_radius(RADIUS_CARD)
            .inner_margin(Margin::same(16))
    }

    /// Banner inline persistente para errores o avisos accionables.
    pub fn banner_frame(&self, semantic: Color32) -> Frame {
        let alpha = if self.is_dark { 26 } else { 20 };
        let stroke_alpha = if self.is_dark { 130 } else { 115 };
        Frame::new()
            .fill(blend_over(semantic, self.bg_card, alpha))
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(
                    semantic.r(),
                    semantic.g(),
                    semantic.b(),
                    stroke_alpha,
                ),
            ))
            .corner_radius(RADIUS_CONTROL)
            .inner_margin(Margin::symmetric(14, 10))
    }

    /// Encabezado principal de sección.
    pub fn section_heading(&self, ui: &mut egui::Ui, title: &str) {
        ui.label(
            RichText::new(title)
                .size(14.5)
                .strong()
                .color(self.text_primary),
        );
    }

    /// Subtítulo discreto dentro de una sección o formulario.
    pub fn subsection_heading(&self, ui: &mut egui::Ui, title: &str) {
        ui.label(
            RichText::new(title)
                .size(12.5)
                .strong()
                .color(self.text_secondary),
        );
    }

    /// Insignia compacta de estado con contraste garantizado y truncado seguro en cabeceras estrechas.
    pub fn status_badge(&self, ui: &mut egui::Ui, text: &str, color: Color32) {
        let fill_alpha = if self.is_dark { 28 } else { 22 };
        let stroke_alpha = if self.is_dark { 110 } else { 95 };
        let bg = blend_over(color, self.bg_card, fill_alpha);
        let target = if self.is_dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let fg = ensure_contrast(color, bg, 4.6, target);
        Frame::new()
            .fill(bg)
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), stroke_alpha),
            ))
            .corner_radius(RADIUS_BADGE)
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(RichText::new(text).size(11.5).strong().color(fg)).truncate(),
                )
                .on_hover_text(text);
            });
    }

    /// Botón principal con color de acento y contraste AA verificado.
    pub fn accent_button(&self, ui: &mut egui::Ui, text: &str) -> Response {
        let btn = egui::Button::new(
            RichText::new(text)
                .strong()
                .color(self.accent_on_fill),
        )
        .fill(self.accent_fill)
        .stroke(Stroke::NONE)
        .corner_radius(RADIUS_CONTROL)
        .min_size(Vec2::new(0.0, 30.0));
        ui.add(btn)
    }

    /// Botón secundario con altura mínima consistente.
    pub fn secondary_button(&self, ui: &mut egui::Ui, text: &str) -> Response {
        let btn = egui::Button::new(RichText::new(text).color(self.text_primary))
            .corner_radius(RADIUS_CONTROL)
            .min_size(Vec2::new(0.0, 30.0));
        ui.add(btn)
    }

    /// Botón destructivo para confirmaciones explícitas.
    pub fn danger_button(&self, ui: &mut egui::Ui, text: &str) -> Response {
        let fg = Color32::WHITE;
        let fill = ensure_contrast(self.semantic_err, fg, 4.6, Color32::BLACK);
        let btn = egui::Button::new(RichText::new(text).strong().color(fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(RADIUS_CONTROL)
            .min_size(Vec2::new(0.0, 30.0));
        ui.add(btn)
    }

    /// Medidor segmentado de capacidad de disco (lecturas externas + pista calibrada coherente con `check_space`).
    #[allow(clippy::too_many_arguments)]
    pub fn storage_meter(
        &self,
        ui: &mut egui::Ui,
        used_ratio: f32,
        delta_ratio: f32,
        delta_status: Option<SpaceStatus>,
        primary_label: &str,
        secondary_label: &str,
        delta_label: Option<&str>,
    ) {
        let used_clamped = used_ratio.clamp(0.0, 1.0);
        let delta_clamped = delta_ratio.clamp(0.0, 1.0 - used_clamped);

        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(secondary_label)
                        .size(11.5)
                        .color(self.text_secondary),
                );
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(primary_label)
                                .size(12.0)
                                .strong()
                                .color(self.text_primary),
                        )
                        .truncate(),
                    );
                });
            });
        });

        ui.add_space(4.0);

        let desired = Vec2::new(ui.available_width().max(120.0), 10.0);
        let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());

        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(4), self.bg_control);
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, self.border_subtle),
            StrokeKind::Inside,
        );

        let used_color = if used_clamped > 0.92 {
            self.semantic_err
        } else if used_clamped > 0.80 {
            self.semantic_warn
        } else if self.is_dark {
            Color32::from_rgb(0x6D, 0x76, 0x87)
        } else {
            Color32::from_rgb(0x64, 0x6D, 0x7D)
        };

        let used_w = rect.width() * used_clamped;
        if used_w > 0.5 {
            let used_rect = Rect::from_min_size(rect.min, Vec2::new(used_w, rect.height()));
            painter.rect_filled(used_rect, CornerRadius::same(4), used_color);
        }

        let (delta_fill, delta_text_col) = match delta_status {
            Some(SpaceStatus::Insufficient { .. }) => (self.semantic_err, self.semantic_err),
            Some(SpaceStatus::LowSpace { .. }) => (self.semantic_warn, self.semantic_warn),
            Some(SpaceStatus::Ok) | None => (self.accent_fill, self.accent_text),
        };

        let delta_w = rect.width() * delta_clamped;
        if delta_w > 0.5 {
            let gap = if used_w > 2.0 { 1.5 } else { 0.0 };
            let start_x = (rect.left() + used_w + gap).min(rect.right());
            let clipped_w = (delta_w - gap).max(2.0).min(rect.right() - start_x);
            if clipped_w > 0.5 {
                let delta_rect = Rect::from_min_size(
                    Pos2::new(start_x, rect.top()),
                    Vec2::new(clipped_w, rect.height()),
                );
                painter.rect_filled(delta_rect, CornerRadius::same(2), delta_fill);
            }
        }

        // Marcas calibradas 25% / 50% / 75% (detalle técnico de equipo de audio).
        for frac in [0.25_f32, 0.50, 0.75] {
            let x = rect.left() + rect.width() * frac;
            painter.line_segment(
                [Pos2::new(x, rect.top() + 2.0), Pos2::new(x, rect.bottom() - 2.0)],
                Stroke::new(1.0, self.bg_card),
            );
        }

        if let Some(delta) = delta_label {
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(delta).size(11.5).strong().color(delta_text_col))
                    .truncate(),
            );
        }

        let accessible = match delta_label {
            Some(delta) => format!("{primary_label}, {secondary_label}, {delta}"),
            None => format!("{primary_label}, {secondary_label}"),
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Meter, true, accessible.clone()));
    }

    /// Medidor limpio de progreso de sincronización con modo indeterminado honesto (`frac = None`).
    pub fn progress_meter(
        &self,
        ui: &mut egui::Ui,
        frac: Option<f32>,
        state_color: Color32,
        left_text: &str,
        right_text: Option<&str>,
    ) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(right) = right_text {
                    ui.label(
                        RichText::new(right)
                            .size(11.5)
                            .color(self.text_secondary),
                    );
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(left_text)
                                .size(12.5)
                                .strong()
                                .color(self.text_primary),
                        )
                        .truncate(),
                    );
                });
            });
        });

        ui.add_space(5.0);

        let desired = Vec2::new(ui.available_width().max(120.0), 8.0);
        let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
        let painter = ui.painter();

        painter.rect_filled(rect, CornerRadius::same(4), self.bg_control);
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0, self.border_subtle),
            StrokeKind::Inside,
        );

        match frac {
            Some(val) => {
                let fill_w = rect.width() * val.clamp(0.0, 1.0);
                if fill_w > 0.5 {
                    let fill_rect =
                        Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
                    painter.rect_filled(fill_rect, CornerRadius::same(4), state_color);
                }
            }
            None => {
                let time = ui.input(|i| i.time) as f32;
                let phase = (time * 0.85) % 2.0;
                let pos = if phase <= 1.0 { phase } else { 2.0 - phase };
                let seg_w = (rect.width() * 0.24).clamp(24.0, rect.width());
                let x = rect.left() + (rect.width() - seg_w) * pos;
                let seg_rect =
                    Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(seg_w, rect.height()));
                painter.rect_filled(seg_rect, CornerRadius::same(4), state_color);
            }
        }

        for frac_tick in [0.25_f32, 0.50, 0.75] {
            let x = rect.left() + rect.width() * frac_tick;
            painter.line_segment(
                [Pos2::new(x, rect.top() + 1.5), Pos2::new(x, rect.bottom() - 1.5)],
                Stroke::new(1.0, self.bg_card),
            );
        }

        let accessible = match right_text {
            Some(r) => format!("{left_text} — {r}"),
            None => left_text.to_string(),
        };
        response.widget_info(|| {
            WidgetInfo::labeled(Role::ProgressIndicator, true, accessible.clone())
        });
    }
}

/// Chip seleccionable accesible con ancho dinámico, estados hover/pressed/focus y soporte AT-SPI.
pub fn accent_chip(
    ui: &mut egui::Ui,
    color: Color32,
    label: &str,
    selected: bool,
    palette: &Palette,
) -> Response {
    let text_col = if selected {
        palette.text_primary
    } else {
        palette.text_secondary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), text_col);
    let desired = Vec2::new((galley.size().x + 42.0).max(96.0), (galley.size().y + 14.0).max(32.0));
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let painter = ui.painter();

    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        palette.border_subtle
    } else if selected || response.hovered() {
        palette.bg_control_hover
    } else {
        palette.bg_control
    };

    let stroke = if selected {
        Stroke::new(1.5, palette.accent_text)
    } else if response.hovered() || pressed {
        Stroke::new(1.0, palette.border_active)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };

    painter.rect_filled(rect, RADIUS_CONTROL, fill);
    painter.rect_stroke(rect, RADIUS_CONTROL, stroke, StrokeKind::Inside);

    if response.has_focus() {
        painter.rect_stroke(
            rect,
            RADIUS_CONTROL,
            Stroke::new(2.0, palette.accent_text),
            StrokeKind::Inside,
        );
    }

    let dot_center = Pos2::new(rect.left() + 16.0, rect.center().y);
    painter.circle_filled(dot_center, 6.5, color);
    if selected {
        painter.circle_stroke(dot_center, 8.5, Stroke::new(1.4, palette.text_primary));
    }

    let text_pos = Pos2::new(rect.left() + 30.0, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, text_col);

    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, label));
    response
}

/// Opción seleccionable compacta para tema/idioma con estados hover/pressed/focus, marca de verificación y rol accesible.
pub fn option_card(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    title: &str,
    selected: bool,
    palette: &Palette,
) -> Response {
    let bg_idx = ui.painter().add(Shape::Noop);
    let inner = Frame::new()
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(24.0);
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                if selected {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (chk_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        let p = ui.painter();
                        let stroke = Stroke::new(1.8, palette.accent_text);
                        p.line_segment(
                            [
                                Pos2::new(chk_rect.left() + 2.0, chk_rect.center().y),
                                Pos2::new(chk_rect.center().x - 1.0, chk_rect.bottom() - 3.0),
                            ],
                            stroke,
                        );
                        p.line_segment(
                            [
                                Pos2::new(chk_rect.center().x - 1.0, chk_rect.bottom() - 3.0),
                                Pos2::new(chk_rect.right() - 2.0, chk_rect.top() + 3.0),
                            ],
                            stroke,
                        );
                    });
                }
            });
        });

    let rect = inner.response.rect;
    let resp = ui.interact(rect, ui.make_persistent_id(id_salt), Sense::click());
    let pressed = resp.is_pointer_button_down_on();

    let fill = if pressed {
        palette.border_subtle
    } else if selected || resp.hovered() {
        palette.bg_control_hover
    } else {
        palette.bg_control
    };
    let stroke = if selected {
        Stroke::new(1.5, palette.accent_text)
    } else if resp.hovered() || pressed {
        Stroke::new(1.0, palette.border_active)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };

    ui.painter().set(
        bg_idx,
        egui::epaint::RectShape::new(rect, RADIUS_CONTROL, fill, stroke, StrokeKind::Inside),
    );
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect,
            RADIUS_CONTROL,
            Stroke::new(2.0, palette.accent_text),
            StrokeKind::Inside,
        );
    }

    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, title));
    resp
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
            palette.accent_fill.r(),
            palette.accent_fill.g(),
            palette.accent_fill.b(),
            if palette.is_dark { 42 } else { 36 },
        );
        visuals.selection.stroke = Stroke::new(1.5, palette.text_primary);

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
        visuals.widgets.active.bg_stroke = Stroke::new(1.5, palette.accent_text);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text_primary);
        visuals.widgets.active.corner_radius = RADIUS_CONTROL;

        style.visuals = visuals;
    });
}

/// Luminancia relativa WCAG 2.1 para un color sRGB opaco.
pub fn srgb_luminance(c: Color32) -> f32 {
    fn channel(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// Relación de contraste WCAG 2.1 entre dos colores opacos (`1.0` a `21.0`).
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = srgb_luminance(a);
    let lb = srgb_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Mezcla `fg` hacia `target` lo mínimo necesario para alcanzar `min_ratio` sobre `bg`.
pub fn ensure_contrast(fg: Color32, bg: Color32, min_ratio: f32, target: Color32) -> Color32 {
    if contrast_ratio(fg, bg) >= min_ratio {
        return fg;
    }
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if contrast_ratio(mix_color(fg, target, mid), bg) >= min_ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    mix_color(fg, target, hi)
}

/// Compone `fg` con opacidad `alpha` (`0..=255`) sobre un fondo opaco `bg`.
pub fn blend_over(fg: Color32, bg: Color32, alpha: u8) -> Color32 {
    mix_color(bg, fg, alpha as f32 / 255.0)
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

#[cfg(test)]
mod tests {
    use super::*;
    use mixtape_core::theme::ACCENT_PRESETS;

    #[test]
    fn wcag_aa_contrast_holds_for_all_presets_and_extremes() {
        let mut accents: Vec<[u8; 3]> = ACCENT_PRESETS.iter().map(|p| p.rgb).collect();
        accents.extend([
            [0x00, 0x00, 0x00],
            [0xFF, 0xFF, 0xFF],
            [0xFF, 0x00, 0xFF],
            [0xC8, 0x5A, 0x32],
        ]);

        for theme in [ResolvedTheme::Dark, ResolvedTheme::Light] {
            for rgb in &accents {
                let p = Palette::for_theme(theme, *rgb);
                assert!(
                    contrast_ratio(p.accent_on_fill, p.accent_fill) >= 4.5,
                    "button contrast failed for {theme:?} {rgb:?}"
                );
                for surf in [
                    p.bg_card,
                    p.bg_control,
                    p.bg_control_hover,
                    p.bg_canvas,
                    p.bg_sidebar,
                ] {
                    assert!(
                        contrast_ratio(p.accent_text, surf) >= 4.5,
                        "accent_text contrast failed for {theme:?} {rgb:?}"
                    );
                    assert!(
                        contrast_ratio(p.text_muted, surf) >= 4.5,
                        "text_muted contrast failed for {theme:?}"
                    );
                }

                let sel_alpha = if p.is_dark { 42 } else { 36 };
                for surf in [p.bg_card, p.bg_control] {
                    let sel_bg = blend_over(p.accent_fill, surf, sel_alpha);
                    assert!(
                        contrast_ratio(p.text_primary, sel_bg) >= 4.5,
                        "selection contrast failed for {theme:?} {rgb:?}"
                    );
                }

                let alpha = if p.is_dark { 28 } else { 22 };
                let target = if p.is_dark { Color32::WHITE } else { Color32::BLACK };
                for sem in [p.semantic_ok, p.semantic_warn, p.semantic_err, p.semantic_info] {
                    let bg = blend_over(sem, p.bg_card, alpha);
                    let fg = ensure_contrast(sem, bg, 4.6, target);
                    assert!(
                        contrast_ratio(fg, bg) >= 4.5,
                        "badge contrast failed for {theme:?}"
                    );
                }
            }
        }
    }
}
