//! Openink's dialog cards (ui/LibraryDialogs.kt).

use super::widgets::{self, FieldLook, Item, Kind as ButtonKind, button, hover_veil, menu, menu_divider, menu_item};
use super::{FOLDER_BLUE, FOLDER_COLORS, Target, color, folder_icon_color, natural, plural};
use crate::ink::Rgba;
use crate::model::{Id, Kind, Library, PageStyle, Template};
use crate::own_templates::OwnTemplates;
use crate::template_ui::{Outcome, TemplateEditor, note_look_used, paper_name, quick_templates, size_name};
use crate::theme::{self, Colors, ThemeMode, Weight, icon, text};
use crate::{Cx, Settings, sym};
use eframe::egui::{self, Align, Align2, Color32, Frame, Layout, Rect, Sense, Shadow, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

/// How a new notebook will look: one choice for pages, one for the canvas.
#[derive(Clone)]
pub struct Look {
    page: PageStyle,
    canvas: PageStyle,
    /// The template editor over the dialog.
    editor: Option<Box<TemplateEditor>>,
}

impl Look {
    fn new(style: PageStyle) -> Look {
        // The canvas only takes patterns that repeat.
        let template = if style.template.endless() { style.template } else { Template::Ruled };
        Look { page: style, canvas: PageStyle { template, own: 0, ..style }, editor: None }
    }
}

#[derive(Clone)]
pub enum Dialog {
    NewNotebook { name: String, kind: Kind, look: Look, folder: Option<Id>, first: bool },
    NewFolder { name: String, color: Rgba, parent: Option<Id>, then_move: Option<Target>, first: bool },
    Rename { target: Target, name: String, first: bool },
    Delete(Target),
    Move { target: Target, picked: Option<Option<Id>> },
    PickTags(Target),
    Tags,
    TagEdit { tag: Option<Id>, name: String, color: Option<Rgba>, back: Option<Target>, first: bool },
    TagDelete(Id),
    Settings,
    Message(String),
}

impl Dialog {
    pub fn new_notebook(kind: Kind) -> Dialog {
        let style = PageStyle { template: Template::Ruled, ..Default::default() };
        Dialog::NewNotebook { name: crate::lang::t("Untitled notebook").into(), kind, look: Look::new(style), folder: None, first: true }
    }

    pub fn new_folder() -> Dialog {
        Dialog::NewFolder { name: crate::lang::t("New folder").into(), color: FOLDER_BLUE, parent: None, then_move: None, first: true }
    }

    pub fn rename(target: Target, name: &str) -> Dialog {
        Dialog::Rename { target, name: name.into(), first: true }
    }

    pub fn move_to(target: Target) -> Dialog {
        Dialog::Move { target, picked: None }
    }

    /// Fills in what a new item takes from where the user is.
    pub fn place_in(&mut self, open: Option<Id>, settings: &Settings) {
        match self {
            Dialog::NewNotebook { folder, look, .. } => {
                *folder = open;
                if let Some(last) = settings.new_style {
                    *look = Look::new(last);
                }
            }
            Dialog::NewFolder { parent, then_move: None, .. } => *parent = open,
            _ => {}
        }
    }

    fn width(&self) -> f32 {
        match self {
            Dialog::NewNotebook { .. } => 480.0,
            Dialog::Move { .. } | Dialog::Tags | Dialog::PickTags(_) | Dialog::TagEdit { .. } => 460.0,
            _ => 440.0,
        }
    }
}

enum Next {
    Stay,
    Close,
    Go(Dialog),
    /// Close and open this notebook.
    Open(Id),
}

/// Draws the dialog. Returns the one to show next frame and a notebook to open.
pub fn show(mut dialog: Dialog, ctx: &egui::Context, cx: &mut Cx) -> (Option<Dialog>, Option<Id>) {
    let c = cx.colors;
    let frame = Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.outline))
        .corner_radius(26)
        .inner_margin(24)
        .shadow(Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) });
    let width = dialog.width();
    let backdrop = if c.dark { Color32::from_black_alpha(0x99) } else { c.scrim };
    let modal = egui::Modal::new(egui::Id::unique("library-dialog")).frame(frame).backdrop_color(backdrop).show(ctx, |ui| {
        ui.set_width(width - 48.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 18.0);
        let limit = ui.ctx().content_rect().height() - 96.0;
        ui.set_max_height(limit);
        egui::ScrollArea::vertical().max_height(limit).show(ui, |ui| body(&mut dialog, ui, cx)).inner
    });
    let outside = modal.should_close();
    if let Dialog::NewNotebook { kind, look, .. } = &mut dialog
        && let Some(mut editor) = look.editor.take()
    {
        match editor.show(ctx, cx) {
            Outcome::Stay => look.editor = Some(editor),
            Outcome::Close => {}
            Outcome::Apply { style, .. } => *(if *kind == Kind::Canvas { &mut look.canvas } else { &mut look.page }) = style,
        }
        return (Some(dialog), None);
    }
    match modal.inner {
        Next::Stay if outside => (None, None),
        Next::Stay => (Some(dialog), None),
        Next::Close => (None, None),
        Next::Go(next) => (Some(next), None),
        Next::Open(id) => (None, Some(id)),
    }
}

