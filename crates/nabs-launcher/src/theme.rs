//! Colours of the brand (tokens.css of the Workspace), the font, and the few widgets the
//! windows are made of.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Response, RichText, Role, Sense, Stroke, TextStyle, Theme, Ui, Vec2,
    WidgetInfo,
};

const SEMIBOLD: &str = "semibold";

pub struct Palette {
    pub background: Color32,
    pub surface: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub edge: Color32,
    pub edge_strong: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

static LIGHT: Palette = Palette {
    background: hex(0xf4f6f8),
    surface: hex(0xffffff),
    ink: hex(0x182230),
    muted: hex(0x526379),
    edge: hex(0xdde3ea),
    edge_strong: hex(0x778699),
    accent: hex(0x216f76),
    on_accent: hex(0xffffff),
    accent_soft: hex(0xe6f1f1),
    success: hex(0x286547),
    warning: hex(0x835514),
    error: hex(0x9e3b43),
};

static DARK: Palette = Palette {
    background: hex(0x11151b),
    surface: hex(0x1a2029),
    ink: hex(0xe7ebf0),
    muted: hex(0xa4b2c4),
    edge: hex(0x303945),
    edge_strong: hex(0x728199),
    accent: hex(0x62b5ba),
    on_accent: hex(0x11151b),
    accent_soft: hex(0x203239),
    success: hex(0x83c49f),
    warning: hex(0xdfb360),
    error: hex(0xf2a4aa),
};

pub fn palette(ui: &Ui) -> &'static Palette {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

/// The font and both colour schemes; the desktop's preference decides which one shows.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        (
            "inter",
            include_bytes!("../assets/inter-400.ttf").as_slice(),
        ),
        (
            "inter-600",
            include_bytes!("../assets/inter-600.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (family, first) in [
        (FontFamily::Proportional, "inter"),
        (FontFamily::Name(SEMIBOLD.into()), "inter-600"),
    ] {
        let mut names = vec![first.to_owned()];
        names.extend(fallback.iter().cloned());
        fonts.families.insert(family, names);
    }
    ctx.set_fonts(fonts);
    // Desktops that do not tell their preference get the light colours.
    ctx.options_mut(|options| options.fallback_theme = Theme::Light);
    for (theme, colors) in [(Theme::Light, &LIGHT), (Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| apply(style, colors));
    }
}

fn apply(style: &mut egui::Style, colors: &Palette) {
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(22.0, FontFamily::Name(SEMIBOLD.into())),
        ),
        (TextStyle::Body, FontId::proportional(14.5)),
        (
            TextStyle::Button,
            FontId::new(14.5, FontFamily::Name(SEMIBOLD.into())),
        ),
        (TextStyle::Small, FontId::proportional(13.0)),
        (TextStyle::Monospace, FontId::monospace(14.0)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(16.0, 9.0);
    style.spacing.interact_size.y = 36.0;
    style.interaction.selectable_labels = false;
    let visuals = &mut style.visuals;
    visuals.panel_fill = colors.background;
    visuals.window_fill = colors.surface;
    visuals.extreme_bg_color = colors.surface;
    visuals.override_text_color = Some(colors.ink);
    visuals.weak_text_color = Some(colors.muted);
    visuals.hyperlink_color = colors.accent;
    visuals.selection.bg_fill = colors.accent_soft;
    visuals.selection.stroke = Stroke::new(1.5, colors.accent);
    visuals.window_corner_radius = CornerRadius::same(12);
    let widgets = &mut visuals.widgets;
    for (widget, fill, edge) in [
        (&mut widgets.noninteractive, colors.surface, colors.edge),
        (&mut widgets.inactive, colors.surface, colors.edge_strong),
        (&mut widgets.hovered, colors.accent_soft, colors.accent),
        (&mut widgets.active, colors.accent_soft, colors.accent),
        (&mut widgets.open, colors.surface, colors.accent),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, edge);
        widget.fg_stroke = Stroke::new(1.5, colors.ink);
        widget.corner_radius = CornerRadius::same(8);
        widget.expansion = 0.0;
    }
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).heading());
}

/// The title of a card.
pub fn title(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text).text_style(TextStyle::Button))
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    let color = palette(ui).muted;
    ui.label(RichText::new(text).color(color));
}

/// The one action a window is about.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let colors = palette(ui);
    let label = RichText::new(text)
        .text_style(TextStyle::Button)
        .color(colors.on_accent);
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = Vec2::new(24.0, 12.0);
            ui.add(
                egui::Button::new(label)
                    .fill(colors.accent)
                    .stroke(Stroke::NONE),
            )
        })
        .inner;
    if response.has_focus() {
        focus_ring(ui, &response);
    }
    response
}

/// An action that reads like a link.
pub fn quiet(ui: &mut Ui, text: &str) -> Response {
    let color = palette(ui).accent;
    let response = ui.add(
        egui::Button::new(RichText::new(text).text_style(TextStyle::Body).color(color))
            .frame(false),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn focus_ring(ui: &Ui, response: &Response) {
    ui.painter().rect_stroke(
        response.rect.expand(2.0),
        CornerRadius::same(10),
        Stroke::new(2.0, palette(ui).accent),
        egui::StrokeKind::Outside,
    );
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let colors = palette(ui);
    Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0, colors.edge))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A whole card that is one choice.
pub fn choice(ui: &mut Ui, title: &str, hint: &str) -> Response {
    let colors = palette(ui);
    let id = ui.next_auto_id();
    // The frame is drawn before its contents, so it takes the state of the last pass.
    let active = ui
        .ctx()
        .read_response(id)
        .is_some_and(|last| last.hovered() || last.has_focus());
    let frame = Frame::new()
        .fill(if active {
            colors.accent_soft
        } else {
            colors.surface
        })
        .stroke(Stroke::new(
            1.0,
            if active { colors.accent } else { colors.edge },
        ))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    chevron(ui);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.label(
                            RichText::new(title)
                                .text_style(TextStyle::Button)
                                .size(16.0),
                        );
                        muted(ui, hint);
                    });
                });
            });
        });
    let response = ui
        .interact(frame.response.rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    ui.skip_ahead_auto_ids(1);
    response
}

