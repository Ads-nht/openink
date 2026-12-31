//! Openink for Windows: the window, switching between library and notebook, saving in the background.
//! Start with AGENTS.md for how the parts fit together.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod android_pen;
mod canvas;
mod dialogs;
mod editor_ui;
mod export;
mod export_ui;
mod gpu;
mod graph;
mod ink;
mod library_ui;
mod model;
mod pdf;
mod pen;
#[cfg(test)]
mod quick_exit;
mod sym;
mod tablet_ui;
mod tasks;
mod tasks_ui;
mod theme;

use canvas::{Canvas, Tools};
use eframe::egui::{self, CursorIcon, Event, PointerButton, Rect, ViewportCommand, pos2};
use model::{Id, Library, Notebook, Store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use theme::{Colors, ThemeMode};
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub pure_black: bool,
    pub tools: Tools,
    /// The editor's settings bar under the tools is folded away.
    pub tool_bar_closed: bool,
    /// The Android tablet used as a pen last: its address, or its serial number with a cable.
    pub tablet_address: String,
    /// The tablet still reacts to fingers while its pen writes here.
    pub tablet_keep_touch: bool,
    pub sort: library_ui::Sort,
    pub list_view: bool,
    pub sidebar_folded: bool,
    /// All notebooks is grouped by folder.
    pub group_by_folder: bool,
    /// Notebooks in the order they were opened, newest first.
    pub recent: Vec<Id>,
    /// The look chosen for the last new notebook.
    pub new_style: Option<model::PageStyle>,
}

/// What the screens may use and change. Set `library_changed` after changing `library`.
pub struct Cx<'a> {
    pub store: &'a Store,
    pub library: &'a mut Library,
    pub settings: &'a mut Settings,
    pub colors: Colors,
    pub gpu: &'a gpu::Renderer,
    pub pdfs: &'a mut pdf::Pdfs,
    pub library_changed: &'a mut bool,
    /// Set to show the card for an Android tablet.
    pub show_tablet: &'a mut bool,
    /// Edits mark it changed; the app writes `tasks.json`.
    pub tasks: &'a mut tasks::Tasks,
}

/// What a screen asks the app to do next.
pub enum Action {
    Open(Id),
    /// Open a notebook at the page a task is linked to.
    OpenAt(tasks::Link),
    BackToLibrary,
    /// Show the card for an Android tablet used as a pen.
    Tablet,
    /// Ask for PDFs and make a notebook of each, in this folder.
    ImportPdf(Option<Id>),
    /// Ask for PDFs and put their pages behind the current page.
    InsertPdf,
    /// The export dialog for a notebook of the library, or (None) the open one.
    Export(Option<Id>),
}

