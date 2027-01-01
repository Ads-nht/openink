//! Colour swatches, palette editing and the colour picker dialog (ui/ColorPicker.kt).

use super::settings_bar::marker;
use super::widgets::{self, Place};
use super::{EditorUi, opaque};
use crate::canvas::{Canvas, INK_DARK, INK_LIGHT, Tool, Tools};
use crate::ink::Rgba;
use crate::theme::{self, Colors, Weight};
use crate::{Cx, sym};
use eframe::egui::{self, Align, Color32, Mesh, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2};

const MAX_COLOURS: usize = 8;

#[derive(Clone, Copy, PartialEq)]
enum Target {
    /// Just use the colour with the current tool.
    Use,
    /// Recolour what the lasso has.
    Selection,
    Replace(usize),
    Add,
}

pub struct Picker {
    target: Target,
    dark: bool,
    old: Color32,
    hue: f32,
    saturation: f32,
    value: f32,
    hex: String,
}

impl Picker {
    fn new(target: Target, dark: bool, old: Color32) -> Picker {
        let (hue, saturation, value) = to_hsv(old);
        Picker { target, dark, old, hue, saturation, value, hex: hex(old) }
    }

    fn colour(&self) -> Color32 {
        theme::hsv(self.hue, self.saturation, self.value)
    }
}

fn to_hsv(c: Color32) -> (f32, f32, f32) {
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (hue / 6.0, if max == 0.0 { 0.0 } else { d / max }, max)
}

