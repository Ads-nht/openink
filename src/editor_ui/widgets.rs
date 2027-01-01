//! Openink's small controls (ui/BarControls.kt, ui/OiComponents.kt) and the popups that hold them.

use crate::theme::{self, Colors, Weight};
use crate::sym;
use eframe::egui::{
    self, Align2, Area, Color32, Frame, Id, LayerId, Margin, Mesh, Order, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

/// Where a popup goes.
#[derive(Clone, Copy)]
pub enum Place {
    /// Under the anchor, left edges aligned.
    Below(Rect),
    /// Under the anchor, right edges aligned.
    BelowRight(Rect),
    Above(Rect),
    AboveLeft(Rect),
    Centre,
}

/// An area over everything. A click beside it (returned as true) should close it; the paper never
/// sees that click or a pen that goes down on the popup.
pub fn popup(ctx: &egui::Context, name: &str, place: Place, scrim: Option<Color32>, add: impl FnOnce(&mut Ui)) -> bool {
    let window = ctx.content_rect();
    let back = Id::unique((name, "back"));
    let outside = Area::new(back)
        .order(Order::Foreground)
        .movable(false)
        .fixed_pos(window.min)
        .show(ctx, |ui| {
            let (rect, response) = ui.allocate_exact_size(window.size(), Sense::click());
            if let Some(color) = scrim {
                ui.painter().rect_filled(rect, 0.0, color);
            }
            response.clicked()
        })
        .inner;
    let (pivot, at) = match place {
        Place::Below(a) => (Align2::LEFT_TOP, a.left_bottom() + vec2(0.0, 12.0)),
        Place::BelowRight(a) => (Align2::RIGHT_TOP, a.right_bottom() + vec2(0.0, 14.0)),
        Place::Above(a) => (Align2::CENTER_BOTTOM, a.center_top() - vec2(0.0, 8.0)),
        Place::AboveLeft(a) => (Align2::LEFT_BOTTOM, a.left_top() - vec2(0.0, 8.0)),
        Place::Centre => (Align2::CENTER_CENTER, window.center()),
    };
    let front = Id::unique(name);
    // Without a default size egui would cap tall cards at 400.
    Area::new(front)
        .order(Order::Foreground)
        .movable(false)
        .fade_in(false)
        .default_size(window.size())
        .pivot(pivot)
        .fixed_pos(at)
        .constrain_to(window.shrink(8.0))
        .show(ctx, add);
    ctx.move_to_top(LayerId::new(Order::Foreground, back));
    ctx.move_to_top(LayerId::new(Order::Foreground, front));
    outside
}

/// The card surface of floating bars, menus and dialogs.
pub fn surface(c: &Colors, radius: f32, elevation: f32, margin: Margin) -> Frame {
    Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.outline))
        .corner_radius(radius)
        .shadow(theme::shadow(elevation))
        .inner_margin(margin)
}

/// A menu card of a fixed width.
pub fn menu(ui: &mut Ui, c: &Colors, width: f32, add: impl FnOnce(&mut Ui)) {
    surface(c, 20.0, 16.0, Margin::same(8)).show(ui, |ui| {
        ui.set_width(width - 18.0);
        ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
        add(ui);
    });
}

/// A settings card: 360 wide with a title row. Returns true when its × was clicked.
pub fn card(ui: &mut Ui, c: &Colors, symbol: &str, title: &str, add: impl FnOnce(&mut Ui)) -> bool {
    let mut close = false;
    let margin = Margin { left: 20, right: 20, top: 18, bottom: 20 };
    surface(c, 24.0, 18.0, margin).show(ui, |ui| {
        ui.set_width(318.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 14.0);
        close = card_header(ui, c, symbol, title);
        let height = ui.ctx().content_rect().height() - 24.0 - 96.0;
        // Without the minimum it keeps its old height when there is more to show.
        egui::ScrollArea::vertical().max_height(height).min_scrolled_height(height).show(ui, |ui| {
            ui.set_width(318.0);
            add(ui);
        });
    });
    close
}