/// Writes notebooks on its own thread, so saving never holds up the pen.
struct Saver {
    jobs: Option<mpsc::Sender<Notebook>>,
    errors: mpsc::Receiver<String>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Saver {
    fn new(root: std::path::PathBuf) -> Saver {
        let (jobs, inbox) = mpsc::channel::<Notebook>();
        let (report, errors) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            for mut book in inbox {
                if let Err(e) = Store::new(root.clone()).and_then(|s| s.save_notebook(&mut book)) {
                    let _ = report.send(e.to_string());
                }
            }
        });
        Saver { jobs: Some(jobs), errors, thread: Some(thread) }
    }

    fn save(&self, book: &mut Notebook) {
        // Strokes are shared, so the copy is small.
        if self.jobs.as_ref().is_some_and(|j| j.send(book.clone()).is_ok()) {
            book.pages.iter_mut().for_each(|p| p.dirty = false);
        }
    }

    /// Waits until everything is on disk.
    fn finish(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct App {
    store: Store,
    library: Library,
    tasks: tasks::Tasks,
    reminders: tasks_ui::Reminders,
    /// The page to scroll to once the notebook just opened has been laid out.
    jump: Option<usize>,
    settings: Settings,
    saved_settings: Settings,
    saver: Saver,
    gpu: gpu::Renderer,
    pdfs: pdf::Pdfs,
    window: isize,
    tablet: android_pen::AndroidPen,
    tablet_ui: tablet_ui::TabletUi,
    canvas: Option<Canvas>,
    library_ui: library_ui::LibraryUi,
    editor_ui: editor_ui::EditorUi,
    export_ui: export_ui::ExportUi,
    /// Pen packets of this frame.
    pen: Vec<pen::Sample>,
    pen_erases: bool,
    pen_seen: Option<Instant>,
    applied: Option<Colors>,
    unsaved_since: Option<f64>,
    tasks_unsaved_since: Option<f64>,
    error: Option<String>,
    /// For checking the look without a person: OPENINK_SHOT=<png path> saves a picture and quits.
    shot: Option<std::path::PathBuf>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> std::io::Result<App> {
        theme::install(&cc.egui_ctx);
        // Ctrl +/- would zoom the buttons; here they are for the paper.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut window = 0;
        if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(cc)
            && let raw_window_handle::RawWindowHandle::Win32(w) = handle.as_raw()
        {
            window = w.hwnd.get();
            pen::attach(window, cc.egui_ctx.clone());
        }
        let store = Store::new(Store::default_root())?;
        let settings: Settings = store.load("settings.json");
        let mut app = App {
            library: store.load("library.json"),
            tasks: store.load("tasks.json"),
            reminders: Default::default(),
            jump: None,
            saver: Saver::new(store.root().to_owned()),
            store,
            saved_settings: settings.clone(),
            settings,
            gpu: Default::default(),
            pdfs: pdf::Pdfs::new(cc.egui_ctx.clone()),
            window,
            tablet: android_pen::AndroidPen::new(window, cc.egui_ctx.clone()),
            tablet_ui: Default::default(),
            canvas: None,
            library_ui: Default::default(),
            editor_ui: Default::default(),
            export_ui: Default::default(),
            pen: vec![],
            pen_erases: false,
            pen_seen: None,
            applied: None,
            unsaved_since: None,
            tasks_unsaved_since: None,
            error: None,
            shot: std::env::var_os("OPENINK_SHOT").map(Into::into),
        };
        #[cfg(debug_assertions)]
        if std::env::var("OPENINK_VIEW").is_ok_and(|v| v.split(',').any(|w| w == "banner"))
            && let Some(t) = app.tasks.tasks.iter().find(|t| !t.done && t.due_minute.is_some())
        {
            app.reminders.preview(t.id.clone());
        }
        // OPENINK_TABLET=1: show the tablet card; =<serial>: start with that tablet (for checking).
        if let Ok(serial) = std::env::var("OPENINK_TABLET") {
            app.tablet_ui.open(&app.tablet);
            if serial != "1" {
                app.tablet.start(serial, false, app.settings.tablet_keep_touch);
            }
        }
        // OPENINK_OPEN=<title>: start in that notebook (for checking).
        if let Ok(title) = std::env::var("OPENINK_OPEN")
            && let Some(id) = app.library.notebooks.iter().find(|n| n.title == title).map(|n| n.id.clone())
        {
            app.act(Action::Open(id));
        }
        // OPENINK_VIEW=export: its dialog right away (for checking).
        #[cfg(debug_assertions)]
        if let Ok(views) = std::env::var("OPENINK_VIEW")
            && views.split(',').any(|v| v.starts_with("export"))
            && app.canvas.is_some()
        {
            app.act(Action::Export(None));
            app.export_ui.debug_view(&views);
        }
        Ok(app)
    }

    fn colors(&self, ctx: &egui::Context) -> Colors {
        let dark = match self.settings.theme {
            ThemeMode::System => ctx.system_theme() != Some(egui::Theme::Light),
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        };
        if !dark { theme::LIGHT } else if self.settings.pure_black { theme::BLACK } else { theme::DARK }
    }

    fn act(&mut self, action: Action) {
        self.save_book();
        match action {
            Action::BackToLibrary => self.canvas = None,
            Action::Tablet => self.tablet_ui.open(&self.tablet),
            Action::ImportPdf(folder) => {
                let files = dialogs::pick_pdfs(self.window);
                self.import_pdfs(files, folder);
            }
            Action::InsertPdf => {
                let files = dialogs::pick_pdfs(self.window);
                self.insert_pdfs(files);
            }
            Action::Export(None) => {
                if let Some(canvas) = &self.canvas {
                    let title = self.library.notebook(&canvas.book.id).map(|n| n.title.clone()).unwrap_or_default();
                    let page = (canvas.book.kind == model::Kind::Pages).then(|| canvas.current_page());
                    self.export_ui.open(canvas.book.clone(), title, page);
                }
            }
            Action::Export(Some(id)) => {
                self.finish_saving();
                let title = self.library.notebook(&id).map(|n| n.title.clone()).unwrap_or_default();
                match self.store.open(&id) {
                    Ok(book) => self.export_ui.open(book, title, None),
                    Err(e) => self.error = Some(format!("This notebook couldn't be opened: {e}")),
                }
            }
            Action::OpenAt(link) => {
                self.act(Action::Open(link.notebook_id.clone()));
                if let Some(canvas) = self.canvas.as_ref().filter(|c| c.book.id == link.notebook_id) {
                    let pages = &canvas.book.pages;
                    let found = pages.iter().position(|p| Some(&p.id) == link.page_id.as_ref());
                    let numbered = link.page_number.checked_sub(1).filter(|i| *i < pages.len());
                    self.jump = found.or(numbered);
                }
            }
            Action::Open(id) => {
                self.finish_saving();
                match self.store.open(&id) {
                    Ok(book) => self.canvas = Some(Canvas::new(book)),
                    Err(e) => self.error = Some(format!("This notebook couldn't be opened: {e}")),
                }
            }
        }
    }

    /// Before reading a notebook: its file may still be on its way to the disk.
    fn finish_saving(&mut self) {
        self.saver.finish();
        self.saver = Saver::new(self.store.root().to_owned());
    }

    /// One PDF opens right away; several stay in the library.
    fn import_pdfs(&mut self, files: Vec<PathBuf>, folder: Option<Id>) {
        let mut made = vec![];
        for f in &files {
            match self.store.import_pdf(&mut self.library, folder.clone(), f) {
                Ok(id) => made.push(id),
                Err(e) => self.pdf_error(f, e),
            }
        }
        if let ([id], 1) = (made.as_slice(), files.len()) {
            self.act(Action::Open(id.clone()));
        }
    }

    fn insert_pdfs(&mut self, files: Vec<PathBuf>) {
        for f in files {
            let Some(canvas) = &mut self.canvas else { return };
            match self.store.add_pdf(&canvas.book.id, &f) {
                Ok(pages) => {
                    let last = canvas.current_page();
                    canvas.insert_pages(last, pages);
                }
                Err(e) => self.pdf_error(&f, e),
            }
        }
    }

    fn pdf_error(&mut self, file: &Path, message: String) {
        self.error = Some(format!("{}: {message}", file.file_name().unwrap_or_default().to_string_lossy()));
    }

    /// PDFs dropped on the window: new notebooks in the library, new pages in an open notebook.
    fn dropped(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_owned()).collect());
        let pdfs: Vec<PathBuf> = files.into_iter().filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))).collect();
        if pdfs.is_empty() {
            return;
        }
        match &self.canvas {
            Some(c) if c.book.kind == model::Kind::Pages => self.insert_pdfs(pdfs),
            Some(_) => self.error = Some("PDF pages can't go on an endless canvas. Drop the file on the library instead.".into()),
            None => self.import_pdfs(pdfs, None),
        }
    }

    fn save_book(&mut self) {
        self.unsaved_since = None;
        let Some(canvas) = &mut self.canvas else { return };
        if !canvas.book.pages.iter().any(|p| p.dirty) && !canvas.take_changed() {
            return;
        }
        canvas.take_changed();
        self.tasks.refresh_page_numbers(&canvas.book);
        self.saver.save(&mut canvas.book);
        if let Some(meta) = self.library.notebook_mut(&canvas.book.id) {
            meta.modified = model::now_ms();
            meta.pages = canvas.book.pages.len();
        }
        self.save_library();
    }

    fn save_library(&mut self) {
        if let Err(e) = self.store.save("library.json", &self.library) {
            self.error = Some(format!("The library couldn't be saved: {e}"));
        }
    }

    fn save_tasks(&mut self) {
        self.tasks.changed = false;
        if let Err(e) = self.store.save("tasks.json", &self.tasks) {
            self.error = Some(format!("The tasks couldn't be saved: {e}"));
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some(canvas) = &mut self.canvas {
            if canvas.take_changed() {
                // Remember that there is something to save even if only a bookmark changed.
                let page = canvas.current_page();
                canvas.book.pages[page].dirty = true;
                self.unsaved_since.get_or_insert(now);
            }
            if self.unsaved_since.is_some_and(|t| now - t > 1.0) && !canvas.is_busy() {
                self.save_book();
            } else if self.unsaved_since.is_some() {
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
        if self.settings != self.saved_settings && !ctx.input(|i| i.pointer.any_down()) {
            self.saved_settings = self.settings.clone();
            if let Err(e) = self.store.save("settings.json", &self.settings) {
                self.error = Some(format!("The settings couldn't be saved: {e}"));
            }
        }
        if self.tasks.changed {
            // Half a second after the first change, so typing doesn't write on every key.
            let since = *self.tasks_unsaved_since.get_or_insert(now);
            if now - since > 0.5 && !ctx.input(|i| i.pointer.any_down()) {
                self.tasks_unsaved_since = None;
                self.save_tasks();
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if let Ok(e) = self.saver.errors.try_recv() {
            if let Some(c) = &mut self.canvas {
                c.book.pages.iter_mut().for_each(|p| p.dirty = true);
            }
            self.error = Some(format!("Your last changes couldn't be saved: {e}"));
        }
    }

    fn error_box(&mut self, ctx: &egui::Context) {
        let Some(message) = self.error.clone() else { return };
        egui::Window::new("Something went wrong").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(message);
            if ui.button("OK").clicked() {
                self.error = None;
            }
        });
    }

    /// The hollow ring instead of the mouse arrow, over everything else.
    fn ring(&self, ctx: &egui::Context, canvas_rect: Option<Rect>, c: &Colors) {
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let over_paper = canvas_rect.is_some_and(|r| r.contains(pos))
            && ctx.layer_id_at(pos).is_none_or(|l| l.order == egui::Order::Background);
        let ring = match (&self.canvas, canvas_rect) {
            (Some(canvas), Some(r)) if over_paper || canvas.is_busy() => canvas.ring(&self.settings.tools, pos, r, c, self.pen_erases),
            _ => Some((canvas::RING_RADIUS, c.dark)),
        };
        if let Some((radius, dark)) = ring {
            let layer = egui::LayerId::new(egui::Order::Debug, egui::Id::unique("ring"));
            canvas::paint_ring(&ctx.layer_painter(layer), pos, radius, dark);
        }
    }

    fn take_shot(&mut self, ctx: &egui::Context) {
        if self.shot.is_none() {
            return;
        }
        ctx.request_repaint();
        // A few frames for fonts and layout to settle; OPENINK_SHOT_FRAMES for what takes longer.
        let frames = std::env::var("OPENINK_SHOT_FRAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(20);
        if ctx.cumulative_frame_nr() == frames {
            let path = self.shot.clone().unwrap();
            let done = ctx.clone();
            let callback = egui::ScreenshotCallback::new(move |image: Arc<egui::ColorImage>| {
                let [w, h] = image.resolution();
                let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
                if let Err(e) = save_png(&path, w as u32, h as u32, &bytes) {
                    eprintln!("screenshot: {e}");
                }
                done.send_viewport_cmd(ViewportCommand::Close);
            });
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(callback));
        }
    }
}

fn save_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), png::EncodingError> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header()?.write_image_data(rgba)
}

