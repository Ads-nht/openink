//! The template editor (ui/PageStyleEditor.kt, ui/OwnTemplates.kt): every template with a live
//! preview and its settings, used by the notebook editor and by New notebook.

use crate::canvas::draw_paper;
use crate::editor_ui::widgets::{self, ButtonKind};
use crate::library_ui::widgets::with_marks;
use crate::model::{PAPER_SIZES, Page, PageStyle, Template, TemplateGroup, template_asset};
use crate::own_templates::{MAX_PT, MIN_PT, OwnKind, OwnTemplate, OwnTemplates};
use crate::pdf::Pdfs;
use crate::theme::{self, Colors, Weight};
use crate::{Cx, Settings, dialogs, sym, templates};
use eframe::egui::{self, Align2, Color32, Frame, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use std::path::{Path, PathBuf};

/// What the editor asks for after a frame.
pub enum Outcome {
    Stay,
    Close,
    /// `all`: every page ("Apply to all"); `keep_sizes`: the look was made on a PDF page.
    Apply { style: PageStyle, all: bool, keep_sizes: bool },
}

#[derive(Clone)]
enum Step {
    /// Asks for a name, then makes the template; None: from these settings.
    Name { picture: Option<PathBuf>, name: String, first: bool },
    Rename { id: u64, name: String, first: bool },
    Delete { id: u64, name: String },
    Problem(String),
}

#[derive(Clone)]
pub struct TemplateEditor {
    pub style: PageStyle,
    for_canvas: bool,
    /// The page shows an imported PDF page: its size comes from the PDF.
    pdf_page: bool,
    title: &'static str,
    /// Set: one button with this label instead of the Apply buttons.
    apply_label: Option<&'static str>,
    mine: bool,
    custom_picked: bool,
    /// The looks used last, as they were when the window opened.
    recent: Vec<PageStyle>,
    own: OwnTemplates,
    /// Where the page's notebook keeps its files, for a background whose template is gone.
    assets: Option<PathBuf>,
    step: Option<Step>,
}

/// Remembers a look as used.
pub fn note_look_used(settings: &mut Settings, style: PageStyle) {
    // One of the user's own keeps its size: it's part of it.
    let look = if style.own == 0 { PageStyle { width: 595.0, height: 842.0, ..style } } else { style };
    settings.recent_looks.retain(|l| l.template != look.template || l.own != look.own);
    settings.recent_looks.insert(0, look);
    settings.recent_looks.truncate(8);
}

/// Without the background of an own template, and so without its size.
fn without_own(style: PageStyle) -> PageStyle {
    if style.own == 0 {
        return style;
    }
    let (width, height) = if style.width > style.height { (842.0, 595.0) } else { (595.0, 842.0) };
    PageStyle { own: 0, width, height, ..style }
}

fn on_size_of(look: PageStyle, page: PageStyle) -> PageStyle {
    PageStyle { width: page.width, height: page.height, ..look }
}

fn mm(pt: f32) -> i32 {
    (pt / 72.0 * 25.4).round() as i32
}

pub fn size_name(style: &PageStyle) -> &'static str {
    let (short, long) = (style.width.min(style.height), style.width.max(style.height));
    PAPER_SIZES.iter().find(|s| s.1 == short && s.2 == long).map_or(crate::lang::t("Custom"), |s| s.0)
}

pub fn paper_name(paper: [u8; 4]) -> &'static str {
    theme::PAPERS.iter().find(|p| p.0.to_array() == paper).map_or(crate::lang::t("Custom colour"), |p| crate::lang::t(p.1))
}

fn color32([r, g, b, a]: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A small picture of `style` that fits `area` (pages keep their shape; the canvas fills it).
pub fn thumbnail(ui: &Ui, pdfs: &mut Pdfs, c: &Colors, area: Rect, style: &PageStyle, endless: bool, background: Option<&Path>) {
    let (w, h) = if endless { (300.0, 300.0 * area.height() / area.width()) } else { (style.width, style.height) };
    let scale = (area.width() / w).min(area.height() / h);
    let paper = Rect::from_center_size(area.center(), vec2(w, h) * scale);
    let painter = ui.painter().with_clip_rect(paper.intersect(ui.clip_rect()));
    if painter.clip_rect().is_positive() {
        draw_paper(&painter, paper, paper.min, scale, style, endless);
        if let Some(file) = background {
            pdfs.paint(&painter, paper, [w, h], file, 0, false);
        }
        ui.painter().rect_stroke(paper, 0.0, Stroke::new(1.0, c.outline), StrokeKind::Outside);
    }
}

/// A dialog card over everything, the template editor too. True: a click beside it or Escape.
pub fn modal<R>(ctx: &egui::Context, c: &Colors, id: &str, margin: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let frame = Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.outline))
        .corner_radius(26)
        .inner_margin(margin)
        .shadow(theme::shadow(20.0));
    let id = egui::Id::unique(id);
    let area = egui::Modal::default_area(id).fade_in(false);
    let shown = egui::Modal::new(id).area(area).frame(frame).backdrop_color(c.scrim).show(ctx, add);
    let close = shown.should_close();
    (shown.inner, close)
}

