//! The More panel, the page template dialog, confirmations, the Pages bar and the selection bar.

use super::colours::dialog_button;
use super::widgets::{self, ButtonKind, Place};
use super::{BAR_SPAN, Confirm, EditorUi, Popup};
use crate::canvas::{Canvas, draw_paper, paint_page};
use crate::ink::HIGHLIGHTER_WIDTHS;
use crate::model::{Kind, PageStyle, Template};
use crate::theme::{self, Colors, Weight};
use crate::{Action, Cx, sym};
use eframe::egui::{self, Align2, Area, Color32, Margin, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

/// The wide Pages bar of Openink.
pub const PAGES_WIDTH: f32 = 164.0;

impl EditorUi {
    pub(super) fn more_panel(&mut self, ctx: &egui::Context, anchor: Rect, canvas: &mut Canvas, cx: &mut Cx, action: &mut Option<Action>) {
        let c = cx.colors;
        self.show_popup(ctx, Place::BelowRight(anchor), |this, ui| {
            widgets::surface(&c, 24.0, 18.0, Margin::same(14)).show(ui, |ui| {
                ui.set_width(234.0);
                ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                let page = canvas.current_page();
                let paged = canvas.book.kind == Kind::Pages;
                if !canvas.view_only && panel_row(ui, &c, sym::IosShare, crate::lang::t("Export"), crate::lang::t("PDF or pictures"), true).clicked() {
                    *action = Some(Action::Export(None));
                    this.popup = Popup::None;
                }
                if paged {
                    let title = if crate::lang::TR.get(){format!("SAYFA {} / {}",page+1,canvas.book.pages.len())}else{format!("PAGE {} OF {}", page + 1, canvas.book.pages.len())};
                    ui.label(egui::RichText::new(title).font(theme::caps()).color(c.text_faint));
                }
                let marked = canvas.book.pages[page].bookmarked;
                if !canvas.view_only {
                    let sub = if paged { crate::lang::t("Paper colour, lines") } else { crate::lang::t("Canvas paper and lines") };
                    let title = if paged { crate::lang::t("Page template") } else { crate::lang::t("Canvas template") };
                    if panel_row(ui, &c, sym::Palette, title, sub, true).clicked() {
                        this.template = Some(canvas.book.pages[page].style);
                        this.popup = Popup::None;
                    }
                }
                if paged {
                    let (title, sub) = if marked { (crate::lang::t("Remove bookmark"), crate::lang::t("This page is bookmarked")) } else { (crate::lang::t("Bookmark this page"), crate::lang::t("To find it again")) };
                    if panel_row(ui, &c, sym::Bookmark, title, sub, false).clicked() {
                        canvas.toggle_bookmark(page);
                    }
                }
                if panel_row(ui, &c, sym::Checklist, crate::lang::t("Tasks"), crate::lang::t("To-dos of this notebook"), true).clicked() {
                    this.tasks.get_or_insert_default();
                    this.popup = Popup::None;
                }
                if canvas.view_only {
                    return;
                }
                if paged && panel_row(ui, &c, sym::NoteAdd, crate::lang::t("Add page"), crate::lang::t("After this one"), false).clicked() {
                    canvas.add_page(page);
                    this.popup = Popup::None;
                }
                if paged && panel_row(ui, &c, sym::PictureAsPdf, crate::lang::t("Add PDF pages"), crate::lang::t("After this one"), false).clicked() {
                    *action = Some(Action::InsertPdf);
                    this.popup = Popup::None;
                }
                ui.horizontal(|ui| {
                    let several = paged && canvas.book.pages.len() > 1;
                    let each = if several { (ui.available_width() - 10.0) / 2.0 } else { ui.available_width() };
                    let clear = if paged { crate::lang::t("Clear page") } else { crate::lang::t("Clear canvas") };
                    if small_action(ui, &c, each, sym::InkEraser, clear, c.text).clicked() {
                        this.confirm = Some(Confirm::Clear(page));
                        this.popup = Popup::None;
                    }
                    if several && small_action(ui, &c, each, sym::Delete, crate::lang::t("Delete page"), c.danger).clicked() {
                        this.confirm = Some(Confirm::Delete(page));
                        this.popup = Popup::None;
                    }
                });
            });
        });
    }

    pub(super) fn template_dialog(&mut self, ctx: &egui::Context, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let Some(mut style) = self.template else { return };
        let paged = canvas.book.kind == Kind::Pages;
        let mut close = false;
        let outside = widgets::popup(ctx, "template", Place::Centre, Some(c.scrim), |ui| {
            let title = if paged { crate::lang::t("Page template") } else { crate::lang::t("Canvas template") };
            close = widgets::card(ui, &c, sym::Palette, title, |ui| {
                preview(ui, &c, &style, !paged);
                ui.horizontal(|ui| {
                    let each = (ui.available_width() - 24.0) / 4.0;
                    for template in Template::ALL {
                        let on = style.template == template;
                        let tile = widgets::tile(ui, &c, vec2(each, 54.0), 12.0, on, |p, r, color| {
                            template_glyph(p, r.center() - vec2(0.0, 8.0), template, color);
                            p.text(r.center() + vec2(0.0, 15.0), Align2::CENTER_CENTER, template.label(), Weight::Medium.at(12.0), color);
                        });
                        if tile.clicked() {
                            style.template = template;
                        }
                    }
                });
                if style.template != Template::Blank {
                    let mut density = style.density as i32;
                    widgets::label_row(ui, &c, crate::lang::t("Density"), Some(&density.to_string()));
                    widgets::step_slider(ui, &c, &mut density, 1, 10, 1, crate::lang::t("Further apart"), crate::lang::t("Closer together"));
                    style.density = density as u8;
                    let mut width = style.line_width as i32;
                    widgets::label_row(ui, &c, crate::lang::t("Line width"), Some(&width.to_string()));
                    widgets::step_slider(ui, &c, &mut width, 1, 10, 1, crate::lang::t("Thinner"), crate::lang::t("Thicker"));
                    style.line_width = width as u8;
                }
                widgets::label_row(ui, &c, crate::lang::t("Paper colour"), None);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for (paper, name) in theme::PAPERS {
                        let on = style.paper == paper.to_array();
                        let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                        if on {
                            ui.painter().circle(rect.center(), 14.5, c.primary_soft, Stroke::new(1.5, c.primary));
                        }
                        let radius = if response.hovered() && !on { 13.0 } else { 11.0 };
                        ui.painter().circle(rect.center(), radius, paper, Stroke::new(1.0, c.text_faint));
                        if response.on_hover_text(name).clicked() {
                            style.paper = paper.to_array();
                        }
                    }
                });
                let width = ui.available_width();
                if paged {
                    if widgets::button(ui, &c, width, ButtonKind::Primary, None, crate::lang::t("Apply to page"), true).clicked() {
                        canvas.set_page_style(canvas.current_page(), style);
                        self.template = None;
                    }
                    if widgets::button(ui, &c, width, ButtonKind::Secondary, None, crate::lang::t("Apply to all"), true).clicked() {
                        canvas.set_all_page_styles(style);
                        self.template = None;
                    }
                } else if widgets::button(ui, &c, width, ButtonKind::Primary, None, crate::lang::t("Apply"), true).clicked() {
                    canvas.set_page_style(0, style);
                    self.template = None;
                }
            });
        });
        if close || outside {
            self.template = None;
        } else if self.template.is_some() {
            self.template = Some(style);
        }
    }

    pub(super) fn confirm_dialog(&mut self, ctx: &egui::Context, canvas: &mut Canvas, c: &Colors) {
        let Some(confirm) = self.confirm else { return };
        let (title, message, yes) = match confirm {
            Confirm::Clear(_) if canvas.book.kind == Kind::Canvas => (crate::lang::t("Clear canvas?"), crate::lang::t("All ink and objects on it will be removed. You can undo this."), crate::lang::t("Clear")),
            Confirm::Clear(_) => (crate::lang::t("Clear current page?"), crate::lang::t("All ink and objects on it will be removed. You can undo this."), crate::lang::t("Clear")),
            Confirm::Delete(_) => (crate::lang::t("Delete page?"), crate::lang::t("The page and everything on it will be removed. You can undo this."), crate::lang::t("Delete")),
        };
        let mut answer = None;
        let outside = widgets::popup(ctx, "confirm", Place::Centre, Some(c.scrim), |ui| {
            widgets::surface(c, 24.0, 18.0, Margin::same(22)).show(ui, |ui| {
                ui.set_width(316.0);
                ui.spacing_mut().item_spacing = vec2(10.0, 14.0);
                ui.label(egui::RichText::new(title).font(theme::section()).color(c.text));
                ui.label(egui::RichText::new(message).font(theme::body()).color(c.text_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dialog_button(ui, c, yes, true).clicked() {
                        answer = Some(true);
                    }
                    if dialog_button(ui, c, crate::lang::t("Cancel"), false).clicked() {
                        answer = Some(false);
                    }
                });
            });
        });
        if answer == Some(true) {
            match confirm {
                Confirm::Clear(page) => canvas.clear_page(page),
                Confirm::Delete(page) => canvas.delete_page(page),
            }
        }
        if answer.is_some() || outside {
            self.confirm = None;
        }
    }

    pub(super) fn pages_panel(&mut self, ctx: &egui::Context, window: Rect, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        if canvas.book.kind != Kind::Pages {
            self.pages_open = false;
            return;
        }
        // Below the floating bars.
        let top = window.top() + BAR_SPAN + 12.0;
        let area = Rect::from_min_max(pos2(window.left(), top), pos2(window.left() + PAGES_WIDTH, window.bottom()));
        Area::new(egui::Id::unique("pages")).order(egui::Order::Middle).movable(false).fixed_pos(area.min).show(ctx, |ui| {
            let (panel, _) = ui.allocate_exact_size(area.size(), Sense::click());
            ui.painter().rect_filled(panel, 0.0, c.sidebar);
            ui.painter().vline(panel.right() - 0.5, panel.y_range(), Stroke::new(1.0, c.outline));
            let current = canvas.current_page();
            let head = Rect::from_min_size(panel.min, vec2(PAGES_WIDTH, 40.0));
            let count = format!("{} / {}", current + 1, canvas.book.pages.len());
            ui.painter().text(head.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, count, Weight::SemiBold.at(14.0), c.primary);
            ui.painter().hline(panel.x_range(), head.bottom(), Stroke::new(1.0, c.outline));
            let body = Rect::from_min_max(head.left_bottom() + vec2(8.0, 1.0), panel.max - vec2(8.0, 0.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.set_width(148.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add_space(7.0);
                    self.thumbnails(ui, canvas, cx, current);
                });
            });
        });
    }

    fn thumbnails(&mut self, ui: &mut egui::Ui, canvas: &mut Canvas, cx: &mut Cx, current: usize) {
        let c = cx.colors;
        let mut ribbons = vec![];
        let picture = PAGES_WIDTH - 24.0;
        for i in 0..canvas.book.pages.len() {
            let style = canvas.book.pages[i].style;
            let height = picture * style.height / style.width;
            let (card, response) = ui.allocate_exact_size(vec2(148.0, height + 40.0), Sense::click());
            let paper = Rect::from_min_size(pos2(card.center().x - picture / 2.0, card.top() + 4.0), vec2(picture, height));
            let menu = Rect::from_center_size(pos2(paper.right() - 14.0, paper.bottom() + 17.0), Vec2::splat(28.0));
            if i == current && self.pages_followed != Some(i) {
                response.scroll_to_me(None);
                self.pages_followed = Some(i);
            }
            if i == current {
                ui.painter().rect(card, 12.0, c.primary_soft, Stroke::new(1.5, c.primary), StrokeKind::Inside);
            } else if response.hovered() {
                ui.painter().rect_filled(card, 12.0, c.field);
            }
            if ui.is_rect_visible(card) {
                let page = &canvas.book.pages[i];
                paint_page(ui.painter(), paper, page, &canvas.book.assets, format!("thumbnail {}", page.id), cx.gpu, cx.pdfs);
                ui.painter().rect_stroke(paper, 2.0, Stroke::new(0.5, c.outline), StrokeKind::Outside);
                if page.bookmarked {
                    ribbons.push(Rect::from_min_size(pos2(paper.right() - 20.0, paper.top()), vec2(14.0, 21.0)));
                }
            }
            let font = if i == current { Weight::Bold } else { Weight::Medium }.at(11.5);
            let color = if i == current { c.primary } else { c.text_muted };
            ui.painter().text(pos2(paper.left() + 6.0, menu.center().y), Align2::LEFT_CENTER, i + 1, font, color);
            let more = ui.interact(menu, ui.scope_id().with(("page menu", i)), Sense::click());
            if more.hovered() {
                ui.painter().circle_filled(menu.center(), 14.0, c.outline);
            }
            theme::icon(ui.painter(), menu.center(), sym::MoreVert, 18.0, c.text_muted, false);
            if more.on_hover_text(crate::lang::t("Page options")).clicked() {
                self.popup = Popup::PageMenu(i, menu);
            } else if response.on_hover_text(if crate::lang::TR.get(){format!("Sayfa {}",i+1)}else{format!("Page {}", i + 1)}).clicked() {
                canvas.go_to_page(i);
                canvas.moved_at = ui.input(|input| input.time);
            }
        }
        for r in ribbons {
            let points = vec![r.left_top(), r.right_top(), r.right_bottom(), pos2(r.center().x, r.top() + r.height() * 0.73), r.left_bottom()];
            ui.painter().add(egui::Shape::Path(egui::epaint::PathShape {
                points,
                closed: true,
                fill: theme::BOOKMARK,
                stroke: Stroke::NONE.into(),
            }));
        }
        if canvas.view_only {
            return;
        }
        let (row, response) = ui.allocate_exact_size(vec2(148.0, 76.0), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(row, 10.0, c.field);
        }
        let dot = pos2(row.center().x, row.top() + 26.0);
        ui.painter().circle_filled(dot, 14.0, c.primary);
        theme::icon(ui.painter(), dot, sym::Add, 19.0, c.on_primary, false);
        ui.painter().text(pos2(row.center().x, row.top() + 57.0), Align2::CENTER_CENTER, crate::lang::t("Add page"), Weight::SemiBold.at(13.0), c.primary);
        if response.clicked() {
            canvas.add_page(canvas.book.pages.len() - 1);
        }
    }

    pub(super) fn page_menu(&mut self, ctx: &egui::Context, anchor: Rect, page: usize, canvas: &mut Canvas, c: &Colors) {
        if page >= canvas.book.pages.len() {
            self.popup = Popup::None;
            return;
        }
        self.show_popup(ctx, Place::Below(anchor), |this, ui| {
            widgets::menu(ui, c, 220.0, |ui| {
                let row = |ui: &mut egui::Ui, symbol: &str, label: &str| {
                    widgets::menu_row(ui, c, 38.0, false, label, "", 20.0, |p, r, color| theme::icon(p, r.center(), symbol, 20.0, color, false))
                        .clicked()
                };
                let mark = if canvas.book.pages[page].bookmarked { crate::lang::t("Remove bookmark") } else { crate::lang::t("Bookmark this page") };
                if row(ui, sym::Bookmark, mark) {
                    canvas.toggle_bookmark(page);
                    this.popup = Popup::None;
                }
                if canvas.view_only {
                    return;
                }
                if row(ui, sym::Add, crate::lang::t("Add page after")) {
                    canvas.add_page(page);
                    this.popup = Popup::None;
                }
                if canvas.book.pages.len() > 1 && row(ui, sym::Delete, crate::lang::t("Delete page")) {
                    this.confirm = Some(Confirm::Delete(page));
                    this.popup = Popup::None;
                }
            });
        });
    }

    /// The short bar beside what the lasso picked.
    pub(super) fn selection_bar(&mut self, ctx: &egui::Context, paper: Rect, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let Some(selection) = canvas.selection_rect(paper).filter(|_| !canvas.is_busy()) else { return };
        // Above the selection, below it when the bars are in the way.
        let above = selection.top() - 20.0 > paper.top() + 100.0 + 48.0;
        let y = if above { selection.top() - 20.0 } else { (selection.bottom() + 20.0).min(paper.bottom() - 56.0) };
        let edge=165f32.min(paper.width()*0.5);
        let x = selection.center().x.clamp(paper.left() + edge, paper.right() - edge);
        let pivot = if above { Align2::CENTER_BOTTOM } else { Align2::CENTER_TOP };
        Area::new(egui::Id::unique("selection bar")).movable(false).fade_in(false).pivot(pivot).fixed_pos(pos2(x, y)).show(ctx, |ui| {
            widgets::surface(&c, 24.0, 10.0, Margin::symmetric(6, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.set_height(38.0);
                    let (rect, colour) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                    if colour.hovered() {
                        ui.painter().circle_filled(rect.center(), 19.0, c.field);
                    }
                    widgets::rainbow(ui.painter(), rect.center(), 11.0, 0.0);
                    if colour.on_hover_text(crate::lang::t("Colour")).clicked() {
                        self.popup = Popup::SelectionColour(rect);
                    }
                    if action(ui,&c,sym::Remove,if cx.settings.tools.turkish{"Küçült"}else{"Shrink"},c.text_muted).clicked(){canvas.resize_selection(1./1.15);}
                    if action(ui,&c,sym::Add,if cx.settings.tools.turkish{"Büyüt"}else{"Enlarge"},c.text_muted).clicked(){canvas.resize_selection(1.15);}
                    let width = action(ui, &c, sym::LineWeight, crate::lang::t("Thickness"), c.text_muted);
                    if width.clicked() {
                        self.popup = Popup::SelectionWidth(width.rect);
                    }
                    if action(ui, &c, sym::ContentCopy, crate::lang::t("Copy"), c.text_muted).clicked() {
                        canvas.copy_selection();
                    }
                    if action(ui, &c, sym::ControlPointDuplicate, crate::lang::t("Duplicate"), c.text_muted).clicked() {
                        canvas.duplicate_selection();
                    }
                    if action(ui, &c, sym::Delete, crate::lang::t("Delete selection"), c.danger).clicked() {
                        canvas.delete_selection();
                    }
                });
            });
        });
    }

    pub(super) fn selection_widths(&mut self, ctx: &egui::Context, anchor: Rect, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let Some(first) = canvas.selection.as_ref().and_then(|s| s.strokes.first()) else {
            self.popup = Popup::None;
            return;
        };
        let marker = first.is_highlighter();
        let t = &cx.settings.tools;
        let presets = if marker { HIGHLIGHTER_WIDTHS.2 } else { t.pens[t.pen as usize].widths.values };
        let current = first.width;
        self.show_popup(ctx, Place::Above(anchor), |this, ui| {
            widgets::surface(&c, 22.0, 10.0, Margin::symmetric(8, 5)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for width in presets {
                        let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                        let on = width == current;
                        widgets::choice_background(ui.painter(), rect, 16.0, &c, on, &response, c.card);
                        let diameter = (9.0 * (width / presets[1]).powf(0.8)).clamp(3.0, 20.0);
                        ui.painter().circle_filled(rect.center(), diameter / 2.0, if on { c.on_primary_soft } else { c.text_muted });
                        if response.on_hover_text(widgets::points(width)).clicked() {
                            canvas.edit_selection(|s| s.width = width);
                            this.popup = Popup::None;
                        }
                    }
                });
            });
        });
    }
}

