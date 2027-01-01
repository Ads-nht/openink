//! The sidebar, and the narrow rail it folds into.

use super::dialogs::Dialog;
use super::widgets::{self, Item, hit, hover_veil, icon_button, menu, menu_divider, menu_item};
use super::{Cmd, Nav, Place, View, color};
use crate::model::Kind;
use crate::theme::{self, Colors, Weight, icon, text};
use crate::sym;
use eframe::egui::{self, Align2, Color32, Rect, Response, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};

fn navigation()->[(Nav, &'static str, &'static str, &'static str);7]{[
    (Nav::Home, crate::lang::t("Home"), crate::lang::t("Home"), sym::Home),
    (Nav::AllFolders, crate::lang::t("All folders"), crate::lang::t("Folders"), sym::Folder),
    (Nav::AllNotebooks, crate::lang::t("All notebooks"), crate::lang::t("Notebooks"), sym::MenuBook),
    (Nav::Recent, crate::lang::t("Recent"), crate::lang::t("Recent"), sym::Schedule),
    (Nav::Favourites, crate::lang::t("Favourites"), crate::lang::t("Favourites"), sym::Star),
    (Nav::Tasks, crate::lang::t("Tasks"), crate::lang::t("Tasks"), sym::Checklist),
    (Nav::Graph, crate::lang::t("Graph"), crate::lang::t("Graph"), sym::Hub),
]}

fn selected(place: &Place, nav: Nav) -> bool {
    place.tags.is_empty() && if place.folder.is_some() { nav == Nav::AllFolders } else { place.nav == nav }
}

fn count(view: &View, nav: Nav) -> usize {
    match nav {
        Nav::Home | Nav::Recent | Nav::Graph => 0,
        Nav::Tasks => view.tasks.open_count(),
        Nav::AllFolders => view.lib.folders.iter().filter(|f| f.parent.is_none()).count(),
        Nav::AllNotebooks => view.lib.notebooks.len(),
        Nav::Favourites => view.lib.notebooks.iter().filter(|n| n.favorite).count(),
    }
}

fn frame(ui: &Ui, c: &Colors, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, c.sidebar);
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, c.outline));
}

fn new_menu(view: &mut View, button: &Response) {
    let c = view.c;
    let cmds = &mut view.cmds;
    menu(button, &c, 284.0, |ui| {
        let tile = |rgb: (u8, u8, u8)| Some(Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, 0x33));
        let mut entry = |ui: &mut Ui, item: Item, dialog: Dialog| {
            if menu_item(ui, &c, item) {
                cmds.push(Cmd::Show(dialog));
            }
        };
        entry(
            ui,
            Item {
                label: crate::lang::t("Notebook"),
                icon: Some(sym::Description),
                description: Some(crate::lang::t("Pages, like a paper notebook")),
                tile: tile((0x5C, 0x8D, 0xF6)),
                icon_color: Some(Color32::from_rgb(0x86, 0xA8, 0xFF)),
                ..Default::default()
            },
            Dialog::new_notebook(Kind::Pages),
        );
        entry(
            ui,
            Item {
                label: crate::lang::t("Infinite canvas"),
                icon: Some(sym::AllOut),
                description: Some(crate::lang::t("Endless space in every direction")),
                tile: tile((0xB8, 0x6E, 0xF0)),
                icon_color: Some(Color32::from_rgb(0xC9, 0x8A, 0xF5)),
                ..Default::default()
            },
            Dialog::new_notebook(Kind::Canvas),
        );
        let item = Item {
            label: crate::lang::t("Import PDF"),
            icon: Some(sym::PictureAsPdf),
            description: Some(if crate::lang::TR.get() { "PDF, resim veya tablet notları" } else { "PDF, images or tablet notes" }),
            tile: tile((0xE5, 0x48, 0x4D)),
            icon_color: Some(Color32::from_rgb(0xFF, 0x8A, 0x80)),
            ..Default::default()
        };
        let pdf = menu_item(ui, &c, item);
        menu_divider(ui, &c);
        entry(
            ui,
            Item {
                label: crate::lang::t("Folder"),
                icon: Some(sym::CreateNewFolder),
                tile: tile((0xF5, 0x9E, 0x42)),
                icon_color: Some(Color32::from_rgb(0xFF, 0xB4, 0x6B)),
                ..Default::default()
            },
            Dialog::new_folder(),
        );
        if pdf {
            cmds.push(Cmd::ImportPdf);
        }
    });
}

