//! Openink's buttons, fields and menu rows (ui/OiComponents.kt).

use crate::sym;
use crate::theme::{self, Colors, Weight, icon, text};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Painter, Pos2, Rect, Response, RichText, Sense, Shadow, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use std::fmt::Debug;
use std::hash::Hash;

pub const DELETE_RED: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
pub const BADGE: Color32 = Color32::from_rgba_premultiplied(16, 17, 21, 0xCC);

/// A clickable area. `key` must be different for every one on screen.
pub fn hit(ui: &Ui, rect: Rect, key: impl Hash + Debug) -> Response {
    ui.interact(rect, egui::Id::unique(key), Sense::click())
}

/// The veil that marks what the ring is over (there is no mouse arrow to say so).
pub fn hover_veil(p: &Painter, rect: Rect, radius: f32, c: &Colors, response: &Response) {
    if response.hovered() {
        let strength = if response.is_pointer_button_down_on() { 0.13 } else { 0.08 };
        p.rect_filled(rect, radius, c.text.gamma_multiply(strength));
    }
}

/// A coloured ring round a hovered card.
pub fn hover_ring(p: &Painter, rect: Rect, radius: f32, c: &Colors, over: bool) {
    if over {
        p.rect_stroke(rect, radius, Stroke::new(2.0, c.primary.gamma_multiply(0.75)), StrokeKind::Inside);
    }
}

pub fn shadow(p: &Painter, rect: Rect, radius: f32, blur: u8, color: Color32) {
    let shadow = Shadow { offset: [0, (blur / 4) as i8], blur, spread: 0, color };
    p.add(shadow.as_shape(rect, CornerRadius::same(radius as u8)));
}

pub fn text_width(p: &Painter, s: &str, font: FontId) -> f32 {
    p.layout_no_wrap(s.to_owned(), font, Color32::WHITE).size().x
}

/// A sentence that names a ⋮ or ⋯ button: Inter has no such glyph, so it comes from the icons.
pub fn with_marks(s: &str, font: FontId, color: Color32) -> egui::text::LayoutJob {
    let symbols = FontId::new(font.size + 2.0, egui::FontFamily::Name("sym".into()));
    let mut job = egui::text::LayoutJob::default();
    let mut put = |part: &str, font_id: FontId| {
        let format = egui::TextFormat { font_id, color, valign: Align::Center, ..Default::default() };
        job.append(part, 0.0, format);
    };
    let mut from = 0;
    for (at, mark) in s.char_indices().filter(|(_, c)| matches!(c, '⋮' | '⋯')) {
        put(&s[from..at], font.clone());
        put(if mark == '⋮' { sym::MoreVert } else { sym::MoreHoriz }, symbols.clone());
        from = at + mark.len_utf8();
    }
    put(&s[from..], font.clone());
    job
}

/// Upper-case section label with wide letters.
pub fn caps(p: &Painter, at: Pos2, anchor: Align2, s: &str, size: f32, color: Color32) -> Rect {
    let format = egui::TextFormat { font_id: Weight::SemiBold.at(size), extra_letter_spacing: size * 0.08, color, ..Default::default() };
    let galley = p.layout_job(egui::text::LayoutJob::single_section(s.to_owned(), format));
    let rect = anchor.anchor_size(at, galley.size());
    p.galley(rect.min, galley, color);
    rect
}

/// The outline of a rounded rectangle, clockwise.
pub fn rounded_points(r: Rect, radius: f32) -> Vec<Pos2> {
    use std::f32::consts::FRAC_PI_2;
    let corners = [
        (pos2(r.right() - radius, r.top() + radius), 3.0),
        (pos2(r.right() - radius, r.bottom() - radius), 0.0),
        (pos2(r.left() + radius, r.bottom() - radius), 1.0),
        (pos2(r.left() + radius, r.top() + radius), 2.0),
    ];
    corners
        .iter()
        .flat_map(|&(centre, quarter)| {
            (0..=8).map(move |k| {
                let a = (quarter + k as f32 / 8.0) * FRAC_PI_2;
                centre + vec2(a.cos(), a.sin()) * radius
            })
        })
        .collect()
}

pub fn dashed(p: &Painter, rect: Rect, radius: f32, color: Color32) {
    let mut points = rounded_points(rect.shrink(0.75), radius);
    points.push(points[0]);
    p.extend(Shape::dashed_line(&points, Stroke::new(1.5, color), 6.0, 5.0));
}