fn action(ui: &mut egui::Ui, c: &Colors, symbol: &str, tip: &str, tint: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
    if response.hovered() {
        ui.painter().circle_filled(rect.center(), 19.0, c.field);
    }
    theme::icon(ui.painter(), rect.center(), symbol, 20.0, tint, false);
    response.on_hover_text(tip)
}

/// A 54-high row of the More panel.
fn panel_row(ui: &mut egui::Ui, c: &Colors, symbol: &str, title: &str, sub: &str, chevron: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    ui.painter().rect_filled(rect, 14.0, if response.hovered() { c.outline } else { c.field });
    theme::icon(ui.painter(), pos2(rect.left() + 22.0, rect.center().y), symbol, 20.0, c.text_muted, false);
    let x = rect.left() + 42.0;
    let room = rect.right() - x - 30.0;
    theme::text(ui.painter(), pos2(x, rect.center().y - 8.0), Align2::LEFT_CENTER, title, Weight::Medium.at(13.0), c.text, room);
    theme::text(ui.painter(), pos2(x, rect.center().y + 9.0), Align2::LEFT_CENTER, sub, Weight::Normal.at(11.0), c.text_muted, room);
    if chevron {
        theme::icon(ui.painter(), pos2(rect.right() - 18.0, rect.center().y), sym::ChevronRight, 18.0, c.text_faint, false);
    }
    response
}

