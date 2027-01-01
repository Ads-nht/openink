//! The page manager (ui/EditorPanels.kt): a picture of every page, select several, drag to
//! reorder, insert, duplicate, delete and bookmark. Also the menu of one page.

use super::widgets;
use super::{EditorUi, Popup};
use crate::canvas::{Canvas, paint_page};
use crate::model::Id;
use crate::template_ui::{confirm_dialog, modal};
use crate::theme::{self, Colors, Weight};
use crate::{Cx, sym};
use eframe::egui::{self, Align2, Color32, Frame, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use std::collections::HashSet;

/// What was picked in a page's menu.
#[derive(Clone, Copy)]
pub(super) enum PageChoice {
    InsertBefore,
    InsertAfter,
    Duplicate,
    Template,
    Bookmark,
    Save,
    All,
    Delete,
}

/// The menu of page `number` (1-based). The Pages bar (`rail`) has entries the manager shows as
/// buttons.
pub(super) fn page_actions(ui: &mut Ui, c: &Colors, number: usize, canvas: &Canvas, rail: bool) -> Option<PageChoice> {
    let page = &canvas.book.pages[number - 1];
    let editable = !canvas.view_only;
    let mut chosen = None;
    widgets::menu(ui, c, 232.0, |ui| {
        widgets::menu_label(ui, c, &format!("Page {number}"));
        let row = |ui: &mut Ui, symbol: &str, label: &str, tint: Color32| {
            widgets::menu_row(ui, c, 38.0, false, label, "", 20.0, |p, r, _| theme::icon(p, r.center(), symbol, 20.0, tint, false)).clicked()
        };
        if editable {
            if row(ui, sym::VerticalAlignTop, crate::lang::t("Insert page before"), c.text) {
                chosen = Some(PageChoice::InsertBefore);
            }
            if row(ui, sym::VerticalAlignBottom, crate::lang::t("Insert page after"), c.text) {
                chosen = Some(PageChoice::InsertAfter);
            }
            if row(ui, sym::ContentCopy, crate::lang::t("Duplicate"), c.text) {
                chosen = Some(PageChoice::Duplicate);
            }
            if rail && row(ui, sym::GridOn, crate::lang::t("Page template"), c.text) {
                chosen = Some(PageChoice::Template);
            }
        }
        if rail {
            let (symbol, label) = if page.bookmarked { (sym::Bookmark, crate::lang::t("Remove bookmark")) } else { (sym::BookmarkBorder, crate::lang::t("Bookmark")) };
            if row(ui, symbol, label, c.text) {
                chosen = Some(PageChoice::Bookmark);
            }
        }
        // A page with a PDF or picture behind it can't be made into a template.
        if editable && page.pdf.is_none() && row(ui, sym::NoteAdd, crate::lang::t("Save as template"), c.text) {
            chosen = Some(PageChoice::Save);
        }
        if rail && row(ui, sym::GridView, crate::lang::t("All pages"), c.text) {
            chosen = Some(PageChoice::All);
        }
        // The last page stays.
        if editable && canvas.book.pages.len() > 1 {
            widgets::card_divider(ui, c);
            if row(ui, sym::Delete, crate::lang::t("Delete"), c.danger) {
                chosen = Some(PageChoice::Delete);
            }
        }
    });
    chosen
}

/// The page being dragged.
struct Drag {
    id: Id,
    /// The order as it would be if it were dropped now.
    order: Vec<Id>,
    /// Where on the card it is held.
    grab: Vec2,
}

#[derive(Default)]
pub(super) struct Organizer {
    pub selecting: bool,
    pub picked: HashSet<Id>,
    bookmarked_only: bool,
    drag: Option<Drag>,
    /// Pages waiting for a yes to be deleted.
    pub confirm: Option<Vec<Id>>,
    /// "Move after page…": the number typed so far, and whether the field still wants the focus.
    pub move_after: Option<(String, bool)>,
    scrolled: bool,
}

impl Organizer {
    /// Escape: closes what is innermost. False when only the manager itself is left.
    pub fn back(&mut self) -> bool {
        let inner = self.confirm.take().is_some() || self.move_after.take().is_some() || self.drag.take().is_some();
        if !inner && self.selecting {
            self.selecting = false;
            self.picked.clear();
            return true;
        }
        inner
    }
}

fn indices(canvas: &Canvas, ids: impl Fn(&Id) -> bool) -> Vec<usize> {
    canvas.book.pages.iter().enumerate().filter(|(_, p)| ids(&p.id)).map(|(i, _)| i).collect()
}

/// A 36-high header pill ("Select", "Bookmarked (3)"), lit when on.
fn header_pill(ui: &mut Ui, c: &Colors, label: &str, symbol: &str, on: bool) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), Weight::SemiBold.at(13.0), c.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 50.0, 36.0), Sense::click());
    widgets::choice_background(ui.painter(), rect, 18.0, c, on, &response, c.field);
    let color = if on { c.on_primary_soft } else { c.text };
    theme::icon(ui.painter(), pos2(rect.left() + 20.0, rect.center().y), symbol, 18.0, color, on);
    ui.painter().text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, label, Weight::SemiBold.at(13.0), color);
    response.clicked()
}

