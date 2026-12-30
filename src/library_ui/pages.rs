//! The top bar and what each page shows under it.

use super::cards::{self, FOLDER_CARD_HEIGHT, RECENT_HEIGHT, ROW_HEIGHT};
use super::dialogs::Dialog;
use super::widgets::{self, FieldLook, Item, Kind as ButtonKind, button, hit, hover_veil, menu, menu_divider, menu_item};
use super::{Cmd, Nav, Place, Sort, View, folder_color, folder_icon_color, path_text, plural, sort_folders, sort_notebooks, time};
use crate::model::{Folder, Kind, NotebookMeta};
use crate::tasks::{self, Now};
use crate::{sym, tasks_ui};
use crate::theme::{self, Weight, icon, text};
use eframe::egui::{self, Align, Align2, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

const MARGIN: f32 = 32.0;

fn folders_of<'a>(view: &View<'a>, parent: Option<&str>) -> Vec<&'a Folder> {
    let mut list: Vec<&Folder> = view.lib.folders.iter().filter(|f| f.parent.as_deref() == parent).collect();
    sort_folders(view.lib, &mut list, view.settings.sort);
    list
}

fn notebooks_where<'a>(view: &View<'a>, keep: impl Fn(&NotebookMeta) -> bool) -> Vec<&'a NotebookMeta> {
    let mut list: Vec<&NotebookMeta> = view.lib.notebooks.iter().filter(|n| keep(n)).collect();
    sort_notebooks(&mut list, view.settings.sort);
    list
}

fn matches(name: &str, query: &str) -> bool {
    query.is_empty() || name.to_lowercase().contains(query)
}

/// What the page is, after the tag filter and the open folder are taken into account.
#[derive(Clone, Copy, PartialEq)]
enum Shown<'a> {
    Tagged,
    Folder(&'a Folder),
    Page(Nav),
}

fn shown<'a>(view: &View<'a>, place: &Place) -> Shown<'a> {
    if !place.tags.is_empty() {
        Shown::Tagged
    } else if let Some(f) = place.folder.as_deref().and_then(|id| view.lib.folder(id)) {
        Shown::Folder(f)
    } else {
        Shown::Page(place.nav)
    }
}

pub fn main_area(view: &mut View, ui: &mut Ui, rect: Rect, place: &Place, search: &mut String, jump: &mut Option<char>) {
    let what = shown(view, place);
    let bottom = top_bar(view, ui, rect, place, what, search);
    let body = Rect::from_min_max(pos2(rect.left(), bottom), rect.max);
    let salt = match what {
        Shown::Tagged => "tagged".into(),
        Shown::Folder(f) => f.id.clone(),
        Shown::Page(nav) => format!("{nav:?}"),
    };
    let query = search.trim().to_lowercase();
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        egui::ScrollArea::vertical().id_salt(salt).auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let width = ui.available_width() - 2.0 * MARGIN;
            let cols = ((width + 17.0) / (190.0 + 17.0)).floor().max(2.0) as usize;
            let grid = Grid { width, cols };
            ui.add_space(4.0);
            match what {
                Shown::Page(Nav::Home) if query.is_empty() => home(view, ui, grid),
                Shown::Page(Nav::Home) => search_results(view, ui, grid, search.trim()),
                Shown::Folder(f) => folder_page(view, ui, grid, f, &query),
                Shown::Page(Nav::AllFolders) => all_folders(view, ui, grid, &query, jump),
                Shown::Page(Nav::AllNotebooks) => all_notebooks(view, ui, grid, &query),
                Shown::Page(Nav::Recent) => recent(view, ui, grid, &query),
                Shown::Page(Nav::Favourites) => favourites(view, ui, grid, &query),
                Shown::Tagged => tagged(view, ui, grid, place, &query),
                Shown::Page(Nav::Tasks | Nav::Graph) => {}
            }
            ui.add_space(MARGIN);
        });
    });
}

fn title_text(view: &View, what: Shown, searching: bool) -> (String, Option<usize>) {
    match what {
        Shown::Tagged => (crate::lang::t("Tagged").into(), None),
        Shown::Folder(f) => (f.name.clone(), None),
        Shown::Page(Nav::Home) if searching => (crate::lang::t("Search").into(), None),
        Shown::Page(Nav::Home) => (time::greeting().into(), None),
        Shown::Page(Nav::AllFolders) => (crate::lang::t("All folders").into(), Some(view.lib.folders.iter().filter(|f| f.parent.is_none()).count())),
        Shown::Page(Nav::AllNotebooks) => (crate::lang::t("All notebooks").into(), Some(view.lib.notebooks.len())),
        Shown::Page(Nav::Recent) => (crate::lang::t("Recent").into(), None),
        Shown::Page(Nav::Favourites) => (crate::lang::t("Favourites").into(), None),
        // These two draw their own pages.
        Shown::Page(Nav::Tasks | Nav::Graph) => (String::new(), None),
    }
}