fn title(ui: &mut Ui, c: &Colors, label: &str, subtitle: Option<&str>) {
    let height = if subtitle.is_some() { 52.0 } else { 28.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    text(ui.painter(), rect.min, Align2::LEFT_TOP, label, theme::dialog_title(), c.text, rect.width());
    if let Some(s) = subtitle {
        text(ui.painter(), rect.left_bottom(), Align2::LEFT_BOTTOM, s, theme::body(), c.text_muted, rect.width());
    }
}

/// The button row: `start` at the left, the rest from the right.
fn actions(ui: &mut Ui, start: impl FnOnce(&mut Ui) -> Option<Next>, end: impl FnOnce(&mut Ui) -> Option<Next>) -> Next {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
    let row = Rect::from_min_max(rect.min + vec2(0.0, 4.0), rect.max);
    let mut left = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
    let a = start(&mut left);
    let mut right = ui.new_child(UiBuilder::new().id_salt("end").max_rect(row).layout(Layout::right_to_left(Align::Center)));
    right.spacing_mut().item_spacing.x = 8.0;
    let b = end(&mut right);
    a.or(b).unwrap_or(Next::Stay)
}

/// Cancel and a confirming button. `done` runs when it is clicked (or `entered`).
fn confirm(ui: &mut Ui, c: &Colors, label: &str, kind: ButtonKind, enabled: bool, entered: bool, done: impl FnOnce() -> Next) -> Next {
    actions(
        ui,
        |_| None,
        |ui| {
            let ok = button(ui, c, label, None, kind, enabled).clicked() || (entered && enabled);
            let cancel = button(ui, c, crate::lang::t("Cancel"), None, ButtonKind::Text, true).clicked();
            if ok { Some(done()) } else { cancel.then_some(Next::Close) }
        },
    )
}

fn name_field(ui: &mut Ui, c: &Colors, name: &mut String, first: &mut bool, hint: &str, lead: Option<(&str, Color32, bool)>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let look = FieldLook { hint, font: Weight::Medium.at(16.0), radius: 14.0, icon: lead, take_focus: std::mem::take(first) };
    widgets::text_field(ui, rect, "dialog-name", c, name, look)
}

/// A labelled line: the label on the left, then whatever `add` puts after it.
fn line(ui: &mut Ui, c: &Colors, label: &str, height: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
        let (rect, _) = ui.allocate_exact_size(vec2(96.0, height), Sense::hover());
        text(ui.painter(), rect.left_center(), Align2::LEFT_CENTER, label, theme::body(), c.text_muted, 96.0);
        add(ui);
    });
}

/// Folders depth first, names in order, with their depth.
fn tree(lib: &Library) -> Vec<(Id, usize)> {
    fn add(lib: &Library, parent: Option<&str>, depth: usize, out: &mut Vec<(Id, usize)>) {
        if depth > lib.folders.len() {
            return;
        }
        let mut list: Vec<_> = lib.folders.iter().filter(|f| f.parent.as_deref() == parent).collect();
        list.sort_by(|a, b| natural(&a.name, &b.name));
        for f in list {
            out.push((f.id.clone(), depth));
            add(lib, Some(&f.id), depth + 1, out);
        }
    }
    let mut out = vec![];
    add(lib, None, 0, &mut out);
    out
}