/// A round button with one icon.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(ui: &Ui, rect: Rect, key: impl Hash + Debug, c: &Colors, symbol: &str, size: f32, tint: Color32, bg: Color32, tip: &str) -> Response {
    let response = hit(ui, rect, key);
    let p = ui.painter();
    let radius = rect.height() / 2.0;
    p.rect_filled(rect, radius, bg);
    hover_veil(p, rect, radius, c, &response);
    icon(p, rect.center(), symbol, size, tint, false);
    response.on_hover_text(tip)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
    Text,
    Danger,
}

/// A text pill, 46 high.
pub fn button(ui: &mut Ui, c: &Colors, label: &str, symbol: Option<&str>, kind: Kind, enabled: bool) -> Response {
    let (mut bg, mut fg) = match kind {
        Kind::Primary => (c.primary, c.on_primary),
        Kind::Secondary => (c.field, c.text),
        Kind::Text => (Color32::TRANSPARENT, c.primary),
        Kind::Danger => (DELETE_RED, Color32::WHITE),
    };
    if !enabled {
        fg = c.text_faint;
        if kind != Kind::Text {
            bg = c.field;
        }
    }
    let (left, extra) = if symbol.is_some() { (16.0, 28.0) } else { (22.0, 0.0) };
    let width = left + extra + text_width(ui.painter(), label, theme::button()) + 22.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 46.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    p.rect_filled(rect, 23.0, bg);
    if enabled {
        hover_veil(p, rect, 23.0, c, &response);
    }
    if let Some(s) = symbol {
        icon(p, pos2(rect.left() + left + 10.0, rect.center().y), s, 20.0, fg, false);
    }
    text(p, pos2(rect.left() + left + extra, rect.center().y), Align2::LEFT_CENTER, label, theme::button(), fg, f32::INFINITY);
    response
}

/// A small text link such as crate::lang::t("See all ›"), ending at `right`.
pub fn link(ui: &Ui, right: Pos2, key: impl Hash + Debug, c: &Colors, label: &str, chevron: bool) -> Response {
    let font = Weight::SemiBold.at(13.5);
    let icon_room = if chevron { 18.0 } else { 0.0 };
    let width = text_width(ui.painter(), label, font.clone()) + icon_room + 8.0;
    let rect = Rect::from_min_max(pos2(right.x - width, right.y - 13.0), pos2(right.x, right.y + 13.0));
    let response = hit(ui, rect, key);
    let p = ui.painter();
    hover_veil(p, rect, 8.0, c, &response);
    text(p, pos2(rect.left() + 4.0, right.y), Align2::LEFT_CENTER, label, font, c.primary, f32::INFINITY);
    if chevron {
        icon(p, pos2(rect.right() - 12.0, right.y), sym::ChevronRight, 18.0, c.primary, false);
    }
    response
}

/// A chip, 34 high. Returns its response; `dot` is a tag colour, `close` adds a cross.
pub fn chip(ui: &mut Ui, c: &Colors, label: &str, dot: Option<Color32>, selected: bool, close: bool) -> Response {
    let font = if selected { Weight::SemiBold.at(13.0) } else { theme::count() };
    let check = selected && dot.is_none() && !close;
    let lead = if dot.is_some() { 12.0 + 9.0 + 7.0 } else if check { 12.0 + 16.0 + 7.0 } else { 14.0 };
    let tail = if close { 7.0 + 16.0 } else { 0.0 };
    let width = lead + text_width(ui.painter(), label, font.clone()) + tail + 14.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    let p = ui.painter();
    let fg = if selected { c.on_primary_soft } else { c.text };
    if selected {
        p.rect_filled(rect, 17.0, c.primary_soft);
    } else {
        p.rect_stroke(rect, 17.0, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    }
    hover_veil(p, rect, 17.0, c, &response);
    let y = rect.center().y;
    if let Some(color) = dot {
        p.circle_filled(pos2(rect.left() + 16.5, y), 4.5, color);
    } else if check {
        icon(p, pos2(rect.left() + 20.0, y), sym::Check, 16.0, fg, false);
    }
    text(p, pos2(rect.left() + lead, y), Align2::LEFT_CENTER, label, font, fg, f32::INFINITY);
    if close {
        icon(p, pos2(rect.right() - 22.0, y), sym::Close, 16.0, fg, false);
    }
    response
}

/// Options side by side in one pill; returns the index clicked.
pub fn segmented(ui: &mut Ui, c: &Colors, height: f32, options: &[(Option<&str>, &str)], selected: usize) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(rect, height / 2.0, c.field);
    let n = options.len() as f32;
    let width = (rect.width() - 8.0 - 4.0 * (n - 1.0)) / n;
    let mut picked = None;
    for (i, (symbol, label)) in options.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + vec2(4.0 + i as f32 * (width + 4.0), 4.0), vec2(width, height - 8.0));
        let response = hit(ui, r, ("segment", *label));
        let on = i == selected;
        let p = ui.painter();
        let radius = r.height() / 2.0;
        if on {
            p.rect_filled(r, radius, c.primary_soft);
        }
        hover_veil(p, r, radius, c, &response);
        let font = if on { theme::button() } else { Weight::Medium.at(14.5) };
        let fg = if on { c.on_primary_soft } else { c.text };
        let lead = if symbol.is_some() { 26.0 } else { 0.0 };
        let x = r.center().x - (lead + text_width(p, label, font.clone())) / 2.0;
        if let Some(s) = symbol {
            icon(p, pos2(x + 10.0, r.center().y), s, 20.0, if on { fg } else { c.text_muted }, on);
        }
        text(p, pos2(x + lead, r.center().y), Align2::LEFT_CENTER, label, font, fg, f32::INFINITY);
        if response.clicked() {
            picked = Some(i);
        }
    }
    picked
}

