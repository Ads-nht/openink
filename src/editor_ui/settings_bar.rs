//! The bar under the dock with the current tool's settings, and its small menus.

use super::widgets::{self, Place};
use super::{EditorUi, GAP, Popup, icons};
use crate::canvas::{Canvas, EraserFilter, Favourite, PenSettings, Tool, Tools, Widths};
use crate::ink::{HIGHLIGHTER_ALPHA, HIGHLIGHTER_WIDTHS, LineStyle, PenType, Tip};
use crate::theme::{self, Colors, Weight};
use crate::{Action, Cx, sym};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

const FAVOURITES: usize = 6;

impl EditorUi {
    pub(super) fn settings_bar(&mut self, ctx: &egui::Context, rect: Rect, centre: f32, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let dark = canvas.paper_is_dark();
        // Kept centred on the dock but inside the window.
        let id = egui::Id::unique("options");
        let half = egui::AreaState::load(ctx, id).and_then(|s| s.size).map_or(0.0, |s| s.x / 2.0);
        let low = rect.left() + GAP + half;
        let x = centre.min(rect.right() - GAP - half).max(low);
        Self::bar(ctx, "options", pos2(x, rect.top() + 64.0), Align2::CENTER_TOP, &c, false, |ui| {
            let tool = cx.settings.tools.tool;
            match tool {
                Tool::Pen => self.pen_bar(ui, dark, cx),
                Tool::Highlighter => {
                    self.colour_swatches(ui, dark, cx, 30.0);
                    widgets::divider(ui, &c, 18.0);
                    self.width_dots(ui, cx);
                }
                Tool::Eraser => self.eraser_bar(ui, cx),
                Tool::Lasso => self.lasso_bar(ui, canvas, cx),
            }
            widgets::divider(ui, &c, 18.0);
            let open = matches!(self.popup, Popup::Card(..));
            let rest = if open { c.primary_soft } else { c.field };
            let tune = widgets::circle_button(ui, &c, 32.0, sym::Tune, 18.0, open, rest, crate::lang::t("Tool settings"));
            self.debug_anchor("tune", tune.rect);
            if tune.clicked() {
                self.popup = Popup::Card(tool, tune.rect);
            }
        });
    }

    fn pen_bar(&mut self, ui: &mut egui::Ui, dark: bool, cx: &mut Cx) {
        let c = cx.colors;
        let t = &cx.settings.tools;
        let (kind, line) = (t.pen, t.line);
        let pen = widgets::pill(ui, &c, 19.0, kind.label(), true, true, |p, at, color| icons::pen(p, at, 19.0, kind, color, color));
        self.debug_anchor("pen-pill", pen.rect);
        if pen.clicked() {
            self.popup = Popup::PenMenu(pen.rect);
        }
        if kind == PenType::Ballpoint {
            let pill = widgets::pill(ui, &c, 24.0, line.label(), false, true, |p, at, color| line_sample(p, at, 24.0, line, color));
            self.debug_anchor("line-pill", pill.rect);
            if pill.clicked() {
                self.popup = Popup::LineMenu(pill.rect);
            }
        }
        widgets::divider(ui, &c, 18.0);
        self.colour_swatches(ui, dark, cx, 30.0);
        widgets::divider(ui, &c, 18.0);
        self.width_dots(ui, cx);
        if cx.settings.tools.favourites.is_empty() {
            return;
        }
        widgets::divider(ui, &c, 18.0);
        for i in 0..cx.settings.tools.favourites.len() {
            let f = cx.settings.tools.favourites[i];
            let t = &cx.settings.tools;
            let on = t.pen == f.kind && t.pens[f.kind as usize].color == f.color && t.pens[f.kind as usize].widths.current() == f.width;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
            widgets::choice_background(ui.painter(), rect, 16.0, &c, on, &response, c.card);
            let sample = Rect::from_center_size(rect.center(), vec2(24.0, 20.0));
            let tip = sample_tip(f.kind, &cx.settings.tools);
            self.ink_sample(ui.painter(), cx.gpu, sample, rect, tip, f.color, f.width.min(5.0));
            let label = format!("Favourite: {}, {}", f.kind.label(), widgets::points(f.width));
            if response.on_hover_text(label).clicked() {
                use_favourite(&mut cx.settings.tools, f);
            }
        }
    }