/// The "save in" pill with its folder menu.
fn folder_picker(ui: &mut Ui, c: &Colors, lib: &Library, menu_title: &str, folder: &mut Option<Id>) {
    let current = folder.as_deref().and_then(|id| lib.folder(id));
    let label = current.map_or(crate::lang::t("Library (no folder)"), |f| &f.name);
    let font = Weight::Medium.at(13.9);
    let width = (10.0 + 18.0 + 8.0 + widgets::text_width(ui.painter(), label, font.clone()) + 8.0 + 18.0 + 10.0).min(ui.available_width());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 36.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 18.0, c.field);
    hover_veil(p, rect, 18.0, c, &response);
    let y = rect.center().y;
    match current {
        Some(f) => icon(p, pos2(rect.left() + 19.0, y), sym::Folder, 18.0, folder_icon_color(lib, f), true),
        None => icon(p, pos2(rect.left() + 19.0, y), sym::Home, 18.0, c.text_muted, false),
    }
    text(p, pos2(rect.left() + 36.0, y), Align2::LEFT_CENTER, label, font, c.text, width - 64.0);
    icon(p, pos2(rect.right() - 19.0, y), sym::ExpandMore, 18.0, c.text_muted, false);
    menu(&response, c, 300.0, |ui| {
        widgets::menu_label(ui, c, menu_title);
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            let home = Item { label: crate::lang::t("Library (no folder)"), icon: Some(sym::Home), selected: folder.is_none(), ..Default::default() };
            if menu_item(ui, c, home) {
                *folder = None;
            }
            if !lib.folders.is_empty() {
                menu_divider(ui, c);
            }
            for (id, depth) in tree(lib) {
                let Some(f) = lib.folder(&id) else { continue };
                let item = Item {
                    label: &f.name,
                    icon: Some(sym::Folder),
                    icon_color: Some(folder_icon_color(lib, f)),
                    icon_filled: true,
                    selected: folder.as_deref() == Some(&id),
                    indent: depth as f32 * 18.0,
                    ..Default::default()
                };
                if menu_item(ui, c, item) {
                    *folder = Some(id.clone());
                }
            }
        });
    });
}

fn new_notebook(ui: &mut Ui, cx: &mut Cx, name: &mut String, kind: &mut Kind, look: &mut Look, folder: &mut Option<Id>, first: &mut bool) -> Next {
    let c = cx.colors;
    title(ui, &c, crate::lang::t("New notebook"), None);
    let entered = name_field(ui, &c, name, first, crate::lang::t("Name"), None);
    let kinds = [(Some(sym::Description), crate::lang::t("Pages")), (Some(sym::AllOut), crate::lang::t("Infinite canvas"))];
    if let Some(i) = widgets::segmented(ui, &c, 48.0, &kinds, usize::from(*kind == Kind::Canvas)) {
        *kind = if i == 0 { Kind::Pages } else { Kind::Canvas };
    }
    let canvas = *kind == Kind::Canvas;
    let style = if canvas { &mut look.canvas } else { &mut look.page };
    let own = OwnTemplates::load(cx.store.root()).list.into_iter().find(|t| t.id == style.own);
    let turn = if style.width > style.height { if crate::lang::TR.get(){"yatay"}else{"landscape"} } else { if crate::lang::TR.get(){"dikey"}else{"portrait"} };
    let (paper, template) = (paper_name(style.paper), style.template.label());
    let summary = match own {
        Some(t) => t.name,
        None if canvas => format!("{paper} · {template}"),
        None => format!("{} {turn} · {paper} · {template}", size_name(style)),
    };
    // The layout in words leads to the template editor.
    let (rect, row) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    hover_veil(ui.painter(), rect, 12.0, &c, &row);
    let heading = if canvas { crate::lang::t("Background") } else { crate::lang::t("Page layout") };
    let drawn = text(ui.painter(), rect.left_center(), Align2::LEFT_CENTER, heading, theme::body(), c.text_muted, 120.0);
    let at = pos2(drawn.right() + 10.0, rect.center().y);
    text(ui.painter(), at, Align2::LEFT_CENTER, &summary, theme::label_strong(), c.text, rect.right() - at.x - 26.0);
    icon(ui.painter(), pos2(rect.right() - 11.0, rect.center().y), sym::ChevronRight, 18.0, c.text_muted, false);
    if quick_templates(ui, cx, style, canvas) || row.clicked() {
        let editor = TemplateEditor::new(*style, canvas, false, cx.settings, cx.store.root(), None);
        look.editor = Some(Box::new(editor.for_new()));
    }
    line(ui, &c, crate::lang::t("Save in"), 36.0, |ui| folder_picker(ui, &c, cx.library, crate::lang::t("SAVE IN"), folder));
    let ok = !name.trim().is_empty() && look.editor.is_none();
    let style = *style;
    confirm(ui, &c, crate::lang::t("Create"), ButtonKind::Primary, ok, entered && ok, || {
        cx.settings.new_style = Some(style);
        note_look_used(cx.settings, style);
        match cx.store.create(cx.library, name.trim(), folder.clone(), *kind, style) {
            Ok(id) => Next::Open(id),
            Err(e) => Next::Go(Dialog::Message(format!("The notebook couldn't be created: {e}"))),
        }
    })
}