/// A 44-high button of the select bar.
fn bar_pill(ui: &mut Ui, c: &Colors, label: &str, symbol: &str, enabled: bool, tint: Color32, chevron: bool) -> Response {
    let color = if enabled { tint } else { c.text_faint };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), Weight::SemiBold.at(14.0), color);
    let width = galley.size().x + 60.0 + if chevron { 20.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), if enabled { Sense::click() } else { Sense::hover() });
    ui.painter().rect_filled(rect, 22.0, if enabled && response.hovered() { c.outline } else { c.field });
    theme::icon(ui.painter(), pos2(rect.left() + 24.0, rect.center().y), symbol, 20.0, color, false);
    ui.painter().galley(pos2(rect.left() + 40.0, rect.center().y - galley.size().y / 2.0), galley, color);
    if chevron {
        theme::icon(ui.painter(), pos2(rect.right() - 20.0, rect.center().y), sym::ExpandMore, 18.0, color, false);
    }
    response
}

fn dashed_tile(p: &egui::Painter, rect: Rect, fill: Color32, line: Color32) {
    p.rect_filled(rect, 16.0, fill);
    let r = rect.shrink(1.0);
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&corners, Stroke::new(1.5, line), 6.0, 5.0));
}

const COVER_RATIO: f32 = 236.0 / 198.0;
const SPACE: f32 = 18.0;

