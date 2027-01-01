//! The Tasks page: smart lists and own lists at the left, the tasks of the one picked beside them.

use super::widgets::{self, FieldLook, Kind as ButtonKind, button, hover_veil};
use crate::model::Id;
use crate::sym;
use crate::tasks::{self, Link, NewTask, Now, Task, Tasks, View};
use crate::tasks_ui::{self, DuePicker, ListDialog, ListOut, Picked, RowAct, RowLook, Sheet, SheetOut, Undo};
use crate::theme::{self, Colors, Weight, icon, text};
use crate::Cx;
use eframe::egui::{self, Align, Align2, Color32, Frame, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

const PAD: f32 = 32.0;
const SMART: [(View, &str); 4] =
    [(View::Inbox, sym::Inbox), (View::Today, sym::CalendarToday), (View::Upcoming, sym::EventUpcoming), (View::Completed, sym::CheckCircle)];

/// What is typed into the add card.
#[derive(Default)]
struct AddCard {
    text: String,
    due: Option<i64>,
    minute: Option<u32>,
    list: Option<Id>,
    picker: Option<DuePicker>,
    /// The view the due day and list were preset for.
    preset: Option<View>,
}

pub struct TasksPage {
    view: View,
    search: String,
    add: AddCard,
    show_done: bool,
    sheet: Option<Sheet>,
    list_dialog: Option<ListDialog>,
    moving: Option<Id>,
    undo: Undo,
    /// The row being dragged to a new place.
    drag: Option<(Id, f32)>,
    /// A list row held down, and since when.
    held: Option<(Id, f64)>,
}

impl Default for TasksPage {
    fn default() -> Self {
        TasksPage {
            view: View::Today,
            search: String::new(),
            add: Default::default(),
            show_done: false,
            sheet: None,
            list_dialog: None,
            moving: None,
            undo: Default::default(),
            drag: None,
            held: None,
        }
    }
}

impl TasksPage {
    pub fn go(&mut self, view: View) {
        if self.view != view {
            self.show_done = view == View::Completed;
            self.view = view;
        }
        self.search.clear();
    }

    /// Shows a task's details.
    pub fn open(&mut self, tasks: &Tasks, id: &str) {
        self.sheet = tasks.get(id).map(Sheet::new);
    }

    /// OPENINK_VIEW=tasks:<inbox|upcoming|completed|sheet|picker|time|list|move>.
    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub fn debug(&mut self, tasks: &Tasks, arg: &str) {
        let first = tasks.tasks.iter().find(|t| !t.done && !t.subtasks.is_empty()).or(tasks.tasks.first());
        match arg {
            "inbox" => self.go(View::Inbox),
            "upcoming" => self.go(View::Upcoming),
            "completed" => self.go(View::Completed),
            "sheet" => self.sheet = first.map(Sheet::new),
            "picker" => self.add.picker = Some(DuePicker::new(None, Some(18 * 60))),
            "time" => self.add.picker = Some(DuePicker::with_time_open(18 * 60)),
            "list" => self.list_dialog = Some(ListDialog::new(tasks.sorted_lists().first().copied())),
            "move" => self.moving = first.map(|t| t.id.clone()),
            _ => {}
        }
    }

    /// Returns a page to open.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, cx: &mut Cx) -> Option<Link> {
        let c = cx.colors;
        let ctx = ui.ctx().clone();
        let now = Now::local();
        if let View::List(id) = &self.view
            && cx.tasks.list(Some(id)).is_none()
        {
            self.view = View::Inbox;
        }
        let mut open_page = None;

        let y = rect.top() + 45.0;
        let title = text(ui.painter(), pos2(rect.left() + PAD, y), Align2::LEFT_CENTER, crate::lang::t("Tasks"), theme::screen_title(), c.text, 300.0);
        let count = cx.tasks.open_count();
        if count > 0 {
            let at = pos2(title.right() + 10.0, y + 3.0);
            text(ui.painter(), at, Align2::LEFT_CENTER, &count.to_string(), Weight::Medium.at(18.0), c.text_faint, 60.0);
        }
        let field = Rect::from_min_size(pos2(rect.right() - PAD - 300.0, y - 23.0), vec2(300.0, 46.0));
        let tint = if self.search.is_empty() { c.text_muted } else { c.primary };
        let look = FieldLook { hint: crate::lang::t("Search tasks"), font: theme::label(), radius: 23.0, icon: Some((sym::Search, tint, false)), take_focus: false };
        widgets::text_field(ui, field, "task-search", &c, &mut self.search, look);

        let body = Rect::from_min_max(pos2(rect.left() + PAD, rect.top() + 86.0), pos2(rect.right() - PAD, rect.bottom()));
        let wide = rect.width() >= 760.0;
        let mut left = body.left();
        if wide {
            let column = Rect::from_min_size(body.min, vec2(300.0, body.height() - 24.0));
            self.lists(ui, column, cx.tasks, &c, now);
            left = column.right() + 24.0;
        }
        let main = Rect::from_min_max(pos2(left, body.top()), body.max);
        ui.scope_builder(UiBuilder::new().id_salt("task-main").max_rect(main), |ui| {
            ui.set_clip_rect(main);
            egui::ScrollArea::vertical().id_salt(("tasks", format!("{:?}", self.view))).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 16.0);
                ui.set_width(main.width());
                if !wide {
                    self.chips(ui, cx.tasks, &c, now);
                }
                open_page = self.body(ui, cx, now);
                ui.add_space(80.0);
            });
        });

        self.undo.show(&ctx, &c, cx.tasks, pos2(rect.center().x, rect.bottom() - 24.0), 420.0);
        self.popups(&ctx, cx).or(open_page)
    }

    fn popups(&mut self, ctx: &egui::Context, cx: &mut Cx) -> Option<Link> {
        let c = cx.colors;
        let mut open_page = None;
        if let Some(sheet) = &mut self.sheet {
            match sheet.show(ctx, &c, cx.tasks, cx.library) {
                SheetOut::Stay => {}
                SheetOut::Close => self.sheet = None,
                SheetOut::Delete => {
                    self.undo.delete(ctx, cx.tasks, &sheet.task);
                    self.sheet = None;
                }
                SheetOut::OpenPage(link) => {
                    open_page = Some(link);
                    self.sheet = None;
                }
            }
        }
        if let Some(picker) = &mut self.add.picker {
            match picker.show(ctx, &c) {
                Some(Picked::Due(day, minute)) => {
                    (self.add.due, self.add.minute) = (day, minute.filter(|_| day.is_some()));
                    self.add.picker = None;
                }
                Some(Picked::Cancel) => self.add.picker = None,
                None => {}
            }
        }
        if let Some(dialog) = &mut self.list_dialog {
            match dialog.show(ctx, &c) {
                Some(ListOut::Save(name, color)) => {
                    match &dialog.edited {
                        Some(id) => cx.tasks.edit_list(id, &name, color),
                        None => {
                            let id = cx.tasks.add_list(&name, color);
                            self.go(View::List(id));
                        }
                    }
                    self.list_dialog = None;
                }
                Some(ListOut::Delete) => {
                    if let Some(id) = &dialog.edited {
                        cx.tasks.delete_list(id);
                    }
                    self.list_dialog = None;
                }
                Some(ListOut::Close) => self.list_dialog = None,
                None => {}
            }
        }
        if let Some(task) = self.moving.clone() {
            let picked = cx.tasks.get(&task).and_then(|t| t.list_id.clone());
            if let Some(moved) = tasks_ui::move_dialog(ctx, &c, cx.tasks, picked.as_deref()) {
                if let Some(list) = moved {
                    cx.tasks.edit(&task, |t| t.list_id = list);
                }
                self.moving = None;
            }
        }
        open_page
    }

    /// The card of places at the left.
    fn lists(&mut self, ui: &mut Ui, column: Rect, tasks: &Tasks, c: &Colors, now: Now) {
        let rows = tasks.lists.len() as f32;
        let height = (16.0 + 22.0 + 4.0 * 48.0 + 25.0 + 22.0 + rows * 48.0 + 44.0 + 16.0).min(column.height());
        let card = Rect::from_min_size(column.min, vec2(column.width(), height));
        ui.painter().rect(card, 20.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        let inner = card.shrink2(vec2(14.0, 16.0));
        ui.scope_builder(UiBuilder::new().id_salt("task-lists").max_rect(inner), |ui| {
            egui::ScrollArea::vertical().id_salt("task-lists").show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
                caps_line(ui, c, crate::lang::t("SMART LISTS"));
                for (view, symbol) in SMART {
                    let on = self.view == view;
                    let response = list_row(ui, c, tasks.title(&view), tasks.count(&view, now), on);
                    let tint = if on { c.on_primary_soft } else { c.text_muted };
                    icon(ui.painter(), pos2(response.rect.left() + 23.0, response.rect.center().y), symbol, 22.0, tint, on);
                    if response.clicked() {
                        self.go(view);
                    }
                }
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
                ui.painter().hline(line.x_range().shrink(8.0), line.center().y, Stroke::new(1.0, c.outline));
                caps_line(ui, c, crate::lang::t("LISTS"));
                let mut held = None;
                for l in tasks.sorted_lists() {
                    let view = View::List(l.id.clone());
                    let response = list_row(ui, c, &l.name, tasks.count(&view, now), self.view == view);
                    ui.painter().circle_filled(pos2(response.rect.left() + 23.0, response.rect.center().y), 5.0, tasks_ui::color(l.color));
                    let response = response.on_hover_text("Right-click or hold to edit");
                    let time = ui.input(|i| i.time);
                    let mut long = false;
                    if response.is_pointer_button_down_on() {
                        let since = self.held.as_ref().filter(|(id, _)| *id == l.id).map_or(time, |h| h.1);
                        long = time - since > 0.5;
                        held = Some((l.id.clone(), if long { f64::INFINITY } else { since }));
                        ui.ctx().request_repaint();
                    }
                    let opened = long && self.held.as_ref().is_some_and(|h| h.1.is_finite());
                    if response.secondary_clicked() || opened {
                        self.list_dialog = Some(ListDialog::new(Some(l)));
                    } else if response.clicked() && self.held.as_ref().is_none_or(|h| h.1.is_finite()) {
                        self.go(view);
                    }
                }
                if held.is_some() || !ui.input(|i| i.pointer.any_released()) {
                    self.held = held;
                } else {
                    self.held = None;
                }
                let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                hover_veil(ui.painter(), row, 12.0, c, &response);
                let y = row.center().y;
                icon(ui.painter(), pos2(row.left() + 24.0, y), sym::Add, 20.0, c.primary, false);
                text(ui.painter(), pos2(row.left() + 46.0, y), Align2::LEFT_CENTER, crate::lang::t("New list"), theme::label_strong(), c.primary, 160.0);
                if response.clicked() {
                    self.list_dialog = Some(ListDialog::new(None));
                }
            });
        });
    }

    /// A narrow window: the same places as a row of chips.
    fn chips(&mut self, ui: &mut Ui, tasks: &Tasks, c: &Colors, now: Now) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let smart = SMART.iter().map(|(v, _)| v.clone());
            let own = tasks.sorted_lists().into_iter().map(|l| View::List(l.id.clone()));
            for view in smart.chain(own) {
                let n = tasks.count(&view, now);
                let title = tasks.title(&view);
                let label = if n > 0 && view != View::Completed { format!("{title} ({n})") } else { title.to_owned() };
                let response = widgets::chip(ui, c, &label, None, self.view == view, false);
                if response.secondary_clicked()
                    && let View::List(id) = &view
                {
                    self.list_dialog = tasks.list(Some(id)).map(|l| ListDialog::new(Some(l)));
                }
                if response.clicked() {
                    self.go(view);
                }
            }
            if widgets::link(ui, ui.cursor().left_top() + vec2(90.0, 17.0), "new-list", c, crate::lang::t("New list"), false).clicked() {
                self.list_dialog = Some(ListDialog::new(None));
            }
        });
    }

    fn body(&mut self, ui: &mut Ui, cx: &mut Cx, now: Now) -> Option<Link> {
        let c = cx.colors;
        let query = self.search.trim().to_lowercase();
        if self.view != View::Completed && query.is_empty() {
            self.add_card(ui, cx.tasks, &c, now);
        }
        let tasks: &Tasks = cx.tasks;
        let (open, finished) = if query.is_empty() {
            tasks.in_view(&self.view, now)
        } else {
            let has = |s: &str| s.to_lowercase().contains(&query);
            let mut open: Vec<&Task> = tasks.tasks.iter().filter(|t| !t.done && (has(&t.title) || has(&t.notes))).collect();
            open.sort_by(|a, b| a.position.total_cmp(&b.position));
            (open, tasks.tasks.iter().filter(|t| t.done && has(&t.title)).collect())
        };
        let title = if query.is_empty() { tasks.title(&self.view) } else { crate::lang::t("Results") };
        if !open.is_empty() || (self.view != View::Completed && finished.is_empty()) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
            let at = pos2(line.left() + 6.0, line.center().y + 2.0);
            let drawn = text(ui.painter(), at, Align2::LEFT_CENTER, title, theme::section(), c.text, line.width() - 120.0);
            if !open.is_empty() {
                let n = format!("{} {}", open.len(), if open.len() == 1 { "task" } else { "tasks" });
                let at = pos2(drawn.right() + 10.0, line.center().y + 3.0);
                text(ui.painter(), at, Align2::LEFT_CENTER, &n, theme::body(), c.text_faint, 100.0);
            }
        }
        let show_list = !matches!(self.view, View::List(_));
        let reorder = query.is_empty() && matches!(self.view, View::Inbox | View::List(_));
        let mut acts: Vec<(Id, RowAct)> = vec![];
        let mut moved: Option<Vec<Id>> = None;
        let mut clear = None;
        let mut focus_add = false;

        if !open.is_empty() {
            let step = tasks_ui::row_height(false) + 1.0;
            let (card, _) = ui.allocate_exact_size(vec2(ui.available_width(), open.len() as f32 * step - 1.0), Sense::hover());
            ui.painter().rect(card, 20.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
            let rect_of = |i: usize| Rect::from_min_size(card.min + vec2(8.0, i as f32 * step), vec2(card.width() - 8.0, step - 1.0));
            for i in 1..open.len() {
                ui.painter().hline(card.x_range(), card.top() + i as f32 * step - 0.5, Stroke::new(1.0, c.outline));
            }
            // The dragged row is drawn last, over the others.
            let dragged = self.drag.as_ref().and_then(|(id, _)| open.iter().position(|t| t.id == *id));
            let order = (0..open.len()).filter(|i| Some(*i) != dragged).chain(dragged);
            for i in order {
                let t = open[i];
                let mut rect = rect_of(i);
                if Some(i) == dragged {
                    rect = rect.translate(vec2(0.0, self.drag.as_ref().map_or(0.0, |d| d.1)));
                    widgets::shadow(ui.painter(), rect, 14.0, 14, Color32::from_black_alpha(100));
                    ui.painter().rect(rect, 14.0, c.card, Stroke::new(1.5, c.primary), StrokeKind::Inside);
                }
                let label = tasks_ui::link_label(cx.library, t);
                let look = RowLook { drag_handle: reorder, show_list, menu: true, link: label.as_deref(), compact: false };
                if ui.is_rect_visible(rect) || Some(i) == dragged {
                    let (act, response) = tasks_ui::row(ui, &c, tasks, t, rect, look, now);
                    acts.extend(act.map(|a| (t.id.clone(), a)));
                    if reorder && response.drag_started() {
                        self.drag = Some((t.id.clone(), 0.0));
                    }
                    if Some(i) == dragged {
                        if response.drag_stopped() {
                            let by = self.drag.take().map_or(0.0, |d| d.1);
                            let to = (i as f32 + by / step).round().clamp(0.0, (open.len() - 1) as f32) as usize;
                            if to != i {
                                let mut ids: Vec<Id> = open.iter().map(|t| t.id.clone()).collect();
                                let id = ids.remove(i);
                                ids.insert(to, id);
                                moved = Some(ids);
                            }
                        } else if let Some(d) = &mut self.drag {
                            d.1 += response.drag_delta().y;
                        }
                    }
                }
            }
        } else if !query.is_empty() {
            let title = format!("No tasks match “{}”", self.search.trim());
            empty(ui, &c, sym::Search, (c.field, c.text_muted), &title, "Try other words.");
        } else if tasks.tasks.is_empty() {
            empty(ui, &c, sym::Checklist, (c.primary_soft, c.on_primary_soft), crate::lang::t("No tasks yet"), crate::lang::t("Add one above."));
            ui.vertical_centered(|ui| {
                focus_add = self.view != View::Completed && button(ui, &c, crate::lang::t("Add a task"), Some(sym::Add), ButtonKind::Primary, true).clicked();
            });
        } else {
            match &self.view {
                View::Today => {
                    let green = Color32::from_rgb(0x3D, 0xD6, 0x8C);
                    let hint = match finished.len() {
                        0 => crate::lang::t("Nothing is due today.").into(),
                        1 => "1 completed task today.".into(),
                        n => format!("{n} completed tasks today."),
                    };
                    empty(ui, &c, sym::CheckCircle, (green.gamma_multiply(0.18), green), crate::lang::t("All caught up for today"), &hint);
                }
                View::Completed if finished.is_empty() => {
                    empty(ui, &c, sym::CheckCircle, (c.field, c.text_muted), crate::lang::t("Nothing completed yet"), crate::lang::t("Ticked tasks gather here."));
                }
                View::Completed => {}
                view => {
                    let title = format!("Nothing in {}", tasks.title(view));
                    empty(ui, &c, sym::Inbox, (c.field, c.text_muted), &title, "Tasks added to this list will appear here.");
                }
            }
        }

        if !finished.is_empty() && query.is_empty() {
            let step = tasks_ui::row_height(false);
            let rows = if self.show_done { finished.len() } else { 0 };
            let (card, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0 + rows as f32 * step), Sense::hover());
            ui.painter().rect(card, 20.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
            let head = Rect::from_min_size(card.min, vec2(card.width(), 60.0));
            let toggle = ui.interact(head, egui::Id::unique("completed"), Sense::click());
            hover_veil(ui.painter(), head, 20.0, &c, &toggle);
            let y = head.center().y;
            let chevron = if self.show_done { sym::ExpandMore } else { sym::ChevronRight };
            icon(ui.painter(), pos2(head.left() + 29.0, y), chevron, 22.0, c.text_muted, false);
            let label = format!("Completed ({})", finished.len());
            text(ui.painter(), pos2(head.left() + 50.0, y), Align2::LEFT_CENTER, &label, theme::label_strong(), c.text_muted, 240.0);
            if self.show_done {
                let area = Rect::from_min_max(pos2(head.right() - 220.0, y - 23.0), pos2(head.right() - 10.0, y + 23.0));
                let mut end = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
                if button(&mut end, &c, crate::lang::t("Clear completed"), None, ButtonKind::Text, true).clicked() {
                    clear = Some(finished.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
                }
            }
            if toggle.clicked() {
                self.show_done = !self.show_done;
            }
            for (i, t) in finished.iter().take(rows).enumerate() {
                let rect = Rect::from_min_size(pos2(card.left() + 8.0, head.bottom() + i as f32 * step), vec2(card.width() - 8.0, step));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let label = tasks_ui::link_label(cx.library, t);
                let look = RowLook { show_list, menu: true, link: label.as_deref(), ..Default::default() };
                let (act, _) = tasks_ui::row(ui, &c, tasks, t, rect, look, now);
                acts.extend(act.map(|a| (t.id.clone(), a)));
            }
        }

        if focus_add {
            ui.memory_mut(|m| m.request_focus(egui::Id::unique("add-task")));
        }
        if let Some(ids) = moved {
            cx.tasks.reorder(&ids);
        }
        if let Some(ids) = clear {
            cx.tasks.clear_completed(&ids);
        }
        let mut open_page = None;
        for (id, act) in acts {
            match act {
                RowAct::Toggle => {
                    let done = cx.tasks.get(&id).is_some_and(|t| t.done);
                    cx.tasks.set_done(&id, !done, now);
                }
                RowAct::Open => self.open(cx.tasks, &id),
                RowAct::Link => open_page = cx.tasks.get(&id).and_then(|t| t.link.clone()),
                RowAct::Move => self.moving = Some(id),
                RowAct::Duplicate => cx.tasks.duplicate(&id),
                RowAct::Delete => self.undo.delete(ui.ctx(), cx.tasks, &id),
            }
        }
        open_page
    }

    /// The "Add a task…" card: field, Add button, due chips and the list it goes into.
    fn add_card(&mut self, ui: &mut Ui, tasks: &mut Tasks, c: &Colors, now: Now) {
        if self.add.preset.as_ref() != Some(&self.view) {
            self.add.preset = Some(self.view.clone());
            self.add.due = match self.view {
                View::Today => Some(now.day),
                View::Upcoming => Some(now.day + 1),
                _ => None,
            };
            self.add.minute = None;
            self.add.list = match &self.view {
                View::List(id) => Some(id.clone()),
                _ => None,
            };
        }
        let mut add = false;
        let frame = Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.outline)).corner_radius(20).inner_margin(15);
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
            let y = row.center().y;
            ui.painter().circle_stroke(pos2(row.left() + 17.0, y), 12.0, Stroke::new(2.0, c.text_faint.gamma_multiply(0.6)));
            let ready = !self.add.text.trim().is_empty();
            let area = Rect::from_min_max(pos2(row.right() - 90.0, row.top()), row.max);
            let mut end = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
            add |= button(&mut end, c, crate::lang::t("Add"), None, ButtonKind::Primary, ready).clicked();
            let line = Rect::from_min_max(pos2(row.left() + 44.0, row.top()), pos2(row.right() - 98.0, row.bottom()));
            let whole = ui.interact(line, egui::Id::unique("add-task-area"), Sense::click());
            hover_veil(ui.painter(), line.expand2(vec2(6.0, -4.0)), 10.0, c, &whole);
            let key = egui::Id::unique("add-task");
            let hint = if crate::lang::TR.get(){"Görev ekle… (klavye veya kalem)"}else{"Add a task… (type or write with stylus)"};
            let field = tasks_ui::plain_field(ui, line, key, c, &mut self.add.text, hint, theme::label(), false);
            if whole.clicked() {
                field.request_focus();
            }
            if tasks_ui::entered(ui, &field) {
                add = true;
                field.request_focus();
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let quick = tasks_ui::quick_days(now.day);
                for (i, (label, day)) in quick.into_iter().enumerate() {
                    let on = self.add.due == Some(day) && self.add.minute.is_none();
                    if tasks_ui::chip(ui, c, label, on, (i == 0).then_some(sym::CalendarToday)).clicked() {
                        (self.add.due, self.add.minute) = ((!on).then_some(day), None);
                    }
                }
                let custom = self.add.due.filter(|d| self.add.minute.is_some() || quick.iter().all(|q| q.1 != *d));
                let label = custom.map_or(crate::lang::t("Pick date").into(), |d| tasks::day_and_time(d, self.add.minute, now.day));
                if tasks_ui::chip(ui, c, &label, custom.is_some(), Some(sym::CalendarToday)).clicked() {
                    self.add.picker = Some(DuePicker::new(self.add.due, self.add.minute));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pill = tasks_ui::list_pill(ui, c, tasks, self.add.list.as_deref(), 38.0, true);
                    widgets::menu(&pill, c, 220.0, |ui| {
                        if let Some(list) = tasks_ui::list_items(ui, c, tasks, self.add.list.as_deref()) {
                            self.add.list = list;
                        }
                    });
                });
            });
        });
        if add && !self.add.text.trim().is_empty() {
            tasks.add(NewTask {
                title: std::mem::take(&mut self.add.text),
                due_day: self.add.due,
                due_minute: self.add.minute.take(),
                list_id: self.add.list.clone().filter(|id| tasks.list(Some(id)).is_some()),
                link: None::<Link>,
            });
        }
    }
}