/// Asks for a name. None: still open; Some(None): cancelled.
pub fn name_dialog(ctx: &egui::Context, c: &Colors, title: &str, confirm: &str, name: &mut String, first: &mut bool) -> Option<Option<String>> {
    let (mut answer, outside) = modal(ctx, c, "template-name", 22.0, |ui| {
        ui.set_width(340.0);
        ui.spacing_mut().item_spacing = vec2(10.0, 14.0);
        ui.label(egui::RichText::new(title).font(theme::section()).color(c.text));
        let edit = egui::TextEdit::singleline(name).font(theme::label()).margin(vec2(12.0, 10.0)).desired_width(f32::INFINITY);
        let field = ui.add(edit);
        if std::mem::take(first) {
            field.request_focus();
        }
        let ok = !name.trim().is_empty();
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut answer = None;
        ui.horizontal(|ui| {
            if widgets::button(ui, c, 165.0, ButtonKind::Secondary, None, crate::lang::t("Cancel"), true).clicked() {
                answer = Some(None);
            }
            if widgets::button(ui, c, 165.0, ButtonKind::Primary, None, confirm, ok).clicked() || (entered && ok) {
                answer = Some(Some(name.trim().to_owned()));
            }
        });
        answer
    });
    if answer.is_none() && outside {
        answer = Some(None);
    }
    answer
}

/// A title, a sentence, and one or two buttons. Some(true): `yes` was picked.
pub fn confirm_dialog(ctx: &egui::Context, c: &Colors, title: &str, message: &str, yes: &str, cancel: bool) -> Option<bool> {
    let (mut answer, outside) = modal(ctx, c, "template-confirm", 22.0, |ui| {
        ui.set_width(340.0);
        ui.spacing_mut().item_spacing = vec2(10.0, 14.0);
        ui.label(egui::RichText::new(title).font(theme::section()).color(c.text));
        ui.label(egui::RichText::new(message).font(theme::body()).color(c.text_muted));
        let mut answer = None;
        let kind = if cancel { ButtonKind::Danger } else { ButtonKind::Secondary };
        ui.horizontal(|ui| {
            let width = if cancel { 165.0 } else { 340.0 };
            if cancel && widgets::button(ui, c, width, ButtonKind::Secondary, None, crate::lang::t("Cancel"), true).clicked() {
                answer = Some(false);
            }
            if widgets::button(ui, c, width, kind, None, yes, true).clicked() {
                answer = Some(true);
            }
        });
        answer
    });
    if answer.is_none() && outside {
        answer = Some(false);
    }
    answer
}

fn caps(ui: &mut Ui, c: &Colors, label: &str, right: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    ui.painter().text(row.left_center(), Align2::LEFT_CENTER, label.to_uppercase(), theme::caps(), c.primary);
    ui.painter().text(row.right_center(), Align2::RIGHT_CENTER, right, Weight::Medium.at(12.5), c.text_muted);
}

/// A card saying why the size can't be set.
fn size_card(ui: &mut Ui, c: &Colors, symbol: &str, title: &str, message: &str) {
    Frame::new().fill(c.bg).stroke(Stroke::new(1.0, c.outline)).corner_radius(16).inner_margin(16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            theme::icon(ui.painter(), icon.center(), symbol, 20.0, c.primary, false);
            ui.label(egui::RichText::new(title).font(Weight::SemiBold.at(15.0)).color(c.text));
        });
        ui.add(egui::Label::new(egui::RichText::new(message).font(Weight::Normal.at(13.0)).color(c.text_muted)).wrap());
    });
}

fn chip(ui: &mut Ui, c: &Colors, label: &str, on: bool) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), if on { Weight::SemiBold } else { Weight::Medium }.at(13.0), c.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 28.0, 36.0), Sense::click());
    widgets::choice_background(ui.painter(), rect, 18.0, c, on, &response, c.field);
    let color = if on { c.on_primary_soft } else { c.text_muted };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, if on { Weight::SemiBold } else { Weight::Medium }.at(13.0), color);
    response.clicked()
}

/// A round colour to pick, with a ring when picked and under the pointer.
fn swatch(ui: &mut Ui, c: &Colors, color: Color32, name: &str, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let ring = if on { Stroke::new(2.5, c.primary) } else { Stroke::new(1.0, c.outline) };
    let radius = if response.hovered() { 17.0 } else { 15.0 };
    ui.painter().circle(rect.center(), radius, color, ring);
    if on {
        let dark = color.r() as u32 + color.g() as u32 + (color.b() as u32) < 384;
        theme::icon(ui.painter(), rect.center(), sym::Check, 18.0, if dark { Color32::WHITE } else { Color32::from_rgb(0x14, 0x15, 0x1A) }, false);
    }
    response.on_hover_text(name)
}

/// A row of colours with a free choice at its end. `automatic`: first an "A" that stands for it.
fn color_row(ui: &mut Ui, c: &Colors, label: &str, value: &mut [u8; 4], presets: &[(Color32, &'static str)], automatic: Option<Color32>) {
    let auto = automatic.is_some() && value[3] == 0;
    let current = if auto { automatic.unwrap_or_default() } else { color32(*value) };
    let preset = presets.iter().find(|p| p.0.to_array() == *value);
    caps(ui, c, label, if auto { crate::lang::t("Automatic") } else { preset.map_or(crate::lang::t("Custom colour"), |p| crate::lang::t(p.1)) });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(9.0, 8.0);
        if automatic.is_some() {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            let ring = if auto { Stroke::new(2.5, c.primary) } else { Stroke::new(1.0, c.outline) };
            ui.painter().circle(rect.center(), 16.0, if response.hovered() { c.outline } else { c.field }, ring);
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, "A", Weight::Bold.at(14.0), c.text);
            if response.on_hover_text(crate::lang::t("Automatic")).clicked() {
                *value = [0; 4];
            }
        }
        for (color, name) in presets {
            if swatch(ui, c, *color, name, color.to_array() == *value).clicked() {
                *value = color.to_array();
            }
        }
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
        widgets::rainbow(ui.painter(), rect.center(), if response.hovered() { 17.0 } else { 14.0 }, 8.0);
        let custom = !auto && preset.is_none();
        ui.painter().circle_filled(rect.center(), 8.0, if custom { current } else { c.card });
        egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.spacing_mut().slider_width = 220.0;
            let mut picked = Color32::from_rgb(current.r(), current.g(), current.b());
            if egui::color_picker::color_picker_color32(ui, &mut picked, egui::color_picker::Alpha::Opaque) {
                *value = picked.to_array();
            }
        });
        response.on_hover_text(crate::lang::t("Custom colour"));
    });
}