/// The 44×26 switch.
pub fn switch(ui: &mut Ui, c: &Colors, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(44.0, 26.0), Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 13.0, c.primary);
        p.circle_filled(pos2(rect.right() - 13.0, rect.center().y), 10.0, c.on_primary);
    } else {
        p.rect(rect, 13.0, c.field, Stroke::new(1.5, c.outline), StrokeKind::Inside);
        p.circle_filled(pos2(rect.left() + 13.0, rect.center().y), 9.0, c.text_muted);
    }
    hover_veil(p, rect, 13.0, c, &response);
    response
}

pub struct FieldLook<'a> {
    pub hint: &'a str,
    pub font: FontId,
    pub radius: f32,
    /// Icon in front, and its colour.
    pub icon: Option<(&'a str, Color32, bool)>,
    /// Take the keyboard and select everything (on the first frame of a dialog).
    pub take_focus: bool,
}

/// A text field filling `rect`. True: Enter was pressed in it.
pub fn text_field(ui: &mut Ui, rect: Rect, key: &str, c: &Colors, value: &mut String, look: FieldLook) -> bool {
    let id = egui::Id::unique(key);
    let focused = ui.memory(|m| m.has_focus(id));
    let whole = ui.interact(rect, id.with("area"), Sense::click());
    ui.painter().rect_filled(rect, look.radius, c.field);
    hover_veil(ui.painter(), rect, look.radius, c, &whole);
    if focused {
        ui.painter().rect_stroke(rect, look.radius, Stroke::new(2.0, c.primary), StrokeKind::Inside);
    }
    let mut left = rect.left() + 14.0;
    if let Some((symbol, tint, filled)) = look.icon {
        icon(ui.painter(), pos2(left + 11.0, rect.center().y), symbol, 22.0, tint, filled);
        left += 22.0 + 10.0;
    }
    let right = rect.right() - if value.is_empty() { 10.0 } else { 46.0 };
    let line = Rect::from_min_max(pos2(left, rect.center().y - 11.0), pos2(right, rect.center().y + 11.0));
    // A child that takes no room of its own: the field's place was allocated by the caller.
    let mut inner = ui.new_child(UiBuilder::new().max_rect(line));
    let output = egui::TextEdit::singleline(value)
        .id(id)
        .frame(Frame::NONE)
        .margin(0.0)
        .desired_width(line.width())
        .font(look.font.clone())
        .text_color(c.text)
        .hint_text(RichText::new(look.hint).font(theme::body()).color(c.text_faint))
        .show(&mut inner);
    if look.take_focus {
        output.response.response.request_focus();
        let mut state = output.state;
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(value.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), id);
    } else if whole.clicked() {
        output.response.response.request_focus();
    }
    let entered = output.response.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if !value.is_empty() {
        let r = Rect::from_center_size(pos2(rect.right() - 27.0, rect.center().y), Vec2::splat(34.0));
        let clear = hit(ui, r, (key, "clear"));
        hover_veil(ui.painter(), r, 17.0, c, &clear);
        icon(ui.painter(), r.center(), sym::Cancel, 22.0, c.text_faint, true);
        if clear.on_hover_text(crate::lang::t("Clear")).clicked() {
            value.clear();
            output.response.response.request_focus();
        }
    }
    entered
}