/// Returns where the bar ends.
fn top_bar(view: &mut View, ui: &mut Ui, rect: Rect, place: &Place, what: Shown, search: &mut String) -> f32 {
    let c = view.c;
    let left = rect.left() + MARGIN;
    let right = rect.right() - MARGIN;
    let crumbs = matches!(what, Shown::Folder(_));
    let row = Rect::from_min_size(pos2(left, rect.top() + if crumbs { 34.0 } else { 26.0 }), vec2(right - left, 46.0));
    let y = row.center().y;
    let home = what == Shown::Page(Nav::Home);
    let searching = home && !search.is_empty();

    // The controls on the right, laid out from the edge inwards.
    let mut controls = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::right_to_left(Align::Center)));
    controls.spacing_mut().item_spacing.x = 10.0;
    let ui_r = &mut controls;
    if searching && button(ui_r, &c, crate::lang::t("Cancel"), None, ButtonKind::Text, true).clicked() {
        view.cmds.push(Cmd::ClearSearch);
    }
    if !home || searching {
        if !searching {
            view_toggle(view, ui_r);
        }
    }
    if what != Shown::Page(Nav::Recent) && !searching {
        sort_pill(view, ui_r, what == Shown::Page(Nav::AllNotebooks));
    }
    let wanted: f32 = if searching { 420.0 } else { 320.0 };
    let room = ui_r.available_width();
    // The title gets its own width first, as long as the field stays usable.
    let (title, count) = title_text(view, what, searching);
    let font = if crumbs { Weight::DisplayBold.at(28.2) } else { theme::screen_title() };
    let around = match what {
        Shown::Folder(_) => 60.0 + 38.0 + 42.0,
        _ if count.is_some() => 48.0,
        _ => 0.0,
    };
    let needed = widgets::text_width(ui_r.painter(), &title, font.clone()) + around + 20.0;
    let width = wanted.min(room - needed).max(220.0).min(room - 140.0);
    let (field, _) = ui_r.allocate_exact_size(vec2(width, 46.0), Sense::hover());
    let hint = match what {
        Shown::Folder(f) => if crate::lang::TR.get(){format!("{} içinde ara", f.name)}else{format!("Search in {}", f.name)},
        Shown::Tagged => crate::lang::t("Filter tagged").into(),
        Shown::Page(Nav::Home) => crate::lang::t("Search titles").into(),
        Shown::Page(Nav::AllFolders) => crate::lang::t("Filter folders").into(),
        Shown::Page(Nav::Recent) => crate::lang::t("Filter recent").into(),
        Shown::Page(_) => crate::lang::t("Filter notebooks").into(),
    };
    let tint = if search.is_empty() { c.text_muted } else { c.primary };
    let look = FieldLook { hint: &hint, font: theme::label(), radius: 23.0, icon: Some((sym::Search, tint, false)), take_focus: false };
    widgets::text_field(ui_r, field, "library-search", &c, search, look);
    let end = field.left() - 10.0;

    let mut x = left;
    if let Shown::Folder(f) = what {
        let back = Rect::from_center_size(pos2(x + 23.0, y), Vec2::splat(46.0));
        if widgets::icon_button(ui, back, "back", &c, sym::ArrowBack, 22.0, c.text, c.field, crate::lang::t("Back")).clicked() {
            view.cmds.push(Cmd::OpenFolder(f.parent.clone()));
        }
        x += 46.0 + 14.0;
        breadcrumbs(view, ui, pos2(x, rect.top() + 24.0), end, f);
        icon(ui.painter(), pos2(x + 14.0, y + 6.0), sym::Folder, 28.0, folder_color(view.lib, f), true);
        x += 38.0;
    }
    let title_y = if crumbs { y + 6.0 } else { y };
    let reserve = if crumbs { 42.0 } else if count.is_some() { 48.0 } else { 0.0 };
    let drawn = text(ui.painter(), pos2(x, title_y), Align2::LEFT_CENTER, &title, font, c.text, end - x - reserve);
    if let Some(n) = count {
        let font = Weight::DisplaySemiBold.at(19.8);
        text(ui.painter(), pos2(drawn.right() + 10.0, title_y + 2.0), Align2::LEFT_CENTER, &n.to_string(), font, c.text_faint, 48.0);
    }
    if let Shown::Folder(f) = what {
        cards::title_menu(view, ui, pos2(drawn.right() + 26.0, title_y), f);
    }

    let mut bottom = row.bottom();
    let subtitle = match what {
        Shown::Page(Nav::Recent) => Some(crate::lang::t("Notebooks you opened, newest first")),
        Shown::Page(Nav::Favourites) => Some(crate::lang::t("Starred notebooks, wherever they are")),
        _ => None,
    };
    if let Some(s) = subtitle {
        text(ui.painter(), pos2(left, bottom + 2.0), Align2::LEFT_TOP, s, Weight::Normal.at(13.5), c.text_muted, right - left);
        bottom += 22.0;
    }
    if what == Shown::Tagged {
        let area = Rect::from_min_size(pos2(left, bottom + 8.0), vec2(right - left, 34.0));
        let mut chips = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)));
        chips.spacing_mut().item_spacing.x = 8.0;
        for tag in place.tags.iter().filter_map(|t| view.lib.tag(t)) {
            if widgets::chip(&mut chips, &c, &tag.name, tag.color.map(super::color), true, true).clicked() {
                view.cmds.push(Cmd::ToggleTag(tag.id.clone()));
            }
        }
        let at = pos2(chips.cursor().left() + 60.0, area.center().y);
        if widgets::link(&chips, at, "clear-tags", &c, crate::lang::t("Clear"), false).clicked() {
            view.cmds.push(Cmd::ClearTags);
        }
        bottom = area.bottom();
    }
    bottom + 18.0
}

fn breadcrumbs(view: &mut View, ui: &Ui, at: egui::Pos2, end: f32, f: &Folder) {
    let c = view.c;
    let mut x = at.x;
    let above = view.lib.folder_path(f.parent.as_deref());
    let crumbs = std::iter::once((None, crate::lang::t("All folders"))).chain(above.iter().map(|f| (Some(f.id.clone()), f.name.as_str())));
    for (id, name) in crumbs {
        let font = theme::count();
        let width = widgets::text_width(ui.painter(), name, font.clone());
        let rect = Rect::from_min_size(pos2(x, at.y - 10.0), vec2(width + 4.0, 20.0));
        if rect.right() > end {
            break;
        }
        let response = hit(ui, rect, ("crumb", &id));
        hover_veil(ui.painter(), rect, 6.0, &c, &response);
        text(ui.painter(), pos2(x + 2.0, at.y), Align2::LEFT_CENTER, name, font, c.primary, width + 1.0);
        if response.clicked() {
            view.cmds.push(Cmd::OpenFolder(id));
        }
        icon(ui.painter(), pos2(rect.right() + 9.0, at.y), sym::ChevronRight, 16.0, c.text_faint, false);
        x = rect.right() + 18.0;
    }
}