fn colour_row(ui: &mut Ui, c: &Colors, picked: &mut Rgba) {
    line(ui, c, crate::lang::t("Colour"), 30.0, |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        if let Some(p) = widgets::swatches(ui, c, &FOLDER_COLORS, Some(*picked), 28.0) {
            *picked = p;
        }
    });
}

/// A 30-point "no colour" circle and the six colours.
fn tag_colours(ui: &mut Ui, c: &Colors, picked: &mut Option<Rgba>) {
    line(ui, c, crate::lang::t("Colour"), 34.0, |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
        let ring = if picked.is_none() { Stroke::new(2.0, c.text) } else { Stroke::new(1.0, c.outline) };
        ui.painter().circle_stroke(rect.center(), 14.0, ring);
        icon(ui.painter(), rect.center(), sym::Block, 16.0, c.text_muted, false);
        if response.hovered() {
            ui.painter().circle_stroke(rect.center(), 17.0, Stroke::new(1.5, c.text_muted));
        }
        if response.on_hover_text(crate::lang::t("No colour")).clicked() {
            *picked = None;
        }
        if let Some(p) = widgets::swatches(ui, c, &FOLDER_COLORS, *picked, 30.0) {
            *picked = Some(p);
        }
    });
}

fn delete(ui: &mut Ui, cx: &mut Cx, target: &Target) -> Next {
    let c = cx.colors;
    let lib = &*cx.library;
    let (name, message) = match target {
        Target::Folder(id) => {
            let Some(f) = lib.folder(id) else { return Next::Close };
            let subfolders = lib.folders.iter().filter(|f| f.id != *id && lib.is_inside(&f.id, id)).count();
            let books = lib.notebooks.iter().filter(|n| n.folder.as_deref().is_some_and(|f| lib.is_inside(f, id))).count();
            let message = format!(
                "Its {} and {} are removed from the library. The notebooks' files go to the trash folder.",
                plural(subfolders, "subfolder"),
                plural(books, "notebook")
            );
            (f.name.clone(), message)
        }
        Target::Notebook(id) => {
            let Some(n) = lib.notebook(id) else { return Next::Close };
            (n.title.clone(), crate::lang::t("All its pages are removed from the library. Its files go to the trash folder.").into())
        }
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 24.0, Color32::from_rgba_unmultiplied(0xF0, 0x61, 0x6D, 0x2E));
    icon(ui.painter(), rect.center(), sym::Delete, 24.0, c.danger, false);
    let question = if crate::lang::TR.get(){format!("“{name}” silinsin mi?")}else{format!("Delete “{name}”?")};
    ui.add(egui::Label::new(egui::RichText::new(question).font(theme::dialog_title()).color(c.text)).wrap());
    let words = egui::RichText::new(message).font(theme::body()).color(c.text_muted).line_height(Some(21.75));
    ui.add(egui::Label::new(words).wrap());
    confirm(ui, &c, crate::lang::t("Delete"), ButtonKind::Danger, true, false, || {
        let done = match target {
            Target::Folder(id) => cx.store.trash_folder(cx.library, id),
            Target::Notebook(id) => cx.store.trash(cx.library, id),
        };
        match done {
            Ok(()) => Next::Close,
            Err(e) => Next::Go(Dialog::Message(format!("That couldn't be deleted: {e}"))),
        }
    })
}

