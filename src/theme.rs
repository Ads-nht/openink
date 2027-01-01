//! Openink's colours, text styles and icons (ui/Theme.kt). Colours live only here.

use crate::sym;
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use eframe::egui::{FontData, FontDefinitions, FontTweak, epaint::text::VariationCoords};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub field: Color32,
    pub desk: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_soft: Color32,
    pub on_primary_soft: Color32,
    pub danger: Color32,
    pub scrim: Color32,
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const DARK: Colors = Colors {
    dark: true,
    bg: rgb(0x101114),
    sidebar: rgb(0x16171B),
    card: rgb(0x1C1D22),
    field: rgb(0x24252C),
    desk: rgb(0x26272E),
    outline: rgb(0x2D2F37),
    text: rgb(0xEDEEF3),
    text_muted: rgb(0x9C9FAD),
    text_faint: rgb(0x6C6F7C),
    primary: rgb(0x8FA3FF),
    on_primary: rgb(0x0D1850),
    primary_soft: rgb(0x262F5E),
    on_primary_soft: rgb(0xD9DFFF),
    danger: rgb(0xFF8A80),
    scrim: Color32::from_black_alpha(0xA0),
};

/// The dark theme on true black.
pub const BLACK: Colors = Colors {
    bg: rgb(0x000000),
    sidebar: rgb(0x000000),
    card: rgb(0x0B0B0D),
    field: rgb(0x1A1B1F),
    desk: rgb(0x17181C),
    outline: rgb(0x2A2C33),
    primary_soft: rgb(0x1D2550),
    ..DARK
};

pub const LIGHT: Colors = Colors {
    dark: false,
    bg: rgb(0xF3F4F8),
    sidebar: rgb(0xFFFFFF),
    card: rgb(0xFFFFFF),
    field: rgb(0xE9EBF1),
    desk: rgb(0xE7E9F0),
    outline: rgb(0xDCDFE7),
    text: rgb(0x14151A),
    text_muted: rgb(0x5C606E),
    text_faint: rgb(0x8B8F9C),
    primary: rgb(0x3B5BDB),
    on_primary: rgb(0xFFFFFF),
    primary_soft: rgb(0xE1E6FF),
    on_primary_soft: rgb(0x1D2E85),
    danger: rgb(0xC62828),
    scrim: Color32::from_rgba_premultiplied(7, 7, 9, 0x55),
};

pub const STAR: Color32 = rgb(0xFFC53D);
pub const BOOKMARK: Color32 = rgb(0xE03131);
/// The rubber end of the eraser icon.
pub const RUBBER: Color32 = rgb(0xF08CA0);
/// Eraser and lasso previews.
pub const PREVIEW: Color32 = rgb(0x3B5BDB);
/// Paper colours of the page template card (ui/PageStyleEditor.kt).
pub const PAPERS: [(Color32, &str); 9] = [
    (rgb(0xFFFFFF), "White"),
    (rgb(0xFFFBF0), "Ivory"),
    (rgb(0xFFF9DB), "Yellow"),
    (rgb(0xEBFBEE), "Green"),
    (rgb(0xE7F5FF), "Blue"),
    (rgb(0xFFF0F6), "Pink"),
    (rgb(0xF1F3F5), "Grey"),
    (rgb(0x2B2D31), "Charcoal"),
    (rgb(0x000000), "Black"),
];

/// Line colours offered next to the automatic one.
pub const LINE_COLORS: [(Color32, &str); 6] = [
    (rgb(0xB8BFCC), "Grey"),
    (rgb(0x9DB7E8), "Blue"),
    (rgb(0x93CDA3), "Green"),
    (rgb(0xEE9AA0), "Red"),
    (rgb(0xBFA3E6), "Purple"),
    (rgb(0x4A4F5C), "Dark"),
];

/// The soft black shadow of floating bars and cards; `elevation` as in the Android app.
pub fn shadow(elevation: f32) -> egui::Shadow {
    egui::Shadow { offset: [0, (elevation * 0.4) as i8], blur: (elevation * 1.6) as u8, spread: 0, color: Color32::from_black_alpha(55) }
}

/// Hue, saturation and value, each 0..1, as a colour.
pub fn hsv(h: f32, s: f32, v: f32) -> Color32 {
    let channel = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        (255.0 * v * (1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0))).round() as u8
    };
    Color32::from_rgb(channel(5.0), channel(3.0), channel(1.0))
}

/// Inter in one weight. `display` is the cut for titles.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Normal,
    Medium,
    SemiBold,
    Bold,
    DisplaySemiBold,
    DisplayBold,
}

impl Weight {
    const ALL: [Weight; 6] =
        [Weight::Normal, Weight::Medium, Weight::SemiBold, Weight::Bold, Weight::DisplaySemiBold, Weight::DisplayBold];

    fn axes(self) -> (&'static str, f32, f32) {
        match self {
            Weight::Normal => ("inter-400", 400.0, 14.0),
            Weight::Medium => ("inter-500", 500.0, 14.0),
            Weight::SemiBold => ("inter-600", 600.0, 14.0),
            Weight::Bold => ("inter-700", 700.0, 14.0),
            Weight::DisplaySemiBold => ("inter-d600", 600.0, 32.0),
            Weight::DisplayBold => ("inter-d700", 700.0, 32.0),
        }
    }

    pub fn at(self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name(self.axes().0.into()))
    }
}

