//! The page and zoom chip at the bottom left (ui/ViewportChip.kt).

use super::widgets::{self, Place};
use super::{EditorUi, Popup};
use crate::canvas::Canvas;
use crate::model::Kind;
use crate::sym;
use crate::theme::{self, Colors, Weight};
use eframe::egui::{self, Align2, Area, Color32, Margin, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

/// How long the chip stays after the view moved.
const VISIBLE: f64 = 5.0;

impl EditorUi {
    pub(super) fn viewport_chip(&mut self, ctx: &egui::Context, paper: Rect, canvas: &mut Canvas, c: &Colors) {
        let left = VISIBLE - (ctx.input(|i| i.time) - canvas.moved_at);
        let held = matches!(self.popup, Popup::GoToPage(_) | Popup::Zoom(_));
        if left <= 0.0 && !held {
            return;
        }
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        let at = pos2(paper.left() + 12.0, paper.bottom() - 12.0);
        Area::new(egui::Id::unique("chip")).movable(false).fade_in(false).pivot(Align2::LEFT_BOTTOM).fixed_pos(at).show(ctx, |ui| {
            let margin = Margin { left: 0, right: 4, top: 0, bottom: 0 };
            widgets::surface(c, 19.0, 10.0, margin).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.set_height(36.0);
                    if canvas.book.kind == Kind::Pages {
                        self.page_part(ui, canvas, c);
                    }
                    let zoom = format!("{:.0}%", canvas.zoom() * 100.0);
                    let part = words(ui, c, &zoom, Weight::Medium.at(13.0), c.text_muted, (10.0, 10.0));
                    let anchor = part.rect;
                    self.debug_anchor("zoom", anchor);
                    if part.on_hover_text(crate::lang::t("Zoom")).clicked() {
                        self.popup = Popup::Zoom(anchor);
                    }
                    if canvas.zoom_locked {
                        let (rect, response) = ui.allocate_exact_size(vec2(28.0, 36.0), Sense::click());
                        ui.painter().circle(rect.center(), 14.0, c.primary_soft, Stroke::new(1.0, c.primary));
                        theme::icon(ui.painter(), rect.center(), sym::Lock, 16.0, c.on_primary_soft, false);
                        if response.on_hover_text(crate::lang::t("Zoom locked: tap to unlock")).clicked() {
                            canvas.zoom_locked = false;
                        }
                    }
                });
            });
        });
    }

    fn page_part(&mut self, ui: &mut egui::Ui, canvas: &mut Canvas, c: &Colors) {
        let page = canvas.current_page();
        let count = format!("{} / {}", page + 1, canvas.book.pages.len());
        let part = words(ui, c, &count, Weight::SemiBold.at(13.0), c.text, (14.0, 6.0));
        let anchor = part.rect;
        self.debug_anchor("goto", anchor);
        if part.on_hover_text(crate::lang::t("Go to page")).clicked() {
            self.popup = Popup::GoToPage(anchor);
        }
        let marked = canvas.book.pages[page].bookmarked;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
        if response.hovered() {
            ui.painter().circle_filled(rect.center(), 17.0, c.field);
        }
        let tint = if marked { theme::BOOKMARK } else { c.text_muted };
        theme::icon(ui.painter(), rect.center(), sym::Bookmark, 20.0, tint, marked);
        if response.on_hover_text(if marked { crate::lang::t("Remove bookmark") } else { crate::lang::t("Bookmark this page") }).clicked() {
            canvas.toggle_bookmark(page);
        }
        ui.add_space(2.0);
        widgets::divider(ui, c, 18.0);
    }

    pub(super) fn go_to_menu(&mut self, ctx: &egui::Context, anchor: Rect, canvas: &mut Canvas, c: &Colors) {
        self.show_popup(ctx, Place::AboveLeft(anchor), |this, ui| {
            widgets::menu(ui, c, 298.0, |ui| {
                widgets::menu_label(ui, c, crate::lang::t("Go to page"));
                let current = canvas.current_page();
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_width(278.0);
                        ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                        for i in 0..canvas.book.pages.len() {
                            let on = i == current;
                            let tile = widgets::tile(ui, c, Vec2::splat(42.0), 10.0, on, |p, r, color| {
                                p.text(r.center(), Align2::CENTER_CENTER, i + 1, Weight::Medium.at(14.0), color);
                            });
                            if tile.clicked() {
                                canvas.go_to_page(i);
                                canvas.moved_at = ui.input(|input| input.time);
                                this.popup = Popup::None;
                            }
                        }
                    });
                });
            });
        });
    }

    pub(super) fn zoom_menu(&mut self, ctx: &egui::Context, anchor: Rect, canvas: &mut Canvas, c: &Colors) {
        self.show_popup(ctx, Place::AboveLeft(anchor), |this, ui| {
            widgets::menu(ui, c, 228.0, |ui| {
                let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                ui.painter().text(head.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, crate::lang::t("Zoom"), Weight::SemiBold.at(12.0), c.text_faint);
                ui.painter().text(head.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, "35%–600%", Weight::Normal.at(11.0), c.text_faint);
                let mut done = false;
                for percent in [50, 75, 100, 150, 200, 400] {
                    let on = (canvas.zoom() * 100.0).round() as i32 == percent;
                    let label = format!("{percent}%");
                    if widgets::menu_row(ui, c, 34.0, on, &label, "", 0.0, |_, _, _| {}).clicked() {
                        canvas.set_zoom(percent as f32 / 100.0);
                        done = true;
                    }
                }
                widgets::card_divider(ui, c);
                let row = |ui: &mut egui::Ui, symbol: &str, label: &str| {
                    widgets::menu_row(ui, c, 38.0, false, label, "", 20.0, |p, r, color| theme::icon(p, r.center(), symbol, 20.0, color, false))
                        .clicked()
                };
                if canvas.book.kind == Kind::Pages && row(ui, sym::FitScreen, crate::lang::t("Zoom to fit page")) {
                    canvas.fit_page();
                    done = true;
                }
                let (symbol, label) = if canvas.zoom_locked { (sym::LockOpen, crate::lang::t("Unlock zoom")) } else { (sym::Lock, crate::lang::t("Lock zoom")) };
                if row(ui, symbol, label) {
                    canvas.zoom_locked = !canvas.zoom_locked;
                    done = true;
                }
                if done {
                    this.popup = Popup::None;
                }
            });
        });
    }
}

/// A clickable word of the chip with its padding.
fn words(ui: &mut egui::Ui, c: &Colors, text: &str, font: egui::FontId, color: Color32, (start, end): (f32, f32)) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(vec2(start + galley.size().x + end, 36.0), Sense::click());
    if response.hovered() {
        ui.painter().rect(rect.shrink(3.0), 16.0, c.field, Stroke::NONE, StrokeKind::Inside);
    }
    ui.painter().galley(pos2(rect.left() + start, rect.center().y - galley.size().y / 2.0), galley, color);
    response
}