pub fn sidebar(view: &mut View, ui: &mut Ui, rect: Rect, place: &Place) {
    let c = view.c;
    frame(ui, &c, rect);
    let inner = Rect::from_min_max(rect.min + vec2(16.0, 22.0), rect.max - vec2(16.0, 16.0));

    let mark = Rect::from_min_size(inner.min + vec2(6.0, 1.0), Vec2::splat(34.0));
    theme::app_mark(ui.painter(), mark);
    text(ui.painter(), pos2(mark.right() + 10.0, mark.center().y), Align2::LEFT_CENTER, "Openink", theme::brand(), c.text, 140.0);
    let fold = Rect::from_center_size(pos2(inner.right() - 18.0, mark.center().y), Vec2::splat(36.0));
    if icon_button(ui, fold, "fold", &c, sym::LeftPanelClose, 22.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Collapse the sidebar")).clicked() {
        view.cmds.push(Cmd::Fold(true));
    }

    let new = Rect::from_min_size(pos2(inner.left(), inner.top() + 36.0 + 22.0), vec2(inner.width(), 48.0));
    let response = hit(ui, new, "new");
    let p = ui.painter();
    widgets::shadow(p, new, 14.0, 14, c.primary.gamma_multiply(0.45));
    p.rect_filled(new, 14.0, c.primary);
    hover_veil(p, new, 14.0, &c, &response);
    let y = new.center().y;
    icon(p, pos2(new.left() + 28.0, y), sym::Add, 24.0, c.on_primary, false);
    text(p, pos2(new.left() + 50.0, y), Align2::LEFT_CENTER, crate::lang::t("New"), theme::label_strong(), c.on_primary, 120.0);
    icon(p, pos2(new.right() - 24.0, y), sym::ExpandMore, 20.0, c.on_primary, false);
    new_menu(view, &response);

    let settings = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 44.0), inner.max);
    let list = Rect::from_min_max(pos2(inner.left(), new.bottom() + 22.0), pos2(inner.right(), settings.top() - 6.0));
    ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
        egui::ScrollArea::vertical().id_salt("sidebar").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
            for (nav, label, _, symbol) in navigation() {
                let response = nav_item(ui, &c, symbol, label, selected(place, nav), count(view, nav));
                if response.clicked() {
                    view.cmds.push(Cmd::Go(nav));
                }
            }
            tags(view, ui, place);
        });
    });

    let response = hit(ui, settings, "settings");
    paint_nav(ui, &c, settings, &response, sym::Settings, crate::lang::t("Settings"), false, 0);
    if response.clicked() {
        view.cmds.push(Cmd::Show(Dialog::Settings));
    }
}

fn nav_item(ui: &mut Ui, c: &Colors, symbol: &str, label: &str, on: bool, count: usize) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    paint_nav(ui, c, rect, &response, symbol, label, on, count);
    response
}

#[allow(clippy::too_many_arguments)]
fn paint_nav(ui: &Ui, c: &Colors, rect: Rect, response: &Response, symbol: &str, label: &str, on: bool, count: usize) {
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 12.0, c.primary_soft);
    }
    hover_veil(p, rect, 12.0, c, response);
    let y = rect.center().y;
    icon(p, pos2(rect.left() + 23.0, y), symbol, 22.0, if on { c.on_primary_soft } else { c.text_muted }, on);
    let (font, fg) = if on { (theme::label_strong(), c.on_primary_soft) } else { (theme::label(), c.text) };
    text(p, pos2(rect.left() + 46.0, y), Align2::LEFT_CENTER, label, font, fg, rect.width() - 80.0);
    if count > 0 {
        let fg = if on { c.on_primary_soft.gamma_multiply(0.7) } else { c.text_faint };
        text(p, pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, &count.to_string(), theme::count(), fg, 40.0);
    }
}