pub fn card_header(ui: &mut Ui, c: &Colors, symbol: &str, title: &str) -> bool {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let badge = Rect::from_min_size(row.min + vec2(0.0, 1.0), Vec2::splat(32.0));
    ui.painter().rect_filled(badge, 10.0, c.primary_soft);
    theme::icon(ui.painter(), badge.center(), symbol, 18.0, c.on_primary_soft, false);
    let at = pos2(badge.right() + 10.0, row.center().y);
    theme::text(ui.painter(), at, Align2::LEFT_CENTER, title, Weight::DisplaySemiBold.at(17.0), c.text, row.width() - 90.0);
    let close = Rect::from_center_size(pos2(row.right() - 17.0, row.center().y), Vec2::splat(34.0));
    let response = ui.interact(close, ui.scope_id().with("close"), Sense::click());
    ui.painter().circle_filled(close.center(), 17.0, if response.hovered() { c.outline } else { c.field });
    theme::icon(ui.painter(), close.center(), sym::Close, 18.0, c.text_muted, false);
    response.on_hover_text(crate::lang::t("Close")).clicked()
}

/// A thin ring that shows what a click would hit, for things that are already filled.
pub fn hover_ring(p: &Painter, rect: Rect, radius: f32, c: &Colors, response: &Response) {
    if response.hovered() {
        p.rect_stroke(rect, radius, Stroke::new(1.0, c.text_faint), StrokeKind::Inside);
    }
}

/// Soft fill and ring when picked, a field fill under the pointer.
pub fn choice_background(p: &Painter, rect: Rect, radius: f32, c: &Colors, on: bool, response: &Response, rest: Color32) {
    if on {
        p.rect(rect, radius, c.primary_soft, Stroke::new(1.0, c.primary), StrokeKind::Inside);
    } else {
        p.rect_filled(rect, radius, rest);
    }
    if response.hovered() && !on {
        let hover = if rest == c.field { c.outline } else { c.field };
        p.rect_filled(rect, radius, hover);
    }
}

pub fn divider(ui: &mut Ui, c: &Colors, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(3.0, height), Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), Stroke::new(1.0, c.outline));
}

/// A round button with an icon; `rest` is its fill when not picked.
pub fn circle_button(ui: &mut Ui, c: &Colors, size: f32, symbol: &str, icon: f32, on: bool, rest: Color32, tip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    choice_background(ui.painter(), rect, size / 2.0, c, on, &response, rest);
    let color = if on { c.on_primary_soft } else { c.text_muted };
    theme::icon(ui.painter(), rect.center(), symbol, icon, color, false);
    response.on_hover_text(tip)
}

/// A 32-high pill: an icon painted by `icon`, a label, and maybe a chevron.
pub fn pill(ui: &mut Ui, c: &Colors, icon_width: f32, label: &str, chevron: bool, enabled: bool, icon: impl FnOnce(&Painter, Pos2, Color32)) -> Response {
    let color = if enabled { c.text } else { c.text_faint };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), Weight::Medium.at(12.5), color);
    let width = 10.0 + icon_width + 6.0 + galley.size().x + if chevron { 22.0 } else { 0.0 } + 12.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 32.0), sense);
    ui.painter().rect_filled(rect, 16.0, if enabled && response.hovered() { c.outline } else { c.field });
    let y = rect.center().y;
    icon(ui.painter(), pos2(rect.left() + 10.0 + icon_width / 2.0, y), color);
    let x = rect.left() + 16.0 + icon_width;
    ui.painter().galley(pos2(x, y - galley.size().y / 2.0), galley, color);
    if chevron {
        theme::icon(ui.painter(), pos2(rect.right() - 16.0, y), sym::ExpandMore, 16.0, c.text_muted, false);
    }
    response
}