fn view_toggle(view: &mut View, ui: &mut Ui) {
    let c = view.c;
    let (rect, _) = ui.allocate_exact_size(vec2(86.0, 46.0), Sense::hover());
    ui.painter().rect_filled(rect, 23.0, c.field);
    for (i, (symbol, tip, list)) in [(sym::GridView, crate::lang::t("Grid view"), false), (sym::ViewAgenda, crate::lang::t("List view"), true)].into_iter().enumerate() {
        let r = Rect::from_min_size(rect.min + vec2(4.0 + i as f32 * 40.0, 4.0), Vec2::splat(38.0));
        let response = hit(ui, r, tip);
        let on = view.settings.list_view == list;
        let p = ui.painter();
        if on {
            p.circle_filled(r.center(), 19.0, c.primary_soft);
        }
        hover_veil(p, r, 19.0, &c, &response);
        icon(p, r.center(), symbol, 22.0, if on { c.on_primary_soft } else { c.text_muted }, on);
        if response.on_hover_text(tip).clicked() {
            view.cmds.push(Cmd::List(list));
        }
    }
}

fn sort_look(sort: Sort) -> (&'static str, &'static str, &'static str) {
    match sort {
        Sort::Modified => (crate::lang::t("Modified"), crate::lang::t("Last modified"), sym::Schedule),
        Sort::Created => (crate::lang::t("Date created"), crate::lang::t("Date created"), sym::CalendarAddOn),
        Sort::NameAsc => (crate::lang::t("Name A–Z"), crate::lang::t("Name A–Z"), sym::SortByAlpha),
        Sort::NameDesc => (crate::lang::t("Name Z–A"), crate::lang::t("Name Z–A"), sym::SortByAlpha),
    }
}

fn sort_pill(view: &mut View, ui: &mut Ui, can_group: bool) {
    let c = view.c;
    let sort = view.settings.sort;
    let grouped = can_group && view.settings.group_by_folder;
    let (label, _, symbol) = sort_look(sort);
    let (label, symbol) = if grouped { (crate::lang::t("By folder"), sym::FolderOpen) } else { (label, symbol) };
    let font = Weight::Medium.at(14.0);
    let width = 14.0 + 20.0 + 8.0 + widgets::text_width(ui.painter(), label, font.clone()) + 8.0 + 18.0 + 12.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 23.0, c.field);
    hover_veil(p, rect, 23.0, &c, &response);
    let y = rect.center().y;
    icon(p, pos2(rect.left() + 24.0, y), symbol, 20.0, c.text, false);
    text(p, pos2(rect.left() + 42.0, y), Align2::LEFT_CENTER, label, font, c.text, width);
    icon(p, pos2(rect.right() - 21.0, y), sym::ExpandMore, 18.0, c.text_muted, false);
    let cmds = &mut view.cmds;
    menu(&response, &c, 240.0, |ui| {
        widgets::menu_label(ui, &c, crate::lang::t("SORT"));
        for option in Sort::ALL {
            let (_, label, symbol) = sort_look(option);
            if menu_item(ui, &c, Item { label, icon: Some(symbol), selected: option == sort, ..Default::default() }) {
                cmds.push(Cmd::Sort(option));
            }
        }
        if can_group {
            menu_divider(ui, &c);
            let description = grouped.then_some(crate::lang::t("Each folder in the order above"));
            let item = Item { label: crate::lang::t("By folder"), icon: Some(sym::FolderOpen), description, selected: grouped, ..Default::default() };
            if menu_item(ui, &c, item) {
                cmds.push(Cmd::GroupByFolder);
            }
        }
    });
}

#[derive(Clone, Copy)]
struct Grid {
    width: f32,
    cols: usize,
}

impl Grid {
    fn cell(self) -> f32 {
        (self.width - 17.0 * (self.cols - 1) as f32) / self.cols as f32
    }

    /// How many cards Home shows before "All N …".
    fn preview(self) -> usize {
        if self.cols >= 5 { self.cols - 1 } else { 2 * self.cols - 1 }
    }
}

/// A strip of the page, inside the side margins.
fn strip(ui: &mut Ui, height: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    rect.shrink2(vec2(MARGIN, 0.0))
}

/// Cards in rows. `extra` is one more cell at the end (a crate::lang::t("New …") card).
fn cells<T>(
    view: &mut View,
    ui: &mut Ui,
    grid: Grid,
    height: f32,
    items: &[T],
    draw: impl Fn(&mut View, &Ui, Rect, &T),
    extra: Option<&dyn Fn(&mut View, &Ui, Rect)>,
) {
    let total = items.len() + usize::from(extra.is_some());
    for row in 0..total.div_ceil(grid.cols) {
        if row > 0 {
            ui.add_space(16.0);
        }
        let line = strip(ui, height);
        if !ui.is_rect_visible(line.expand(40.0)) {
            continue;
        }
        for col in 0..grid.cols {
            let min = pos2(line.left() + col as f32 * (grid.cell() + 17.0), line.top());
            let rect = Rect::from_min_size(min, vec2(grid.cell(), height));
            let i = row * grid.cols + col;
            match (items.get(i), extra) {
                (Some(item), _) => draw(view, ui, rect, item),
                (None, Some(extra)) if i == items.len() => extra(view, ui, rect),
                _ => {}
            }
        }
    }
}