fn tags(view: &mut View, ui: &mut Ui, place: &Place) {
    let c = view.c;
    ui.add_space(14.0);
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    widgets::caps(ui.painter(), pos2(head.left() + 12.0, head.center().y), Align2::LEFT_CENTER, crate::lang::t("TAGS"), 12.0, c.text_faint);
    let add = Rect::from_center_size(pos2(head.right() - 18.0, head.center().y), Vec2::splat(32.0));
    if icon_button(ui, add, "edit-tags", &c, sym::Add, 20.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Edit tags")).clicked() {
        view.cmds.push(Cmd::Show(Dialog::Tags));
    }
    if view.lib.tags.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        text(ui.painter(), rect.min + vec2(12.0, 4.0), Align2::LEFT_TOP, crate::lang::t("No tags yet"), Weight::Medium.at(13.5), c.text_faint, 200.0);
    }
    for tag in &view.lib.tags {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        let on = place.tags.contains(&tag.id);
        let p = ui.painter();
        if on {
            p.rect_filled(rect, 12.0, c.primary_soft);
        }
        hover_veil(p, rect, 12.0, &c, &response);
        let y = rect.center().y;
        p.circle_filled(pos2(rect.left() + 21.0, y), 5.0, tag.color.map_or(c.text_faint, color));
        let fg = if on { c.on_primary_soft } else { c.text };
        text(p, pos2(rect.left() + 38.0, y), Align2::LEFT_CENTER, &tag.name, Weight::Medium.at(14.5), fg, rect.width() - 76.0);
        let n = view.lib.tag_use_count(&tag.id).to_string();
        text(p, pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, &n, theme::count(), c.text_faint, 40.0);
        if response.clicked() {
            view.cmds.push(Cmd::ToggleTag(tag.id.clone()));
        }
    }
}

pub fn rail(view: &mut View, ui: &mut Ui, rect: Rect, place: &Place, wide: bool) {
    let c = view.c;
    frame(ui, &c, rect);
    let x = rect.center().x;
    let top = Rect::from_center_size(pos2(x, rect.top() + 44.0), Vec2::splat(44.0));
    if wide {
        if icon_button(ui, top, "unfold", &c, sym::LeftPanelOpen, 24.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Show the sidebar")).clicked() {
            view.cmds.push(Cmd::Fold(false));
        }
    } else {
        theme::app_mark(ui.painter(), top.shrink(3.0));
    }

    let new = Rect::from_center_size(pos2(x, top.bottom() + 14.0 + 28.0), Vec2::splat(56.0));
    let response = hit(ui, new, "new");
    let p = ui.painter();
    widgets::shadow(p, new, 18.0, 14, c.primary.gamma_multiply(0.45));
    p.rect_filled(new, 18.0, c.primary);
    hover_veil(p, new, 18.0, &c, &response);
    icon(p, new.center(), sym::Add, 28.0, c.on_primary, false);
    new_menu(view, &response.on_hover_text(crate::lang::t("New")));

    let settings = Rect::from_center_size(pos2(x, rect.bottom() - 40.0), Vec2::splat(48.0));
    let list = Rect::from_min_max(pos2(rect.left(), new.bottom() + 20.0), pos2(rect.right() - 1.0, settings.top() - 6.0));
    ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
        egui::ScrollArea::vertical().id_salt("rail").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 6.0);
            for (nav, _, label, symbol) in navigation() {
                if rail_item(ui, &c, symbol, label, selected(place, nav)).clicked() {
                    view.cmds.push(Cmd::Go(nav));
                }
            }
            if rail_item(ui, &c, sym::Sell, crate::lang::t("Tags"), !place.tags.is_empty()).clicked() {
                view.cmds.push(Cmd::Show(Dialog::Tags));
            }
        });
    });
    if icon_button(ui, settings, "settings", &c, sym::Settings, 24.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Settings")).clicked() {
        view.cmds.push(Cmd::Show(Dialog::Settings));
    }
}

fn rail_item(ui: &mut Ui, c: &Colors, symbol: &str, label: &str, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
    let p = ui.painter();
    let pill = Rect::from_center_size(pos2(rect.center().x, rect.top() + 18.0), vec2(56.0, 32.0));
    if on {
        p.rect_filled(pill, 16.0, c.primary_soft);
    }
    hover_veil(p, pill, 16.0, c, &response);
    icon(p, pill.center(), symbol, 22.0, if on { c.on_primary_soft } else { c.text_muted }, on);
    let (font, fg) = if on { (Weight::SemiBold.at(12.0), c.text) } else { (Weight::Medium.at(12.0), c.text_muted) };
    text(p, pos2(rect.center().x, rect.top() + 44.0), Align2::CENTER_CENTER, label, font, fg, rect.width() - 4.0);
    response
}