fn small_action(ui: &mut egui::Ui, c: &Colors, width: f32, symbol: &str, label: &str, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    ui.painter().rect_filled(rect, 14.0, if response.hovered() { c.outline } else { c.field });
    let galley = ui.painter().layout_no_wrap(label.to_owned(), Weight::Medium.at(12.5), color);
    let left = rect.center().x - (galley.size().x + 24.0) / 2.0;
    theme::icon(ui.painter(), pos2(left + 9.0, rect.center().y), symbol, 18.0, color, false);
    ui.painter().galley(pos2(left + 24.0, rect.center().y - galley.size().y / 2.0), galley, color);
    response
}

/// A piece of the chosen paper.
fn preview(ui: &mut egui::Ui, c: &Colors, style: &PageStyle, endless: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 108.0), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // As if looking at the top left part of a page.
    let origin = rect.min - if endless { Vec2::ZERO } else { vec2(0.0, 40.0) };
    draw_paper(&painter, rect, origin, 0.9, style, endless);
    ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, c.outline), StrokeKind::Outside);
}

fn template_glyph(p: &egui::Painter, at: egui::Pos2, template: Template, color: Color32) {
    let area = Rect::from_center_size(at, vec2(20.0, 20.0));
    let line = Stroke::new(1.2, color);
    p.rect_stroke(area, 3.0, line, StrokeKind::Inside);
    for k in [-4.0, 1.0, 6.0] {
        match template {
            Template::Blank => {}
            Template::Ruled => {
                p.hline(area.x_range().shrink(3.0), at.y + k - 1.0, line);
            }
            Template::Grid => {
                p.hline(area.x_range(), at.y + k - 1.0, line);
                p.vline(at.x + k - 1.0, area.y_range(), line);
            }
            Template::Dotted => {
                for j in [-4.0, 1.0, 6.0] {
                    p.circle_filled(at + vec2(k - 1.0, j - 1.0), 1.1, color);
                }
            }
        }
    }
}