fn move_to(ui: &mut Ui, cx: &mut Cx, target: &Target, picked: &mut Option<Option<Id>>) -> Next {
    let c = cx.colors;
    let lib = &*cx.library;
    let (name, here) = match target {
        Target::Folder(id) => match lib.folder(id) {
            Some(f) => (f.name.clone(), f.parent.clone()),
            None => return Next::Close,
        },
        Target::Notebook(id) => match lib.notebook(id) {
            Some(n) => (n.title.clone(), n.folder.clone()),
            None => return Next::Close,
        },
    };
    title(ui, &c, &if crate::lang::TR.get(){format!("“{name}” öğesini taşı")}else{format!("Move “{name}”")}, Some(crate::lang::t("Pick a folder")));
    Frame::new().fill(c.bg).corner_radius(16).inner_margin(6).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
            let rows = std::iter::once((None, 0)).chain(tree(lib).into_iter().map(|(id, depth)| (Some(id), depth)));
            for (id, depth) in rows {
                let folder = id.as_deref().and_then(|id| lib.folder(id));
                let own = matches!(target, Target::Folder(t) if id.as_deref().is_some_and(|id| lib.is_inside(id, t)));
                let disabled = own || id == here;
                let sense = if disabled { Sense::hover() } else { Sense::click() };
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), sense);
                let on = *picked == Some(id.clone());
                let p = ui.painter();
                if on {
                    p.rect_filled(rect, 12.0, c.primary_soft);
                }
                if !disabled {
                    hover_veil(p, rect, 12.0, &c, &response);
                }
                let alpha = if disabled { 0.45 } else { 1.0 };
                let fg = if on { c.on_primary_soft } else { c.text };
                let x = rect.left() + 12.0 + depth as f32 * 22.0;
                let y = rect.center().y;
                match folder {
                    Some(f) => icon(p, pos2(x + 10.0, y), sym::Folder, 20.0, folder_icon_color(lib, f).gamma_multiply(alpha), true),
                    None => icon(p, pos2(x + 10.0, y), sym::Home, 20.0, c.text_muted.gamma_multiply(alpha), false),
                }
                let label = folder.map_or(crate::lang::t("Library (no folder)"), |f| &f.name);
                let room = rect.right() - x - 30.0 - 80.0;
                text(p, pos2(x + 30.0, y), Align2::LEFT_CENTER, label, Weight::Medium.at(14.5), fg.gamma_multiply(alpha), room);
                if id == here {
                    text(p, pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, crate::lang::t("Here now"), theme::meta(), c.text_muted, 80.0);
                } else if on {
                    icon(p, pos2(rect.right() - 22.0, y), sym::Check, 20.0, fg, false);
                }
                if response.clicked() && !disabled {
                    *picked = Some(id);
                }
            }
        });
    });
    let mut moved = None;
    let next = actions(
        ui,
        |ui| {
            button(ui, &c, crate::lang::t("New folder"), Some(sym::CreateNewFolder), ButtonKind::Text, true).clicked().then(|| {
                let mut dialog = Dialog::new_folder();
                if let Dialog::NewFolder { parent, then_move, .. } = &mut dialog {
                    *parent = picked.clone().unwrap_or_else(|| here.clone());
                    *then_move = Some(target.clone());
                }
                Next::Go(dialog)
            })
        },
        |ui| {
            let ok = button(ui, &c, crate::lang::t("Move here"), None, ButtonKind::Primary, picked.is_some()).clicked();
            let cancel = button(ui, &c, crate::lang::t("Cancel"), None, ButtonKind::Text, true).clicked();
            if ok {
                moved = picked.clone();
                Some(Next::Close)
            } else {
                cancel.then_some(Next::Close)
            }
        },
    );
    if let Some(to) = moved {
        match target {
            Target::Folder(id) => {
                if let Some(f) = cx.library.folder_mut(id) {
                    f.parent = to;
                }
            }
            Target::Notebook(id) => {
                if let Some(n) = cx.library.notebook_mut(id) {
                    n.folder = to;
                }
            }
        }
        *cx.library_changed = true;
    }
    next
}

fn item_tags<'a>(lib: &'a mut Library, target: &Target) -> Option<&'a mut Vec<Id>> {
    match target {
        Target::Folder(id) => lib.folder_mut(id).map(|f| &mut f.tags),
        Target::Notebook(id) => lib.notebook_mut(id).map(|n| &mut n.tags),
    }
}

fn new_tag(back: Option<Target>) -> Dialog {
    Dialog::TagEdit { tag: None, name: String::new(), color: Some(FOLDER_COLORS[1]), back, first: true }
}

