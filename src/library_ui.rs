//! The library screen (docs/spec-library.md): state, navigation and what the clicks do.

mod cards;
mod covers;
mod dialogs;
mod graph_page;
mod pages;
mod sidebar;
mod tasks_page;
pub(crate) mod time;
pub(crate) mod widgets;

use crate::ink::Rgba;
use crate::model::{Folder, Id, Library, NotebookMeta};
use crate::tasks::{self, Tasks};
use crate::theme::Colors;
use crate::{Action, Cx, Settings, gpu, model};
use covers::Covers;
use dialogs::Dialog;
use eframe::egui::{self, Color32, Rect, pos2};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Modified,
    Created,
    NameAsc,
    NameDesc,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Modified, Sort::Created, Sort::NameAsc, Sort::NameDesc];
}

/// The page picked in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Nav {
    #[default]
    Home,
    AllFolders,
    AllNotebooks,
    Recent,
    Favourites,
    Tasks,
    Graph,
}

/// Where we are: a sidebar page, a folder opened on it, or a tag filter over it.
#[derive(Clone, Debug, Default)]
struct Place {
    nav: Nav,
    folder: Option<Id>,
    tags: Vec<Id>,
}

/// A folder or a notebook.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    Folder(Id),
    Notebook(Id),
}

/// What a click asks for; carried out after the screen is drawn.
enum Cmd {
    Go(Nav),
    OpenFolder(Option<Id>),
    Open(Id),
    Export(Id),
    ImportPdf,
    ToggleTag(Id),
    ClearTags,
    ClearSearch,
    Sort(Sort),
    List(bool),
    GroupByFolder,
    Fold(bool),
    Favourite(Id),
    Duplicate(Id),
    FolderColor(Id, Option<Rgba>),
    Show(Dialog),
    ShowTasks(tasks::View),
    /// The Tasks page with this task's details open.
    ShowTask(Id),
    TickTask(Id),
    OpenPage(tasks::Link),
}

/// What the drawing code reads, and where it puts its requests.
struct View<'a> {
    lib: &'a Library,
    settings: &'a Settings,
    c: Colors,
    store: &'a model::Store,
    gpu: &'a gpu::Renderer,
    pdfs: &'a mut crate::pdf::Pdfs,
    covers: &'a mut Covers,
    tasks: &'a Tasks,
    cmds: Vec<Cmd>,
    now: u64,
}

#[derive(Default)]
pub struct LibraryUi {
    place: Place,
    search: String,
    covers: Covers,
    dialog: Option<Dialog>,
    /// The letter the A–Z strip was clicked on.
    jump: Option<char>,
    tasks: tasks_page::TasksPage,
    graph: graph_page::GraphPage,
    #[cfg(any(debug_assertions,feature="screenshots"))]
    started: bool,
}