// The OiType styles.
pub fn screen_title() -> FontId {
    Weight::DisplayBold.at(30.0)
}
pub fn dialog_title() -> FontId {
    Weight::DisplaySemiBold.at(22.0)
}
pub fn section() -> FontId {
    Weight::DisplaySemiBold.at(18.0)
}
pub fn brand() -> FontId {
    Weight::DisplayBold.at(21.0)
}
pub fn label() -> FontId {
    Weight::Medium.at(15.0)
}
pub fn label_strong() -> FontId {
    Weight::SemiBold.at(15.0)
}
pub fn body() -> FontId {
    Weight::Normal.at(14.5)
}
pub fn button() -> FontId {
    Weight::SemiBold.at(14.5)
}
pub fn meta() -> FontId {
    Weight::Normal.at(12.5)
}
pub fn count() -> FontId {
    Weight::Medium.at(13.0)
}
pub fn caps() -> FontId {
    Weight::SemiBold.at(12.0)
}

/// Loads the fonts. Call once at start.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut add = |name: &str, bytes: &'static [u8], coords: VariationCoords| {
        let tweak = FontTweak { coords, ..Default::default() };
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes).tweak(tweak)));
        let mut list = vec![name.to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), list);
    };
    for w in Weight::ALL {
        let (name, weight, size) = w.axes();
        let coords = VariationCoords::new([(b"wght", weight), (b"opsz", size)]);
        add(name, include_bytes!("../assets/inter_variable.ttf"), coords);
    }
    for (name, fill) in [("sym", 0.0), ("sym-filled", 1.0)] {
        let coords = VariationCoords::new([(b"FILL", fill)]);
        add(name, include_bytes!("../assets/material_symbols_rounded.ttf"), coords);
    }
    // Text fields and anything else that asks for the standard font get Inter too.
    fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "inter-400".into());
    // Use the system copy only. Never bundle proprietary Windows fonts.
    let mut writing=fonts.families[&FontFamily::Proportional].clone();
    if let Some(bytes)=std::env::var_os("WINDIR")
        .and_then(|root|std::fs::read(std::path::PathBuf::from(root).join("Fonts/segoepr.ttf")).ok()){
        fonts.font_data.insert("segoe-print".into(),Arc::new(FontData::from_owned(bytes)));
        writing.insert(0,"segoe-print".into());
    }
    fonts.families.insert(FontFamily::Name("handwriting".into()),writing);
    ctx.set_fonts(fonts);
}

/// Gives egui's own widgets (text fields, menus, scroll bars) Openink's colours.
pub fn apply(ctx: &egui::Context, c: &Colors) {
    let mut v = if c.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = c.bg;
    v.window_fill = c.card;
    v.window_stroke = Stroke::new(1.0, c.outline);
    v.window_corner_radius = 16.into();
    v.menu_corner_radius = 16.into();
    v.extreme_bg_color = c.field;
    v.override_text_color = Some(c.text);
    v.selection.bg_fill = c.primary_soft;
    v.selection.stroke = Stroke::new(1.0, c.primary);
    ctx.set_visuals(v);
}

/// An icon from [`crate::sym`], centred on `center`.
pub fn icon(p: &Painter, center: Pos2, symbol: &str, size: f32, color: Color32, filled: bool) {
    let family = FontFamily::Name(if filled { "sym-filled" } else { "sym" }.into());
    p.text(center, Align2::CENTER_CENTER, symbol, FontId::new(size, family), color);
}

/// One line of text that ends in "…" when it is wider than `max_width`. Returns its rectangle.
pub fn text(p: &Painter, at: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, max_width: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    let galley = p.layout_job(job);
    let rect = anchor.anchor_size(at, galley.size());
    p.galley(rect.min, galley, color);
    rect
}

/// The round 40-point button of the editor's bars: lit (`on`) it has a soft fill and a ring.
pub fn round_button(ui: &mut Ui, c: &Colors, size: f32, symbol: &str, icon_size: f32, on: bool, enabled: bool, tip: &str) -> egui::Response {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    if on {
        ui.painter().circle(rect.center(), size / 2.0 - 0.5, c.primary_soft, Stroke::new(1.0, c.primary));
    } else if enabled && response.hovered() {
        ui.painter().circle_filled(rect.center(), size / 2.0, c.field);
    }
    let color = if !enabled { c.text_faint } else if on { c.on_primary_soft } else { c.text_muted };
    icon(ui.painter(), rect.center(), symbol, icon_size, color, on);
    response.on_hover_text(tip)
}

/// The app's mark: the pen nib on a blue tile (docs/icon.svg of Openink).
pub fn app_mark(p: &Painter, rect: Rect) {
    let k = rect.width() / 220.0;
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * k;
    p.rect(rect, 48.0 * k, rgb(0x3B5BDB), Stroke::NONE, StrokeKind::Inside);
    let nib = vec![at(110.0, 52.0), at(142.0, 108.0), at(128.0, 144.0), at(92.0, 144.0), at(78.0, 108.0)];
    p.add(egui::Shape::convex_polygon(nib, Color32::WHITE, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(at(92.0, 150.0), at(128.0, 159.0)), 4.5 * k, Color32::WHITE);
    p.line_segment([at(110.0, 54.0), at(110.0, 104.0)], Stroke::new(4.5 * k, rgb(0x2E4AC4)));
    p.circle_filled(at(110.0, 108.0), 7.0 * k, rgb(0x2E4AC4));
}

/// Shown until a screen is written; keeps `sym` in use from the start.
pub const PLACEHOLDER_ICON: &str = sym::Description;