/// The list of tags: with a target, ticking puts them on it; without, they are edited here.
fn tag_list(ui: &mut Ui, cx: &mut Cx, target: Option<&Target>) -> Next {
    let c = cx.colors;
    let subtitle = match target {
        Some(_) => crate::lang::t("The first coloured tag gives the colour."),
        None => crate::lang::t("An item's first coloured tag gives it its colour. Tap a tag to edit."),
    };
    title(ui, &c, crate::lang::t("Tags"), Some(subtitle));
    let mut next = None;
    let mut toggled = None;
    let ticked: Vec<Id> = match target {
        Some(t) => item_tags(cx.library, t).map(|t| t.clone()).unwrap_or_default(),
        None => vec![],
    };
    if cx.library.tags.is_empty() {
        ui.label(egui::RichText::new(crate::lang::t("No tags yet")).font(theme::body()).color(c.text_faint));
    } else {
        Frame::new().fill(c.bg).corner_radius(16).inner_margin(4).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for tag in &cx.library.tags {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                    let p = ui.painter();
                    hover_veil(p, rect, 12.0, &c, &response);
                    let y = rect.center().y;
                    let dot = pos2(rect.left() + 19.0, y);
                    match tag.color {
                        Some(rgba) => p.circle_filled(dot, 5.0, color(rgba)),
                        None => p.circle_stroke(dot, 4.5, Stroke::new(1.5, c.text_faint)),
                    };
                    text(p, pos2(rect.left() + 36.0, y - 8.0), Align2::LEFT_CENTER, &tag.name, theme::label_strong(), c.text, rect.width() - 130.0);
                    let used = plural(cx.library.tag_use_count(&tag.id), "item");
                    text(p, pos2(rect.left() + 36.0, y + 11.0), Align2::LEFT_CENTER, &used, theme::meta(), c.text_faint, 120.0);
                    if target.is_some() {
                        let square = Rect::from_center_size(pos2(rect.right() - 24.0, y), Vec2::splat(22.0));
                        if ticked.contains(&tag.id) {
                            p.rect_filled(square, 6.0, c.primary);
                            icon(p, square.center(), sym::Check, 18.0, c.on_primary, false);
                        } else {
                            p.rect_stroke(square, 6.0, Stroke::new(2.0, c.text_faint), StrokeKind::Inside);
                        }
                        if response.clicked() {
                            toggled = Some(tag.id.clone());
                        }
                        continue;
                    }
                    let edit = || Dialog::TagEdit { tag: Some(tag.id.clone()), name: tag.name.clone(), color: tag.color, back: None, first: true };
                    let bin = Rect::from_center_size(pos2(rect.right() - 24.0, y), Vec2::splat(40.0));
                    let pen = bin.translate(vec2(-42.0, 0.0));
                    let tip = format!("Rename or recolour {}", tag.name);
                    let pen = widgets::icon_button(ui, pen, ("tag-edit", &tag.id), &c, sym::Edit, 20.0, c.text_muted, Color32::TRANSPARENT, &tip);
                    let tip = format!("Delete {}", tag.name);
                    let bin = widgets::icon_button(ui, bin, ("tag-bin", &tag.id), &c, sym::Delete, 20.0, c.text_muted, Color32::TRANSPARENT, &tip);
                    if bin.clicked() {
                        next = Some(Next::Go(Dialog::TagDelete(tag.id.clone())));
                    } else if pen.clicked() || response.clicked() {
                        next = Some(Next::Go(edit()));
                    }
                }
            });
        });
    }
    if let (Some(id), Some(t)) = (toggled, target)
        && let Some(tags) = item_tags(cx.library, t)
    {
        match tags.iter().position(|x| *x == id) {
            Some(i) => {
                tags.remove(i);
            }
            None => tags.push(id),
        }
        *cx.library_changed = true;
    }
    let buttons = actions(
        ui,
        |ui| {
            let add = button(ui, &c, crate::lang::t("New tag"), Some(sym::Add), ButtonKind::Text, true).clicked();
            add.then(|| Next::Go(new_tag(target.cloned())))
        },
        |ui| button(ui, &c, crate::lang::t("Done"), None, ButtonKind::Primary, true).clicked().then_some(Next::Close),
    );
    next.unwrap_or(buttons)
}