impl LibraryUi {
    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, cx: &mut Cx) -> Option<Action> {
        #[cfg(any(debug_assertions,feature="screenshots"))]
        self.debug_view(ui.ctx(), cx);
        // The folder or tag being looked at may be gone.
        if self.place.folder.as_ref().is_some_and(|f| cx.library.folder(f).is_none()) {
            self.place.folder = None;
        }
        self.place.tags.retain(|t| cx.library.tag(t).is_some());

        let mut view = View {
            lib: cx.library,
            settings: cx.settings,
            c: cx.colors,
            store: cx.store,
            gpu: cx.gpu,
            pdfs: cx.pdfs,
            covers: &mut self.covers,
            tasks: cx.tasks,
            cmds: vec![],
            now: model::now_ms(),
        };
        let wide = rect.width() >= 1000.0;
        let folded = !wide || view.settings.sidebar_folded;
        let side = if folded { 88.0 } else { 264.0 };
        let side_rect = Rect::from_min_max(rect.min, pos2(rect.left() + side, rect.bottom()));
        if folded {
            sidebar::rail(&mut view, ui, side_rect, &self.place, wide);
        } else {
            sidebar::sidebar(&mut view, ui, side_rect, &self.place);
        }
        let main = Rect::from_min_max(pos2(rect.left() + side, rect.top()), rect.max);
        let own_page = self.place.folder.is_none() && self.place.tags.is_empty() && matches!(self.place.nav, Nav::Tasks | Nav::Graph);
        if !own_page {
            pages::main_area(&mut view, ui, main, &self.place, &mut self.search, &mut self.jump);
        }

        let mut cmds = view.cmds;
        let mut action = None;
        if own_page && self.place.nav == Nav::Tasks {
            cmds.extend(self.tasks.show(ui, main, cx).map(Cmd::OpenPage));
        } else if own_page {
            cmds.extend(self.graph.show(ui, main, cx, &mut self.covers));
        }
        for cmd in cmds {
            action = self.run(cmd, cx).or(action);
        }
        if let Some(dialog) = self.dialog.take() {
            let (next, open) = dialogs::show(dialog, ui.ctx(), cx);
            self.dialog = next;
            if let Some(id) = open {
                action = self.run(Cmd::Open(id), cx);
            }
        }
        action
    }

    /// Goes to the Tasks page and opens a task there (from a reminder).
    pub fn open_task(&mut self, tasks: &Tasks, id: &str) {
        self.place = Place { nav: Nav::Tasks, ..Default::default() };
        self.dialog = None;
        self.tasks.go(tasks::View::Today);
        self.tasks.open(tasks, id);
    }

    fn run(&mut self, cmd: Cmd, cx: &mut Cx) -> Option<Action> {
        match cmd {
            Cmd::ImportPdf => return Some(Action::ImportPdf(self.place.folder.clone())),
            Cmd::Export(id) => return Some(Action::Export(Some(id))),
            Cmd::Go(nav) => {
                self.place = Place { nav, ..Default::default() };
                self.search.clear();
            }
            Cmd::OpenFolder(folder) => {
                if folder.is_none() {
                    self.place.nav = Nav::AllFolders;
                }
                self.place.folder = folder;
                self.place.tags.clear();
                self.search.clear();
            }
            Cmd::Open(id) => {
                remember(cx, &id);
                return Some(Action::Open(id));
            }
            Cmd::OpenPage(link) => {
                if cx.library.notebook(&link.notebook_id).is_some() {
                    remember(cx, &link.notebook_id);
                    return Some(Action::OpenAt(link));
                }
            }
            Cmd::ShowTasks(view) => {
                self.run(Cmd::Go(Nav::Tasks), cx);
                self.tasks.go(view);
            }
            Cmd::ShowTask(id) => self.open_task(cx.tasks, &id),
            Cmd::TickTask(id) => cx.tasks.set_done(&id, true, tasks::Now::local()),
            Cmd::ToggleTag(tag) => {
                self.place.folder = None;
                match self.place.tags.iter().position(|t| *t == tag) {
                    Some(i) => {
                        self.place.tags.remove(i);
                    }
                    None => self.place.tags.push(tag),
                }
                self.search.clear();
            }
            Cmd::ClearTags => self.place.tags.clear(),
            Cmd::ClearSearch => self.search.clear(),
            Cmd::Sort(sort) => cx.settings.sort = sort,
            Cmd::List(list) => cx.settings.list_view = list,
            Cmd::GroupByFolder => cx.settings.group_by_folder = !cx.settings.group_by_folder,
            Cmd::Fold(folded) => cx.settings.sidebar_folded = folded,
            Cmd::Favourite(id) => {
                if let Some(n) = cx.library.notebook_mut(&id) {
                    n.favorite = !n.favorite;
                    *cx.library_changed = true;
                }
            }
            Cmd::Duplicate(id) => {
                if let Err(e) = cx.store.duplicate(cx.library, &id) {
                    self.dialog = Some(Dialog::Message(format!("The notebook couldn't be duplicated: {e}")));
                }
            }
            Cmd::FolderColor(id, color) => {
                if let Some(f) = cx.library.folder_mut(&id) {
                    f.color = color;
                    *cx.library_changed = true;
                }
            }
            Cmd::Show(mut dialog) => {
                // A new notebook or folder goes into the folder that is open.
                dialog.place_in(self.place.folder.clone(), cx.settings);
                self.dialog = Some(dialog);
            }
        }
        None
    }

    /// OPENINK_VIEW=<page or dialog>[,…]: start somewhere else, to take pictures of it.
    #[cfg(any(debug_assertions,feature="screenshots"))]
    fn debug_view(&mut self, ctx: &egui::Context, cx: &mut Cx) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let Ok(views) = std::env::var("OPENINK_VIEW") else { return };
        for view in views.split(',') {
            let (name, arg) = view.split_once(':').unwrap_or((view, ""));
            let folder = cx.library.folders.iter().find(|f| f.name == arg).map(|f| f.id.clone());
            let notebook = cx.library.notebooks.iter().find(|n| n.title == arg).map(|n| n.id.clone());
            let cmd = match name {
                "folders" => Cmd::Go(Nav::AllFolders),
                "notebooks" => Cmd::Go(Nav::AllNotebooks),
                "recent" => Cmd::Go(Nav::Recent),
                "favourites" => Cmd::Go(Nav::Favourites),
                "tasks" => {
                    self.tasks.debug(cx.tasks, arg);
                    Cmd::Go(Nav::Tasks)
                }
                "graph" => {
                    if arg == "filters" {
                        egui::Popup::open_id(ctx, egui::Id::unique(("graph-pill", "filters")).with("popup"));
                    }
                    self.graph.debug(cx.library, arg);
                    Cmd::Go(Nav::Graph)
                }
                "folder" => Cmd::OpenFolder(folder),
                "tag" => match cx.library.tags.iter().find(|t| t.name == arg) {
                    Some(t) => Cmd::ToggleTag(t.id.clone()),
                    None => continue,
                },
                "search" => {
                    self.search = arg.into();
                    continue;
                }
                "new-notebook" => Cmd::Show(Dialog::new_notebook(model::Kind::Pages)),
                "new-canvas" => Cmd::Show(Dialog::new_notebook(model::Kind::Canvas)),
                "new-folder" => Cmd::Show(Dialog::new_folder()),
                "new-menu" => {
                    egui::Popup::open_id(ctx, egui::Id::unique("new").with("popup"));
                    continue;
                }
                "settings" => Cmd::Show(Dialog::Settings),
                "tags" => Cmd::Show(Dialog::Tags),
                "move" => match notebook {
                    Some(id) => Cmd::Show(Dialog::move_to(Target::Notebook(id))),
                    None => continue,
                },
                "delete" => match folder {
                    Some(id) => Cmd::Show(Dialog::Delete(Target::Folder(id))),
                    None => continue,
                },
                _ => continue,
            };
            self.run(cmd, cx);
        }
    }
}