fn caps_line(ui: &mut Ui, c: &Colors, label: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    widgets::caps(ui.painter(), pos2(rect.left() + 14.0, rect.top()), Align2::LEFT_TOP, label, 12.0, c.text_faint);
}

/// A place in the lists card, without its icon.
fn list_row(ui: &mut Ui, c: &Colors, label: &str, count: usize, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 12.0, c.primary_soft);
    }
    hover_veil(p, rect, 12.0, c, &response);
    let y = rect.center().y;
    let (font, fg) = if on { (theme::label_strong(), c.on_primary_soft) } else { (theme::label(), c.text) };
    text(p, pos2(rect.left() + 46.0, y), Align2::LEFT_CENTER, label, font, fg, rect.width() - 90.0);
    if count > 0 {
        let fg = if on { c.on_primary_soft } else { c.text_faint };
        text(p, pos2(rect.right() - 12.0, y), Align2::RIGHT_CENTER, &count.to_string(), theme::count(), fg, 40.0);
    }
    response
}

fn empty(ui: &mut Ui, c: &Colors, symbol: &str, (bg, fg): (Color32, Color32), title: &str, hint: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let tile = Rect::from_center_size(pos2(rect.center().x, rect.top() + 56.0), Vec2::splat(64.0));
    let p = ui.painter();
    p.rect_filled(tile, 20.0, bg);
    icon(p, tile.center(), symbol, 34.0, fg, true);
    let at = pos2(rect.center().x, tile.bottom() + 24.0);
    text(p, at, Align2::CENTER_CENTER, title, Weight::DisplaySemiBold.at(18.9), c.text, rect.width() - 48.0);
    text(p, at + vec2(0.0, 28.0), Align2::CENTER_CENTER, hint, theme::body(), c.text_muted, rect.width() - 48.0);
}