fn slider_row(ui: &mut Ui, c: &Colors, title: &str, hint: &str, low: &str, high: &str, value: &mut u8) {
    ui.spacing_mut().item_spacing.y = 8.0;
    widgets::label_row(ui, c, title, Some(&value.to_string()));
    widgets::hint(ui, c, hint);
    let mut v = *value as i32;
    widgets::step_slider(ui, c, &mut v, 1, 10, 1, low, high);
    *value = v as u8;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    ui.painter().text(row.left_center(), Align2::LEFT_CENTER, low, Weight::Medium.at(11.5), c.text_faint);
    ui.painter().text(row.right_center(), Align2::RIGHT_CENTER, high, Weight::Medium.at(11.5), c.text_faint);
}

/// One side of a custom page, in whole millimetres.
fn mm_row(ui: &mut Ui, c: &Colors, title: &str, pt: &mut f32) {
    let (min, max) = (mm(MIN_PT), mm(MAX_PT));
    let mut value = mm(*pt);
    widgets::label_row(ui, c, title, Some(&format!("{value} mm")));
    ui.push_id(title, |ui| {
        if widgets::step_slider(ui, c, &mut value, min, max, 1, "Smaller", crate::lang::t("Larger")) {
            *pt = value.clamp(min, max) as f32 / 25.4 * 72.0;
        }
    });
}

/// Name, picture and favourite or menu button of one tile. `corner` draws over the picture.
fn tile(ui: &mut Ui, c: &Colors, label: &str, selected: bool, picture: impl FnOnce(&Ui, Rect), corner: impl FnOnce(&mut Ui, Rect)) -> bool {
    let (all, response) = ui.allocate_exact_size(vec2(112.0, 156.0), Sense::click());
    let card = Rect::from_min_size(all.min, vec2(112.0, 132.0));
    if ui.is_rect_visible(all) {
        let fill = if selected { c.primary_soft } else { c.desk };
        ui.painter().rect_filled(card, 14.0, fill);
        let edge = if selected {
            Stroke::new(2.0, c.primary)
        } else if response.hovered() {
            Stroke::new(2.0, c.text_faint)
        } else {
            Stroke::new(1.0, c.outline)
        };
        ui.painter().rect_stroke(card, 14.0, edge, StrokeKind::Inside);
        picture(ui, Rect::from_center_size(card.center(), vec2(92.0, 114.0)));
        let (weight, color) = if selected { (Weight::SemiBold, c.primary) } else { (Weight::Medium, c.text) };
        theme::text(ui.painter(), pos2(all.center().x, all.bottom() - 9.0), Align2::CENTER_CENTER, label, weight.at(12.5), color, 112.0);
    }
    corner(ui, Rect::from_min_size(pos2(card.right() - 36.0, card.top()), Vec2::splat(36.0)));
    response.clicked()
}

fn corner_button(ui: &mut Ui, c: &Colors, area: Rect, key: impl std::hash::Hash + std::fmt::Debug, symbol: &str, tint: Color32, filled: bool, tip: &str) -> Response {
    let response = ui.interact(area, egui::Id::unique(key), Sense::click());
    ui.painter().circle(area.center(), 13.0, c.card, Stroke::new(1.0, if response.hovered() { c.primary } else { c.card }));
    theme::icon(ui.painter(), area.center(), symbol, 17.0, tint, filled);
    response.on_hover_text(tip)
}

fn section(ui: &mut Ui, c: &Colors, label: &str, tiles: impl FnOnce(&mut Ui)) {
    caps(ui, c, label, "");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 14.0);
        tiles(ui);
    });
}

impl TemplateEditor {
    pub fn new(style: PageStyle, for_canvas: bool, pdf_page: bool, settings: &Settings, root: &Path, assets: Option<PathBuf>) -> TemplateEditor {
        TemplateEditor {
            style,
            for_canvas,
            pdf_page,
            title: if for_canvas { crate::lang::t("Canvas template") } else { crate::lang::t("Page template") },
            apply_label: None,
            mine: style.own != 0,
            custom_picked: false,
            recent: settings.recent_looks.clone(),
            own: OwnTemplates::load(root),
            assets,
            step: None,
        }
    }

    /// For New notebook: another heading and a single "Done".
    pub fn for_new(mut self) -> TemplateEditor {
        self.title = if self.for_canvas { crate::lang::t("Canvas layout") } else { crate::lang::t("Page layout") };
        self.apply_label = Some(crate::lang::t("Done"));
        self
    }

    /// OPENINK_VIEW=template:mine: start on "My templates".
    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub fn show_mine(&mut self) {
        self.mine = true;
    }

    /// Escape: closes a dialog of the editor. False when there is none.
    pub fn back(&mut self) -> bool {
        self.step.take().is_some()
    }

    /// The file under the ink of a page with `style`.
    fn background(&self, style: &PageStyle) -> Option<PathBuf> {
        if style.own == 0 {
            return None;
        }
        let file = self.own.file(style.own);
        if file.exists() {
            return Some(file);
        }
        self.assets.as_ref().map(|a| a.join(template_asset(style.own))).filter(|f| f.exists())
    }