fn folder_grid(view: &mut View, ui: &mut Ui, grid: Grid, folders: &[&Folder], with_new: bool) {
    let new = |view: &mut View, ui: &Ui, rect: Rect| {
        cards::new_card(view, ui, rect, sym::CreateNewFolder, crate::lang::t("New folder"), Dialog::new_folder());
    };
    let extra: Option<&dyn Fn(&mut View, &Ui, Rect)> = if with_new { Some(&new) } else { None };
    cells(view, ui, grid, FOLDER_CARD_HEIGHT, folders, |v, ui, r, f| cards::folder_card(v, ui, r, f), extra);
}

fn notebook_grid(view: &mut View, ui: &mut Ui, grid: Grid, books: &[&NotebookMeta], with_new: bool) {
    let new = move |view: &mut View, ui: &Ui, rect: Rect| {
        // As tall as a cover, not as a whole card.
        let rect = Rect::from_min_size(rect.min, vec2(rect.width(), rect.width() * 236.0 / 198.0));
        cards::new_card(view, ui, rect, sym::NoteAdd, crate::lang::t("New notebook"), Dialog::new_notebook(Kind::Pages));
    };
    let extra: Option<&dyn Fn(&mut View, &Ui, Rect)> = if with_new { Some(&new) } else { None };
    let height = cards::notebook_card_height(grid.cell());
    cells(view, ui, grid, height, books, |v, ui, r, n| cards::notebook_card(v, ui, r, n), extra);
}

fn folder_list(view: &mut View, ui: &mut Ui, folders: &[&Folder], with_path: bool) {
    for (i, f) in folders.iter().enumerate() {
        let rect = strip(ui, ROW_HEIGHT);
        let at = cards::Place { first: i == 0, last: i + 1 == folders.len() };
        let meta = match path_text(view.lib, f.parent.as_deref()) {
            Some(path) if with_path => format!("in {path}"),
            _ => match view.lib.item_count(&f.id) {
                0 => crate::lang::t("Empty").into(),
                n => plural(n, "item"),
            },
        };
        cards::folder_row(view, ui, rect, f, at, &meta);
    }
}

fn notebook_list(view: &mut View, ui: &mut Ui, books: &[&NotebookMeta], in_folder: bool) {
    for (i, n) in books.iter().enumerate() {
        let rect = strip(ui, ROW_HEIGHT);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let at = cards::Place { first: i == 0, last: i + 1 == books.len() };
        let second = if !in_folder {
            path_text(view.lib, n.folder.as_deref()).unwrap_or_else(|| crate::lang::t("Not in a folder").into())
        } else if n.kind == Kind::Canvas {
            crate::lang::t("Infinite canvas").into()
        } else {
            if crate::lang::TR.get(){time::relative(n.modified,view.now)}else{format!("Edited {}", time::relative(n.modified, view.now))}
        };
        cards::notebook_row(view, ui, rect, n, at, &second);
    }
}

/// The notebooks of a page, as cards or as rows.
fn notebooks(view: &mut View, ui: &mut Ui, grid: Grid, books: &[&NotebookMeta], with_new: bool, in_folder: bool) {
    if view.settings.list_view {
        notebook_list(view, ui, books, in_folder);
    } else {
        notebook_grid(view, ui, grid, books, with_new);
    }
}

fn folders(view: &mut View, ui: &mut Ui, grid: Grid, list: &[&Folder], with_new: bool, with_path: bool) {
    if view.settings.list_view {
        folder_list(view, ui, list, with_path);
    } else {
        folder_grid(view, ui, grid, list, with_new);
    }
}

/// A section title with its count and optional link on the right. True: the link was clicked.
fn header(view: &View, ui: &mut Ui, title: &str, count: usize, link: Option<&str>, symbol: Option<(&str, Color32)>) -> bool {
    let c = view.c;
    let rect = strip(ui, 40.0);
    let y = rect.center().y - 3.0;
    let mut x = rect.left();
    if let Some((s, tint)) = symbol {
        icon(ui.painter(), pos2(x + 11.0, y), s, 22.0, tint, true);
        x += 30.0;
    }
    let drawn = text(ui.painter(), pos2(x, y), Align2::LEFT_CENTER, title, theme::section(), c.text, rect.width() - 200.0);
    if count > 0 {
        let font = Weight::Medium.at(13.9);
        text(ui.painter(), pos2(drawn.right() + 8.0, y + 1.0), Align2::LEFT_CENTER, &count.to_string(), font, c.text_faint, 60.0);
    }
    link.is_some_and(|label| widgets::link(ui, pos2(rect.right() - 4.0, y), ("header", title), &c, label, true).clicked())
}

fn home(view: &mut View, ui: &mut Ui, grid: Grid) {
    if view.lib.notebooks.is_empty() && view.lib.folders.is_empty() {
        welcome(view, ui);
        return;
    }
    let mut recent: Vec<&NotebookMeta> = view.settings.recent.iter().filter_map(|id| view.lib.notebook(id)).take(3).collect();
    if recent.is_empty() {
        let mut all: Vec<&NotebookMeta> = view.lib.notebooks.iter().collect();
        sort_notebooks(&mut all, Sort::Modified);
        recent = all.into_iter().take(3).collect();
    }
    if !recent.is_empty() {
        ui.add_space(6.0);
        if header(view, ui, crate::lang::t("Jump back in"), 0, Some(crate::lang::t("See all")), None) {
            view.cmds.push(Cmd::Go(Nav::Recent));
        }
        ui.add_space(4.0);
        // Three across when they fit; otherwise the row scrolls sideways.
        let width = if grid.width >= 960.0 { (grid.width - 32.0) / 3.0 } else { 342.0 };
        let area = strip(ui, RECENT_HEIGHT);
        ui.scope_builder(UiBuilder::new().id_salt("jump").max_rect(area), |ui| {
            egui::ScrollArea::horizontal().id_salt("jump-back").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for n in recent {
                        let (rect, _) = ui.allocate_exact_size(vec2(width, RECENT_HEIGHT), Sense::hover());
                        cards::recent_card(view, ui, rect, n);
                    }
                });
            });
        });
        ui.add_space(22.0);
    }
    today(view, ui);
    let top = folders_of(view, None);
    let all = if crate::lang::TR.get(){format!("Tüm klasörler ({})",top.len())}else{format!("All {} folders", top.len())};
    if header(view, ui, crate::lang::t("Folders"), top.len(), (top.len() > grid.preview()).then_some(all.as_str()), None) {
        view.cmds.push(Cmd::Go(Nav::AllFolders));
    }
    folder_grid(view, ui, grid, &top[..top.len().min(grid.preview())], true);
    ui.add_space(22.0);
    let books = notebooks_where(view, |_| true);
    let all = if crate::lang::TR.get(){format!("Tüm defterler ({})",books.len())}else{format!("All {} notebooks", books.len())};
    if header(view, ui, crate::lang::t("Notebooks"), books.len(), (books.len() > grid.preview()).then_some(all.as_str()), None) {
        view.cmds.push(Cmd::Go(Nav::AllNotebooks));
    }
    notebook_grid(view, ui, grid, &books[..books.len().min(grid.preview())], true);
}