fn hex(c: Color32) -> String {
    format!("{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// The swatches for this kind of paper.
pub fn palette(t: &mut Tools, dark: bool) -> &mut Vec<Rgba> {
    if dark { &mut t.palette_dark } else { &mut t.palette_light }
}

/// The current tool's colour, without the highlighter's transparency.
pub fn tool_colour(t: &Tools) -> Color32 {
    opaque(if t.tool == Tool::Highlighter { t.highlighter_color } else { t.pens[t.pen as usize].color })
}

fn set_tool_colour(t: &mut Tools, colour: Rgba) {
    if t.tool == Tool::Highlighter {
        t.highlighter_color = marker(colour);
    } else {
        t.pen_settings().color = colour;
    }
}

fn same(a: Rgba, b: Color32) -> bool {
    a[..3] == [b.r(), b.g(), b.b()]
}

/// One swatch: a dot, ringed when picked. `size` is what can be clicked.
pub fn swatch(ui: &mut egui::Ui, c: &Colors, size: f32, colour: Color32, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    if on {
        p.circle(rect.center(), size / 2.0 - 0.75, c.primary_soft, Stroke::new(1.5, c.primary));
        p.circle(rect.center(), size * 0.34, colour, Stroke::new(1.5, Color32::WHITE));
    } else {
        if response.hovered() {
            p.circle_filled(rect.center(), size / 2.0, c.field);
        }
        let light = 0.299 * colour.r() as f32 + 0.587 * colour.g() as f32 + 0.114 * colour.b() as f32;
        let ring = if !(25.0..=230.0).contains(&light) { Stroke::new(1.0, c.text_faint) } else { Stroke::NONE };
        let radius = if size < 30.0 { size * 0.43 } else { size * 0.3 };
        p.circle(rect.center(), radius + if response.hovered() { 1.0 } else { 0.0 }, colour, ring);
    }
    response
}

impl EditorUi {
    /// Every swatch of the paper's palette, the wheel and the pencil.
    pub(super) fn colour_swatches(&mut self, ui: &mut egui::Ui, dark: bool, cx: &mut Cx, size: f32) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        let current = tool_colour(t);
        let colours = palette(t, dark).clone();
        let custom = !colours.iter().any(|k| same(*k, current));
        let mut remove = None;
        for (i, colour) in colours.iter().enumerate() {
            let response = swatch(ui, &c, size, opaque(*colour), !self.editing_palette && same(*colour, current));
            let mut removed = false;
            if self.editing_palette && colours.len() > 1 {
                let at = response.rect.right_top() + vec2(-5.0, 5.0);
                let badge = Rect::from_center_size(at, Vec2::splat(13.0));
                let x = ui.interact(badge, ui.scope_id().with(("remove colour", i)), Sense::click());
                let fill = if x.hovered() { c.outline } else { c.card };
                ui.painter().circle(at, 6.5, fill, Stroke::new(1.0, c.outline));
                theme::icon(ui.painter(), at, sym::Close, 9.0, c.text, false);
                removed = x.on_hover_text(crate::lang::t("Remove colour")).clicked();
            }
            if removed {
                remove = Some(i);
            } else if response.clicked() {
                if self.editing_palette {
                    self.picker = Some(Picker::new(Target::Replace(i), dark, opaque(*colour)));
                } else {
                    set_tool_colour(t, *colour);
                }
            }
        }
        if let Some(i) = remove {
            palette(t, dark).remove(i);
        }
        if !self.editing_palette {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
            let at = rect.center();
            let outer = size * 0.335 + if response.hovered() { 1.0 } else { 0.0 };
            if custom {
                ui.painter().circle(at, size / 2.0 - 0.75, c.primary_soft, Stroke::new(1.5, c.primary));
            }
            widgets::rainbow(ui.painter(), at, outer, outer * 0.4);
            if custom {
                ui.painter().circle(at, outer * 0.55, current, Stroke::new(1.0, Color32::WHITE));
            } else {
                ui.painter().circle_filled(at, outer * 0.4, c.card);
            }
            self.debug_anchor("wheel", rect);
            if response.on_hover_text(crate::lang::t("Pick a colour")).clicked() {
                self.picker = Some(Picker::new(Target::Use, dark, current));
            }
        } else {
            if colours.len() < MAX_COLOURS {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
                let fill = if response.hovered() { c.field } else { Color32::TRANSPARENT };
                ui.painter().circle(rect.center(), size * 0.4, fill, Stroke::new(1.0, c.outline));
                theme::icon(ui.painter(), rect.center(), sym::Add, 16.0, c.primary, false);
                if response.on_hover_text(crate::lang::t("Add a colour")).clicked() {
                    self.picker = Some(Picker::new(Target::Add, dark, current));
                }
            }
            let default: &[Rgba] = if dark { &INK_DARK } else { &INK_LIGHT };
            let changed = colours != default;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), if changed { Sense::click() } else { Sense::hover() });
            ui.painter().circle_filled(rect.center(), 14.0, if changed && response.hovered() { c.outline } else { c.field });
            let tint = if changed { c.text_muted } else { c.text_faint };
            theme::icon(ui.painter(), rect.center(), sym::RestartAlt, 15.0, tint, false);
            if response.on_hover_text(crate::lang::t("Back to the default colours")).clicked() {
                *palette(t, dark) = default.to_vec();
            }
        }
        let (symbol, tip) = if self.editing_palette { (sym::Check, crate::lang::t("Done editing colours")) } else { (sym::Edit, crate::lang::t("Edit colours")) };
        let pencil = widgets::circle_button(ui, &c, 28.0, symbol, 15.0, self.editing_palette, c.field, tip);
        if pencil.clicked() {
            self.editing_palette = !self.editing_palette;
        }
    }

    pub(super) fn pick_for_selection(&mut self, dark: bool, old: Color32) {
        self.picker = Some(Picker::new(Target::Selection, dark, old));
    }

    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub(super) fn open_wheel(&mut self, cx: &Cx, dark: bool) {
        self.picker = Some(Picker::new(Target::Use, dark, tool_colour(&cx.settings.tools)));
    }

    pub(super) fn picker_dialog(&mut self, ctx: &egui::Context, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let Some(mut p) = self.picker.take() else { return };
        let (title, confirm) = match p.target {
            Target::Use | Target::Selection => (crate::lang::t("Pick a colour"), crate::lang::t("Use colour")),
            Target::Replace(_) => (crate::lang::t("Replace colour"), crate::lang::t("Replace")),
            Target::Add => (crate::lang::t("Add colour"), crate::lang::t("Add")),
        };
        let mut done = None;
        widgets::popup(ctx, "picker", Place::Centre, Some(c.scrim), |ui| {
            let margin = egui::Margin { left: 20, right: 20, top: 18, bottom: 20 };
            widgets::surface(&c, 24.0, 18.0, margin).show(ui, |ui| {
                ui.set_width(318.0);
                ui.spacing_mut().item_spacing = vec2(10.0, 16.0);
                if widgets::card_header(ui, &c, sym::Palette, title) {
                    done = Some(false);
                }
                wheel(ui, &mut p);
                widgets::label_row(ui, &c, crate::lang::t("Brightness"), Some(&format!("{:.0}%", p.value * 100.0)));
                brightness(ui, &c, &mut p);
                hex_row(ui, &c, &mut p);
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if dialog_button(ui, &c, confirm, true).clicked() {
                        done = Some(true);
                    }
                    if dialog_button(ui, &c, crate::lang::t("Cancel"), false).clicked() {
                        done = Some(false);
                    }
                });
            });
        });
        match done {
            None => self.picker = Some(p),
            Some(false) => {}
            Some(true) => {
                let colour = p.colour();
                let colour = [colour.r(), colour.g(), colour.b(), 255];
                let t = &mut cx.settings.tools;
                let list = palette(t, p.dark);
                match p.target {
                    Target::Use => set_tool_colour(t, colour),
                    Target::Selection => canvas.recolor_selection(colour),
                    Target::Replace(i) => {
                        if let Some(slot) = list.get_mut(i) {
                            *slot = colour;
                            set_tool_colour(t, colour);
                        }
                    }
                    Target::Add => {
                        if list.len() < MAX_COLOURS {
                            list.push(colour);
                            set_tool_colour(t, colour);
                        }
                    }
                }
            }
        }
    }
}