/// One of several choices of which one holds.
pub fn option(ui: &mut Ui, chosen: bool, title: &str, hint: &str) -> Response {
    let colors = palette(ui);
    let edge = if chosen { colors.accent } else { colors.edge };
    let frame = Frame::new()
        .fill(if chosen {
            colors.accent_soft
        } else {
            colors.surface
        })
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                let ring = if chosen {
                    colors.accent
                } else {
                    colors.edge_strong
                };
                ui.painter()
                    .circle_stroke(rect.center(), 7.0, Stroke::new(1.5, ring));
                if chosen {
                    ui.painter()
                        .circle_filled(rect.center(), 4.0, colors.accent);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(title).text_style(TextStyle::Button));
                    muted(ui, hint);
                });
            });
        });
    let response = ui
        .interact(
            frame.response.rect,
            ui.scope_id().with(title),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, title));
    if response.has_focus() {
        focus_ring(ui, &response);
    }
    response
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Done,
    Now,
    Open,
    Failed,
}

/// One line of a progress list.
pub fn step(ui: &mut Ui, mark: Mark, text: &str) {
    let colors = palette(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        let center = rect.center();
        let painter = ui.painter();
        match mark {
            Mark::Done => {
                painter.circle_filled(center, 9.0, colors.accent);
                let stroke = Stroke::new(2.0, colors.on_accent);
                let bend = center + Vec2::new(-1.0, 3.0);
                painter.line_segment([center + Vec2::new(-4.0, 0.0), bend], stroke);
                painter.line_segment([bend, center + Vec2::new(4.5, -3.0)], stroke);
            }
            Mark::Open => {
                painter.circle_stroke(center, 8.0, Stroke::new(1.5, colors.edge_strong));
            }
            Mark::Failed => {
                painter.circle_filled(center, 9.0, colors.error);
                let stroke = Stroke::new(2.0, colors.surface);
                painter.line_segment(
                    [center - Vec2::splat(3.5), center + Vec2::splat(3.5)],
                    stroke,
                );
                let other = Vec2::new(3.5, -3.5);
                painter.line_segment([center - other, center + other], stroke);
            }
            Mark::Now => {
                egui::Spinner::new()
                    .color(colors.accent)
                    .paint_at(ui, rect.shrink(1.0));
            }
        }
        let text = RichText::new(text);
        ui.label(match mark {
            Mark::Now | Mark::Failed => text.strong().text_style(TextStyle::Button),
            Mark::Open => text.color(colors.muted),
            Mark::Done => text,
        });
    });
}

fn chevron(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let center = rect.center();
    let stroke = Stroke::new(1.8, palette(ui).accent);
    let tip = center + Vec2::new(3.0, 0.0);
    for y in [-5.0, 5.0] {
        ui.painter()
            .line_segment([center + Vec2::new(-2.5, y), tip], stroke);
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Neutral,
    Good,
    Warning,
    Problem,
}

impl Tone {
    pub fn color(self, colors: &Palette) -> Color32 {
        match self {
            Self::Neutral => colors.muted,
            Self::Good => colors.success,
            Self::Warning => colors.warning,
            Self::Problem => colors.error,
        }
    }
}

/// A coloured dot and what it means in words.
pub fn status(ui: &mut Ui, tone: Tone, text: &str) {
    let color = tone.color(palette(ui));
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.5, color);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
    });
}

/// A message with a coloured edge.
pub fn note(ui: &mut Ui, tone: Tone, text: &str) {
    let colors = palette(ui);
    let color = tone.color(colors);
    let shown = Frame::new()
        .fill(colors.surface)
        .stroke(Stroke::new(1.0, colors.edge))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin {
            left: 16,
            right: 12,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(text).wrap());
        });
    let mut bar = shown.response.rect;
    bar.set_width(4.0);
    ui.painter().rect_filled(bar, CornerRadius::same(2), color);
}

/// Text a person reads out, compares or copies by hand.
pub fn code(ui: &mut Ui, text: &str) {
    let colors = palette(ui);
    Frame::new()
        .fill(colors.accent_soft)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).monospace())
                    .selectable(true)
                    .wrap(),
            );
        });
}

/// The logo for the current colour scheme, 300 points wide.
pub struct Logo {
    light: egui::TextureHandle,
    dark: egui::TextureHandle,
}

impl Logo {
    pub fn load(ctx: &egui::Context) -> Self {
        let load = |name: &str, png: &[u8]| {
            let image = match eframe::icon_data::from_png_bytes(png) {
                Ok(icon) => egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                Err(_) => egui::ColorImage::example(),
            };
            ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
        };
        Self {
            light: load("logo-light", include_bytes!("../assets/logo-light.png")),
            dark: load("logo-dark", include_bytes!("../assets/logo-dark.png")),
        }
    }

    pub fn show(&self, ui: &mut Ui) {
        let texture = if ui.visuals().dark_mode {
            &self.dark
        } else {
            &self.light
        };
        let size = texture.resolution_vec2();
        ui.add(
            egui::Image::new(texture)
                .fit_to_exact_size(Vec2::new(300.0, 300.0 * size.y / size.x))
                .alt_text("Not Another Business System"),
        );
    }
}