    pub fn show(&mut self, ctx: &egui::Context, cx: &mut Cx) -> Outcome {
        let c = cx.colors;
        let window = ctx.content_rect();
        let sideways = window.width() >= 900.0;
        let size = vec2(if sideways { 1160f32 } else { 760.0 }.min(window.width() - 48.0), window.height() - 56.0);
        let (mut outcome, outside) = modal(ctx, &c, "template-editor", 0.0, |ui| {
            let (card, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.set_clip_rect(card);
            let mut outcome = Outcome::Stay;
            let head = Rect::from_min_size(card.min, vec2(size.x, 68.0));
            theme::text(ui.painter(), head.left_center() + vec2(24.0, 0.0), Align2::LEFT_CENTER, self.title, theme::dialog_title(), c.text, size.x - 380.0);
            let close = Rect::from_center_size(pos2(head.right() - 40.0, head.center().y), Vec2::splat(40.0));
            let response = ui.interact(close, egui::Id::unique("template close"), Sense::click());
            ui.painter().circle_filled(close.center(), 20.0, if response.hovered() { c.outline } else { c.field });
            theme::icon(ui.painter(), close.center(), sym::Close, 20.0, c.text_muted, false);
            if response.on_hover_text(crate::lang::t("Close")).clicked() {
                outcome = Outcome::Close;
            }
            let tabs = Rect::from_min_max(pos2(close.left() - 290.0, head.top() + 18.0), pos2(close.left() - 12.0, head.bottom()));
            let mut tab_ui = ui.new_child(UiBuilder::new().id_salt("tabs").max_rect(tabs).layout(Layout::right_to_left(egui::Align::Min)));
            if let Some(i) = widgets::segmented(&mut tab_ui, &c, &[crate::lang::t("Library"), crate::lang::t("My templates")], usize::from(self.mine)) {
                self.mine = i == 1;
            }
            let line = |ui: &Ui, a: egui::Pos2, b: egui::Pos2| ui.painter().line_segment([a, b], Stroke::new(1.0, c.outline));
            line(ui, head.left_bottom(), head.right_bottom());
            let body = Rect::from_min_max(head.left_bottom() + vec2(0.0, 1.0), card.max);
            let buttons_height = 72.0;
            let (list, preview, settings, buttons);
            if sideways {
                let split = body.right() - 388.0;
                list = Rect::from_min_max(body.min, pos2(split, body.bottom()));
                let tall = if self.for_canvas { 162.0 } else { 300f32.min(body.height() * 0.45) };
                preview = Rect::from_min_size(pos2(split + 20.0, body.top() + 20.0), vec2(348.0, tall));
                buttons = Rect::from_min_max(pos2(split, body.bottom() - buttons_height), body.max);
                settings = Rect::from_min_max(pos2(split, preview.bottom() + 14.0), pos2(body.right(), buttons.top()));
                line(ui, pos2(split, body.top()), pos2(split, body.bottom()));
                line(ui, settings.left_top(), settings.right_top());
                line(ui, buttons.left_top(), buttons.right_top());
            } else {
                buttons = Rect::from_min_max(pos2(body.left(), body.bottom() - buttons_height), body.max);
                let low = 340f32.min(body.height() * 0.5);
                list = Rect::from_min_max(body.min, pos2(body.right(), buttons.top() - low));
                let split = body.left() + body.width() * 0.42;
                preview = Rect::from_min_max(pos2(body.left() + 20.0, list.bottom() + 20.0), pos2(split, buttons.top() - 16.0));
                settings = Rect::from_min_max(pos2(split, list.bottom()), pos2(body.right(), buttons.top()));
                line(ui, list.left_bottom(), list.right_bottom());
                line(ui, buttons.left_top(), buttons.right_top());
            }

            let mut list_ui = ui.new_child(UiBuilder::new().id_salt("list").max_rect(list.shrink2(vec2(24.0, 0.0))));
            list_ui.set_clip_rect(list);
            egui::ScrollArea::vertical().id_salt(("template list", self.mine)).auto_shrink(false).show(&mut list_ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
                ui.add_space(8.0);
                if self.mine { self.own_list(ui, cx) } else { self.library_list(ui, cx) }
                ui.add_space(12.0);
            });

            self.preview(ui, cx.pdfs, &c, preview);

            let mut settings_ui = ui.new_child(UiBuilder::new().id_salt("settings").max_rect(settings.shrink2(vec2(20.0, 1.0))));
            settings_ui.set_clip_rect(settings.shrink(1.0));
            egui::ScrollArea::vertical().id_salt("template settings").auto_shrink(false).show(&mut settings_ui, |ui| {
                ui.set_width(ui.available_width() - 6.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                ui.add_space(10.0);
                self.settings(ui, &c, window.size());
                ui.add_space(10.0);
            });

            let row = buttons.shrink2(vec2(20.0, 14.0));
            let mut row_ui = ui.new_child(UiBuilder::new().id_salt("apply").max_rect(row).layout(Layout::right_to_left(egui::Align::Center)));
            row_ui.spacing_mut().item_spacing.x = 10.0;
            let apply = |all| Outcome::Apply { style: self.style, all, keep_sizes: self.pdf_page };
            if self.for_canvas || self.apply_label.is_some() {
                if widgets::button(&mut row_ui, &c, 140.0, ButtonKind::Primary, None, self.apply_label.unwrap_or(crate::lang::t("Apply")), true).clicked() {
                    outcome = apply(true);
                }
            } else {
                if widgets::button(&mut row_ui, &c, 140.0, ButtonKind::Primary, None, crate::lang::t("Apply to all"), true).clicked() {
                    outcome = apply(true);
                }
                if widgets::button(&mut row_ui, &c, 140.0, ButtonKind::Secondary, None, crate::lang::t("Apply to page"), true).clicked() {
                    outcome = apply(false);
                }
            }
            outcome
        });
        self.steps(ctx, &c);
        if outside && matches!(outcome, Outcome::Stay) {
            outcome = Outcome::Close;
        }
        // With a label of its own it is only a choice so far; it counts once the notebook is made.
        if let Outcome::Apply { style, .. } = outcome
            && self.apply_label.is_none()
        {
            note_look_used(cx.settings, style);
        }
        outcome
    }

    fn library_list(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let c = cx.colors;
        let current = self.style;
        // Picking one of these takes a background of the user's own away.
        let style = without_own(current);
        let for_canvas = self.for_canvas;
        let fits = |t: Template| !for_canvas || t.endless();
        // Tiles show the chosen colours; spacing and width stay standard, so shapes are easy to compare.
        let shown = |t: Template| {
            let (width, height) = if !for_canvas && style.width > style.height { (842.0, 595.0) } else { (595.0, 842.0) };
            PageStyle { template: t, width, height, density: 5, line_width: 3, ..style }
        };
        let favourites = cx.settings.favourite_templates.clone();
        let recent: Vec<PageStyle> = self.recent.iter().copied().filter(|l| l.own == 0).collect();
        let mut picked = None;
        let mut star = None;
        let mut one = |ui: &mut Ui, pdfs: &mut Pdfs, key: (&str, Template), look: PageStyle, pick: PageStyle| {
            let t = key.1;
            let selected = t == style.template && current.own == 0;
            let favourite = favourites.contains(&t);
            let picture = |ui: &Ui, area: Rect| thumbnail(ui, pdfs, &c, area, &look, for_canvas, None);
            let corner = |ui: &mut Ui, area: Rect| {
                if !selected && !favourite {
                    return;
                }
                let (tint, tip) =
                    if favourite { (theme::STAR, crate::lang::t("Remove from favourites")) } else { (c.text_muted, crate::lang::t("Add to favourites")) };
                if corner_button(ui, &c, area, ("star", key.0, key.1.label()), sym::Star, tint, favourite, tip).clicked() {
                    star = Some(t);
                }
            };
            if tile(ui, &c, t.label(), selected, picture, corner) {
                picked = Some(pick);
            }
        };

        let starred: Vec<Template> = favourites.iter().copied().filter(|t| fits(*t)).collect();
        let used: Vec<PageStyle> = recent.iter().copied().filter(|l| fits(l.template) && !starred.contains(&l.template)).take(6).collect();
        if !starred.is_empty() || !used.is_empty() {
            let label = if starred.is_empty() {
                crate::lang::t("Recent")
            } else if used.is_empty() {
                crate::lang::t("Favourites")
            } else {
                crate::lang::t("Favourites and recent")
            };
            section(ui, &c, label, |ui| {
                // A template used before comes back as it was set up; its own section has it plain.
                let before = |t: Template| recent.iter().copied().find(|l| l.template == t);
                for (look, again) in starred.iter().map(|&t| (before(t).unwrap_or(shown(t)), before(t).is_some())).chain(used.iter().map(|&l| (l, true))) {
                    let t = look.template;
                    let pick = if again { on_size_of(look, style) } else { PageStyle { template: t, ..style } };
                    one(ui, cx.pdfs, ("top", t), on_size_of(look, shown(t)), pick);
                }
            });
        }
        for group in TemplateGroup::ALL {
            let inside: Vec<Template> = Template::ALL.into_iter().filter(|t| t.group() == group && fits(*t)).collect();
            if !inside.is_empty() {
                section(ui, &c, group.label(), |ui| {
                    for t in inside {
                        one(ui, cx.pdfs, ("group", t), shown(t), PageStyle { template: t, ..style });
                    }
                });
            }
        }
        if let Some(p) = picked {
            self.style = p;
        }
        if let Some(t) = star {
            match cx.settings.favourite_templates.iter().position(|f| *f == t) {
                Some(i) => {
                    cx.settings.favourite_templates.remove(i);
                }
                None => cx.settings.favourite_templates.push(t),
            }
        }
    }

    fn own_list(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let c = cx.colors;
        let plain_only = self.for_canvas || self.pdf_page;
        let usable = |t: &OwnTemplate| !(plain_only && t.kind != OwnKind::Settings) && !(self.for_canvas && !t.style.template.endless());
        let shown: Vec<OwnTemplate> = self.own.list.iter().rev().filter(|t| usable(t)).cloned().collect();
        let left = self.own.list.len() - shown.len();
        let mut step = None;
        let mut picked = None;
        section(ui, &c, crate::lang::t("My templates"), |ui| {
            // The "New" tile.
            let (all, response) = ui.allocate_exact_size(vec2(112.0, 156.0), Sense::click());
            let card = Rect::from_min_size(all.min, vec2(112.0, 132.0));
            let edge = if response.hovered() { c.primary } else { c.outline };
            ui.painter().rect(card, 14.0, c.field, Stroke::new(1.0, edge), StrokeKind::Inside);
            theme::icon(ui.painter(), card.center(), sym::Add, 30.0, c.primary, false);
            ui.painter().text(pos2(all.center().x, all.bottom() - 9.0), Align2::CENTER_CENTER, crate::lang::t("New"), Weight::Medium.at(12.5), c.text);
            let settings = self.style.own == 0;
            // On a PDF page or a canvas only the settings can be saved, and a background can't be.
            if settings || !plain_only {
                egui::Popup::menu(&response).frame(Frame::NONE).show(|ui| {
                    widgets::menu(ui, &c, 270.0, |ui| {
                        let row = |ui: &mut Ui, symbol: &str, label: &str, sub: &str| {
                            widgets::menu_row(ui, &c, 48.0, false, label, sub, 20.0, |p, r, color| theme::icon(p, r.center(), symbol, 20.0, color, false))
                                .clicked()
                        };
                        if settings && row(ui, sym::Tune, crate::lang::t("These settings"), crate::lang::t("Pattern, colours, lines and size")) {
                            step = Some(Step::Name { picture: None, name: self.style.template.label().into(), first: true });
                        }
                        if !plain_only
                            && row(ui, sym::PhotoLibrary, crate::lang::t("Picture"), crate::lang::t("Fills the page"))
                            && let Some(path) = dialogs::pick_picture()
                        {
                            let name = path.file_stem().map_or(crate::lang::t("My picture").into(), |n| n.to_string_lossy().chars().take(60).collect());
                            step = Some(Step::Name { picture: Some(path), name, first: true });
                        }
                    });
                });
            }
            for t in &shown {
                let look = if plain_only { on_size_of(t.style, without_own(self.style)) } else { t.style };
                let selected = if t.kind == OwnKind::Settings { self.style == look } else { self.style.own == t.id };
                let file = self.background(&look);
                let picture = |ui: &Ui, area: Rect| thumbnail(ui, cx.pdfs, &c, area, &look, self.for_canvas, file.as_deref());
                let corner = |ui: &mut Ui, area: Rect| {
                    let more = corner_button(ui, &c, area, ("own menu", t.id), sym::MoreVert, c.text, false, "Template actions");
                    egui::Popup::menu(&more).frame(Frame::NONE).show(|ui| {
                        widgets::menu(ui, &c, 200.0, |ui| {
                            let row = |ui: &mut Ui, symbol: &str, label: &str| {
                                widgets::menu_row(ui, &c, 38.0, false, label, "", 20.0, |p, r, color| theme::icon(p, r.center(), symbol, 20.0, color, false))
                                    .clicked()
                            };
                            if row(ui, sym::Edit, crate::lang::t("Rename")) {
                                step = Some(Step::Rename { id: t.id, name: t.name.clone(), first: true });
                            }
                            if row(ui, sym::Delete, crate::lang::t("Delete")) {
                                step = Some(Step::Delete { id: t.id, name: t.name.clone() });
                            }
                        });
                    });
                };
                if tile(ui, &c, &t.name, selected, picture, corner) {
                    picked = Some(look);
                }
            }
        });
        let plural = if left == 1 { "1 template".into() } else { format!("{left} templates") };
        let words = if left > 0 && self.for_canvas {
            format!("{plural} can't be used on an infinite canvas: only patterns that repeat.")
        } else if left > 0 {
            format!("{plural} with a picture or page can't be used here, because this page shows an imported PDF.")
        } else if plain_only {
            "Save the settings on the right as your own template.".into()
        } else {
            "Make one from these settings or a picture. To use a page you wrote yourself: open it, then ⋯ → Save page as template.".into()
        };
        let mut job = with_marks(&words, Weight::Normal.at(12.5), c.text_muted);
        job.wrap.max_width = ui.available_width();
        ui.label(job);
        if let Some(p) = picked {
            self.style = p;
        }
        if step.is_some() {
            self.step = step;
        }
    }

    /// The name, delete and problem dialogs of "My templates".
    fn steps(&mut self, ctx: &egui::Context, c: &Colors) {
        let Some(mut step) = self.step.take() else { return };
        let done: Result<bool, String> = match &mut step {
            Step::Name { picture, name, first } => match name_dialog(ctx, c, "Save as my template", crate::lang::t("Save"), name, first) {
                None => Ok(false),
                Some(None) => Ok(true),
                Some(Some(name)) => {
                    let made = match picture {
                        Some(path) => self.own.add_picture(&name, path),
                        None => self.own.add_style(&name, self.style),
                    };
                    made.map(|t| {
                        if t.kind != OwnKind::Settings {
                            self.style = t.style;
                        }
                        true
                    })
                }
            },
            Step::Rename { id, name, first } => match name_dialog(ctx, c, "Rename template", crate::lang::t("Rename"), name, first) {
                None => Ok(false),
                Some(None) => Ok(true),
                Some(Some(name)) => self.own.rename(*id, &name).map(|_| true),
            },
            Step::Delete { id, name } => {
                match confirm_dialog(ctx, c, &format!("Delete “{name}”?"), "Pages that use it keep it. This can't be undone.", crate::lang::t("Delete"), true) {
                    None => Ok(false),
                    Some(false) => Ok(true),
                    Some(true) => self.own.delete(*id).map(|_| true),
                }
            }
            Step::Problem(text) => Ok(confirm_dialog(ctx, c, crate::lang::t("My templates"), text, crate::lang::t("OK"), false).is_some()),
        };
        match done {
            Ok(true) => {}
            Ok(false) => self.step = Some(step),
            Err(e) => self.step = Some(Step::Problem(e)),
        }
    }

    fn preview(&self, ui: &Ui, pdfs: &mut Pdfs, c: &Colors, area: Rect) {
        let style = &self.style;
        ui.painter().rect(area, 16.0, c.desk, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        let (w, h, scale) = if self.for_canvas {
            // A patch showing about 510 x 280 pt of canvas.
            let scale = 132.0 / 280.0;
            (240f32.min(area.width() - 16.0) / scale, 280.0, scale)
        } else {
            // An A3 sheet's long side fits the preview; smaller sizes shrink in proportion.
            let room = area.width().min(area.height()) - 16.0;
            (style.width, style.height, (room / 1191.0).min(room / style.width.max(style.height)))
        };
        let paper = Rect::from_center_size(area.center(), vec2(w, h) * scale);
        ui.painter().add(theme::shadow(8.0).as_shape(paper, 4.0));
        let painter = ui.painter().with_clip_rect(paper.intersect(ui.clip_rect()));
        draw_paper(&painter, paper, paper.min, scale, style, self.for_canvas);
        if let Some(file) = self.background(style) {
            pdfs.paint(&painter, paper, [style.width, style.height], &file, 0, false);
        }
        ui.painter().rect_stroke(paper, 4.0, Stroke::new(1.0, c.outline), StrokeKind::Outside);
        let (words, fill, color) = if self.for_canvas {
            let words = format!("Infinite canvas · {} · {}", paper_name(style.paper).trim_end_matches(" colour"), style.template.label());
            (words, c.primary_soft, c.on_primary_soft)
        } else {
            let name = if self.pdf_page {
                "PDF page"
            } else if style.own != 0 {
                crate::lang::t("My template")
            } else {
                size_name(style)
            };
            (format!("{name} · {} × {} mm", mm(style.width), mm(style.height)), c.card, c.text_muted)
        };
        let galley = ui.painter().layout_no_wrap(words, Weight::SemiBold.at(11.5), color);
        let badge = Rect::from_min_size(pos2(area.left() + 10.0, area.bottom() - 36.0), vec2(galley.size().x + 20.0, 26.0));
        ui.painter().rect(badge, 13.0, fill, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        ui.painter().galley(badge.center() - galley.size() / 2.0, galley, color);
    }

    fn settings(&mut self, ui: &mut Ui, c: &Colors, screen: Vec2) {
        if self.style.own != 0 {
            let words = format!("{} × {} mm. A template with a picture or page keeps its size.", mm(self.style.width), mm(self.style.height));
            size_card(ui, c, sym::Straighten, "Size from your template", &words);
            return;
        }
        if self.pdf_page {
            let words =
                format!("From the PDF: {} × {} mm. PDF pages keep their size; the pattern still applies.", mm(self.style.width), mm(self.style.height));
            size_card(ui, c, sym::PictureAsPdf, "Size locked to PDF page", &words);
        } else {
            if !self.for_canvas {
                self.size_settings(ui, c, screen);
            }
            color_row(ui, c, crate::lang::t("Paper colour"), &mut self.style.paper, &theme::PAPERS, None);
        }
        let template = self.style.template;
        if template != Template::Blank {
            let auto = templates::main_color(&PageStyle { line_color: [0; 4], ..self.style });
            color_row(ui, c, crate::lang::t("Line colour"), &mut self.style.line_color, &theme::LINE_COLORS, Some(color32(auto)));
        }
        if template.has_accent() {
            let auto = templates::accent_color(&PageStyle { accent_color: [0; 4], ..self.style });
            color_row(ui, c, crate::lang::t("Accent colour"), &mut self.style.accent_color, &theme::LINE_COLORS, Some(color32(auto)));
        }
        if template.has_fill() {
            caps(ui, c, crate::lang::t("In the columns"), "");
            let fills = [Template::Blank, Template::Ruled, Template::Grid, Template::Dotted];
            let picked = fills.iter().position(|f| *f == self.style.fill).unwrap_or(1);
            if let Some(i) = widgets::segmented(ui, c, &[crate::lang::t("Blank"), crate::lang::t("Lines"), crate::lang::t("Grid"), crate::lang::t("Dots")], picked) {
                self.style.fill = fills[i];
            }
        }
        if template == Template::Cornell {
            caps(ui, c, crate::lang::t("Narrow column"), "");
            if let Some(i) = widgets::segmented(ui, c, &[crate::lang::t("Left"), crate::lang::t("Right")], usize::from(self.style.mirrored)) {
                self.style.mirrored = i == 1;
            }
        }
        if template.has_week() {
            caps(ui, c, crate::lang::t("Week starts on"), "");
            if let Some(i) = widgets::segmented(ui, c, &[crate::lang::t("Monday"), crate::lang::t("Sunday")], usize::from(!self.style.monday_first)) {
                self.style.monday_first = i == 0;
            }
        }
        if template != Template::Blank {
            Frame::new().fill(c.bg).stroke(Stroke::new(1.0, c.outline)).corner_radius(16).inner_margin(14).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if template.has_spacing() && !(template.has_fill() && self.style.fill == Template::Blank) {
                    ui.push_id("density", |ui| {
                        slider_row(ui, c, crate::lang::t("Line density"), crate::lang::t("How close together the lines or dots are"), crate::lang::t("Sparse"), crate::lang::t("Dense"), &mut self.style.density);
                    });
                    widgets::card_divider(ui, c);
                }
                ui.push_id("line width", |ui| {
                    slider_row(ui, c, crate::lang::t("Line width"), crate::lang::t("How bold the lines or dots are"), crate::lang::t("Thin"), crate::lang::t("Bold"), &mut self.style.line_width);
                });
            });
        }
    }

    /// Paper size (A3 ... Letter, the screen's shape, or any size) and which way round it is.
    fn size_settings(&mut self, ui: &mut Ui, c: &Colors, screen: Vec2) {
        let style = &mut self.style;
        let sideways = style.width > style.height;
        // The screen's shape, as wide (or high) as an A4 sheet's short side.
        let short = 595.0;
        let long = short * screen.max_elem() / screen.min_elem().max(1.0);
        let is_screen = (style.width.min(style.height) - short).abs() < 1.0 && (style.width.max(style.height) - long).abs() < 1.0;
        let named = size_name(style);
        // Custom stays picked while its sliders pass a size that has its own name.
        let custom = self.custom_picked || (named == crate::lang::t("Custom") && !is_screen);
        caps(ui, c, crate::lang::t("Paper size"), "");
        let turned = |w: f32, h: f32| if sideways { (h, w) } else { (w, h) };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (label, w, h) in PAPER_SIZES {
                if chip(ui, c, label, named == label && !custom) {
                    (style.width, style.height) = turned(w, h);
                    self.custom_picked = false;
                }
            }
            if chip(ui, c, crate::lang::t("Fit screen"), is_screen && !custom) {
                (style.width, style.height) = turned(short, long);
                self.custom_picked = false;
            }
            if chip(ui, c, crate::lang::t("Custom"), custom) {
                self.custom_picked = true;
            }
        });
        if custom {
            mm_row(ui, c, crate::lang::t("Width"), &mut style.width);
            mm_row(ui, c, crate::lang::t("Height"), &mut style.height);
        }
        if let Some(i) = widgets::segmented(ui, c, &[crate::lang::t("Portrait"), crate::lang::t("Landscape")], usize::from(sideways))
            && (i == 1) != sideways
        {
            std::mem::swap(&mut style.width, &mut style.height);
        }
    }
}