impl EditorUi {
    pub(super) fn organizer(&mut self, ctx: &egui::Context, canvas: &mut Canvas, cx: &mut Cx) {
        let Some(mut o) = self.organizer.take() else { return };
        let c = cx.colors;
        let window = ctx.content_rect();
        let size = vec2(900f32.min(window.width() - 80.0), window.height() - 80.0);
        let ids: Vec<Id> = canvas.book.pages.iter().map(|p| p.id.clone()).collect();
        o.picked.retain(|id| ids.contains(id));
        let (close, outside) = modal(ctx, &c, "page-manager", 0.0, |ui| {
            let (card, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.set_clip_rect(card);
            let mut close = false;

            let head = Rect::from_min_size(card.min, vec2(size.x, 72.0));
            let title = if o.selecting { if crate::lang::TR.get(){format!("{} seçili",o.picked.len())}else{format!("{} selected", o.picked.len())} } else { if crate::lang::TR.get(){format!("Sayfalar ({})",ids.len())}else{format!("Pages ({})", ids.len())} };
            theme::text(ui.painter(), head.left_center() + vec2(24.0, 0.0), Align2::LEFT_CENTER, &title, theme::dialog_title(), c.text, size.x - 440.0);
            let buttons = Rect::from_min_max(pos2(head.left() + 200.0, head.top() + 16.0), pos2(head.right() - 20.0, head.bottom() - 16.0));
            let mut row = ui.new_child(UiBuilder::new().id_salt("head").max_rect(buttons).layout(Layout::right_to_left(egui::Align::Center)));
            row.spacing_mut().item_spacing.x = 12.0;
            if widgets::circle_button(&mut row, &c, 40.0, sym::Close, 20.0, false, c.field, crate::lang::t("Close")).clicked() {
                close = true;
            }
            let marks = canvas.book.pages.iter().filter(|p| p.bookmarked).count();
            if header_pill(&mut row, &c, &if crate::lang::TR.get(){format!("Yer imleri ({marks})")}else{format!("Bookmarked ({marks})")}, sym::Bookmark, o.bookmarked_only) {
                o.bookmarked_only = !o.bookmarked_only;
            }
            if header_pill(&mut row, &c, if o.selecting { crate::lang::t("Done") } else { crate::lang::t("Select") }, sym::CheckCircle, o.selecting) {
                o.selecting = !o.selecting;
                o.picked.clear();
                o.drag = None;
            }
            ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, c.outline));

            let editable = !canvas.view_only;
            let can_drag = editable && !o.bookmarked_only && !o.selecting;
            let mut top = head.bottom() + 1.0;
            if can_drag || o.selecting {
                let hint = if o.selecting { if crate::lang::TR.get(){"Seçmek için sayfalara dokun"}else{"Tap pages to select them"} } else { if crate::lang::TR.get(){"Taşımak için sayfayı basılı tutup sürükle"}else{"Press and hold a page, then drag to move it"} };
                ui.painter().text(pos2(card.left() + 24.0, top + 18.0), Align2::LEFT_CENTER, hint, theme::meta(), c.text_muted);
                top += 30.0;
            }
            let bottom = if o.selecting { card.bottom() - 75.0 } else { card.bottom() - 2.0 };
            let grid = Rect::from_min_max(pos2(card.left() + 24.0, top), pos2(card.right() - 12.0, bottom));
            if self.page_grid(ui, grid, &mut o, canvas, cx, can_drag) {
                close = true;
            }

            if o.selecting {
                ui.painter().hline(card.x_range(), bottom, Stroke::new(1.0, c.outline));
                let bar = Rect::from_min_max(pos2(card.left() + 24.0, bottom + 14.0), pos2(card.right() - 24.0, card.bottom() - 16.0));
                let shown: Vec<Id> = canvas.book.pages.iter().filter(|p| !o.bookmarked_only || p.bookmarked).map(|p| p.id.clone()).collect();
                let all = !shown.is_empty() && shown.iter().all(|id| o.picked.contains(id));
                let mut left = ui.new_child(UiBuilder::new().id_salt("bar").max_rect(bar).layout(Layout::left_to_right(egui::Align::Center)));
                if bar_pill(&mut left, &c, if all { "Select none" } else { crate::lang::t("Select all") }, sym::SelectAll, true, c.text, false).clicked() {
                    for id in &shown {
                        if all { o.picked.remove(id) } else { o.picked.insert(id.clone()) };
                    }
                }
                if !editable {
                    left.label(egui::RichText::new("View only: turn it off (eye button) to move or delete pages").font(theme::meta()).color(c.text_muted));
                } else {
                    let mut right = ui.new_child(UiBuilder::new().id_salt("bar end").max_rect(bar).layout(Layout::right_to_left(egui::Align::Center)));
                    right.spacing_mut().item_spacing.x = 10.0;
                    let count = o.picked.len();
                    if bar_pill(&mut right, &c, crate::lang::t("Delete"), sym::Delete, count > 0 && count < ids.len(), c.danger, false).clicked() {
                        o.confirm = Some(o.picked.iter().cloned().collect());
                    }
                    let more = bar_pill(&mut right, &c, crate::lang::t("Move"), sym::DriveFileMove, count > 0, c.text, true);
                    if count > 0 {
                        egui::Popup::menu(&more).frame(Frame::NONE).show(|ui| {
                            widgets::menu(ui, &c, 232.0, |ui| {
                                widgets::menu_label(ui, &c, &if count == 1 { "Move 1 page".into() } else { format!("Move {count} pages") });
                                let row = |ui: &mut Ui, symbol: &str, label: &str| {
                                    widgets::menu_row(ui, &c, 38.0, false, label, "", 20.0, |p, r, color| {
                                        theme::icon(p, r.center(), symbol, 20.0, color, false)
                                    })
                                    .clicked()
                                };
                                let picked = indices(canvas, |id| o.picked.contains(id));
                                if row(ui, sym::VerticalAlignTop, crate::lang::t("Move to start")) {
                                    canvas.move_pages(&picked, 0);
                                }
                                if row(ui, sym::VerticalAlignBottom, crate::lang::t("Move to end")) {
                                    canvas.move_pages(&picked, ids.len());
                                }
                                if row(ui, sym::FormatListNumbered, crate::lang::t("Move after page…")) {
                                    o.move_after = Some((String::new(), true));
                                }
                            });
                        });
                    }
                }
            }
            close
        });