    /// The three width circles of the pen or the highlighter.
    fn width_dots(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        let widths = widths_of(t);
        let middle = widths.values[1];
        for i in 0..3 {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
            let on = widths.selected == i && widths.custom.is_none();
            widgets::choice_background(ui.painter(), rect, 16.0, &c, on, &response, c.card);
            let diameter = (9.0 * (widths.values[i] / middle).powf(0.8)).clamp(3.0, 20.0);
            ui.painter().circle_filled(rect.center(), diameter / 2.0, if on { c.on_primary_soft } else { c.text_muted });
            if i == 1 {
                self.debug_anchor("width", rect);
            }
            if response.on_hover_text(widgets::points(widths.values[i])).clicked() {
                if on {
                    self.popup = Popup::Width(rect);
                } else {
                    widths.pick(i);
                }
            }
        }
    }

    pub(super) fn width_popup(&mut self, ctx: &egui::Context, anchor: Rect, cx: &mut Cx) {
        let c = cx.colors;
        // Roughly centred under the circle.
        let place = Place::BelowRight(anchor.translate(vec2(150.0, -4.0)));
        self.show_popup(ctx, place, |_, ui| {
            widgets::surface(&c, 22.0, 10.0, egui::Margin::symmetric(8, 5)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let t = &mut cx.settings.tools;
                    let limits = width_limits(t);
                    let mut width = widths_of(t).current();
                    widgets::width_slider(ui, &c, 170.0, &mut width, limits);
                    widths_of(t).set_current(width);
                    let galley = ui.painter().layout_no_wrap(widgets::points(width), Weight::SemiBold.at(12.5), c.text);
                    let (pill, _) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 32.0), Sense::hover());
                    ui.painter().rect_filled(pill, 16.0, c.field);
                    ui.painter().galley(pill.center() - galley.size() / 2.0, galley, c.text);
                });
            });
        });
    }

    fn eraser_bar(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        if let Some(i) = widgets::segmented(ui, &c, &[crate::lang::t("Partial"), crate::lang::t("Whole stroke")], t.eraser_whole as usize) {
            t.eraser_whole = i == 1;
        }
        widgets::divider(ui, &c, 18.0);
        for (i, (ring, name)) in [(7.0, "small eraser"), (14.0, "medium eraser"), (20.0, "large eraser")].into_iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
            let on = t.eraser_size == i;
            widgets::choice_background(ui.painter(), rect, 16.0, &c, on, &response, c.card);
            let color = if on { c.on_primary_soft } else { c.text };
            ui.painter().circle_stroke(rect.center(), ring / 2.0, Stroke::new(1.5, color));
            if response.on_hover_text(name).clicked() {
                t.eraser_size = i;
            }
        }
        widgets::divider(ui, &c, 18.0);
        let keep = !t.back_to_pen_after_erasing;
        let label = if t.turkish { "Silgi seçili kalsın" } else { "Keep eraser selected" };
        if widgets::circle_button(ui,&c,32.,sym::Repeat,18.,keep,c.card,label).clicked() {
            t.back_to_pen_after_erasing = keep;
        }
        for (filter, symbol, tip) in [
            (EraserFilter::InkOnly, sym::InkPen, crate::lang::t("Ink only")),
            (EraserFilter::HighlighterOnly, sym::InkHighlighter, crate::lang::t("Highlighter only")),
        ] {
            let on = t.eraser_filter == filter;
            if widgets::circle_button(ui, &c, 32.0, symbol, 18.0, on, c.card, tip).clicked() {
                t.eraser_filter = if on { EraserFilter::All } else { filter };
            }
        }
    }

    fn lasso_bar(&mut self, ui: &mut egui::Ui, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        if let Some(i) = widgets::segmented(ui, &c, &[crate::lang::t("Freehand"), crate::lang::t("Rectangle")], t.lasso_rectangle as usize) {
            t.lasso_rectangle = i == 1;
        }
        widgets::divider(ui, &c, 18.0);
        if widgets::circle_button(ui, &c, 32.0, sym::TouchApp, 18.0, t.lasso_touch, c.card, crate::lang::t("Select on touch")).clicked() {
            t.lasso_touch = !t.lasso_touch;
        }
        widgets::divider(ui, &c, 18.0);
        let paste = widgets::pill(ui, &c, 16.0, crate::lang::t("Paste"), false, canvas.can_paste(), |p, at, color| {
            theme::icon(p, at, sym::ContentPaste, 16.0, color, false)
        });
        if paste.clicked() {
            canvas.paste();
        }
    }

    pub(super) fn line_menu(&mut self, ctx: &egui::Context, anchor: Rect, cx: &mut Cx) {
        let c = cx.colors;
        self.show_popup(ctx, Place::Below(anchor), |this, ui| {
            widgets::menu(ui, &c, 200.0, |ui| {
                for line in LineStyle::ALL {
                    let on = cx.settings.tools.line == line;
                    let row = widgets::menu_row(ui, &c, 40.0, on, line.label(), "", 36.0, |p, r, color| {
                        line_sample(p, r.center(), 36.0, line, color)
                    });
                    if row.clicked() {
                        cx.settings.tools.line = line;
                        this.popup = Popup::None;
                    }
                }
            });
        });
    }

    pub(super) fn pen_menu(&mut self, ctx: &egui::Context, anchor: Rect, cx: &mut Cx) {
        let c = cx.colors;
        self.show_popup(ctx, Place::Below(anchor), |this, ui| {
            widgets::menu(ui, &c, 316.0, |ui| {
                for kind in PenType::ALL {
                    let t = &cx.settings.tools;
                    let on = t.pen == kind;
                    let PenSettings { widths, .. } = t.pens[kind as usize];
                    let row = widgets::menu_row(ui, &c, 52.0, on, "", "", 24.0, |p, r, color| {
                        icons::pen(p, r.center(), 23.0, kind, color, color)
                    });
                    let color = if on { c.on_primary_soft } else { c.text };
                    let x = row.rect.left() + 48.0;
                    ui.painter().text(pos2(x, row.rect.center().y - 8.0), Align2::LEFT_CENTER, kind.label(), Weight::Medium.at(14.5), color);
                    ui.painter().text(pos2(x, row.rect.center().y + 10.0), Align2::LEFT_CENTER, kind.hint(), Weight::Normal.at(11.5), c.text_muted);
                    let sample = Rect::from_center_size(pos2(row.rect.right() - 36.0, row.rect.center().y), vec2(56.0, 30.0));
                    let ink = if on { c.on_primary_soft } else { c.text };
                    let width = (widths.current() * 1.8).clamp(1.5, 9.0);
                    let tip = sample_tip(kind, &cx.settings.tools);
                    this.ink_sample(ui.painter(), cx.gpu, sample, row.rect, tip, ink.to_array(), width);
                    if row.clicked() {
                        cx.settings.tools.pen = kind;
                        this.popup = Popup::None;
                    }
                }
                widgets::card_divider(ui, &c);
                this.favourite_rows(ui, &c, cx);
            });
        });
    }

    fn favourite_rows(&mut self, ui: &mut egui::Ui, c: &Colors, cx: &mut Cx) {
        widgets::menu_label(ui, c, crate::lang::t("Favourites"));
        let mut remove = None;
        for (i, f) in cx.settings.tools.favourites.clone().into_iter().enumerate() {
            let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(row, 12.0, c.field);
            }
            let sample = Rect::from_min_size(pos2(row.left() + 12.0, row.center().y - 13.0), vec2(44.0, 26.0));
            let tip = sample_tip(f.kind, &cx.settings.tools);
            self.ink_sample(ui.painter(), cx.gpu, sample, row, tip, c.text.to_array(), (f.width * 1.8).clamp(1.5, 7.0));
            let name = format!("{}, {}", f.kind.label(), widgets::points(f.width));
            theme::text(ui.painter(), pos2(row.left() + 68.0, row.center().y), Align2::LEFT_CENTER, &name, Weight::Medium.at(14.0), c.text, 170.0);
            let close = Rect::from_center_size(pos2(row.right() - 17.0, row.center().y), Vec2::splat(34.0));
            let x = ui.interact(close, ui.scope_id().with(("remove favourite", i)), Sense::click());
            if x.hovered() {
                ui.painter().circle_filled(close.center(), 15.0, c.outline);
            }
            theme::icon(ui.painter(), close.center(), sym::Close, 18.0, c.text_muted, false);
            if x.on_hover_text(crate::lang::t("Remove")).clicked() {
                remove = Some(i);
            } else if response.clicked() {
                use_favourite(&mut cx.settings.tools, f);
                self.popup = Popup::None;
            }
        }
        let t = &mut cx.settings.tools;
        if let Some(i) = remove {
            t.favourites.remove(i);
        }
        let p = t.pens[t.pen as usize];
        let current = Favourite { kind: t.pen, color: p.color, width: p.widths.current() };
        let (symbol, label, sub, enabled) = if t.favourites.contains(&current) {
            (sym::Star, crate::lang::t("This pen is a favourite"), "", false)
        } else if t.favourites.len() >= FAVOURITES {
            (sym::Add, crate::lang::t("Remove one to save another"), "", false)
        } else {
            (sym::Add, crate::lang::t("Save this pen"), crate::lang::t("Its colour and width too"), true)
        };
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), if enabled { Sense::click() } else { Sense::hover() });
        if enabled && response.hovered() {
            ui.painter().rect_filled(row, 12.0, c.field);
        }
        let color = if enabled { c.text } else { c.text_faint };
        theme::icon(ui.painter(), pos2(row.left() + 24.0, row.center().y), symbol, 20.0, color, false);
        let x = row.left() + 48.0;
        let lift = if sub.is_empty() { 0.0 } else { 8.0 };
        ui.painter().text(pos2(x, row.center().y - lift), Align2::LEFT_CENTER, label, Weight::Medium.at(14.0), color);
        ui.painter().text(pos2(x, row.center().y + 10.0), Align2::LEFT_CENTER, sub, Weight::Normal.at(11.5), c.text_muted);
        if response.clicked() {
            t.favourites.push(current);
        }
    }

    pub(super) fn switch_menu(&mut self, ctx: &egui::Context, anchor: Rect, canvas: &Canvas, cx: &mut Cx, action: &mut Option<Action>) {
        let c = cx.colors;
        let mut books: Vec<_> = cx.library.notebooks.iter().filter(|n| n.id != canvas.book.id).collect();
        books.sort_by_key(|n| std::cmp::Reverse(n.modified));
        self.show_popup(ctx, Place::Below(anchor), |this, ui| {
            widgets::menu(ui, &c, 280.0, |ui| {
                widgets::menu_label(ui, &c, crate::lang::t("Recent notebooks"));
                if books.is_empty() {
                    ui.add_space(4.0);
                    widgets::hint(ui, &c, "   No other notebooks yet");
                    ui.add_space(8.0);
                }
                for n in books.iter().take(8) {
                    let title = if n.title.trim().is_empty() { crate::lang::t("Untitled") } else { &n.title };
                    let symbol = if n.kind == crate::model::Kind::Canvas { sym::AllInclusive } else { sym::Description };
                    let row = widgets::menu_row(ui, &c, 40.0, false, title, "", 20.0, |p, r, color| {
                        theme::icon(p, r.center(), symbol, 20.0, color, false)
                    });
                    if row.clicked() {
                        *action = Some(Action::Open(n.id.clone()));
                        this.popup = Popup::None;
                    }
                }
            });
        });
    }
}

