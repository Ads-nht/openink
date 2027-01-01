//! The Export dialog in Openink's look (ui/ExportUi.kt, ui/PngExportUi.kt), and the thread that
//! writes the files.

use crate::library_ui::widgets::{self, FieldLook, Kind as ButtonKind, button, hover_veil};
use crate::model::{Kind, Notebook};
use crate::theme::{self, Colors, Weight, text};
use crate::{dialogs, export, sym};
use eframe::egui::{self, Align, Align2, Color32, Frame, Layout, Rect, Sense, Shadow, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Format {
    Pdf,
    Png,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    This,
    Choose,
    All,
}

/// Where the files go.
enum Target {
    File(PathBuf),
    Folder(PathBuf),
}

enum Message {
    Progress(String),
    /// What to tell the user.
    Done(Result<String, String>),
}

struct Running {
    inbox: mpsc::Receiver<Message>,
    status: String,
    cancel: Arc<AtomicBool>,
}

struct Dialog {
    /// The notebook as it was on screen, unsaved changes included.
    book: Arc<Notebook>,
    title: String,
    /// The page on screen; None when opened from the library.
    current: Option<usize>,
    format: Format,
    /// None: PDF starts with all pages, PNG with the page on screen.
    scope: Option<Scope>,
    typed: String,
    focus_field: bool,
    background: bool,
    running: Option<Running>,
    error: Option<String>,
}

impl Dialog {
    fn scope(&self) -> Scope {
        let start = if self.format == Format::Png && self.current.is_some() { Scope::This } else { Scope::All };
        self.scope.unwrap_or(start)
    }

    fn can_choose(&self) -> bool {
        self.book.kind == Kind::Pages && self.book.pages.len() > 1
    }

    /// The pages to export, as indices. Empty while "Choose pages" has no valid choice.
    fn pages(&self) -> Vec<usize> {
        let count = self.book.pages.len();
        match self.scope() {
            _ if !self.can_choose() => (0..count).collect(),
            Scope::This => self.current.into_iter().collect(),
            Scope::Choose => export::parse_pages(&self.typed, count).unwrap_or_default().into_iter().map(|n| n - 1).collect(),
            Scope::All => (0..count).collect(),
        }
    }

    fn file_name(&self, pages: &[usize]) -> String {
        let stem = export::file_stem(&self.title);
        let several = self.book.pages.len() > 1;
        match (self.format, pages) {
            (Format::Png, [page]) if several => format!("{stem} - p{}.png", page + 1),
            (Format::Png, _) => format!("{stem}.png"),
            (Format::Pdf, _) if pages.len() == self.book.pages.len() => format!("{stem}.pdf"),
            (Format::Pdf, [page]) => format!("{stem} (page {}).pdf", page + 1),
            (Format::Pdf, _) => format!("{stem} ({} pages).pdf", pages.len()),
        }
    }

    /// Asks where to save and starts writing.
    fn save(&mut self, ctx: &egui::Context, window: isize) {
        let pages = self.pages();
        let several = self.format == Format::Png && pages.len() > 1;
        let ext = if self.format == Format::Pdf { "pdf" } else { "png" };
        let target = if several {
            dialogs::pick_folder(window).map(Target::Folder)
        } else {
            dialogs::save_file(window, &self.file_name(&pages), ext).map(Target::File)
        };
        if let Some(target) = target {
            self.start(target, false, ctx);
        }
    }

    /// Writes the files on a thread. `copy`: then put the file on the clipboard.
    fn start(&mut self, target: Target, copy: bool, ctx: &egui::Context) {
        let pages = self.pages();
        let (report, inbox) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let status = if self.format == Format::Pdf { "Creating PDF…" } else { "Creating picture…" };
        self.running = Some(Running { inbox, status: status.into(), cancel: cancel.clone() });
        self.error = None;
        let (book, format, background, ctx) = (self.book.clone(), self.format, self.background, ctx.clone());
        let stem = export::file_stem(&self.title);
        std::thread::spawn(move || {
            let send = |m| {
                let _ = report.send(m);
                ctx.request_repaint();
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                write(&book, &pages, format, background, &stem, &target, &cancel, &|s| send(Message::Progress(s)))
            }));
            let mut said = result.unwrap_or_else(|_| Err("The export stopped unexpectedly.".into()));
            if let (true, Ok(_), Target::File(path)) = (copy, &said, &target) {
                said = Ok(match dialogs::copy_file(path) {
                    Ok(()) => "PDF copied: paste it in WhatsApp with Ctrl+V. It is also in Documents, Openink.".into(),
                    Err(_) => "PDF saved in Documents, Openink".into(),
                });
            }
            send(Message::Done(said));
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn write(
    book: &Notebook,
    pages: &[usize],
    format: Format,
    background: bool,
    stem: &str,
    target: &Target,
    cancel: &AtomicBool,
    status: &dyn Fn(String),
) -> Result<String, String> {
    let going = || !cancel.load(Ordering::Relaxed);
    let failed = |path: &Path, e: std::io::Error| format!("{} couldn't be saved: {e}", path.file_name().unwrap_or_default().to_string_lossy());
    match (format, target) {
        (Format::Pdf, Target::File(path)) => {
            let bytes = export::pdf(book, pages, background, &mut |done| {
                status(format!("Creating PDF… page {} of {}", done + 1, pages.len()));
                going()
            })?;
            export::write_file(path, &bytes).map_err(|e| failed(path, e))?;
            Ok(crate::lang::t("PDF saved").into())
        }
        _ => {
            for (done, &page) in pages.iter().enumerate() {
                if !going() {
                    return Err("Cancelled".into());
                }
                if pages.len() > 1 {
                    status(format!("Creating picture {} of {}…", done + 1, pages.len()));
                }
                let bytes = export::png(book, page, background)?;
                let path = match target {
                    Target::File(path) => path.clone(),
                    // Nothing in the folder is replaced; a taken name gets a number.
                    Target::Folder(dir) => export::free_path(dir, &format!("{stem} - p{}", page + 1), "png"),
                };
                export::write_file(&path, &bytes).map_err(|e| failed(&path, e))?;
            }
            Ok(if pages.len() == 1 { crate::lang::t("Picture saved").into() } else { format!("{} pictures saved", pages.len()) })
        }
    }
}

#[derive(Default)]
pub struct ExportUi {
    dialog: Option<Dialog>,
    /// "PDF saved", for a moment after the dialog has closed.
    notice: Option<(String, Instant)>,
}

impl ExportUi {
    pub fn open(&mut self, book: Notebook, title: String, current: Option<usize>) {
        self.dialog = Some(Dialog {
            book: Arc::new(book),
            title,
            current,
            format: Format::Pdf,
            scope: None,
            typed: String::new(),
            focus_field: false,
            background: true,
            running: None,
            error: None,
        });
    }

    /// The whole notebook as a PDF in Documents, and on the clipboard to paste somewhere: the quickest way
    /// to hand it to someone.
    pub fn quick(&mut self, book: Notebook, title: String, ctx: &egui::Context) {
        let stem = format!("{} {}", export::file_stem(&title), crate::library_ui::time::stamp());
        self.open(book, title, None);
        let Some(d) = &mut self.dialog else { return };
        let dir = dialogs::documents().map(|d| d.join("Openink"));
        match dir.map(|dir| std::fs::create_dir_all(&dir).map(|_| dir)) {
            Some(Ok(dir)) => d.start(Target::File(export::free_path(&dir, &stem, "pdf")), true, ctx),
            _ => d.error = Some("The Documents folder can't be written to. Choose a place with Save.".into()),
        }
    }

    pub fn say(&mut self, said: String) {
        self.notice = Some((said, Instant::now()));
    }

    /// The notebook with its ink as ink, for Openink on a tablet: in Documents and on the clipboard.
    pub fn send(&mut self, book: &Notebook, meta: &crate::model::NotebookMeta) -> Result<(), String> {
        let stem = format!("{} {}", export::file_stem(&meta.title), crate::library_ui::time::stamp());
        let dir = dialogs::documents().ok_or("There is no Documents folder")?.join("Openink");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = export::free_path(&dir, &stem, "zip");
        export::write_file(&path, &crate::android_file::export(book, meta)?).map_err(|e| e.to_string())?;
        self.say(match dialogs::copy_file(&path) {
            Ok(()) => "Copied: paste it in WhatsApp with Ctrl+V. It is also in Documents, Openink.".into(),
            Err(_) => "Saved in Documents, Openink".into(),
        });
        Ok(())
    }

    /// OPENINK_VIEW=export[-png|-choose]: the dialog at once, to take pictures of it.
    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub fn debug_view(&mut self, views: &str) {
        let Some(d) = &mut self.dialog else { return };
        for view in views.split(',') {
            match view {
                "export-png" => d.format = Format::Png,
                "export-choose" => (d.scope, d.typed) = (Some(Scope::Choose), "1-2".into()),
                _ => {}
            }
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, c: &Colors, window: isize) {
        self.show_notice(ctx, c);
        let Some(mut d) = self.dialog.take() else { return };
        if let Some(running) = &mut d.running {
            let messages: Vec<Message> = running.inbox.try_iter().collect();
            for m in messages {
                match m {
                    Message::Progress(s) => running.status = s,
                    Message::Done(Ok(said)) => {
                        self.notice = Some((said, Instant::now()));
                        ctx.request_repaint();
                        return;
                    }
                    Message::Done(Err(e)) => {
                        d.error = Some(e);
                        d.running = None;
                        break;
                    }
                }
            }
        }
        let frame = Frame::new()
            .fill(c.card)
            .stroke(Stroke::new(1.0, c.outline))
            .corner_radius(26)
            .inner_margin(24)
            .shadow(Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) });
        let backdrop = if c.dark { Color32::from_black_alpha(0x99) } else { c.scrim };
        let modal = egui::Modal::new(egui::Id::unique("export-dialog")).frame(frame).backdrop_color(backdrop).show(ctx, |ui| {
            ui.set_width(452.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 16.0);
            body(&mut d, ui, c, window)
        });
        // The keys are the dialog's, not the paper's behind it.
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_))));
        let close = modal.inner || (modal.should_close() && d.running.is_none());
        if !close {
            self.dialog = Some(d);
        }
    }

    fn show_notice(&mut self, ctx: &egui::Context, c: &Colors) {
        let Some((said, since)) = &self.notice else { return };
        let left = Duration::from_millis(if said.len() > 40 { 9000 } else { 2500 }).saturating_sub(since.elapsed());
        if left.is_zero() {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(left);
        egui::Area::new(egui::Id::unique("export-notice")).order(egui::Order::Foreground).anchor(Align2::CENTER_BOTTOM, [0.0, -28.0]).interactable(false).show(
            ctx,
            |ui| {
                Frame::new().fill(c.text).corner_radius(20).inner_margin(egui::Margin::symmetric(18, 10)).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(said).font(Weight::Medium.at(13.5)).color(c.card)).extend());
                });
            },
        );
    }
}

