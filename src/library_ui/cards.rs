//! Folder and notebook cards and rows, and their ⋯ menus.

use super::covers::{self, Fit};
use super::dialogs::Dialog;
use super::widgets::{self, BADGE, Item, hit, hover_ring, hover_veil, menu, menu_divider, menu_item};
use super::{Cmd, FOLDER_BLUE, FOLDER_COLORS, Target, View, color, folder_color, folder_icon_color, folder_modified, path_text, plural, time};
use crate::model::{Folder, Kind, NotebookMeta};
use crate::sym;
use crate::theme::{self, Weight, icon, text};
use eframe::egui::{self, Align2, Color32, Mesh, Rect, Response, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// The folder's ⋯ or notebook's ⋮ button with its menu.
fn more_button(view: &mut View, ui: &Ui, centre: egui::Pos2, key: (&str, &str), symbol: &str, name: &str) -> Response {
    let rect = Rect::from_center_size(centre, Vec2::splat(32.0));
    let tip = if crate::lang::TR.get(){format!("{name} seçenekleri")}else{format!("More options for {name}")};
    widgets::icon_button(ui, rect, ("more", key), &view.c, symbol, 20.0, view.c.text_muted, Color32::TRANSPARENT, &tip)
}

fn folder_menu(view: &mut View, button: &Response, f: &Folder) {
    let c = view.c;
    let lib = view.lib;
    let cmds = &mut view.cmds;
    menu(button, &c, 260.0, |ui| {
        ui.add_space(8.0);
        if let Some((tag, rgba)) = lib.tag_color(&f.tags) {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 6.0, color(rgba));
                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("Colour from tag “{}”", tag.name)).font(theme::meta()).color(c.text_muted));
            });
        } else {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.spacing_mut().item_spacing.x = 12.0;
                if let Some(picked) = widgets::swatches(ui, &c, &FOLDER_COLORS, Some(f.color.unwrap_or(FOLDER_BLUE)), 24.0) {
                    cmds.push(Cmd::FolderColor(f.id.clone(), (picked != FOLDER_BLUE).then_some(picked)));
                    ui.close();
                }
            });
        }
        ui.add_space(8.0);
        menu_divider(ui, &c);
        let target = Target::Folder(f.id.clone());
        if menu_item(ui, &c, Item { label: crate::lang::t("Tags…"), icon: Some(sym::Sell), ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::PickTags(target.clone())));
        }
        if menu_item(ui, &c, Item { label: crate::lang::t("Rename"), icon: Some(sym::Edit), ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::rename(target.clone(), &f.name)));
        }
        if menu_item(ui, &c, Item { label: crate::lang::t("Move to…"), icon: Some(sym::DriveFileMove), ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::move_to(target.clone())));
        }
        menu_divider(ui, &c);
        if menu_item(ui, &c, Item { label: crate::lang::t("Delete folder"), icon: Some(sym::Delete), danger: true, ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::Delete(target)));
        }
    });
}

fn notebook_menu(view: &mut View, button: &Response, n: &NotebookMeta) {
    let c = view.c;
    let cmds = &mut view.cmds;
    menu(button, &c, 260.0, |ui| {
        let label = if n.favorite { crate::lang::t("Remove from favourites") } else { crate::lang::t("Add to favourites") };
        let star = Item { label, icon: Some(sym::Star), icon_color: Some(theme::STAR), icon_filled: n.favorite, ..Default::default() };
        if menu_item(ui, &c, star) {
            cmds.push(Cmd::Favourite(n.id.clone()));
        }
        let target = Target::Notebook(n.id.clone());
        if menu_item(ui, &c, Item { label: crate::lang::t("Tags…"), icon: Some(sym::Sell), ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::PickTags(target.clone())));
        }
        menu_divider(ui, &c);
        if menu_item(ui, &c, Item { label: crate::lang::t("Rename"), icon: Some(sym::Edit), ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::rename(target.clone(), &n.title)));
        }
        if menu_item(ui, &c, Item { label: crate::lang::t("Move to…"), icon: Some(sym::DriveFileMove), ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::move_to(target.clone())));
        }
        if menu_item(ui, &c, Item { label: crate::lang::t("Duplicate"), icon: Some(sym::ContentCopy), ..Default::default() }) {
            cmds.push(Cmd::Duplicate(n.id.clone()));
        }
        if menu_item(ui, &c, Item { label: "Export…", icon: Some(sym::IosShare), ..Default::default() }) {
            cmds.push(Cmd::Export(n.id.clone()));
        }
        menu_divider(ui, &c);
        if menu_item(ui, &c, Item { label: crate::lang::t("Delete"), icon: Some(sym::Delete), danger: true, ..Default::default() }) {
            cmds.push(Cmd::Show(Dialog::Delete(target)));
        }
    });
}