/// Two or more words in one pill, one of them picked.
pub fn segmented(ui: &mut Ui, c: &Colors, labels: &[&str], picked: usize) -> Option<usize> {
    let fonts: Vec<_> = (0..labels.len()).map(|i| if i == picked { Weight::SemiBold } else { Weight::Medium }.at(12.5)).collect();
    let widths: Vec<f32> =
        labels.iter().zip(&fonts).map(|(l, f)| ui.painter().layout_no_wrap((*l).to_owned(), f.clone(), c.text).size().x + 24.0).collect();
    let total = widths.iter().sum::<f32>() + 6.0 + 2.0 * (labels.len() - 1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 32.0), Sense::hover());
    ui.painter().rect_filled(rect, 16.0, c.field);
    let mut x = rect.left() + 3.0;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let part = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(widths[i], 26.0));
        x += widths[i] + 2.0;
        let response = ui.interact(part, ui.scope_id().with((*label, "segment")), Sense::click());
        if i == picked {
            ui.painter().rect_filled(part, 13.0, c.primary_soft);
        } else if response.hovered() {
            ui.painter().rect_filled(part, 13.0, c.outline);
        }
        let color = if i == picked { c.on_primary_soft } else { c.text_muted };
        ui.painter().text(part.center(), Align2::CENTER_CENTER, label, fonts[i].clone(), color);
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Openink's slider over 0..=1. `bool`: the user let go, so the value is final.
pub fn slider(ui: &mut Ui, c: &Colors, width: f32, position: &mut f32) -> (Response, bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click_and_drag());
    let (from, to) = (rect.left() + 8.0, rect.right() - 8.0);
    if let Some(p) = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on() || response.clicked()) {
        *position = ((p.x - from) / (to - from)).clamp(0.0, 1.0);
    }
    let y = rect.center().y;
    let x = from + (to - from) * position.clamp(0.0, 1.0);
    let track = |a: f32, b: f32| Rect::from_min_max(pos2(a - 2.0, y - 2.0), pos2(b + 2.0, y + 2.0));
    ui.painter().rect_filled(track(from, to), 2.0, c.field);
    ui.painter().rect_filled(track(from, x), 2.0, c.primary);
    let grow = if response.hovered() || response.dragged() { 1.0 } else { 0.0 };
    ui.painter().circle_filled(pos2(x, y), 10.0 + grow, c.card);
    ui.painter().circle_filled(pos2(x, y), 8.0 + grow, c.primary);
    let done = response.drag_stopped() || response.clicked();
    (response, done)
}

/// − slider +, for a whole number.
pub fn step_slider(ui: &mut Ui, c: &Colors, value: &mut i32, min: i32, max: i32, step: i32, less: &str, more: &str) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        if circle_button(ui, c, 32.0, sym::Remove, 16.0, false, c.field, less).clicked() {
            *value = (*value - step).max(min);
        }
        let mut position = (*value - min) as f32 / (max - min) as f32;
        let (response, _) = slider(ui, c, ui.available_width() - 40.0, &mut position);
        if response.is_pointer_button_down_on() || response.clicked() {
            *value = min + (position * (max - min) as f32 / step as f32).round() as i32 * step;
        }
        if circle_button(ui, c, 32.0, sym::Add, 16.0, false, c.field, more).clicked() {
            *value = (*value + step).min(max);
        }
    });
    *value != before
}

/// − slider + for a width in points; the slider is quadratic, so thin widths have room.
pub fn width_slider(ui: &mut Ui, c: &Colors, slider_width: f32, width: &mut f32, (min, max, step): (f32, f32, f32)) -> bool {
    let snap = |w: f32| ((w / step).round() * step).clamp(min, max);
    if circle_button(ui, c, 32.0, sym::Remove, 16.0, false, c.field, crate::lang::t("Thinner")).clicked() {
        *width = snap(((*width / step - 0.01).ceil() - 1.0) * step);
    }
    let mut position = ((*width - min) / (max - min)).max(0.0).sqrt();
    let (response, done) = slider(ui, c, slider_width, &mut position);
    if response.is_pointer_button_down_on() || response.clicked() {
        *width = snap(min + (max - min) * position * position);
    }
    let mut finished = done;
    if circle_button(ui, c, 32.0, sym::Add, 16.0, false, c.field, crate::lang::t("Thicker")).clicked() {
        *width = snap(((*width / step + 0.01).floor() + 1.0) * step);
        finished = true;
    }
    finished
}