/// A 42-high pill button of a dialog.
pub fn dialog_button(ui: &mut egui::Ui, c: &Colors, label: &str, primary: bool) -> egui::Response {
    let color = if primary { c.on_primary } else { c.text };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), Weight::SemiBold.at(14.0), color);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, 42.0), Sense::click());
    let fill = if primary { c.primary } else if response.hovered() { c.outline } else { c.field };
    ui.painter().rect_filled(rect, 21.0, fill);
    if primary {
        widgets::hover_ring(ui.painter(), rect, 21.0, c, &response);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// Hue around, saturation from the middle out, darkened by the brightness.
fn wheel(ui: &mut egui::Ui, p: &mut Picker) {
    const STEPS: u32 = 90;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    let area = Rect::from_center_size(row.center(), Vec2::splat(220.0));
    let response = ui.interact(area, ui.scope_id().with("wheel"), Sense::click_and_drag());
    let centre = area.center();
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on() || response.clicked()) {
        let v = at - centre;
        p.hue = (v.y.atan2(v.x) / std::f32::consts::TAU).rem_euclid(1.0);
        p.saturation = (v.length() / 110.0).min(1.0);
        if p.value < 0.05 {
            p.value = 1.0;
        }
        p.hex = hex(p.colour());
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, theme::hsv(0.0, 0.0, p.value));
    for i in 0..=STEPS {
        let turn = i as f32 / STEPS as f32;
        mesh.colored_vertex(centre + Vec2::angled(turn * std::f32::consts::TAU) * 110.0, theme::hsv(turn % 1.0, 1.0, p.value));
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
    ui.painter().circle_stroke(centre, 110.0, Stroke::new(1.0, Color32::from_black_alpha(50)));
    let thumb = centre + Vec2::angled(p.hue * std::f32::consts::TAU) * p.saturation * 110.0;
    ui.painter().circle_stroke(thumb, 12.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    ui.painter().circle(thumb, 9.5, p.colour(), Stroke::new(3.0, Color32::WHITE));
}

fn brightness(ui: &mut egui::Ui, c: &Colors, p: &mut Picker) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click_and_drag());
    let (from, to) = (rect.left() + 11.0, rect.right() - 11.0);
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on() || response.clicked()) {
        p.value = ((at.x - from) / (to - from)).clamp(0.0, 1.0);
        p.hex = hex(p.colour());
    }
    let track = rect.shrink2(vec2(0.0, 4.0));
    widgets::gradient(ui.painter(), track, &[Color32::BLACK, theme::hsv(p.hue, p.saturation, 1.0)]);
    ui.painter().rect_stroke(track, 8.0, Stroke::new(1.0, c.outline), egui::StrokeKind::Outside);
    ui.painter().circle(pos2(from + (to - from) * p.value, rect.center().y), 11.0, p.colour(), Stroke::new(1.5, Color32::WHITE));
}

/// Old and new side by side, and the HEX field.
fn hex_row(ui: &mut egui::Ui, c: &Colors, p: &mut Picker) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(100.0, 40.0), Sense::hover());
        let (old, new) = rect.split_left_right_at_fraction(0.5);
        ui.painter().rect_filled(old, egui::CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, p.old);
        ui.painter().rect_filled(new, egui::CornerRadius { nw: 0, sw: 0, ne: 12, se: 12 }, p.colour());
        ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0, c.outline), egui::StrokeKind::Inside);
        let (field, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        ui.painter().rect_filled(field, 12.0, c.field);
        ui.painter().text(field.left_center() + vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, "HEX", Weight::Medium.at(12.0), c.text_muted);
        let font = Weight::SemiBold.at(14.0);
        let digits = ui.painter().layout_no_wrap(p.hex.clone(), font.clone(), c.text).size().x;
        let right = field.right() - 14.0;
        let input = Rect::from_min_max(pos2(right - 110.0, field.top() + 10.0), pos2(right, field.bottom() - 10.0));
        ui.painter().text(pos2(input.right() - digits - 6.0, field.center().y), egui::Align2::RIGHT_CENTER, "#", font.clone(), c.text_muted);
        let edit = egui::TextEdit::singleline(&mut p.hex).font(font).frame(egui::Frame::NONE).align(egui::Align2::RIGHT_CENTER).char_limit(7);
        if ui.put(input, edit).changed() {
            p.hex = p.hex.chars().filter(char::is_ascii_hexdigit).take(6).collect::<String>().to_uppercase();
            if let (6, Ok(n)) = (p.hex.len(), u32::from_str_radix(&p.hex, 16)) {
                (p.hue, p.saturation, p.value) = to_hsv(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8));
            }
        }
    });
}