/// Draws the dialog. True: close it.
fn body(d: &mut Dialog, ui: &mut Ui, c: &Colors, window: isize) -> bool {
    let (title, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    text(ui.painter(), title.min, Align2::LEFT_TOP, crate::lang::t("Export"), theme::dialog_title(), c.text, title.width());

    let busy = d.running.is_some();
    let limit = ui.ctx().content_rect().height() - 190.0;
    egui::ScrollArea::vertical().max_height(limit).show(ui, |ui| {
        ui.add_enabled_ui(!busy, |ui| choices(d, ui, c));
        if let Some(running) = &d.running {
            progress(ui, c, &running.status);
        }
        if let Some(e) = &d.error {
            error(ui, c, e);
        }
    });

    let pages = d.pages();
    let folder = d.format == Format::Png && pages.len() > 1;
    let mut close = false;
    let mut save = false;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let mut left = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
    // Stops between two pages or pictures.
    if button(&mut left, c, crate::lang::t("Cancel"), None, ButtonKind::Text, true).clicked() {
        if let Some(running) = &d.running {
            running.cancel.store(true, Ordering::Relaxed);
        }
        close = true;
    }
    let mut right = ui.new_child(UiBuilder::new().id_salt("end").max_rect(row).layout(Layout::right_to_left(Align::Center)));
    let (label, symbol) = if folder { (crate::lang::t("Save to folder…"), sym::FolderOpen) } else { (crate::lang::t("Save…"), sym::IosShare) };
    if button(&mut right, c, label, Some(symbol), ButtonKind::Primary, !busy && !pages.is_empty()).clicked() {
        save = true;
    }
    if save {
        d.save(ui.ctx(), window);
    }
    close
}

fn choices(d: &mut Dialog, ui: &mut Ui, c: &Colors) {
    ui.spacing_mut().item_spacing = vec2(8.0, 16.0);
    let format = usize::from(d.format == Format::Png);
    if let Some(i) = widgets::segmented(ui, c, 42.0, &[(None, "PDF"), (None, "PNG")], format) {
        d.format = [Format::Pdf, Format::Png][i];
        d.error = None;
    }
    let count = d.book.pages.len();
    if d.can_choose() {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            caps(ui, c, crate::lang::t("PAGES"));
            let all = if crate::lang::TR.get(){format!("Tümü ({count})")}else{format!("All {count} pages")};
            let mut scopes = vec![(Scope::Choose, crate::lang::t("Choose pages")), (Scope::All, all.as_str())];
            if d.current.is_some() {
                scopes.insert(0, (Scope::This, crate::lang::t("This page")));
            }
            let labels: Vec<(Option<&str>, &str)> = scopes.iter().map(|(_, l)| (None, *l)).collect();
            let picked = scopes.iter().position(|(s, _)| *s == d.scope()).unwrap_or(0);
            if let Some(i) = widgets::segmented(ui, c, 42.0, &labels, picked) {
                d.focus_field = scopes[i].0 == Scope::Choose && d.scope() != Scope::Choose;
                d.scope = Some(scopes[i].0);
                d.error = None;
            }
            let typed = export::parse_pages(&d.typed, count);
            if d.scope() == Scope::Choose {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
                let look = FieldLook { hint: "1-3, 5", font: Weight::Medium.at(15.0), radius: 14.0, icon: None, take_focus: std::mem::take(&mut d.focus_field) };
                widgets::text_field(ui, rect, "export-pages", c, &mut d.typed, look);
                if typed.is_none() && !d.typed.trim().is_empty() {
                    ui.painter().rect_stroke(rect, 14.0, Stroke::new(2.0, c.danger), StrokeKind::Inside);
                }
            }
            let chosen = d.pages().len();
            let line = match d.scope() {
                Scope::Choose if typed.is_none() => format!("Page numbers from 1 to {count}, for example 1-3, 5"),
                _ if d.format == Format::Png => pictures(chosen),
                Scope::All => crate::lang::t("The whole notebook in one PDF.").into(),
                _ => format!("{} in one PDF.", if chosen == 1 { "1 page".into() } else { format!("{chosen} pages") }),
            };
            hint(ui, c, &line);
        });
    } else if d.format == Format::Png {
        let line = if d.book.kind == Kind::Canvas { "One picture of everything on the canvas.".into() } else { pictures(count) };
        hint(ui, c, &line);
    }
    let sub = match (d.background, d.format) {
        (true, _) => if crate::lang::TR.get(){"Kâğıt rengi ve şablon deseni de eklenir."}else{"Paper colour and its lines, grid or dots are included."},
        (false, Format::Png) => if crate::lang::TR.get(){"Saydam arka planda yalnızca yazı ve nesneler."}else{"Only ink and objects, on a transparent (see-through) background."},
        (false, Format::Pdf) => crate::lang::t("Ink and objects on plain white."),
    };
    switch_row(ui, c, crate::lang::t("Include paper background"), sub, &mut d.background);
}