/// "1.35 pt": up to two decimals, no trailing zeros.
pub fn points(width: f32) -> String {
    let s = format!("{width:.2}");
    format!("{} pt", s.trim_end_matches('0').trim_end_matches('.'))
}

/// A label at the left and the value in a small pill at the right.
pub fn label_row(ui: &mut Ui, c: &Colors, label: &str, value: Option<&str>) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(row.left_center(), Align2::LEFT_CENTER, label, Weight::SemiBold.at(13.5), c.text);
    if let Some(v) = value {
        let galley = ui.painter().layout_no_wrap(v.to_owned(), Weight::SemiBold.at(12.0), c.text);
        let pill = Rect::from_min_max(pos2(row.right() - galley.size().x - 20.0, row.top()), row.max);
        ui.painter().rect_filled(pill, 13.0, c.field);
        ui.painter().galley(pill.center() - galley.size() / 2.0, galley, c.text);
    }
}

pub fn hint(ui: &mut Ui, c: &Colors, text: &str) {
    ui.label(egui::RichText::new(text).font(Weight::Normal.at(12.0)).color(c.text_muted));
}

pub fn card_divider(ui: &mut Ui, c: &Colors) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, c.outline);
}

/// A tile that is picked or not; `paint` draws its content in the given colour.
pub fn tile(ui: &mut Ui, c: &Colors, size: Vec2, radius: f32, on: bool, paint: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    choice_background(ui.painter(), rect, radius, c, on, &response, c.field);
    paint(ui.painter(), rect, if on { c.on_primary_soft } else { c.text });
    response
}

/// Title and one line under it, centred in a tile.
pub fn title_tile(ui: &mut Ui, c: &Colors, width: f32, on: bool, title: &str, sub: &str) -> Response {
    let muted = c.text_muted;
    tile(ui, c, vec2(width, 56.0), 14.0, on, |p, r, color| {
        p.text(r.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, title, Weight::SemiBold.at(13.0), color);
        p.text(r.center() + vec2(0.0, 10.0), Align2::CENTER_CENTER, sub, Weight::Normal.at(11.0), muted);
    })
}