/// The popup that opens when `button` is clicked.
pub fn menu(button: &Response, c: &Colors, width: f32, add: impl FnOnce(&mut Ui)) {
    let frame = Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.outline))
        .corner_radius(20)
        .inner_margin(8)
        .shadow(Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(90) });
    egui::Popup::menu(button).frame(frame).gap(6.0).show(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.with_layout(Layout::top_down(Align::Min), add);
    });
}

#[derive(Default)]
pub struct Item<'a> {
    pub label: &'a str,
    pub icon: Option<&'a str>,
    pub icon_color: Option<Color32>,
    pub icon_filled: bool,
    /// Tile colour behind the icon.
    pub tile: Option<Color32>,
    pub description: Option<&'a str>,
    pub selected: bool,
    pub danger: bool,
    /// Extra room on the left (folder trees).
    pub indent: f32,
}

pub fn menu_item(ui: &mut Ui, c: &Colors, item: Item) -> bool {
    let height = if item.tile.is_some() { 60.0 } else if item.description.is_some() { 54.0 } else { 42.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let p = ui.painter();
    if item.selected {
        p.rect_filled(rect, 12.0, c.primary_soft);
    }
    hover_veil(p, rect, 12.0, c, &response);
    let fg = if item.danger { c.danger } else if item.selected { c.on_primary_soft } else { c.text };
    let tint = item.icon_color.unwrap_or(if item.danger || item.selected { fg } else { c.text_muted });
    let mut x = rect.left() + 12.0 + item.indent;
    let y = rect.center().y;
    if let Some(s) = item.icon {
        if let Some(tile) = item.tile {
            let r = Rect::from_min_size(pos2(x, y - 20.0), Vec2::splat(40.0));
            p.rect_filled(r, 12.0, tile);
            icon(p, r.center(), s, 22.0, tint, item.icon_filled);
            x += 52.0;
        } else {
            icon(p, pos2(x + 10.0, y), s, 20.0, tint, item.icon_filled);
            x += 32.0;
        }
    }
    let font = if item.selected || item.description.is_some() { theme::button() } else { Weight::Medium.at(14.5) };
    let room = rect.right() - x - if item.selected { 36.0 } else { 8.0 };
    if let Some(d) = item.description {
        text(p, pos2(x, y - 9.0), Align2::LEFT_CENTER, item.label, font, fg, room);
        text(p, pos2(x, y + 10.0), Align2::LEFT_CENTER, d, theme::meta(), c.text_muted, room);
    } else {
        text(p, pos2(x, y), Align2::LEFT_CENTER, item.label, font, fg, room);
    }
    if item.selected {
        icon(p, pos2(rect.right() - 22.0, y), sym::Check, 20.0, fg, false);
    }
    response.clicked()
}

pub fn menu_divider(ui: &mut Ui, c: &Colors) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, c.outline));
}

pub fn menu_label(ui: &mut Ui, c: &Colors, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    caps(ui.painter(), rect.min + vec2(12.0, 6.0), Align2::LEFT_TOP, label, 12.0, c.text_faint);
}

/// The six folder colours as dots. Returns the one clicked.
pub fn swatches(ui: &mut Ui, c: &Colors, colors: &[[u8; 4]], picked: Option<[u8; 4]>, size: f32) -> Option<[u8; 4]> {
    let mut clicked = None;
    for &rgba in colors {
        let color = super::color(rgba);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let p = ui.painter();
        let selected = picked == Some(rgba);
        p.circle_filled(rect.center(), size / 2.0, color);
        if selected {
            p.circle_stroke(rect.center(), size / 2.0 - 1.0, Stroke::new(2.0, c.text));
            let light = 0.299 * rgba[0] as f32 + 0.587 * rgba[1] as f32 + 0.114 * rgba[2] as f32 > 153.0;
            let mark = if light { Color32::from_rgb(0x14, 0x15, 0x1A) } else { Color32::WHITE };
            icon(p, rect.center(), sym::Check, size * 0.66, mark, false);
        }
        if response.hovered() {
            p.circle_stroke(rect.center(), size / 2.0 + 2.0, Stroke::new(1.5, c.text_muted));
        }
        if response.clicked() {
            clicked = Some(rgba);
        }
    }
    clicked
}