impl eframe::App for App {
    /// Replaces egui's rough idea of the pen with our packets, hovering included.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.pen = pen::drain();
        if let Some(last) = self.pen.last() {
            self.pen_erases = last.barrel || last.eraser;
            self.pen_seen = Some(Instant::now());
        }
        // egui's own version of the pen may come a frame later than our packets.
        if self.pen_seen.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
            return;
        }
        raw.events.retain(|e| !matches!(e, Event::Touch { .. } | Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone));
        let (ppp, modifiers) = (ctx.pixels_per_point(), ctx.input(|i| i.modifiers));
        for s in &self.pen {
            let pos = pos2(s.x / ppp, s.y / ppp);
            let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers };
            match s.phase {
                pen::Phase::Hover | pen::Phase::Move => raw.events.push(Event::PointerMoved(pos)),
                pen::Phase::Down => raw.events.extend([Event::PointerMoved(pos), button(true)]),
                pen::Phase::Up => raw.events.push(button(false)),
                pen::Phase::Leave => raw.events.push(Event::PointerGone),
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let c = self.colors(&ctx);
        if self.applied != Some(c) {
            theme::apply(&ctx, &c);
            self.applied = Some(c);
        }
        self.pdfs.tick();
        self.dropped(&ctx);
        let rect = ctx.content_rect();
        ui.painter().rect_filled(rect, 0.0, c.bg);
        // Before the screens, so its keys don't reach them.
        self.export_ui.show(&ctx, &c, self.window);
        self.tablet_ui.show(&ctx, &mut self.tablet, &mut self.settings, &c);
        let mut library_changed = false;
        let mut show_tablet = false;
        let mut cx = Cx {
            store: &self.store,
            library: &mut self.library,
            settings: &mut self.settings,
            colors: c,
            gpu: &self.gpu,
            pdfs: &mut self.pdfs,
            library_changed: &mut library_changed,
            show_tablet: &mut show_tablet,
            tasks: &mut self.tasks,
        };
        let mut paper = None;
        let action = if let Some(canvas) = &mut self.canvas {
            let r = self.editor_ui.paper_rect(rect);
            paper = Some(r);
            canvas.show(ui, r, editor_ui::BAR_SPAN, &mut cx.settings.tools, &self.pen, &c, cx.gpu, cx.pdfs);
            if let Some(page) = self.jump.take() {
                canvas.go_to_page(page);
                ctx.request_repaint();
            }
            self.editor_ui.show(ui, rect, canvas, &mut cx)
        } else {
            self.library_ui.show(ui, rect, &mut cx)
        };
        if library_changed {
            self.save_library();
        }
        if show_tablet {
            self.tablet_ui.open(&self.tablet);
        }
        if let Some(task) = self.reminders.show(&ctx, &c, &mut self.tasks, &self.library) {
            self.library_ui.open_task(&self.tasks, &task);
            if self.canvas.is_some() {
                self.act(Action::BackToLibrary);
            }
        }
        if let Some(a) = action {
            self.act(a);
        }
        self.autosave(&ctx);
        self.error_box(&ctx);
        self.ring(&ctx, paper, &c);
        self.take_shot(&ctx);
    }

    /// The arrow never shows, whatever a widget asked for.
    fn output_hook(&mut self, _: &egui::Context, output: &mut egui::FullOutput) {
        output.platform_output.cursor_icon = CursorIcon::None;
    }

    fn on_exit(&mut self, _: Option<&glow::Context>) {
        self.save_book();
        if self.tasks.changed {
            self.save_tasks();
        }
        self.saver.finish();
        self.tablet.stop();
        self.pdfs.finish();
    }
}

fn main() {
    let mut viewport = egui::ViewportBuilder::default().with_title("Openink").with_inner_size([1280.0, 800.0]).with_min_inner_size([720.0, 480.0]);
    if std::env::var_os("OPENINK_ON_TOP").is_some() {
        viewport = viewport.with_always_on_top();
    }
    let options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Glow, ..Default::default() };
    let result = eframe::run_native("Openink", options, Box::new(|cc| Ok(Box::new(App::new(cc)?))));
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
    // Everything is saved by now. An ordinary exit would unload Windows' PDF reader, which hangs
    // once it has drawn a page, and the app would stay behind as a dead process.
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
}