/// Title, maybe a line under it, and the 44×26 switch. The whole row toggles.
pub fn switch_row(ui: &mut Ui, c: &Colors, title: &str, sub: &str, on: &mut bool) {
    let text_width = ui.available_width() - 56.0;
    let under = ui.painter().layout(sub.to_owned(), Weight::Normal.at(11.5), c.text_muted, text_width);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 + under.size().y), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    if response.hovered() {
        ui.painter().rect_filled(rect.expand2(vec2(8.0, 2.0)), 12.0, c.field);
    }
    theme::text(ui.painter(), rect.min + vec2(0.0, 1.0), Align2::LEFT_TOP, title, Weight::Medium.at(13.5), c.text, text_width);
    ui.painter().galley(rect.min + vec2(0.0, 20.0), under, c.text_muted);
    let track = Rect::from_min_size(pos2(rect.right() - 44.0, rect.center().y - 13.0), vec2(44.0, 26.0));
    if *on {
        ui.painter().rect_filled(track, 13.0, c.primary);
        ui.painter().circle_filled(pos2(track.right() - 13.0, track.center().y), 10.0, c.on_primary);
    } else {
        ui.painter().rect(track, 13.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        ui.painter().circle_filled(pos2(track.left() + 13.0, track.center().y), 10.0, c.text_muted);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
}

/// A full-width button of a card or dialog.
pub fn button(ui: &mut Ui, c: &Colors, width: f32, kind: ButtonKind, symbol: Option<&str>, label: &str, enabled: bool) -> Response {
    let (height, radius) = if kind == ButtonKind::Primary { (44.0, 22.0) } else { (40.0, 14.0) };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let hovered = enabled && response.hovered();
    let (fill, color) = match kind {
        ButtonKind::Primary => (c.primary, c.on_primary),
        ButtonKind::Secondary => (if hovered { c.outline } else { c.field }, c.text),
        ButtonKind::Danger => (if hovered { c.outline } else { c.field }, c.danger),
    };
    let color = if enabled { color } else { c.text_faint };
    ui.painter().rect_filled(rect, radius, fill);
    if kind == ButtonKind::Primary {
        hover_ring(ui.painter(), rect, radius, c, &response);
    }
    let galley = ui.painter().layout_no_wrap(label.to_owned(), Weight::SemiBold.at(13.0), color);
    let icon = if symbol.is_some() { 26.0 } else { 0.0 };
    let left = rect.center().x - (galley.size().x + icon) / 2.0;
    if let Some(s) = symbol {
        theme::icon(ui.painter(), pos2(left + 9.0, rect.center().y), s, 18.0, color, false);
    }
    ui.painter().galley(pos2(left + icon, rect.center().y - galley.size().y / 2.0), galley, color);
    response
}

/// One line of a menu: something painted at the left, a label and a hint under it.
pub fn menu_row(ui: &mut Ui, c: &Colors, height: f32, on: bool, label: &str, sub: &str, left: f32, paint: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if on {
        ui.painter().rect_filled(rect, 12.0, c.primary_soft);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 12.0, c.field);
    }
    let color = if on { c.on_primary_soft } else { c.text };
    let icon = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top()), vec2(left, height));
    paint(ui.painter(), icon, color);
    let x = icon.right() + 12.0;
    let room = rect.right() - x - 8.0;
    if sub.is_empty() {
        theme::text(ui.painter(), pos2(x, rect.center().y), Align2::LEFT_CENTER, label, Weight::Medium.at(14.0), color, room);
    } else {
        theme::text(ui.painter(), pos2(x, rect.center().y - 8.0), Align2::LEFT_CENTER, label, Weight::Medium.at(14.5), color, room);
        theme::text(ui.painter(), pos2(x, rect.center().y + 10.0), Align2::LEFT_CENTER, sub, Weight::Normal.at(11.5), c.text_muted, room);
    }
    response
}

pub fn menu_label(ui: &mut Ui, c: &Colors, text: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(row.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, text, Weight::SemiBold.at(12.0), c.text_faint);
}

/// A band of colour between rounded ends, going through `colors` from left to right.
pub fn gradient(p: &Painter, rect: Rect, colors: &[Color32]) {
    let r = rect.height() / 2.0;
    let (first, last) = (colors[0], colors[colors.len() - 1]);
    p.circle_filled(pos2(rect.left() + r, rect.center().y), r, first);
    p.circle_filled(pos2(rect.right() - r, rect.center().y), r, last);
    let mut mesh = Mesh::default();
    let inner = rect.shrink2(vec2(r, 0.0));
    for (i, color) in colors.iter().enumerate() {
        let x = inner.left() + inner.width() * i as f32 / (colors.len() - 1) as f32;
        mesh.colored_vertex(pos2(x, inner.top()), *color);
        mesh.colored_vertex(pos2(x, inner.bottom()), *color);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// A rainbow ring, hues running clockwise from 3 o'clock.
pub fn rainbow(p: &Painter, at: Pos2, outer: f32, inner: f32) {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let turn = i as f32 / STEPS as f32;
        let dir = Vec2::angled(turn * std::f32::consts::TAU);
        let color = theme::hsv(turn % 1.0, 1.0, 1.0);
        mesh.colored_vertex(at + dir * outer, color);
        mesh.colored_vertex(at + dir * inner, color);
        if i > 0 {
            let k = 2 * i;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.circle_stroke(at, outer, Stroke::new(0.6, Color32::from_black_alpha(40)));
}