/// Up to five tasks due today or earlier; nothing when nothing is due.
fn today(view: &mut View, ui: &mut Ui) {
    let c = view.c;
    let now = Now::local();
    let tasks = view.tasks;
    let due = tasks.in_view(&tasks::View::Today, now).0;
    if due.is_empty() {
        return;
    }
    if header(view, ui, crate::lang::t("Today"), due.len(), Some(crate::lang::t("See all")), None) {
        view.cmds.push(Cmd::ShowTasks(tasks::View::Today));
    }
    ui.add_space(4.0);
    let shown = &due[..due.len().min(5)];
    let card = strip(ui, shown.len() as f32 * 69.0 - 1.0);
    ui.painter().rect(card, 20.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    for (i, t) in shown.iter().enumerate() {
        let rect = Rect::from_min_size(card.min + vec2(0.0, i as f32 * 69.0), vec2(card.width(), 68.0));
        if i > 0 {
            ui.painter().hline(card.x_range(), rect.top() - 0.5, Stroke::new(1.0, c.outline));
        }
        let response = hit(ui, rect, ("today", &t.id));
        hover_veil(ui.painter(), rect, 14.0, &c, &response);
        if response.clicked() {
            view.cmds.push(Cmd::ShowTask(t.id.clone()));
        }
        let y = rect.center().y;
        if tasks_ui::circle(ui, &c, pos2(rect.left() + 30.0, y), 26.0, false, ("today", &t.id)).clicked() {
            view.cmds.push(Cmd::TickTask(t.id.clone()));
        }
        let x = rect.left() + 58.0;
        let link = t.link.as_ref().filter(|l| view.lib.notebook(&l.notebook_id).is_some());
        let end = rect.right() - if link.is_some() { 68.0 } else { 16.0 };
        text(ui.painter(), pos2(x, y - 10.0), Align2::LEFT_CENTER, &t.title, Weight::Medium.at(16.0), c.text, end - x);
        let late = t.due_day.is_some_and(|d| d < now.day);
        let when = match (t.due_day, t.due_minute) {
            (Some(d), _) if late => format!("{} · Overdue", tasks::day_name(d, now.day)),
            (_, Some(m)) => tasks::clock(m),
            _ => crate::lang::t("Today").into(),
        };
        let font = if late { Weight::SemiBold.at(13.0) } else { Weight::Normal.at(13.0) };
        let fg = if late { c.danger } else { c.text_muted };
        let drawn = text(ui.painter(), pos2(x, y + 11.0), Align2::LEFT_CENTER, &when, font, fg, end - x);
        if let Some(label) = tasks_ui::link_label(view.lib, t) {
            let at = pos2(drawn.right(), y + 11.0);
            text(ui.painter(), at, Align2::LEFT_CENTER, &format!(" · {label}"), Weight::Normal.at(13.0), c.text_muted, end - at.x);
        }
        if let Some(link) = link {
            let r = Rect::from_center_size(pos2(rect.right() - 36.0, y), Vec2::splat(40.0));
            let key = ("today-page", &t.id);
            if widgets::icon_button(ui, r, key, &c, sym::Description, 20.0, c.text_muted, c.field, crate::lang::t("Open page")).clicked() {
                view.cmds.push(Cmd::OpenPage(link.clone()));
            }
        }
    }
    ui.add_space(22.0);
}

fn search_results(view: &mut View, ui: &mut Ui, grid: Grid, typed: &str) {
    let query = typed.to_lowercase();
    let found_folders: Vec<&Folder> = {
        let mut list: Vec<&Folder> = view.lib.folders.iter().filter(|f| matches(&f.name, &query)).collect();
        sort_folders(view.lib, &mut list, view.settings.sort);
        list
    };
    let books = notebooks_where(view, |n| matches(&n.title, &query));
    let total = found_folders.len() + books.len();
    if total == 0 {
        let title = if crate::lang::TR.get(){format!("“{typed}” için sonuç yok")}else{format!("Nothing matches “{typed}”")};
        empty(view, ui, sym::SearchOff, None, &title, crate::lang::t("Titles and folder names were searched."), &[]);
        return;
    }
    let line = strip(ui, 30.0);
    let count = if total == 1 { format!("1 match for “{typed}”") } else { format!("{total} matches for “{typed}”") };
    text(ui.painter(), line.left_center(), Align2::LEFT_CENTER, &count, theme::body(), view.c.text_muted, grid.width);
    if !found_folders.is_empty() {
        header(view, ui, crate::lang::t("Folders"), found_folders.len(), None, None);
        folder_list(view, ui, &found_folders, true);
        ui.add_space(16.0);
    }
    if !books.is_empty() {
        header(view, ui, crate::lang::t("In titles"), books.len(), None, Some((sym::Title, view.c.text_muted)));
        notebook_list(view, ui, &books, false);
    }
}

fn folder_page(view: &mut View, ui: &mut Ui, grid: Grid, f: &Folder, query: &str) {
    let mut subfolders = folders_of(view, Some(&f.id));
    let mut books = notebooks_where(view, |n| n.folder.as_deref() == Some(&f.id));
    if subfolders.is_empty() && books.is_empty() {
        ui.add_space(40.0);
        let tint = (folder_color(view.lib, f).gamma_multiply(0.18), folder_icon_color(view.lib, f));
        let buttons = [
            (crate::lang::t("New notebook"), sym::NoteAdd, ButtonKind::Primary, Dialog::new_notebook(Kind::Pages)),
            (crate::lang::t("Folder"), sym::CreateNewFolder, ButtonKind::Secondary, Dialog::new_folder()),
        ];
        let hint = crate::lang::t("Add a notebook, or move notebooks here from another folder.");
        empty(view, ui, sym::FolderOpen, Some(tint), crate::lang::t("This folder is empty"), hint, &buttons);
        return;
    }
    subfolders.retain(|f| matches(&f.name, query));
    books.retain(|n| matches(&n.title, query));
    if !query.is_empty() && subfolders.is_empty() && books.is_empty() {
        nothing_matches(view, ui, query);
        return;
    }
    let with_new = !view.settings.list_view && query.is_empty();
    if !subfolders.is_empty() || with_new {
        header(view, ui, crate::lang::t("Folders"), subfolders.len(), None, None);
        folders(view, ui, grid, &subfolders, with_new, false);
        ui.add_space(22.0);
    }
    if !books.is_empty() || with_new {
        header(view, ui, crate::lang::t("Notebooks"), books.len(), None, None);
        if view.settings.list_view {
            list_header(view, ui);
        }
        notebooks(view, ui, grid, &books, with_new, true);
    }
}

fn list_header(view: &mut View, ui: &mut Ui) {
    let c = view.c;
    let rect = strip(ui, 34.0);
    ui.add_space(10.0);
    ui.painter().rect_filled(rect, 12.0, c.card);
    let cols = cards::columns(rect);
    let y = rect.center().y;
    let sort = view.settings.sort;
    let by_name = matches!(sort, Sort::NameAsc | Sort::NameDesc);
    let mut column = |ui: &Ui, x: f32, label: &str, arrow: Option<&str>, next: Option<Sort>| {
        let fg = if arrow.is_some() { c.primary } else { c.text_faint };
        let drawn = widgets::caps(ui.painter(), pos2(x, y), Align2::LEFT_CENTER, label, 12.0, fg);
        if let Some(a) = arrow {
            icon(ui.painter(), pos2(drawn.right() + 9.0, y), a, 14.0, fg, false);
        }
        if let Some(next) = next {
            let area = drawn.expand2(vec2(12.0, 9.0));
            let response = hit(ui, area, ("column", label));
            hover_veil(ui.painter(), area, 8.0, &c, &response);
            if response.clicked() {
                view.cmds.push(Cmd::Sort(next));
            }
        }
    };
    let arrow = match sort {
        Sort::NameAsc => Some(sym::ArrowUpward),
        Sort::NameDesc => Some(sym::ArrowDownward),
        _ => None,
    };
    let next = if sort == Sort::NameAsc { Sort::NameDesc } else { Sort::NameAsc };
    column(ui, rect.left() + 20.0 + 44.0 + 8.0, crate::lang::t("NAME"), arrow, Some(next));
    if let (Some(tags), Some(pages)) = (cols.tags, cols.pages) {
        column(ui, tags, crate::lang::t("TAGS"), None, None);
        column(ui, pages, crate::lang::t("PAGES"), None, None);
    }
    let label = if sort == Sort::Created { crate::lang::t("CREATED") } else { crate::lang::t("MODIFIED") };
    column(ui, cols.date, label, (!by_name).then_some(sym::ArrowDownward), by_name.then_some(Sort::Modified));
}

fn all_folders(view: &mut View, ui: &mut Ui, grid: Grid, query: &str, jump: &mut Option<char>) {
    if view.lib.folders.is_empty() {
        let buttons = [(crate::lang::t("New folder"), sym::CreateNewFolder, ButtonKind::Primary, Dialog::new_folder())];
        empty(view, ui, sym::Folder, None, crate::lang::t("No folders yet"), crate::lang::t("Folders keep your notebooks together."), &buttons);
        return;
    }
    let mut list = if query.is_empty() {
        folders_of(view, None)
    } else {
        view.lib.folders.iter().filter(|f| matches(&f.name, query)).collect()
    };
    sort_folders(view.lib, &mut list, view.settings.sort);
    if list.is_empty() {
        nothing_matches(view, ui, query);
        return;
    }
    if !matches!(view.settings.sort, Sort::NameAsc | Sort::NameDesc) {
        folders(view, ui, grid, &list, false, true);
        return;
    }
    let letter = |f: &Folder| f.name.chars().next().filter(|c| c.is_alphabetic()).map_or('#', |c| c.to_uppercase().next().unwrap_or(c));
    let groups: Vec<(char, Vec<&Folder>)> = list.chunk_by(|a, b| letter(a) == letter(b)).map(|g| (letter(g[0]), g.to_vec())).collect();
    for (initial, group) in &groups {
        let rect = strip(ui, 40.0);
        let at = pos2(rect.left(), rect.center().y);
        text(ui.painter(), at, Align2::LEFT_CENTER, &initial.to_string(), theme::section(), view.c.primary, 40.0);
        if *jump == Some(*initial) {
            ui.scroll_to_rect(rect, Some(Align::Min));
            *jump = None;
        }
        folders(view, ui, grid, group, false, true);
    }
    if list.len() > 12 {
        jump_strip(view, ui, groups.iter().map(|g| g.0), jump);
    }
}

fn jump_strip(view: &View, ui: &Ui, letters: impl Iterator<Item = char>, jump: &mut Option<char>) {
    let c = view.c;
    let letters: Vec<char> = letters.collect();
    let shown = ui.clip_rect();
    let height = letters.len() as f32 * 18.0 + 16.0;
    let rect = Rect::from_center_size(pos2(shown.right() - 16.0, shown.center().y), vec2(22.0, height));
    ui.painter().rect_filled(rect, 12.0, c.field);
    for (i, letter) in letters.into_iter().enumerate() {
        let r = Rect::from_min_size(rect.min + vec2(0.0, 8.0 + i as f32 * 18.0), vec2(22.0, 18.0));
        let response = hit(ui, r, ("jump", letter));
        hover_veil(ui.painter(), r, 8.0, &c, &response);
        widgets::caps(ui.painter(), r.center(), Align2::CENTER_CENTER, &letter.to_string(), 12.0, c.text_muted);
        if response.clicked() {
            *jump = Some(letter);
        }
    }
}

fn all_notebooks(view: &mut View, ui: &mut Ui, grid: Grid, query: &str) {
    if view.lib.notebooks.is_empty() {
        empty(view, ui, sym::MenuBook, None, crate::lang::t("No notebooks yet"), crate::lang::t("Start one with the New button."), &[]);
        return;
    }
    let books = notebooks_where(view, |n| matches(&n.title, query));
    if books.is_empty() {
        nothing_matches(view, ui, query);
        return;
    }
    if view.settings.list_view {
        list_header(view, ui);
    }
    if !view.settings.group_by_folder {
        notebooks(view, ui, grid, &books, false, false);
        return;
    }
    // Loose notebooks first, then the folders in tree order.
    let mut order: Vec<Option<&Folder>> = vec![None];
    let mut stack = folders_of(view, None);
    stack.reverse();
    while let Some(f) = stack.pop() {
        order.push(Some(f));
        let mut children = folders_of(view, Some(&f.id));
        children.reverse();
        stack.extend(children);
    }
    for folder in order {
        let group: Vec<&NotebookMeta> = books.iter().copied().filter(|n| n.folder.as_deref() == folder.map(|f| f.id.as_str())).collect();
        if group.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        match folder {
            None => {
                header(view, ui, crate::lang::t("Not in a folder"), group.len(), None, Some((sym::Inbox, view.c.text_muted)));
            }
            Some(f) => {
                let title = path_text(view.lib, Some(&f.id)).unwrap_or_default();
                let tint = folder_icon_color(view.lib, f);
                if header(view, ui, &title, group.len(), Some(crate::lang::t("Open folder")), Some((sym::Folder, tint))) {
                    view.cmds.push(Cmd::OpenFolder(Some(f.id.clone())));
                }
            }
        }
        notebooks(view, ui, grid, &group, false, false);
    }
}

fn recent(view: &mut View, ui: &mut Ui, grid: Grid, query: &str) {
    let opened: Vec<&NotebookMeta> = view.settings.recent.iter().filter_map(|id| view.lib.notebook(id)).collect();
    if opened.is_empty() {
        empty(view, ui, sym::Schedule, None, crate::lang::t("Nothing opened yet"), crate::lang::t("Notebooks you open show up here."), &[]);
        return;
    }
    let books: Vec<&NotebookMeta> = opened.into_iter().filter(|n| matches(&n.title, query)).collect();
    if books.is_empty() {
        nothing_matches(view, ui, query);
        return;
    }
    notebooks(view, ui, grid, &books, false, false);
}

fn favourites(view: &mut View, ui: &mut Ui, grid: Grid, query: &str) {
    if !view.lib.notebooks.iter().any(|n| n.favorite) {
        let hint = crate::lang::t("Star a notebook from its ⋮ menu to keep it here.");
        let tint = (view.c.field, theme::STAR);
        empty(view, ui, sym::Star, Some(tint), crate::lang::t("No favourites yet"), hint, &[]);
        return;
    }
    let books = notebooks_where(view, |n| n.favorite && matches(&n.title, query));
    if books.is_empty() {
        nothing_matches(view, ui, query);
        return;
    }
    if view.settings.list_view {
        list_header(view, ui);
    }
    notebooks(view, ui, grid, &books, false, false);
    ui.add_space(12.0);
    let line = strip(ui, 44.0);
    let label = crate::lang::t("Star a notebook from its ⋮ menu to keep it here");
    let font = Weight::Normal.at(13.5);
    let words = ui.painter().layout_job(widgets::with_marks(label, font, view.c.text_muted));
    let width = 14.0 + 20.0 + 10.0 + words.size().x + 16.0;
    let pill = Rect::from_min_size(line.min, vec2(width, 44.0));
    ui.painter().rect_filled(pill, 14.0, view.c.field);
    icon(ui.painter(), pos2(pill.left() + 24.0, pill.center().y), sym::Star, 20.0, theme::STAR, true);
    let at = pos2(pill.left() + 44.0, pill.center().y - words.size().y / 2.0);
    ui.painter().galley(at, words, view.c.text_muted);
}

fn tagged(view: &mut View, ui: &mut Ui, grid: Grid, place: &Place, query: &str) {
    let picked = |tags: &[String]| tags.iter().any(|t| place.tags.contains(t));
    let mut found: Vec<&Folder> = view.lib.folders.iter().filter(|f| picked(&f.tags) && matches(&f.name, query)).collect();
    sort_folders(view.lib, &mut found, view.settings.sort);
    let books = notebooks_where(view, |n| picked(&n.tags) && matches(&n.title, query));
    if found.is_empty() && books.is_empty() {
        if query.is_empty() {
            let hint = crate::lang::t("Add tags with ⋯ → Tags… on a folder or notebook.");
            empty(view, ui, sym::Sell, None, crate::lang::t("Nothing with these tags yet"), hint, &[]);
        } else {
            nothing_matches(view, ui, query);
        }
        return;
    }
    if !found.is_empty() {
        header(view, ui, crate::lang::t("Folders"), found.len(), None, None);
        folders(view, ui, grid, &found, false, true);
        ui.add_space(16.0);
    }
    if !books.is_empty() {
        header(view, ui, crate::lang::t("Notebooks"), books.len(), None, None);
        notebooks(view, ui, grid, &books, false, false);
    }
}

fn nothing_matches(view: &mut View, ui: &mut Ui, query: &str) {
    let title = if crate::lang::TR.get(){format!("“{query}” için sonuç yok")}else{format!("Nothing matches “{query}”")};
    empty(view, ui, sym::SearchOff, None, &title, crate::lang::t("Titles and folder names were searched."), &[]);
}

type Offer<'a> = (&'a str, &'a str, ButtonKind, Dialog);

/// Buttons side by side in the middle of the page.
fn centred_buttons(view: &mut View, ui: &mut Ui, buttons: &[Offer]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let width: f32 = buttons
        .iter()
        .map(|(label, _, _, _)| 16.0 + 28.0 + widgets::text_width(ui.painter(), label, theme::button()) + 22.0)
        .sum::<f32>()
        + 10.0 * (buttons.len() - 1) as f32;
    let area = Rect::from_center_size(rect.center(), vec2(width + 1.0, 46.0));
    let mut row = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)));
    row.spacing_mut().item_spacing.x = 10.0;
    for (label, symbol, kind, dialog) in buttons {
        if button(&mut row, &view.c, label, Some(symbol), *kind, true).clicked() {
            view.cmds.push(Cmd::Show(dialog.clone()));
        }
    }
}