/// Card colour with the folder's colour fading out from the top left.
fn gradient(ui: &Ui, rect: Rect, radius: f32, card: Color32, tint: Color32) {
    let at = |p: egui::Pos2| {
        let d = vec2(rect.width(), rect.height());
        let t = ((p - rect.min).dot(d) / d.length_sq()).clamp(0.0, 1.0);
        card.lerp_to_gamma(tint, 0.24 - 0.20 * t)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), at(rect.center()));
    let points = widgets::rounded_points(rect, radius);
    for &p in &points {
        mesh.colored_vertex(p, at(p));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// A small sheet of paper, turned by `degrees`.
fn sheet(p: &egui::Painter, min: egui::Pos2, degrees: f32, fill: Color32) {
    let size = vec2(38.0, 52.0);
    let centre = min + size / 2.0;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let corners = [vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(0.5, 0.5), vec2(-0.5, 0.5)]
        .map(|k| {
            let v = k * size;
            centre + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
        })
        .to_vec();
    p.add(Shape::convex_polygon(corners, fill, Stroke::NONE));
}

pub const FOLDER_CARD_HEIGHT: f32 = 132.0;

pub fn folder_card(view: &mut View, ui: &Ui, rect: Rect, f: &Folder) {
    let c = view.c;
    let tint = folder_color(view.lib, f);
    let card = hit(ui, rect, ("folder", &f.id));
    gradient(ui, rect, 18.0, c.card, tint);
    ui.painter().rect_stroke(rect, 18.0, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    hover_veil(ui.painter(), rect, 18.0, &c, &card);
    hover_ring(ui.painter(), rect, 18.0, &c, ui.rect_contains_pointer(rect));

    let items = view.lib.item_count(&f.id);
    if items > 0 {
        let corner = ui.painter().with_clip_rect(rect.shrink(1.0));
        let origin = rect.max - vec2(64.0, 56.0);
        sheet(&corner, origin + vec2(18.0, 12.0), -10.0, Color32::from_white_alpha(89));
        widgets::shadow(&corner, Rect::from_min_size(origin + vec2(11.0, 17.0), vec2(36.0, 50.0)), 3.0, 8, Color32::from_black_alpha(70));
        sheet(&corner, origin + vec2(10.0, 16.0), 6.0, Color32::from_white_alpha(235));
    }

    let p = ui.painter();
    icon(p, rect.min + vec2(31.0, 28.0), sym::Folder, 30.0, folder_icon_color(view.lib, f), true);
    let meta = if items == 0 { crate::lang::t("Empty").into() } else { plural(items, "item") };
    let bottom = rect.bottom() - 14.0;
    text(p, pos2(rect.left() + 16.0, bottom), Align2::LEFT_BOTTOM, &meta, theme::meta(), c.text_muted, rect.width() - 68.0);
    let mut job = egui::text::LayoutJob::simple(f.name.clone(), Weight::SemiBold.at(15.5), c.text, rect.width() - 68.0);
    job.wrap.max_rows = 2;
    let galley = p.layout_job(job);
    p.galley(pos2(rect.left() + 16.0, bottom - 18.0 - galley.size().y), galley, c.text);

    let more = more_button(view, ui, pos2(rect.right() - 24.0, rect.top() + 28.0), ("card", &f.id), sym::MoreHoriz, &f.name);
    folder_menu(view, &more, f);
    if card.clicked() {
        view.cmds.push(Cmd::OpenFolder(Some(f.id.clone())));
    }
}

pub fn notebook_card_height(width: f32) -> f32 {
    width * 236.0 / 198.0 + 10.0 + 40.0
}

/// "Canvas · 2 h ago", "3 pages · yesterday".
fn meta_text(view: &View, n: &NotebookMeta) -> String {
    let when = time::relative(n.modified, view.now);
    match (n.kind, n.pages) {
        (Kind::Canvas, _) => if crate::lang::TR.get(){format!("Tuval · {when}")}else{format!("Canvas · {when}")},
        (_, 0) => if crate::lang::TR.get(){when.to_string()}else{format!("Edited {when}")},
        (_, pages) => format!("{} · {when}", plural(pages, "page")),
    }
}

fn badge(ui: &Ui, at: egui::Pos2, symbol: &str, label: &str) {
    let p = ui.painter();
    let width = 6.0 + 15.0 + 4.0 + widgets::text_width(p, label, Weight::SemiBold.at(11.0)) + 8.0;
    let rect = Rect::from_min_size(at, vec2(width, 24.0));
    p.rect_filled(rect, 12.0, BADGE);
    icon(p, pos2(rect.left() + 13.5, rect.center().y), symbol, 15.0, Color32::WHITE, false);
    text(p, pos2(rect.left() + 25.0, rect.center().y), Align2::LEFT_CENTER, label, Weight::SemiBold.at(11.0), Color32::WHITE, width);
}

fn thumbnail(view: &mut View, ui: &Ui, n: &NotebookMeta, frame: Rect, radius: f32, fit: Fit, around: Color32) {
    ui.painter().rect_filled(frame, radius, view.c.desk);
    covers::paint(view.covers, ui, view.store, view.gpu, view.pdfs, n, frame, radius, fit, around, view.now);
}

pub fn notebook_card(view: &mut View, ui: &Ui, rect: Rect, n: &NotebookMeta) {
    let c = view.c;
    let cover = Rect::from_min_size(rect.min, vec2(rect.width(), rect.width() * 236.0 / 198.0));
    let card = hit(ui, rect, ("notebook", &n.id));
    thumbnail(view, ui, n, cover, 16.0, Fit::Centre(vec2(22.0, 12.0)), c.bg);
    hover_ring(ui.painter(), cover, 16.0, &c, ui.rect_contains_pointer(rect));
    if card.is_pointer_button_down_on() {
        ui.painter().rect_filled(cover, 16.0, c.text.gamma_multiply(0.08));
    }
    if n.kind == Kind::Canvas {
        badge(ui, cover.min + vec2(10.0, 10.0), sym::AllOut, crate::lang::t("Canvas"));
    }
    if n.favorite {
        let centre = pos2(cover.right() - 23.0, cover.top() + 23.0);
        ui.painter().circle_filled(centre, 13.0, BADGE);
        icon(ui.painter(), centre, sym::Star, 16.0, theme::STAR, true);
    }

    let top = cover.bottom() + 10.0;
    let room = rect.width() - 4.0 - 36.0;
    let p = ui.painter();
    text(p, pos2(rect.left() + 4.0, top), Align2::LEFT_TOP, &n.title, theme::button(), c.text, room);
    let mut x = rect.left() + 4.0;
    if let Some((_, rgba)) = view.lib.tag_color(&n.tags) {
        p.circle_filled(pos2(x + 4.0, top + 28.0), 4.0, color(rgba));
        x += 14.0;
    }
    let meta = meta_text(view, n);
    text(ui.painter(), pos2(x, top + 21.0), Align2::LEFT_TOP, &meta, theme::meta(), c.text_muted, rect.left() + 4.0 + room - x);

    let more = more_button(view, ui, pos2(rect.right() - 16.0, top + 18.0), ("card", &n.id), sym::MoreVert, &n.title);
    notebook_menu(view, &more, n);
    if card.clicked() {
        view.cmds.push(Cmd::Open(n.id.clone()));
    }
}

/// The dashed crate::lang::t("New …") card.
pub fn new_card(view: &mut View, ui: &Ui, rect: Rect, symbol: &str, label: &str, dialog: Dialog) {
    let c = view.c;
    let response = hit(ui, rect, ("new-card", label));
    let p = ui.painter();
    hover_veil(p, rect, 18.0, &c, &response);
    widgets::dashed(p, rect, 18.0, if response.hovered() { c.primary } else { c.outline });
    let fg = if response.hovered() { c.text } else { c.text_muted };
    icon(p, rect.center() - vec2(0.0, 13.0), symbol, 28.0, fg, false);
    text(p, rect.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, label, Weight::Medium.at(13.9), fg, rect.width());
    if response.clicked() {
        view.cmds.push(Cmd::Show(dialog));
    }
}

pub const RECENT_HEIGHT: f32 = 84.0;

pub fn recent_card(view: &mut View, ui: &Ui, rect: Rect, n: &NotebookMeta) {
    let c = view.c;
    let response = hit(ui, rect, ("recent", &n.id));
    ui.painter().rect(rect, 18.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    hover_veil(ui.painter(), rect, 18.0, &c, &response);
    hover_ring(ui.painter(), rect, 18.0, &c, response.hovered());
    let thumb = Rect::from_min_size(rect.min + vec2(10.0, 10.0), Vec2::splat(64.0));
    let around = if response.hovered() { c.card.lerp_to_gamma(c.text, 0.08) } else { c.card };
    thumbnail(view, ui, n, thumb, 12.0, Fit::Top(vec2(8.0, 6.0)), around);

    let p = ui.painter();
    let x = thumb.right() + 14.0;
    let room = rect.right() - x - 10.0;
    text(p, pos2(x, rect.top() + 22.0), Align2::LEFT_CENTER, &n.title, Weight::SemiBold.at(15.0), c.text, room);
    let path = path_text(view.lib, n.folder.as_deref()).unwrap_or_else(|| crate::lang::t("Not in a folder").into());
    text(p, pos2(x, rect.top() + 42.0), Align2::LEFT_CENTER, &path, theme::meta(), c.text_muted, room);
    icon(p, pos2(x + 7.0, rect.top() + 63.0), sym::Edit, 13.0, c.primary, false);
    let edited = if crate::lang::TR.get(){time::relative(n.modified,view.now)}else{format!("Edited {}", time::relative(n.modified, view.now))};
    text(p, pos2(x + 19.0, rect.top() + 63.0), Align2::LEFT_CENTER, &edited, Weight::Medium.at(12.5), c.primary, room - 19.0);
    if response.clicked() {
        view.cmds.push(Cmd::Open(n.id.clone()));
    }
}

pub const ROW_HEIGHT: f32 = 68.0;

/// Where a row sits in its group, for the corners and the dividers.
#[derive(Clone, Copy)]
pub struct Place {
    pub first: bool,
    pub last: bool,
}

/// Column positions shared by the list header and the rows, counted from the right.
pub struct Columns {
    pub tags: Option<f32>,
    pub pages: Option<f32>,
    pub date: f32,
}

pub fn columns(rect: Rect) -> Columns {
    let date = rect.right() - 12.0 - 32.0 - 16.0 - 120.0;
    let wide = rect.width() >= 600.0;
    Columns { pages: wide.then(|| date - 16.0 - 64.0), tags: wide.then(|| date - 16.0 - 64.0 - 16.0 - 170.0), date }
}

fn row_back(view: &View, ui: &Ui, rect: Rect, at: Place, response: &Response) {
    let c = view.c;
    let r = |round: bool| if round { 18 } else { 0 };
    let radius = egui::CornerRadius { nw: r(at.first), ne: r(at.first), sw: r(at.last), se: r(at.last) };
    let p = ui.painter();
    p.rect_filled(rect, radius, c.card);
    if response.hovered() {
        p.rect_filled(rect, radius, c.text.gamma_multiply(0.07));
    }
    if !at.last {
        p.hline(rect.shrink2(vec2(8.0, 0.0)).x_range(), rect.bottom() - 0.5, Stroke::new(1.0, c.outline));
    }
}

pub fn notebook_row(view: &mut View, ui: &Ui, rect: Rect, n: &NotebookMeta, at: Place, second: &str) {
    let c = view.c;
    let response = hit(ui, rect, ("row", &n.id));
    row_back(view, ui, rect, at, &response);
    let y = rect.center().y;
    let thumb = Rect::from_min_size(pos2(rect.left() + 12.0, y - 26.0), vec2(44.0, 52.0));
    let around = if response.hovered() { c.card.lerp_to_gamma(c.text, 0.07) } else { c.card };
    thumbnail(view, ui, n, thumb, 8.0, Fit::Top(vec2(7.0, 6.0)), around);

    let cols = columns(rect);
    let x = thumb.right() + 16.0;
    let end = cols.tags.unwrap_or(cols.date) - 16.0;
    let canvas = n.kind == Kind::Canvas;
    let extra = if canvas { 72.0 } else { 0.0 } + if n.favorite { 24.0 } else { 0.0 };
    let p = ui.painter();
    let title = text(p, pos2(x, y - 10.0), Align2::LEFT_CENTER, &n.title, theme::label_strong(), c.text, end - x - extra);
    let mut after = title.right() + 8.0;
    if canvas {
        let small = Rect::from_min_size(pos2(after, y - 20.0), vec2(64.0, 20.0));
        p.rect_filled(small, 10.0, c.field);
        icon(p, pos2(small.left() + 12.0, y - 10.0), sym::AllOut, 13.0, c.text_muted, false);
        text(p, pos2(small.left() + 21.0, y - 10.0), Align2::LEFT_CENTER, crate::lang::t("Canvas"), theme::meta(), c.text_muted, 44.0);
        after = small.right() + 8.0;
    }
    if n.favorite {
        icon(p, pos2(after + 8.0, y - 10.0), sym::Star, 16.0, theme::STAR, true);
    }
    text(p, pos2(x, y + 11.0), Align2::LEFT_CENTER, second, theme::meta(), c.text_muted, end - x);

    if let Some(at) = cols.tags {
        let tags: Vec<_> = n.tags.iter().filter_map(|t| view.lib.tag(t)).collect();
        if let Some(tag) = tags.first() {
            let width = (widgets::text_width(p, &tag.name, Weight::Medium.at(12.5)) + 32.0).min(140.0);
            let pill = Rect::from_min_size(pos2(at, y - 12.0), vec2(width, 24.0));
            p.rect_filled(pill, 12.0, c.field);
            p.circle_filled(pos2(at + 12.0, y), 4.0, tag.color.map_or(c.text_faint, color));
            text(p, pos2(at + 22.0, y), Align2::LEFT_CENTER, &tag.name, Weight::Medium.at(12.5), c.text, width - 30.0);
            if tags.len() > 1 {
                let more = format!("+{}", tags.len() - 1);
                text(p, pos2(pill.right() + 6.0, y), Align2::LEFT_CENTER, &more, theme::meta(), c.text_faint, 30.0);
            }
        }
    }
    let small = Weight::Normal.at(13.5);
    if let Some(at) = cols.pages {
        let pages = if n.pages == 0 { "—".into() } else { n.pages.to_string() };
        text(p, pos2(at, y), Align2::LEFT_CENTER, &pages, small.clone(), c.text_muted, 64.0);
    }
    let date = if view.settings.sort == super::Sort::Created { n.created } else { n.modified };
    text(p, pos2(cols.date, y), Align2::LEFT_CENTER, &time::relative(date, view.now), small, c.text_muted, 120.0);

    let more = more_button(view, ui, pos2(rect.right() - 28.0, y), ("row", &n.id), sym::MoreVert, &n.title);
    notebook_menu(view, &more, n);
    if response.clicked() {
        view.cmds.push(Cmd::Open(n.id.clone()));
    }
}

pub fn folder_row(view: &mut View, ui: &Ui, rect: Rect, f: &Folder, at: Place, meta: &str) {
    let c = view.c;
    let response = hit(ui, rect, ("folder-row", &f.id));
    row_back(view, ui, rect, at, &response);
    let y = rect.center().y;
    let tile = Rect::from_min_size(pos2(rect.left() + 12.0, y - 22.0), Vec2::splat(44.0));
    let p = ui.painter();
    p.rect_filled(tile, 12.0, folder_color(view.lib, f).gamma_multiply(0.2));
    icon(p, tile.center(), sym::Folder, 24.0, folder_icon_color(view.lib, f), true);
    let x = tile.right() + 16.0;
    let date = rect.right() - 12.0 - 20.0 - 4.0 - 32.0 - 16.0 - 110.0;
    text(p, pos2(x, y - 10.0), Align2::LEFT_CENTER, &f.name, theme::label_strong(), c.text, date - x - 16.0);
    text(p, pos2(x, y + 11.0), Align2::LEFT_CENTER, meta, theme::meta(), c.text_muted, date - x - 16.0);
    let changed = time::relative(folder_modified(view.lib, f), view.now);
    text(p, pos2(date, y), Align2::LEFT_CENTER, &changed, Weight::Normal.at(13.5), c.text_muted, 110.0);
    icon(p, pos2(rect.right() - 22.0, y), sym::ChevronRight, 20.0, c.text_faint, false);
    let more = more_button(view, ui, pos2(rect.right() - 52.0, y), ("row", &f.id), sym::MoreHoriz, &f.name);
    folder_menu(view, &more, f);
    if response.clicked() {
        view.cmds.push(Cmd::OpenFolder(Some(f.id.clone())));
    }
}

/// The ⋯ button beside a folder page's title.
pub fn title_menu(view: &mut View, ui: &Ui, centre: egui::Pos2, f: &Folder) {
    let more = more_button(view, ui, centre, ("title", &f.id), sym::MoreHoriz, &f.name);
    folder_menu(view, &more, f);
}