        if let Some(doomed) = o.confirm.clone() {
            let picked = indices(canvas, |id| doomed.contains(id));
            let (title, message) = match (o.selecting, picked.as_slice()) {
                (false, [i]) => (format!("Delete page {}?", i + 1), format!("Page {} and everything on it will be deleted. You can undo this in the editor.", i + 1)),
                _ => (
                    if picked.len() == 1 { "Delete 1 page?".into() } else { format!("Delete {} pages?", picked.len()) },
                    "The selected pages and everything on them will be deleted. You can undo this in the editor.".into(),
                ),
            };
            if let Some(yes) = confirm_dialog(ctx, &c, &title, &message, crate::lang::t("Delete"), true) {
                if yes {
                    canvas.delete_pages(&picked);
                    if o.selecting {
                        o.selecting = false;
                        o.picked.clear();
                    }
                }
                o.confirm = None;
            }
        }
        if o.move_after.is_some() {
            move_after(ctx, &c, &mut o, canvas);
        }

        // Escape was handled before; a click beside the manager closes it.
        let inner = o.confirm.is_some() || o.move_after.is_some();
        if !(close || outside && !inner) {
            self.organizer = Some(o);
        }
    }

    /// The thumbnails. True: a page was picked to go to.
    #[allow(clippy::too_many_arguments)]
    fn page_grid(&mut self, ui: &mut Ui, area: Rect, o: &mut Organizer, canvas: &mut Canvas, cx: &mut Cx, can_drag: bool) -> bool {
        let c = cx.colors;
        let mut go = false;
        let mut child = ui.new_child(UiBuilder::new().id_salt("grid").max_rect(area));
        child.set_clip_rect(area);
        // Dragging moves pages here; the wheel scrolls.
        let source = egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() };
        egui::ScrollArea::vertical().auto_shrink(false).scroll_source(source).show(&mut child, |ui| {
            let width = ui.available_width() - 12.0;
            let columns = (((width + SPACE) / (160.0 + SPACE)) as usize).max(1);
            let cell = vec2((width - SPACE * (columns - 1) as f32) / columns as f32, 0.0);
            let cover = cell.x * COVER_RATIO;
            let cell = vec2(cell.x, cover + 36.0);

            let current = canvas.current_page();
            let all: Vec<Id> = canvas.book.pages.iter().map(|p| p.id.clone()).collect();
            if o.drag.as_ref().is_some_and(|d| !can_drag || !all.contains(&d.id)) {
                o.drag = None;
            }
            let shown: Vec<Id> = match &o.drag {
                Some(d) => d.order.clone(),
                None => canvas.book.pages.iter().filter(|p| !o.bookmarked_only || p.bookmarked).map(|p| p.id.clone()).collect(),
            };
            if shown.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(crate::lang::t("No bookmarked pages yet")).font(theme::section()).color(c.text));
                    ui.label(egui::RichText::new("Tap the bookmark on a page to add one.").font(theme::body()).color(c.text_muted));
                });
                return;
            }
            let new_tile = can_drag && o.drag.is_none();
            let cells = shown.len() + usize::from(new_tile);
            let rows = cells.div_ceil(columns);
            let (space, _) = ui.allocate_exact_size(vec2(width, rows as f32 * (cell.y + SPACE) + 8.0), Sense::hover());
            let slot = |k: usize| {
                let at = vec2((k % columns) as f32 * (cell.x + SPACE), (k / columns) as f32 * (cell.y + SPACE) + 8.0);
                Rect::from_min_size(space.min + at, cell)
            };
            // The page in view is scrolled to once.
            if !std::mem::replace(&mut o.scrolled, true)
                && let Some(k) = shown.iter().position(|id| *id == all[current])
            {
                ui.scroll_to_rect(slot(k), Some(egui::Align::Center));
            }

            let pointer = ui.input(|i| i.pointer.latest_pos());
            if let (Some(d), Some(at)) = (&mut o.drag, pointer) {
                let from = d.order.iter().position(|id| *id == d.id).unwrap_or(0);
                let last = d.order.len() - 1;
                let to = (0..=last).find(|&k| slot(k).expand(SPACE / 2.0).contains(at)).or_else(|| {
                    // Over the empty space after the last page.
                    let end = slot(last);
                    (at.y > end.bottom() || at.y >= end.top() && at.x > end.right()).then_some(last)
                });
                if let Some(to) = to.filter(|&to| to != from) {
                    let id = d.order.remove(from);
                    d.order.insert(to, id);
                }
                // Near the top or bottom edge the grid scrolls along.
                let edge = 60.0;
                let speed = (area.top() + edge - at.y).max(0.0) - (at.y - (area.bottom() - edge)).max(0.0);
                if speed != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, speed.clamp(-edge, edge) * 0.25));
                }
                ui.ctx().request_repaint();
            }

            let mut lifted = None;
            for (k, id) in shown.iter().enumerate() {
                let Some(i) = all.iter().position(|p| p == id) else { continue };
                if o.drag.as_ref().is_some_and(|d| d.id == *id) {
                    let home = slot(k);
                    dashed_tile(ui.painter(), Rect::from_min_size(home.min, vec2(cell.x, cover)), c.primary_soft, c.primary);
                    lifted = Some((i, k));
                    continue;
                }
                go |= self.page_card(ui, slot(k), i, k, false, o, canvas, cx, can_drag, current);
                // A menu may have changed the pages: draw them again next frame.
                if canvas.book.pages.len() != all.len() {
                    ui.ctx().request_repaint();
                    return;
                }
            }
            if let (Some((i, k)), Some(at)) = (lifted, pointer) {
                let grab = o.drag.as_ref().map_or(Vec2::ZERO, |d| d.grab);
                self.page_card(ui, Rect::from_min_size(at - grab, cell), i, k, true, o, canvas, cx, can_drag, current);
                // Let go: the page takes the place it is shown in.
                if !ui.input(|input| input.pointer.primary_down())
                    && let Some(d) = o.drag.take()
                    && let Some(to) = d.order.iter().position(|id| *id == d.id)
                {
                    canvas.move_page(i, to);
                    ui.ctx().request_repaint();
                }
            }
            if new_tile {
                let at = slot(shown.len());
                let tile = Rect::from_min_size(at.min, vec2(cell.x, cover));
                let response = ui.interact(tile, egui::Id::unique("new page tile"), Sense::click());
                let line = if response.hovered() { c.primary } else { c.outline };
                dashed_tile(ui.painter(), tile, if response.hovered() { c.field } else { c.bg }, line);
                ui.painter().circle_filled(tile.center() - vec2(0.0, 14.0), 22.0, c.primary_soft);
                theme::icon(ui.painter(), tile.center() - vec2(0.0, 14.0), sym::Add, 24.0, c.on_primary_soft, false);
                ui.painter().text(tile.center() + vec2(0.0, 26.0), Align2::CENTER_CENTER, crate::lang::t("New page"), Weight::SemiBold.at(13.5), c.text_muted);
                if response.clicked() {
                    canvas.insert_page(all.len());
                }
            }
        });
        go
    }

    /// One page of the manager: cover, bookmark, number and menu. True: go to this page.
    #[allow(clippy::too_many_arguments)]
    fn page_card(&mut self, ui: &mut Ui, at: Rect, i: usize, k: usize, lifted: bool, o: &mut Organizer, canvas: &mut Canvas, cx: &mut Cx, can_drag: bool, current: usize) -> bool {
        let c = cx.colors;
        let Some(page) = canvas.book.pages.get(i) else { return false };
        let (id, style, bookmarked) = (page.id.clone(), page.style, page.bookmarked);
        let number = if lifted || o.drag.is_some() { k + 1 } else { i + 1 };
        let cover = Rect::from_min_size(at.min, vec2(at.width(), at.width() * COVER_RATIO));
        if !lifted && !ui.is_rect_visible(at) {
            return false;
        }
        let response = ui.interact(cover, egui::Id::unique(("page card", &id)), Sense::click_and_drag());
        let picked = o.picked.contains(&id);
        let lit = if o.selecting { picked } else { i == current };
        if lifted {
            ui.painter().add(theme::shadow(24.0).as_shape(cover, 16.0));
        }
        ui.painter().rect_filled(cover, 16.0, c.desk);
        let ring = if lit || lifted {
            Stroke::new(2.5, c.primary)
        } else if response.hovered() {
            Stroke::new(2.0, c.text_faint)
        } else {
            Stroke::new(1.0, c.outline)
        };
        ui.painter().rect_stroke(cover, 16.0, ring, StrokeKind::Inside);
        // Each page keeps its own shape inside the cover.
        let room = cover.shrink(11.0);
        let scale = (room.width() / style.width).min(room.height() / style.height);
        let paper = Rect::from_center_size(room.center(), vec2(style.width, style.height) * scale);
        ui.painter().add(theme::shadow(3.0).as_shape(paper, 2.0));
        paint_page(ui.painter(), paper, page, &canvas.book.assets, format!("manager {id}"), cx.gpu, cx.pdfs);

        let corner = Rect::from_min_size(pos2(cover.right() - 46.0, cover.top()), Vec2::splat(46.0));
        let mark = ui.interact(corner, egui::Id::unique(("page mark", &id)), Sense::click());
        let disc = if bookmarked { Color32::from_white_alpha(230) } else { Color32::from_rgba_unmultiplied(0x14, 0x15, 0x1A, 0x80) };
        ui.painter().circle(corner.center(), 15.0, disc, Stroke::new(if mark.hovered() { 2.0 } else { 0.0 }, c.primary));
        let tint = if bookmarked { theme::BOOKMARK } else { Color32::WHITE };
        theme::icon(ui.painter(), corner.center(), sym::Bookmark, 18.0, tint, bookmarked);
        if mark.on_hover_text(if bookmarked { crate::lang::t("Remove bookmark") } else { crate::lang::t("Bookmark page") }).clicked() {
            canvas.toggle_bookmark(i);
        }
        let top_left = cover.min + vec2(22.0, 22.0);
        if lifted {
            let words = format!("Moving p. {}", i + 1);
            let galley = ui.painter().layout_no_wrap(words, Weight::SemiBold.at(11.0), c.on_primary);
            let chip = Rect::from_min_size(cover.min + vec2(10.0, 10.0), vec2(galley.size().x + 18.0, 24.0));
            ui.painter().rect_filled(chip, 12.0, c.primary);
            ui.painter().galley(chip.center() - galley.size() / 2.0, galley, c.on_primary);
        } else if o.selecting {
            ui.painter().circle(top_left, 11.0, if picked { c.primary } else { c.card }, Stroke::new(1.5, c.primary));
            if picked {
                theme::icon(ui.painter(), top_left, sym::Check, 16.0, c.on_primary, false);
            }
        }

        let foot = cover.bottom() + 22.0;
        let font = if i == current { Weight::Bold } else { Weight::SemiBold }.at(13.5);
        let color = if i == current { c.primary } else { c.text };
        let shift = if i == current { 30.0 } else { 0.0 };
        ui.painter().text(pos2(cover.center().x - shift, foot), Align2::CENTER_CENTER, number, font, color);
        if i == current {
            let pill = Rect::from_center_size(pos2(cover.center().x + 12.0, foot), vec2(60.0, 20.0));
            ui.painter().rect_filled(pill, 10.0, c.primary_soft);
            ui.painter().text(pill.center(), Align2::CENTER_CENTER, crate::lang::t("Current"), Weight::SemiBold.at(11.0), c.on_primary_soft);
        }
        if !o.selecting && !lifted {
            let menu = Rect::from_center_size(pos2(cover.right() - 14.0, foot), Vec2::splat(28.0));
            let more = ui.interact(menu, egui::Id::unique(("page actions", &id)), Sense::click());
            if more.hovered() {
                ui.painter().circle_filled(menu.center(), 14.0, c.outline);
            }
            theme::icon(ui.painter(), menu.center(), sym::MoreVert, 19.0, c.text_muted, false);
            let mut choice = None;
            egui::Popup::menu(&more).frame(Frame::NONE).show(|ui| choice = page_actions(ui, &c, i + 1, canvas, false));
            more.on_hover_text(crate::lang::t("Page actions"));
            match choice {
                Some(PageChoice::Delete) => o.confirm = Some(vec![id.clone()]),
                Some(choice) => self.page_choice(choice, i, canvas, cx),
                None => {}
            }
        }

        if can_drag && !lifted && response.drag_started() {
            let order = canvas.book.pages.iter().map(|p| p.id.clone()).collect();
            let held = ui.input(|input| input.pointer.press_origin()).unwrap_or(cover.center());
            o.drag = Some(Drag { id: id.clone(), order, grab: held - at.min });
        }
        if response.clicked() {
            if o.selecting {
                if !o.picked.remove(&id) {
                    o.picked.insert(id);
                }
            } else {
                canvas.go_to_page(i);
                canvas.moved_at = ui.input(|input| input.time);
                return true;
            }
        }
        false
    }

    /// Carries out a page menu's choice; deleting is confirmed by the caller first.
    pub(super) fn page_choice(&mut self, choice: PageChoice, i: usize, canvas: &mut Canvas, cx: &mut Cx) {
        match choice {
            PageChoice::InsertBefore => canvas.insert_page(i),
            PageChoice::InsertAfter => canvas.insert_page(i + 1),
            PageChoice::Duplicate => canvas.duplicate_page(i),
            PageChoice::Template => self.open_template(canvas, cx, i),
            PageChoice::Bookmark => canvas.toggle_bookmark(i),
            PageChoice::Save => self.save_page = Some((canvas.book.pages[i].id.clone(), crate::lang::t("My page").into(), true)),
            PageChoice::All => self.organizer = Some(Default::default()),
            PageChoice::Delete => self.confirm = Some(super::Confirm::Delete(i)),
        }
        self.popup = Popup::None;
    }
}