/// New notebook: the templates used last, and a way to all of them. True: "All templates".
pub fn quick_templates(ui: &mut Ui, cx: &mut Cx, style: &mut PageStyle, for_canvas: bool) -> bool {
    let c = cx.colors;
    let own = OwnTemplates::load(cx.store.root());
    let settings = &*cx.settings;
    // The user's own that is chosen now or was used last comes first.
    let mine = (!for_canvas)
        .then(|| std::iter::once(&*style).chain(&settings.recent_looks).find_map(|l| own.list.iter().find(|t| t.id == l.own && own.file(t.id).exists())))
        .flatten();
    let used: Vec<PageStyle> = settings.recent_looks.iter().copied().filter(|l| l.own == 0 && (!for_canvas || l.template.endless())).collect();
    let mut list: Vec<Template> = vec![];
    let usual = [Template::Ruled, Template::Grid, Template::Blank, Template::Dotted];
    for t in used.iter().map(|l| l.template).chain(settings.favourite_templates.iter().copied()).chain(usual) {
        if !list.contains(&t) && (!for_canvas || t.endless()) {
            list.push(t);
        }
    }
    let mut all = false;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 88.0), Sense::hover());
    let width = (row.width() - 40.0) / 5.0;
    let mut slot = 0;
    let mut tile = |ui: &mut Ui, pdfs: &mut Pdfs, label: &str, selected: bool, look: Option<(PageStyle, Option<PathBuf>)>| {
        let at = Rect::from_min_size(row.min + vec2(slot as f32 * (width + 10.0), 0.0), vec2(width, 88.0));
        slot += 1;
        let response = ui.interact(at, egui::Id::unique(("quick template", slot)), Sense::click());
        let card = Rect::from_min_size(at.min, vec2(width, 66.0));
        ui.painter().rect_filled(card, 12.0, if selected { c.primary_soft } else { c.desk });
        let edge = if selected {
            Stroke::new(2.0, c.primary)
        } else if response.hovered() {
            Stroke::new(2.0, c.text_faint)
        } else {
            Stroke::new(1.0, c.outline)
        };
        ui.painter().rect_stroke(card, 12.0, edge, StrokeKind::Inside);
        match look {
            Some((look, file)) => thumbnail(ui, pdfs, &c, Rect::from_center_size(card.center(), vec2(48.0, 54.0)), &look, for_canvas, file.as_deref()),
            None => theme::icon(ui.painter(), card.center(), sym::GridView, 24.0, c.primary, false),
        }
        let (weight, color) = if selected { (Weight::SemiBold, c.primary) } else { (Weight::Medium, c.text) };
        theme::text(ui.painter(), pos2(at.center().x, at.bottom() - 9.0), Align2::CENTER_CENTER, label, weight.at(11.5), color, width);
        response.clicked()
    };
    if let Some(t) = mine
        && tile(ui, cx.pdfs, &t.name, style.own == t.id, Some((t.style, Some(own.file(t.id)))))
    {
        *style = t.style;
    }
    for t in list.into_iter().take(if mine.is_some() { 3 } else { 4 }) {
        let selected = t == style.template && style.own == 0;
        // As it was set up last time; one not used yet takes the colours chosen now.
        let look = if selected {
            *style
        } else {
            used.iter().copied().find(|l| l.template == t).unwrap_or(PageStyle { template: t, ..without_own(*style) })
        };
        // Far apart: this small, a grid would be one grey block.
        let picture = PageStyle { density: 1, line_width: 3, ..look };
        if tile(ui, cx.pdfs, t.label(), selected, Some((picture, None))) {
            *style = on_size_of(look, without_own(*style));
        }
    }
    if tile(ui, cx.pdfs, crate::lang::t("All templates"), false, None) {
        all = true;
    }
    all
}

/// Saves a page as an own template, from the notebook editor's menus.
pub fn save_page(root: &Path, name: &str, page: &Page) -> Result<(), String> {
    OwnTemplates::load(root).add_page(name, page).map(|_| ())
}