fn tag_edit(ui: &mut Ui, cx: &mut Cx, tag: &Option<Id>, name: &mut String, picked: &mut Option<Rgba>, back: &Option<Target>, first: &mut bool) -> Next {
    let c = cx.colors;
    title(ui, &c, if tag.is_some() { crate::lang::t("Edit tag") } else { crate::lang::t("New tag") }, None);
    let lead = (sym::Sell, picked.map_or(c.text_muted, color), picked.is_some());
    let entered = name_field(ui, &c, name, first, crate::lang::t("Tag name"), Some(lead));
    let trimmed = name.trim().to_owned();
    let taken = cx.library.tags.iter().any(|t| Some(&t.id) != tag.as_ref() && t.name.to_lowercase() == trimmed.to_lowercase());
    if taken {
        ui.label(egui::RichText::new(crate::lang::t("There's already a tag with this name")).font(theme::meta()).color(c.danger));
    }
    tag_colours(ui, &c, picked);
    let list = match back {
        Some(target) => Dialog::PickTags(target.clone()),
        None => Dialog::Tags,
    };
    let ok = !trimmed.is_empty() && !taken;
    let label = if tag.is_some() { crate::lang::t("Save") } else { crate::lang::t("Create") };
    let next = confirm(ui, &c, label, ButtonKind::Primary, ok, entered, || {
        match tag {
            Some(id) => {
                if let Some(t) = cx.library.tags.iter_mut().find(|t| t.id == *id) {
                    (t.name, t.color) = (trimmed.clone(), *picked);
                }
            }
            None => {
                let id = cx.library.add_tag(&trimmed, *picked);
                if let Some(tags) = back.as_ref().and_then(|t| item_tags(cx.library, t)) {
                    tags.push(id);
                }
            }
        }
        *cx.library_changed = true;
        Next::Close
    });
    // Both buttons lead back to the list this came from.
    match next {
        Next::Close => Next::Go(list),
        other => other,
    }
}

fn tag_delete(ui: &mut Ui, cx: &mut Cx, id: &str) -> Next {
    let c = cx.colors;
    let Some(tag) = cx.library.tag(id) else { return Next::Go(Dialog::Tags) };
    let question = format!("Delete tag \"{}\"?", tag.name);
    let message = match cx.library.tag_use_count(id) {
        0 => crate::lang::t("No folder or notebook has this tag.").into(),
        n => format!("It's removed from {}. The folders and notebooks themselves stay.", plural(n, "item")),
    };
    title(ui, &c, &question, None);
    ui.add(egui::Label::new(egui::RichText::new(message).font(theme::body()).color(c.text_muted)).wrap());
    let next = confirm(ui, &c, crate::lang::t("Delete"), ButtonKind::Danger, true, false, || {
        cx.library.remove_tag(id);
        *cx.library_changed = true;
        Next::Close
    });
    match next {
        Next::Close => Next::Go(Dialog::Tags),
        other => other,
    }
}