fn pictures(n: usize) -> String {
    if n == 1 { crate::lang::t("One picture.").into() } else { format!("{n} pictures, one per page.") }
}

fn caps(ui: &mut Ui, c: &Colors, label: &str) {
    ui.label(egui::RichText::new(label).font(theme::caps()).color(c.text_muted));
}

fn hint(ui: &mut Ui, c: &Colors, line: &str) {
    ui.add(egui::Label::new(egui::RichText::new(line).font(Weight::Normal.at(12.0)).color(c.text_muted)).wrap());
}

/// A `field` row with a title, its explanation and a switch.
fn switch_row(ui: &mut Ui, c: &Colors, title: &str, sub: &str, on: &mut bool) {
    let room = ui.available_width() - 24.0 - 14.0 - 16.0 - 44.0;
    let under = ui.painter().layout(sub.to_owned(), Weight::Normal.at(12.0), c.text_muted, room);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0 + under.size().y), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    ui.painter().rect_filled(rect, 14.0, c.field);
    hover_veil(ui.painter(), rect, 14.0, c, &response);
    let at = rect.min + vec2(24.0, 20.0);
    text(ui.painter(), at, Align2::LEFT_TOP, title, Weight::Medium.at(14.5), c.text, room);
    ui.painter().galley(at + vec2(0.0, 22.0), under, c.text_muted);
    let track = Rect::from_min_size(pos2(rect.right() - 58.0, rect.center().y - 13.0), vec2(44.0, 26.0));
    if *on {
        ui.painter().rect_filled(track, 13.0, c.primary);
        ui.painter().circle_filled(pos2(track.right() - 13.0, track.center().y), 10.0, c.on_primary);
    } else {
        ui.painter().rect(track, 13.0, c.card, Stroke::new(1.5, c.outline), StrokeKind::Inside);
        ui.painter().circle_filled(pos2(track.left() + 13.0, track.center().y), 9.0, c.text_muted);
    }
}

