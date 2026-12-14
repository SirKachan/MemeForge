use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Margin, Painter, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

pub const WINDOW: Color32 = Color32::from_rgb(15, 22, 16);
pub const PANEL: Color32 = Color32::from_rgb(17, 26, 19);
pub const CANVAS: Color32 = Color32::from_rgb(12, 19, 14);
pub const SURFACE: Color32 = Color32::from_rgb(22, 33, 24);
pub const EDGE: Color32 = Color32::from_rgb(43, 59, 45);
pub const ACCENT: Color32 = Color32::from_rgb(159, 217, 101);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(39, 57, 34);
pub const TEXT: Color32 = Color32::from_rgb(233, 239, 230);
pub const MUTED: Color32 = Color32::from_rgb(151, 171, 151);
pub const DIM: Color32 = Color32::from_rgb(114, 138, 116);
pub const ERROR: Color32 = Color32::from_rgb(248, 160, 142);

pub fn theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "manrope".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Manrope-Medium.ttf"
        ))),
    );
    fonts.font_data.insert(
        "manrope-bold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Manrope-ExtraBold.ttf"
        ))),
    );
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "manrope".into());
    }
    fonts.families.insert(
        FontFamily::Name("strong".into()),
        vec!["manrope-bold".into(), "manrope".into()],
    );
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(10.0, 7.0);
    style.spacing.interact_size = vec2(42.0, 28.0);
    style.spacing.slider_width = 140.0;
    style.animation_time = 0.13;
    style.visuals = egui::Visuals::dark();
    let v = &mut style.visuals;
    v.panel_fill = PANEL;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0_f32, EDGE);
    v.extreme_bg_color = WINDOW;
    v.faint_bg_color = CANVAS;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(8);
        widget.bg_fill = SURFACE;
        widget.weak_bg_fill = SURFACE;
        widget.bg_stroke = Stroke::new(1.0_f32, EDGE);
        widget.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    v.widgets.hovered.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke.color = ACCENT;
    v.widgets.open.bg_stroke.color = ACCENT;
    ctx.set_style(style);
}

pub fn strong(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Name("strong".into())))
        .color(color)
}

pub fn label(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).size(12.0).color(color)
}

pub fn panel(margin: Margin) -> Frame {
    Frame::new().fill(PANEL).inner_margin(margin)
}

#[derive(Clone, Copy)]
pub enum Icon {
    Open,
    Export,
    Undo,
    Redo,
    Copy,
    Trash,
    Plus,
    Image,
    Text,
    Top,
    Center,
    Bottom,
    Left,
    Right,
    Middle,
    Minus,
    Fit,
    Upload,
    Settings,
}