pub(super) fn widths_of(t: &mut Tools) -> &mut Widths {
    if t.tool == Tool::Highlighter { &mut t.highlighter_widths } else { &mut t.pens[t.pen as usize].widths }
}

pub(super) fn width_limits(t: &Tools) -> (f32, f32, f32) {
    if t.tool == Tool::Highlighter {
        (HIGHLIGHTER_WIDTHS.0, HIGHLIGHTER_WIDTHS.1, 1.0)
    } else {
        (t.pen.widths().0, t.pen.widths().1, 0.1)
    }
}

fn use_favourite(t: &mut Tools, f: Favourite) {
    t.pen = f.kind;
    let p = &mut t.pens[f.kind as usize];
    p.color = f.color;
    match p.widths.values.iter().position(|w| *w == f.width) {
        Some(i) => p.widths.pick(i),
        None => p.widths.custom = Some(f.width),
    }
}

pub(super) fn sample_tip(kind: PenType, t: &Tools) -> Tip {
    Tip::Pen { kind, line: LineStyle::Solid, pressure: t.pens[kind as usize].pressure, nib: t.nib }
}

/// The highlighter's colour as it is stored in strokes.
pub(super) fn marker([r, g, b, _]: [u8; 4]) -> [u8; 4] {
    [r, g, b, HIGHLIGHTER_ALPHA]
}

/// A short line in this style, `width` long, around `at`.
pub(super) fn line_sample(p: &Painter, at: Pos2, width: f32, line: LineStyle, color: egui::Color32) {
    let (dash, gap): (f32, f32) = match line {
        LineStyle::Solid => (width, 0.0),
        LineStyle::Dashed => (5.0, 4.0),
        LineStyle::LongDash => (10.0, 4.0),
        LineStyle::Dotted => (1.0, 4.0),
    };
    let mut x = at.x - width / 2.0 + 1.0;
    let end = at.x + width / 2.0 - 1.0;
    while x < end {
        let to = (x + dash).min(end);
        p.line_segment([pos2(x, at.y), pos2(to, at.y)], Stroke::new(2.0, color));
        p.circle_filled(pos2(x, at.y), 1.0, color);
        p.circle_filled(pos2(to, at.y), 1.0, color);
        x = to + gap.max(0.1);
    }
}