fn progress(ui: &mut Ui, c: &Colors, status: &str) {
    Frame::new().fill(c.field).corner_radius(14).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.add(egui::Spinner::new().size(18.0).color(c.primary));
            ui.label(egui::RichText::new(status).font(Weight::Medium.at(13.5)).color(c.text));
        });
    });
}

fn error(ui: &mut Ui, c: &Colors, message: &str) {
    let edge = Stroke::new(1.0, c.danger.gamma_multiply(0.33));
    Frame::new().fill(c.danger.gamma_multiply(0.10)).stroke(edge).corner_radius(14).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(egui::RichText::new(message).font(theme::body()).color(c.danger)).wrap());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Page, PageStyle};

    fn dialog(pages: usize, current: Option<usize>) -> Dialog {
        let book = Notebook { pages: (0..pages).map(|_| Page::new(PageStyle::default())).collect(), ..Default::default() };
        let mut ui = ExportUi::default();
        ui.open(book, "Maths: 1".into(), current);
        ui.dialog.unwrap()
    }

    #[test]
    fn scope_and_names_follow_the_choice() {
        let mut d = dialog(5, Some(2));
        assert_eq!((d.pages().len(), d.file_name(&d.pages())), (5, "Maths_ 1.pdf".into()));
        d.format = Format::Png;
        assert_eq!((d.pages(), d.file_name(&d.pages())), (vec![2], "Maths_ 1 - p3.png".into()));
        d.format = Format::Pdf;
        (d.scope, d.typed) = (Some(Scope::Choose), "4-5, 1".into());
        assert_eq!((d.pages(), d.file_name(&d.pages())), (vec![0, 3, 4], "Maths_ 1 (3 pages).pdf".into()));
        d.typed = "6".into();
        assert!(d.pages().is_empty());
        let mut one = dialog(1, Some(0));
        one.format = Format::Png;
        assert_eq!(one.file_name(&one.pages()), "Maths_ 1.png");
    }

    #[test]
    fn several_pictures_never_replace_a_file() {
        let d = dialog(2, None);
        let dir = std::env::temp_dir().join(format!("openink-export-{}", crate::model::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("T - p1.png"), b"mine").unwrap();
        let cancel = AtomicBool::new(false);
        let said = write(&d.book, &[0, 1], Format::Png, true, "T", &Target::Folder(dir.clone()), &cancel, &|_| {}).unwrap();
        assert_eq!(said, "2 pictures saved");
        assert_eq!(std::fs::read(dir.join("T - p1.png")).unwrap(), b"mine");
        assert!(dir.join("T - p1 (2).png").exists() && dir.join("T - p2.png").exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        cancel.store(true, Ordering::Relaxed);
        assert!(write(&d.book, &[0], Format::Pdf, true, "T", &Target::File(dir.join("x.pdf")), &cancel, &|_| {}).is_err());
        assert!(!dir.join("x.pdf").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