pub fn icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x * rect.width() / 24.0,
            rect.top() + y * rect.height() / 24.0,
        )
    };
    let s = Stroke::new((rect.width() / 13.6).clamp(1.05, 2.45), color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            s,
        ));
    };
    let box_at = |x, y, w, h| {
        painter.rect_stroke(
            Rect::from_min_max(at(x, y), at(w, h)),
            2,
            s,
            egui::StrokeKind::Middle,
        );
    };
    match icon {
        Icon::Open => line(&[
            (3., 19.),
            (3., 6.),
            (9., 6.),
            (11., 9.),
            (21., 9.),
            (21., 11.),
            (18., 19.),
            (3., 19.),
            (6., 12.),
            (20., 12.),
        ]),
        Icon::Export => {
            line(&[(12., 3.), (12., 15.)]);
            line(&[(7., 11.), (12., 16.), (17., 11.)]);
            line(&[(4., 16.), (4., 20.), (20., 20.), (20., 16.)]);
        }
        Icon::Upload => {
            line(&[(12., 17.), (12., 5.)]);
            line(&[(7., 10.), (12., 5.), (17., 10.)]);
            line(&[(4., 16.), (4., 20.), (20., 20.), (20., 16.)]);
        }
        Icon::Undo | Icon::Redo => {
            let x = |p| {
                if matches!(icon, Icon::Undo) {
                    p
                } else {
                    24. - p
                }
            };
            line(&[(x(8.), 4.), (x(3.), 9.), (x(8.), 14.)]);
            line(&[
                (x(3.), 9.),
                (x(14.), 9.),
                (x(18.), 10.),
                (x(20.), 13.),
                (x(20.), 16.),
                (x(18.), 19.),
                (x(14.), 20.),
                (x(10.), 20.),
            ]);
        }
        Icon::Copy => {
            box_at(8., 8., 20., 21.);
            line(&[(5., 16.), (4., 16.), (4., 4.), (16., 4.), (16., 5.)]);
        }
        Icon::Trash => {
            line(&[(4., 7.), (20., 7.)]);
            line(&[(9., 7.), (9., 4.), (15., 4.), (15., 7.)]);
            line(&[(6., 8.), (7., 20.), (17., 20.), (18., 8.)]);
            line(&[(10., 11.), (10., 17.)]);
            line(&[(14., 11.), (14., 17.)]);
        }
        Icon::Plus | Icon::Minus => {
            line(&[(5., 12.), (19., 12.)]);
            if matches!(icon, Icon::Plus) {
                line(&[(12., 5.), (12., 19.)]);
            }
        }
        Icon::Image => {
            box_at(3., 4., 21., 20.);
            painter.circle_stroke(at(9., 9.), rect.width() / 15.0, s);
            line(&[(4., 17.), (8., 13.), (11., 16.), (16., 10.), (21., 16.)]);
        }
        Icon::Text => {
            line(&[(5., 8.), (5., 5.), (19., 5.), (19., 8.)]);
            line(&[(12., 5.), (12., 19.)]);
            line(&[(8., 19.), (16., 19.)]);
        }
        Icon::Top | Icon::Center | Icon::Bottom => {
            box_at(4., 4., 20., 20.);
            let y = match icon {
                Icon::Top => 8.0,
                Icon::Center => 12.0,
                _ => 16.0,
            };
            line(&[(8., y), (16., y)]);
        }
        Icon::Left | Icon::Right | Icon::Middle => {
            for (index, y) in [5., 10., 15., 20.].into_iter().enumerate() {
                let (left, right) = if index % 2 == 0 {
                    (4., 20.)
                } else {
                    match icon {
                        Icon::Left => (4., 14.),
                        Icon::Right => (10., 20.),
                        _ => (7., 17.),
                    }
                };
                line(&[(left, y), (right, y)]);
            }
        }
        Icon::Fit => {
            line(&[(4., 9.), (4., 4.), (9., 4.)]);
            line(&[(15., 4.), (20., 4.), (20., 9.)]);
            line(&[(20., 15.), (20., 20.), (15., 20.)]);
            line(&[(9., 20.), (4., 20.), (4., 15.)]);
        }
        Icon::Settings => {
            for (x, y) in [(6., 8.), (12., 16.), (18., 10.)] {
                line(&[(x, 4.), (x, y - 2.)]);
                line(&[(x, y + 2.), (x, 20.)]);
                painter.circle_stroke(at(x, y), rect.width() / 13.0, s);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum ButtonStyle {
    Normal,
    Primary,
    Selected,
    Quiet,
}

pub fn button(
    ui: &mut Ui,
    size: Vec2,
    symbol: Option<Icon>,
    text: &str,
    description: &str,
    variant: ButtonStyle,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Button,
            ui.is_enabled(),
            if text.is_empty() { description } else { text },
        )
    });
    let hovered = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.14);
    let painter = ui.painter();
    let disabled = !ui.is_enabled();
    let (base, hover, border, foreground) = match variant {
        ButtonStyle::Normal => (SURFACE, ACCENT_SOFT, EDGE, TEXT),
        ButtonStyle::Primary => (ACCENT, Color32::from_rgb(190, 239, 143), ACCENT, WINDOW),
        ButtonStyle::Selected => (
            ACCENT_SOFT,
            Color32::from_rgb(55, 74, 43),
            Color32::from_rgb(87, 118, 65),
            ACCENT,
        ),
        ButtonStyle::Quiet => (PANEL, SURFACE, PANEL, MUTED),
    };
    let mix = if response.is_pointer_button_down_on() {
        1.0
    } else {
        hovered
    };
    let fill = if disabled {
        SURFACE
    } else {
        egui::lerp(egui::Rgba::from(base)..=egui::Rgba::from(hover), mix).into()
    };
    let foreground = if disabled { DIM } else { foreground };
    let border = if response.has_focus() {
        ACCENT
    } else if disabled {
        EDGE
    } else {
        border
    };
    painter.rect(
        rect,
        9,
        fill,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
    let font = FontId::new(12.0, FontFamily::Name("strong".into()));
    let galley = (!text.is_empty()).then(|| painter.layout_no_wrap(text.into(), font, foreground));
    let icon_size = if galley.is_some() { 16.0 } else { 18.0 };
    let width = galley.as_ref().map_or(0.0, |row| row.size().x)
        + symbol.map_or(0.0, |_| icon_size + if text.is_empty() { 0.0 } else { 7.0 });
    let mut x = rect.center().x - width / 2.0;
    if let Some(symbol) = symbol {
        icon(
            painter,
            symbol,
            Rect::from_center_size(
                Pos2::new(x + icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            ),
            foreground,
        );
        x += icon_size + 7.0;
    }
    if let Some(galley) = galley {
        painter.galley(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            foreground,
        );
    }
    if description.is_empty() {
        response
    } else {
        response.on_hover_text(description)
    }
}