fn move_after(ctx: &egui::Context, c: &Colors, o: &mut Organizer, canvas: &mut Canvas) {
    let Some((mut typed, mut first)) = o.move_after.take() else { return };
    let (pages, count) = (canvas.book.pages.len(), o.picked.len());
    let (mut answer, outside) = modal(ctx, c, "move-after", 22.0, |ui| {
        ui.set_width(340.0);
        ui.spacing_mut().item_spacing = vec2(10.0, 12.0);
        let title = if count == 1 { "Move 1 page".into() } else { format!("Move {count} pages") };
        ui.label(egui::RichText::new(title).font(theme::section()).color(c.text));
        ui.label(egui::RichText::new("Put them right after page:").font(theme::body()).color(c.text_muted));
        let field = ui.add(egui::TextEdit::singleline(&mut typed).font(theme::label()).margin(vec2(12.0, 10.0)).desired_width(f32::INFINITY));
        if std::mem::take(&mut first) {
            field.request_focus();
        }
        typed.retain(|ch| ch.is_ascii_digit());
        typed.truncate(5);
        let number = typed.parse::<usize>().ok().filter(|n| (1..=pages).contains(n));
        ui.label(egui::RichText::new(format!("1 to {pages}, as the pages are numbered now")).font(theme::meta()).color(c.text_faint));
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut answer = None;
        ui.horizontal(|ui| {
            if widgets::button(ui, c, 165.0, widgets::ButtonKind::Secondary, None, crate::lang::t("Cancel"), true).clicked() {
                answer = Some(None);
            }
            let ok = widgets::button(ui, c, 165.0, widgets::ButtonKind::Primary, None, crate::lang::t("Move"), number.is_some()).clicked();
            if let Some(n) = number.filter(|_| ok || entered) {
                answer = Some(Some(n));
            }
        });
        answer
    });
    if answer.is_none() && outside {
        answer = Some(None);
    }
    match answer {
        None => o.move_after = Some((typed, first)),
        Some(None) => {}
        Some(Some(after)) => {
            let picked = indices(canvas, |id| o.picked.contains(id));
            // The place among the pages that stay: those up to page `after` that aren't picked.
            let at = (0..after).filter(|i| !picked.contains(i)).count();
            canvas.move_pages(&picked, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Library, Notebook, Page, PageStyle, Store, new_id};
    use crate::pdf::Pdfs;
    use egui::{Event, Modifiers, PointerButton, Pos2};

    /// The manager driven by a made-up mouse, without a window.
    #[test]
    fn dragging_reorders_and_tapping_selects() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let store = Store::new(std::env::temp_dir().join(format!("openink-test-pages-{}", new_id()))).unwrap();
        let (mut library, mut settings, mut changed) = (Library::default(), crate::Settings::default(), false);
        let (gpu, mut pdfs) = (crate::gpu::Renderer::default(), Pdfs::new(ctx.clone()));
        let pages = (0..4).map(|_| Page::new(PageStyle::default())).collect();
        let mut canvas = Canvas::new(Notebook { id: "t".into(), pages, ..Default::default() });
        let ids = |c: &Canvas| c.book.pages.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        let start = ids(&canvas);
        let mut editor = EditorUi { organizer: Some(Default::default()), ..Default::default() };
        let mut time = 0.0;
        let mut frame = |editor: &mut EditorUi, canvas: &mut Canvas, events: Vec<Event>| {
            time += 0.05;
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
            let input = egui::RawInput { screen_rect: Some(screen), events, time: Some(time), ..Default::default() };
            let mut cx = Cx {
                store: &store,
                library: &mut library,
                tasks: &mut crate::tasks::Tasks::default(),
                settings: &mut settings,
                colors: theme::LIGHT,
                gpu: &gpu,
                pdfs: &mut pdfs,
                library_changed: &mut changed,
                show_tablet: &mut false,
            };
            let mut out = ctx.run_ui(input, |ui| editor.organizer(ui.ctx(), canvas, &mut cx));
            out.textures_delta.clear();
        };
        let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for _ in 0..3 {
            frame(&mut editor, &mut canvas, vec![]);
        }
        // Four to a row: the first card's cover is around x 314, the third's around 749.
        let (first, third) = (pos2(314.0, 270.0), pos2(749.0, 270.0));
        frame(&mut editor, &mut canvas, vec![Event::PointerMoved(first)]);
        frame(&mut editor, &mut canvas, vec![press(first, true)]);
        for k in 1..=10 {
            frame(&mut editor, &mut canvas, vec![Event::PointerMoved(first.lerp(third, k as f32 / 10.0))]);
        }
        assert_eq!(ids(&canvas), start, "nothing moves before the page is let go");
        frame(&mut editor, &mut canvas, vec![press(third, false)]);
        frame(&mut editor, &mut canvas, vec![]);
        assert_eq!(ids(&canvas), [1, 2, 0, 3].map(|i| start[i].clone()));
        canvas.undo();
        assert_eq!(ids(&canvas), start);

        let o = editor.organizer.as_mut().unwrap();
        o.selecting = true;
        frame(&mut editor, &mut canvas, vec![]);
        for at in [first, third] {
            frame(&mut editor, &mut canvas, vec![Event::PointerMoved(at)]);
            frame(&mut editor, &mut canvas, vec![press(at, true)]);
            frame(&mut editor, &mut canvas, vec![press(at, false)]);
        }
        let picked = &editor.organizer.as_ref().unwrap().picked;
        assert_eq!(picked.len(), 2);
        assert!(picked.contains(&start[0]) && picked.contains(&start[2]));
        let _ = std::fs::remove_dir_all(store.root());
    }
}