fn settings(ui: &mut Ui, cx: &mut Cx) -> Next {
    let c = cx.colors;
    let t=&mut cx.settings.tools;
    title(ui, &c, crate::lang::t("Settings"), None);
    let langs=[(None,"English"),(None,"Türkçe")];
    if let Some(i)=widgets::segmented(ui,&c,38.,&langs,t.turkish as usize){t.turkish=i==1;}
    let tr=t.turkish;
    ui.add(egui::Slider::new(&mut t.stabilize,0..=10).text(if tr{"Titreme düzeltme"}else{"Stabilization"}));
    ui.checkbox(&mut t.hold,if tr{"Bekletince düz çizgi (0,5 sn)"}else{"Hold for straight line (0.5 s)"});
    ui.add_enabled_ui(t.hold,|ui|{ui.checkbox(&mut t.snap,if tr{"45° katlarına kilitle"}else{"Snap near 45° increments"});});
    ui.checkbox(&mut t.shapes,if tr{"Bekletince şekli düzelt"}else{"Hold to refine shapes"});
    ui.checkbox(&mut t.straight_marker,if tr{"Düz fosforlu kalem"}else{"Straight highlighter"});
    ui.checkbox(&mut t.handwriting,if tr{"El yazısını metne dönüştür"}else{"Convert handwriting to text"});
    if t.handwriting {ui.label(if tr{"Windows Türkçe el yazısı tanıyıcısını kullanır."}else{"Uses the Windows English handwriting recognizer."});}
    ui.separator();
    ui.label(egui::RichText::new(crate::lang::t("Theme")).font(theme::body()).color(c.text_muted));
    let modes = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
    let names = [(None, crate::lang::t("System")), (None, crate::lang::t("Light")), (None, crate::lang::t("Dark"))];
    let current = modes.iter().position(|m| *m == cx.settings.theme).unwrap_or(0);
    if let Some(i) = widgets::segmented(ui, &c, 48.0, &names, current) {
        cx.settings.theme = modes[i];
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    text(ui.painter(), pos2(rect.left(), rect.center().y - 10.0), Align2::LEFT_CENTER, crate::lang::t("Pure black"), theme::label_strong(), c.text, 250.0);
    let hint = crate::lang::t("True black backgrounds in the dark theme");
    text(ui.painter(), pos2(rect.left(), rect.center().y + 11.0), Align2::LEFT_CENTER, hint, theme::meta(), c.text_muted, 320.0);
    let knob = Rect::from_min_size(pos2(rect.right() - 44.0, rect.center().y - 13.0), vec2(44.0, 26.0));
    let mut right = ui.new_child(UiBuilder::new().max_rect(knob));
    if widgets::switch(&mut right, &c, cx.settings.pure_black).clicked() {
        cx.settings.pure_black = !cx.settings.pure_black;
    }
    if button(ui, &c, "Android tablet as pen", Some(sym::Draw), ButtonKind::Text, true).clicked() {
        *cx.show_tablet = true;
        return Next::Close;
    }
    actions(ui, |_| None, |ui| button(ui, &c, crate::lang::t("Done"), None, ButtonKind::Primary, true).clicked().then_some(Next::Close))
}

fn body(dialog: &mut Dialog, ui: &mut Ui, cx: &mut Cx) -> Next {
    let c = cx.colors;
    match dialog {
        Dialog::NewNotebook { name, kind, look, folder, first } => new_notebook(ui, cx, name, kind, look, folder, first),
        Dialog::NewFolder { name, color: picked, parent, then_move, first } => {
            title(ui, &c, crate::lang::t("New folder"), None);
            let entered = name_field(ui, &c, name, first, crate::lang::t("Name"), Some((sym::Folder, color(*picked).lerp_to_gamma(Color32::WHITE, 0.22), true)));
            colour_row(ui, &c, picked);
            line(ui, &c, crate::lang::t("Inside"), 36.0, |ui| folder_picker(ui, &c, cx.library, crate::lang::t("INSIDE"), parent));
            let ok = !name.trim().is_empty();
            let next = confirm(ui, &c, crate::lang::t("Create"), ButtonKind::Primary, ok, entered, || {
                let own = (*picked != FOLDER_BLUE).then_some(*picked);
                let id = cx.library.add_folder(name.trim(), parent.clone(), own);
                *cx.library_changed = true;
                match then_move {
                    Some(target) => Next::Go(Dialog::Move { target: target.clone(), picked: Some(Some(id)) }),
                    None => Next::Close,
                }
            });
            match (next, then_move) {
                (Next::Close, Some(target)) => Next::Go(Dialog::move_to(target.clone())),
                (next, _) => next,
            }
        }
        Dialog::Rename { target, name, first } => {
            let folder = matches!(target, Target::Folder(_));
            title(ui, &c, if folder { crate::lang::t("Rename folder") } else { crate::lang::t("Rename notebook") }, None);
            let entered = name_field(ui, &c, name, first, crate::lang::t("Name"), None);
            let ok = !name.trim().is_empty();
            confirm(ui, &c, crate::lang::t("Rename"), ButtonKind::Primary, ok, entered, || {
                match target {
                    Target::Folder(id) => {
                        if let Some(f) = cx.library.folder_mut(id) {
                            f.name = name.trim().into();
                        }
                    }
                    Target::Notebook(id) => {
                        if let Some(n) = cx.library.notebook_mut(id) {
                            n.title = name.trim().into();
                        }
                    }
                }
                *cx.library_changed = true;
                Next::Close
            })
        }
        Dialog::Delete(target) => delete(ui, cx, target),
        Dialog::Move { target, picked } => move_to(ui, cx, target, picked),
        Dialog::PickTags(target) => tag_list(ui, cx, Some(target)),
        Dialog::Tags => tag_list(ui, cx, None),
        Dialog::TagEdit { tag, name, color, back, first } => tag_edit(ui, cx, tag, name, color, back, first),
        Dialog::TagDelete(id) => tag_delete(ui, cx, id),
        Dialog::Settings => settings(ui, cx),
        Dialog::Message(message) => {
            title(ui, &c, crate::lang::t("Something went wrong"), None);
            ui.add(egui::Label::new(egui::RichText::new(message.as_str()).font(theme::body()).color(c.text_muted)).wrap());
            actions(ui, |_| None, |ui| button(ui, &c, crate::lang::t("OK"), None, ButtonKind::Primary, true).clicked().then_some(Next::Close))
        }
    }
}