fn remember(cx: &mut Cx, id: &str) {
    cx.settings.recent.retain(|r| r != id && cx.library.notebook(r).is_some());
    cx.settings.recent.insert(0, id.to_owned());
    cx.settings.recent.truncate(100);
}

const FOLDER_BLUE: Rgba = [0x62, 0xA0, 0xFF, 255];

/// The folder colours to pick from; the first one is "no colour".
const FOLDER_COLORS: [Rgba; 6] = [
    FOLDER_BLUE,
    [0xDD, 0x6B, 0xF5, 255],
    [0xF2, 0x61, 0x5D, 255],
    [0xFF, 0x9A, 0x3D, 255],
    [0xF2, 0xC2, 0x30, 255],
    [0x45, 0xC2, 0x7A, 255],
];

fn color(c: Rgba) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A folder's colour: its first coloured tag, else its own, else blue.
fn folder_color(lib: &Library, f: &Folder) -> Color32 {
    color(lib.tag_color(&f.tags).map(|t| t.1).or(f.color).unwrap_or(FOLDER_BLUE))
}

/// The folder colour a little lighter, for folder icons.
fn folder_icon_color(lib: &Library, f: &Folder) -> Color32 {
    folder_color(lib, f).lerp_to_gamma(Color32::WHITE, 0.22)
}

fn folder_modified(lib: &Library, f: &Folder) -> u64 {
    lib.notebooks
        .iter()
        .filter(|n| n.folder.as_deref().is_some_and(|id| lib.is_inside(id, &f.id)))
        .map(|n| n.modified)
        .fold(f.created, u64::max)
}

/// Names with their numbers in counting order: "Week 2" before "Week 10".
fn natural(a: &str, b: &str) -> Ordering {
    fn chunk(s: &[char]) -> (usize, bool) {
        let digits = s[0].is_ascii_digit();
        (s.iter().take_while(|c| c.is_ascii_digit() == digits).count(), digits)
    }
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let ((n, x), (m, y)) = (chunk(&a[i..]), chunk(&b[j..]));
        let (p, q) = (&a[i..i + n], &b[j..j + m]);
        let order = if x && y {
            let trim = |s: &[char]| s.iter().skip_while(|c| **c == '0').copied().collect::<Vec<_>>();
            let (p, q) = (trim(p), trim(q));
            p.len().cmp(&q.len()).then_with(|| p.cmp(&q))
        } else {
            p.cmp(q)
        };
        if order != Ordering::Equal {
            return order;
        }
        (i, j) = (i + n, j + m);
    }
    (a.len() - i).cmp(&(b.len() - j))
}

fn sort_folders<'a>(lib: &Library, list: &mut [&'a Folder], sort: Sort) {
    match sort {
        Sort::Modified => list.sort_by_cached_key(|f| std::cmp::Reverse(folder_modified(lib, f))),
        Sort::Created => list.sort_by_key(|f| std::cmp::Reverse(f.created)),
        Sort::NameAsc => list.sort_by(|a, b| natural(&a.name, &b.name)),
        Sort::NameDesc => list.sort_by(|a, b| natural(&b.name, &a.name)),
    }
}

fn sort_notebooks(list: &mut [&NotebookMeta], sort: Sort) {
    match sort {
        Sort::Modified => list.sort_by_key(|n| std::cmp::Reverse(n.modified)),
        Sort::Created => list.sort_by_key(|n| std::cmp::Reverse(n.created)),
        Sort::NameAsc => list.sort_by(|a, b| natural(&a.title, &b.title)),
        Sort::NameDesc => list.sort_by(|a, b| natural(&b.title, &a.title)),
    }
}

/// "A › B", or None outside any folder.
fn path_text(lib: &Library, folder: Option<&str>) -> Option<String> {
    let path: Vec<&str> = lib.folder_path(folder).iter().map(|f| f.name.as_str()).collect();
    (!path.is_empty()).then(|| path.join(" › "))
}

fn plural(n: usize, one: &str) -> String {
    if crate::lang::TR.get(){
        let name=match one{"page"=>"sayfa","notebook"=>"defter","subfolder"=>"alt klasör",_=>"öğe"};
        return format!("{n} {name}")
    }
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_with_numbers_in_counting_order() {
        let mut names = ["week 10", "Week 2", "Art", "week 2b"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["Art", "Week 2", "week 2b", "week 10"]);
    }
}