fn centred_line(ui: &mut Ui, label: &str, font: egui::FontId, color: Color32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, label, font, color, rect.width() - 48.0);
}

fn empty(view: &mut View, ui: &mut Ui, symbol: &str, tint: Option<(Color32, Color32)>, title: &str, hint: &str, buttons: &[Offer]) {
    let c = view.c;
    let (bg, fg) = tint.unwrap_or((c.field, c.text_muted));
    ui.add_space(36.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
    let tile = Rect::from_center_size(rect.center(), Vec2::splat(64.0));
    ui.painter().rect_filled(tile, 20.0, bg);
    icon(ui.painter(), tile.center(), symbol, 34.0, fg, true);
    ui.add_space(10.0);
    centred_line(ui, title, Weight::DisplaySemiBold.at(18.9), c.text, 28.0);
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let words = ui.painter().layout_job(widgets::with_marks(hint, theme::body(), c.text_muted));
    ui.painter().galley(rect.center() - words.size() / 2.0, words, c.text_muted);
    if !buttons.is_empty() {
        ui.add_space(18.0);
        centred_buttons(view, ui, buttons);
    }
}

fn welcome(view: &mut View, ui: &mut Ui) {
    let c = view.c;
    ui.add_space(36.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let art = Rect::from_center_size(rect.center(), vec2(200.0, 150.0)).min;
    let p = ui.painter();
    p.circle_filled(art + vec2(100.0, 80.0), 70.0, c.primary_soft);
    let turned = |min: egui::Pos2, degrees: f32| {
        let size = vec2(70.0, 96.0);
        let (sin, cos) = degrees.to_radians().sin_cos();
        [vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(0.5, 0.5), vec2(-0.5, 0.5)].map(|k| {
            let v = k * size;
            min + size / 2.0 + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
        })
    };
    let back = turned(art + vec2(62.0, 30.0), -10.0).to_vec();
    p.add(egui::Shape::convex_polygon(back, Color32::from_white_alpha(140), Stroke::NONE));
    let front = Rect::from_min_size(art + vec2(70.0, 26.0), vec2(70.0, 96.0));
    widgets::shadow(p, front, 4.0, 10, Color32::from_black_alpha(70));
    p.add(egui::Shape::convex_polygon(turned(front.min, 5.0).to_vec(), Color32::WHITE, Stroke::NONE));
    let line = |dy: f32, width: f32, height: f32, color: Color32| {
        let r = Rect::from_min_size(front.min + vec2(12.0, dy), vec2(width, height));
        p.rect(r, 1.0, color, Stroke::NONE, StrokeKind::Inside);
    };
    let grey = Color32::from_rgb(0xC9, 0xD2, 0xE6);
    line(20.0, 34.0, 3.0, Color32::from_rgb(0x3B, 0x5B, 0xDB));
    for i in 0..3 {
        line(34.0 + 11.0 * i as f32, 48.0, 2.0, grey);
    }
    line(67.0, 30.0, 2.0, grey);
    theme::app_mark(p, Rect::from_min_size(art + vec2(128.0, 90.0), Vec2::splat(44.0)));
    ui.add_space(14.0);
    centred_line(ui, crate::lang::t("Welcome to Openink"), Weight::DisplaySemiBold.at(24.2), c.text, 34.0);
    ui.add_space(4.0);
    centred_line(ui, crate::lang::t("Start a notebook to write by hand."), theme::body(), c.text_muted, 22.0);
    ui.add_space(18.0);
    let buttons = [
        (crate::lang::t("New notebook"), sym::NoteAdd, ButtonKind::Primary, Dialog::new_notebook(Kind::Pages)),
        (crate::lang::t("New folder"), sym::CreateNewFolder, ButtonKind::Text, Dialog::new_folder()),
    ];
    centred_buttons(view, ui, &buttons);
}
