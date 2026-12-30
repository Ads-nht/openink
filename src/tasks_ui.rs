//! What the Tasks page, Home, the editor's panel and reminders share (ui/TasksUi.kt): task rows,
//! the details sheet, the due date picker, small dialogs, the Undo bar and the reminder banner.

use crate::ink::Rgba;
use crate::library_ui::time::{date, days};
use crate::library_ui::widgets::{self, Item, Kind as ButtonKind, button, hover_veil, menu, menu_divider, menu_item};
use crate::model::{Id, Library};
use crate::sym;
use crate::tasks::{self, Link, Now, Repeat, Subtask, Task, Tasks};
use crate::theme::{self, Colors, Weight, icon, text};
use eframe::egui::{
    self, Align, Align2, Area, Color32, FontId, Frame, Layout, Order, Rect, Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, pos2, vec2,
};
use std::collections::HashMap;

/// The colours a list may have (the folder colours).
pub const LIST_COLORS: [Rgba; 6] = [
    [0x62, 0xA0, 0xFF, 255],
    [0xDD, 0x6B, 0xF5, 255],
    [0xF2, 0x61, 0x5D, 255],
    [0xFF, 0x9A, 0x3D, 255],
    [0xF2, 0xC2, 0x30, 255],
    [0x45, 0xC2, 0x7A, 255],
];

pub fn color(c: Rgba) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// "Physics notes · p. 12" for a task whose notebook is still there.
pub fn link_label(lib: &Library, t: &Task) -> Option<String> {
    let link = t.link.as_ref()?;
    lib.notebook(&link.notebook_id).map(|n| tasks::link_label(&n.title, link))
}

fn id(key: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::unique(key)
}

// ---- Small pieces --------------------------------------------------------------------------

/// The round tick of a task: an empty ring, or filled with a check.
pub fn circle(ui: &Ui, c: &Colors, centre: egui::Pos2, size: f32, done: bool, key: impl std::hash::Hash + std::fmt::Debug) -> Response {
    let area = Rect::from_center_size(centre, Vec2::splat(size + 14.0));
    let response = ui.interact(area, id(("circle", key)), Sense::click());
    let p = ui.painter();
    hover_veil(p, area, area.width() / 2.0, c, &response);
    if done {
        p.circle_filled(centre, size / 2.0, c.primary);
        icon(p, centre, sym::Check, size * 0.7, c.on_primary, false);
    } else {
        p.circle_stroke(centre, size / 2.0 - 1.0, Stroke::new(2.0, c.text_faint));
    }
    response
}

/// Due date, repeat, subtasks and the list, under a task's title.
fn meta_line(ui: &Ui, c: &Colors, tasks: &Tasks, t: &Task, show_list: bool, now: Now, at: egui::Pos2, room: f32) {
    let p = ui.painter().with_clip_rect(Rect::from_min_size(pos2(at.x, at.y - 12.0), vec2(room, 24.0)).intersect(ui.clip_rect()));
    let mut x = at.x;
    let mut item = |symbol: Option<&str>, dot: Option<Color32>, label: &str, fg: Color32| {
        if let Some(s) = symbol {
            icon(&p, pos2(x + 7.5, at.y), s, 15.0, fg, false);
            x += 19.0;
        }
        if let Some(d) = dot {
            p.circle_filled(pos2(x + 4.0, at.y), 4.0, d);
            x += 12.0;
        }
        x = text(&p, pos2(x, at.y), Align2::LEFT_CENTER, label, Weight::Normal.at(13.0), fg, f32::INFINITY).right() + 14.0;
    };
    if let Some(due) = tasks::due_text(t, now) {
        let fg = if t.done {
            c.text_faint
        } else if t.overdue(now) {
            c.danger
        } else if t.due_day.is_some_and(|d| d <= now.day) {
            c.primary
        } else {
            c.text_muted
        };
        item(Some(sym::CalendarToday), None, &due, fg);
    }
    if t.repeat != Repeat::None {
        item(Some(sym::Repeat), None, t.repeat.label(), c.text_muted);
    }
    if !t.subtasks.is_empty() {
        item(Some(sym::Checklist), None, &format!("{}/{}", t.subtasks_done(), t.subtasks.len()), c.text_muted);
    }
    if show_list && let Some(l) = tasks.list(t.list_id.as_deref()) {
        item(None, Some(color(l.color)), &l.name, c.text_muted);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum RowAct {
    Toggle,
    Open,
    Link,
    Move,
    Duplicate,
    Delete,
}

#[derive(Clone, Copy, Default)]
pub struct RowLook<'a> {
    pub compact: bool,
    pub drag_handle: bool,
    pub show_list: bool,
    pub menu: bool,
    /// The page pill.
    pub link: Option<&'a str>,
}

pub fn row_height(compact: bool) -> f32 {
    if compact { 64.0 } else { 72.0 }
}

/// One task in `rect`: tick, title, meta line, page pill and ⋮ menu. Returns what was clicked
/// and the response of the row itself (for dragging).
pub fn row(ui: &Ui, c: &Colors, tasks: &Tasks, t: &Task, rect: Rect, look: RowLook, now: Now) -> (Option<RowAct>, Response) {
    let sense = if look.drag_handle { Sense::click_and_drag() } else { Sense::click() };
    let response = ui.interact(rect, id(("task", &t.id)), sense);
    let p = ui.painter();
    hover_veil(p, rect, 14.0, c, &response);
    let mut act = response.clicked().then_some(RowAct::Open);
    let y = rect.center().y;
    let mut x = rect.left() + if look.drag_handle { 4.0 } else { 8.0 };
    if look.drag_handle {
        icon(p, pos2(x + 9.0, y), sym::DragIndicator, 18.0, c.text_faint, false);
        x += 24.0;
    }
    if circle(ui, c, pos2(x + 20.0, y), 26.0, t.done, &t.id).clicked() {
        act = Some(RowAct::Toggle);
    }
    x += 46.0;
    let mut right = rect.right() - if look.menu { 4.0 } else { 14.0 };
    if look.menu {
        let button = Rect::from_center_size(pos2(right - 20.0, y), Vec2::splat(40.0));
        let more = widgets::icon_button(ui, button, ("task-menu", &t.id), c, sym::MoreVert, 22.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Task menu"));
        menu(&more, c, 220.0, |ui| {
            let mut entry = |ui: &mut Ui, label, symbol, danger, what| {
                if menu_item(ui, c, Item { label, icon: Some(symbol), danger, ..Default::default() }) {
                    act = Some(what);
                }
            };
            entry(ui, crate::lang::t("Move to list"), sym::DriveFileMove, false, RowAct::Move);
            entry(ui, crate::lang::t("Duplicate"), sym::ContentCopy, false, RowAct::Duplicate);
            menu_divider(ui, c);
            entry(ui, crate::lang::t("Delete"), sym::Delete, true, RowAct::Delete);
        });
        right -= 46.0;
    }
    if let Some(label) = look.link {
        let font = Weight::SemiBold.at(13.0);
        let room = (rect.width() * 0.4).max(80.0);
        let width = widgets::text_width(ui.painter(), label, font.clone()).min(room - 46.0) + 12.0 + 22.0 + 12.0;
        let pill = Rect::from_min_size(pos2(right - width, y - 16.0), vec2(width, 32.0));
        let link = ui.interact(pill, id(("task-link", &t.id)), Sense::click());
        let p = ui.painter();
        p.rect_filled(pill, 16.0, c.primary_soft);
        hover_veil(p, pill, 16.0, c, &link);
        icon(p, pos2(pill.left() + 20.0, y), sym::Description, 16.0, c.on_primary_soft, false);
        text(p, pos2(pill.left() + 34.0, y), Align2::LEFT_CENTER, label, font, c.on_primary_soft, width - 44.0);
        if link.on_hover_text(crate::lang::t("Open page")).clicked() {
            act = Some(RowAct::Link);
        }
        right = pill.left() - 6.0;
    }
    let title = if t.title.is_empty() { crate::lang::t("Untitled task") } else { &t.title };
    let size = if look.compact { 15.0 } else { 16.0 };
    let fg = if t.done { c.text_faint } else { c.text };
    let has_meta = t.due_day.is_some() || t.repeat != Repeat::None || !t.subtasks.is_empty() || (look.show_list && t.list_id.is_some());
    let title_y = if has_meta { y - 10.0 } else { y };
    let p = ui.painter();
    let drawn = text(p, pos2(x, title_y), Align2::LEFT_CENTER, title, Weight::Medium.at(size), fg, right - x);
    if t.done {
        p.hline(drawn.x_range(), drawn.center().y, Stroke::new(1.0, c.text_faint));
    }
    meta_line(ui, c, tasks, t, look.show_list, now, pos2(x, y + 12.0), right - x);
    (act, response)
}

/// A chip of the add card, the sheet and the picker, 38 high.
pub fn chip(ui: &mut Ui, c: &Colors, label: &str, selected: bool, symbol: Option<&str>) -> Response {
    let font = if selected { Weight::SemiBold.at(14.5) } else { Weight::Medium.at(14.5) };
    let lead = if symbol.is_some() { 24.0 } else { 0.0 };
    let width = 28.0 + lead + widgets::text_width(ui.painter(), label, font.clone());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 38.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 19.0, if selected { c.primary_soft } else { c.field });
    hover_veil(p, rect, 19.0, c, &response);
    let fg = if selected { c.on_primary_soft } else { c.text_muted };
    if let Some(s) = symbol {
        icon(p, pos2(rect.left() + 22.5, rect.center().y), s, 17.0, fg, false);
    }
    text(p, pos2(rect.left() + 14.0 + lead, rect.center().y), Align2::LEFT_CENTER, label, font, fg, f32::INFINITY);
    response
}

/// The "which list" pill; `dot` and `name` show the list picked.
pub fn list_pill(ui: &mut Ui, c: &Colors, tasks: &Tasks, picked: Option<&str>, height: f32, outlined: bool) -> Response {
    let list = tasks.list(picked);
    let name = list.map_or(crate::lang::t("Inbox"), |l| &l.name);
    let font = Weight::Medium.at(14.5);
    let width = 14.0 + 24.0 + widgets::text_width(ui.painter(), name, font.clone()).min(160.0) + 8.0 + 18.0 + 12.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let p = ui.painter();
    if outlined {
        p.rect_stroke(rect, height / 2.0, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    } else {
        p.rect_filled(rect, height / 2.0, c.field);
    }
    hover_veil(p, rect, height / 2.0, c, &response);
    let y = rect.center().y;
    match list {
        Some(l) => {
            p.circle_filled(pos2(rect.left() + 21.0, y), 4.5, color(l.color));
        }
        None => icon(p, pos2(rect.left() + 22.0, y), sym::Inbox, 17.0, c.text_muted, false),
    }
    text(p, pos2(rect.left() + 38.0, y), Align2::LEFT_CENTER, name, font, c.text, 160.0);
    icon(p, pos2(rect.right() - 21.0, y), sym::ExpandMore, 18.0, c.text_muted, false);
    response
}

/// Inbox and the user's lists. Returns the one clicked.
pub fn list_items(ui: &mut Ui, c: &Colors, tasks: &Tasks, picked: Option<&str>) -> Option<Option<Id>> {
    let mut out = None;
    let inbox = Item { label: crate::lang::t("Inbox"), icon: Some(sym::Inbox), selected: picked.is_none(), ..Default::default() };
    if menu_item(ui, c, inbox) {
        out = Some(None);
    }
    if !tasks.lists.is_empty() {
        menu_divider(ui, c);
    }
    for l in tasks.sorted_lists() {
        let selected = picked == Some(l.id.as_str());
        let item = Item { label: &l.name, icon: Some(sym::Circle), icon_color: Some(color(l.color)), icon_filled: true, selected, ..Default::default() };
        if menu_item(ui, c, item) {
            out = Some(Some(l.id.clone()));
        }
    }
    out
}

/// A text field without a box of its own. Returns its response (Enter: see [`entered`]).
pub fn plain_field(ui: &mut Ui, rect: Rect, key: egui::Id, c: &Colors, value: &mut String, hint: &str, font: FontId, lines: bool) -> Response {
    let height = if lines { rect.height() } else { font.size + 8.0 };
    let line = Rect::from_min_size(pos2(rect.left(), if lines { rect.top() } else { rect.center().y - height / 2.0 }), vec2(rect.width(), height));
    // A child that takes no room of its own: the field's place was allocated by the caller.
    let mut inner = ui.new_child(UiBuilder::new().max_rect(line));
    let edit = if lines { egui::TextEdit::multiline(value) } else { egui::TextEdit::singleline(value) };
    let response = edit
        .id(key)
        .frame(Frame::NONE)
        .margin(0.0)
        .desired_width(line.width())
        .desired_rows(1)
        .font(font.clone())
        .text_color(c.text)
        .hint_text(RichText::new(hint).font(font).color(c.text_faint))
        .show(&mut inner)
        .response
        .response;
    response.on_hover_cursor(egui::CursorIcon::Text)
}

pub fn entered(ui: &Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// A field box with a hover veil and a ring while typed in.
fn boxed(ui: &Ui, c: &Colors, rect: Rect, radius: f32, key: egui::Id) {
    let over = ui.rect_contains_pointer(rect);
    let focused = ui.memory(|m| m.has_focus(key));
    let p = ui.painter();
    p.rect_filled(rect, radius, c.field);
    if over {
        p.rect_filled(rect, radius, c.text.gamma_multiply(0.05));
    }
    let edge = if focused { Stroke::new(1.5, c.primary) } else { Stroke::new(1.0, c.outline) };
    p.rect_stroke(rect, radius, edge, StrokeKind::Inside);
}

/// A centred dialog card. Returns what `add` returns and whether a click beside it asked to close.
pub fn dialog<R>(ctx: &egui::Context, name: &str, c: &Colors, width: f32, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
    let frame = Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.outline))
        .corner_radius(26)
        .inner_margin(24)
        .shadow(Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(110) });
    let backdrop = if c.dark { Color32::from_black_alpha(0x99) } else { c.scrim };
    let modal = egui::Modal::new(id(name)).frame(frame).backdrop_color(backdrop).show(ctx, |ui| {
        ui.set_width(width - 48.0);
        ui.spacing_mut().item_spacing = vec2(8.0, gap);
        add(ui)
    });
    let close = modal.should_close();
    (modal.inner, close)
}

fn heading(ui: &mut Ui, c: &Colors, label: &str, font: FontId) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), font.size + 8.0), Sense::hover());
    text(ui.painter(), rect.left_center(), Align2::LEFT_CENTER, label, font, c.text, rect.width());
}

/// The buttons at the bottom of a dialog, laid out from the right.
fn actions(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 46.0), Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui);
    });
}

// ---- Undo ----------------------------------------------------------------------------------

/// "Task deleted · Undo", for five seconds.
#[derive(Default)]
pub struct Undo(Option<(Task, f64)>);

impl Undo {
    pub fn delete(&mut self, ctx: &egui::Context, tasks: &mut Tasks, task: &str) {
        let now = ctx.input(|i| i.time);
        self.0 = tasks.delete(task).map(|t| (t, now + 5.0));
    }

    pub fn show(&mut self, ctx: &egui::Context, c: &Colors, tasks: &mut Tasks, bottom_centre: egui::Pos2, width: f32) {
        let Some((_, until)) = self.0 else { return };
        let left = until - ctx.input(|i| i.time);
        if left <= 0.0 {
            self.0 = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        let mut undo = false;
        Area::new(id("task-undo")).order(Order::Foreground).pivot(Align2::CENTER_BOTTOM).fixed_pos(bottom_centre).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::click());
            let p = ui.painter();
            widgets::shadow(p, rect, 16.0, 16, Color32::from_black_alpha(90));
            p.rect(rect, 16.0, c.field, Stroke::new(1.0, c.outline), StrokeKind::Inside);
            text(p, pos2(rect.left() + 20.0, rect.center().y), Align2::LEFT_CENTER, "Task deleted", theme::label(), c.text, width - 120.0);
            let area = Rect::from_min_max(pos2(rect.right() - 90.0, rect.top() + 3.0), rect.max - vec2(8.0, 3.0));
            let mut end = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
            undo = button(&mut end, c, crate::lang::t("Undo"), None, ButtonKind::Text, true).clicked();
        });
        if undo && let Some((task, _)) = self.0.take() {
            tasks.restore(task);
        }
    }
}

// ---- Due date picker -----------------------------------------------------------------------

/// The quick choices: today, tomorrow and next Monday.
pub fn quick_days(today: i64) -> [(&'static str, i64); 3] {
    [(crate::lang::t("Today"), today), (crate::lang::t("Tomorrow"), today + 1), (crate::lang::t("Next week"), today + 7 - tasks::weekday(today) as i64)]
}

/// The time being typed in the crate::lang::t("Due time") dialog.
struct Clock {
    hour: String,
    minute: String,
    pm: bool,
}

impl Clock {
    fn new(minute: u32) -> Clock {
        let h = minute / 60;
        let shown = if crate::library_ui::time::uses_24_hours() { h } else { (h + 11) % 12 + 1 };
        Clock { hour: format!("{shown:02}"), minute: format!("{:02}", minute % 60), pm: h >= 12 }
    }

    fn value(&self, h24: bool) -> Option<u32> {
        let h: u32 = self.hour.trim().parse().ok()?;
        let m: u32 = self.minute.trim().parse().ok()?;
        let h = match h24 {
            true if h < 24 => h,
            false if (1..=12).contains(&h) => h % 12 + if self.pm { 12 } else { 0 },
            _ => return None,
        };
        (m < 60).then_some(h * 60 + m)
    }
}

/// crate::lang::t("Pick due date"): quick chips, a month, an optional time.
pub struct DuePicker {
    day: i64,
    month: (i64, i64),
    minute: Option<u32>,
    clock: Option<Clock>,
}

pub enum Picked {
    Cancel,
    /// Day None: crate::lang::t("Clear").
    Due(Option<i64>, Option<u32>),
}

impl DuePicker {
    pub fn new(day: Option<i64>, minute: Option<u32>) -> DuePicker {
        let day = day.unwrap_or_else(|| Now::local().day);
        let (y, m, _) = date(day);
        DuePicker { day, month: (y, m), minute, clock: None }
    }

    /// For pictures: the crate::lang::t("Due time") dialog over the picker.
    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub fn with_time_open(minute: u32) -> DuePicker {
        DuePicker { clock: Some(Clock::new(minute)), ..DuePicker::new(None, Some(minute)) }
    }

    fn go(&mut self, day: i64) {
        let (y, m, _) = date(day);
        (self.day, self.month) = (day, (y, m));
    }

    fn step_month(&mut self, by: i64) {
        let total = self.month.0 * 12 + self.month.1 - 1 + by;
        self.month = (total.div_euclid(12), total.rem_euclid(12) + 1);
    }

    pub fn show(&mut self, ctx: &egui::Context, c: &Colors) -> Option<Picked> {
        let today = Now::local().day;
        let (mut out, outside) = dialog(ctx, "due-picker", c, 380.0, 14.0, |ui| {
            let mut out = None;
            heading(ui, c, crate::lang::t("Pick due date"), Weight::DisplaySemiBold.at(19.8));
            ui.horizontal(|ui| {
                for (label, d) in quick_days(today) {
                    if chip(ui, c, label, self.day == d, None).clicked() {
                        self.go(d);
                    }
                }
            });
            self.calendar(ui, c, today);
            self.time_row(ui, c);
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 46.0), Layout::left_to_right(Align::Center), |ui| {
                if button(ui, c, crate::lang::t("Clear"), None, ButtonKind::Text, true).clicked() {
                    out = Some(Picked::Due(None, None));
                }
                actions(ui, |ui| {
                    if button(ui, c, crate::lang::t("Done"), None, ButtonKind::Primary, true).clicked() {
                        out = Some(Picked::Due(Some(self.day), self.minute));
                    }
                });
            });
            out
        });
        if let Some(clock) = &mut self.clock {
            let (set, close) = time_dialog(ctx, c, clock);
            match set {
                Some(minute) => (self.minute, self.clock) = (minute.or(self.minute), None),
                None if close => self.clock = None,
                None => {}
            }
        } else if outside {
            out = Some(Picked::Cancel);
        }
        out
    }

    fn calendar(&mut self, ui: &mut Ui, c: &Colors, today: i64) {
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        for (x, symbol, tip, by) in [
            (head.left() + 20.0, sym::ChevronLeft, crate::lang::t("Previous month"), -1),
            (head.right() - 20.0, sym::ChevronRight, crate::lang::t("Next month"), 1),
        ] {
            let r = Rect::from_center_size(pos2(x, head.center().y), Vec2::splat(40.0));
            if widgets::icon_button(ui, r, tip, c, symbol, 22.0, c.text_muted, Color32::TRANSPARENT, tip).clicked() {
                self.step_month(by);
            }
        }
        let (year, month) = self.month;
        let name = format!("{} {year}", tasks::MONTHS[month as usize - 1]);
        text(ui.painter(), head.center(), Align2::CENTER_CENTER, &name, Weight::SemiBold.at(17.1), c.text, 220.0);
        let cell = ui.available_width() / 7.0;
        let (names, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        for (i, d) in ["M", "T", "W", "T", "F", "S", "S"].into_iter().enumerate() {
            let at = pos2(names.left() + (i as f32 + 0.5) * cell, names.center().y);
            text(ui.painter(), at, Align2::CENTER_CENTER, d, theme::caps(), c.text_faint, cell);
        }
        let first = days(year, month, 1);
        let start = first - tasks::weekday(first) as i64;
        let weeks = (tasks::weekday(first) as i64 + tasks::month_length(year, month) + 6) / 7;
        let (grid, _) = ui.allocate_exact_size(vec2(ui.available_width(), weeks as f32 * 44.0 - 4.0), Sense::hover());
        for i in 0..weeks * 7 {
            let d = start + i;
            let (_, m, number) = date(d);
            let centre = grid.min + vec2(((i % 7) as f32 + 0.5) * cell, (i / 7) as f32 * 44.0 + 20.0);
            let area = Rect::from_center_size(centre, Vec2::splat(38.0));
            let response = ui.interact(area, id(("day", d)), Sense::click());
            let on = d == self.day;
            let p = ui.painter();
            if on {
                p.circle_filled(centre, 19.0, c.primary);
            } else if d == today {
                p.circle_stroke(centre, 18.5, Stroke::new(1.0, c.primary));
            }
            hover_veil(p, area, 19.0, c, &response);
            let fg = if on { c.on_primary } else if m == month { c.text } else { c.text_faint.gamma_multiply(0.5) };
            let font = if on { theme::label_strong() } else { theme::label() };
            text(p, centre, Align2::CENTER_CENTER, &number.to_string(), font, fg, 38.0);
            if response.clicked() {
                self.day = d;
                if m != month {
                    self.go(d);
                }
            }
        }
    }

    fn time_row(&mut self, ui: &mut Ui, c: &Colors) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, 16.0, c.field);
        hover_veil(p, rect, 16.0, c, &response);
        let y = rect.center().y;
        let set = self.minute.is_some();
        icon(p, pos2(rect.left() + 27.0, y), sym::Schedule, 22.0, if set { c.primary } else { c.text_muted }, false);
        let label = self.minute.map_or(crate::lang::t("Add a time").into(), tasks::clock);
        text(p, pos2(rect.left() + 50.0, y), Align2::LEFT_CENTER, &label, theme::label(), if set { c.text } else { c.text_muted }, 200.0);
        if response.clicked() {
            self.clock = Some(Clock::new(self.minute.unwrap_or(17 * 60)));
        }
        if set {
            let r = Rect::from_center_size(pos2(rect.right() - 26.0, y), Vec2::splat(40.0));
            if widgets::icon_button(ui, r, "no-time", c, sym::Close, 18.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Remove the time")).clicked() {
                self.minute = None;
            }
        }
    }
}

/// crate::lang::t("Due time"). Returns the minute when Set was clicked, and whether to close.
fn time_dialog(ctx: &egui::Context, c: &Colors, clock: &mut Clock) -> (Option<Option<u32>>, bool) {
    let h24 = crate::library_ui::time::uses_24_hours();
    let ((set, cancel), outside) = dialog(ctx, "due-time", c, 360.0, 16.0, |ui| {
        heading(ui, c, crate::lang::t("Due time"), theme::section());
        let mut enter = false;
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
        let mut x = row.left();
        for (name, value) in [("hour", &mut clock.hour), ("minute", &mut clock.minute)] {
            let r = Rect::from_min_size(pos2(x, row.top()), vec2(96.0, 72.0));
            let key = id(("clock", name));
            boxed(ui, c, r, 14.0, key);
            let inner = r.shrink2(vec2(24.0, 8.0));
            let field = plain_field(ui, inner, key, c, value, "00", Weight::Medium.at(36.0), false);
            value.retain(|ch| ch.is_ascii_digit());
            value.truncate(2);
            enter |= entered(ui, &field);
            x += 96.0;
            if name == "hour" {
                text(ui.painter(), pos2(x + 12.0, row.center().y), Align2::CENTER_CENTER, ":", Weight::Medium.at(36.0), c.text, 20.0);
                x += 24.0;
            }
        }
        if !h24 {
            for (i, (label, pm)) in [("AM", false), ("PM", true)].into_iter().enumerate() {
                let r = Rect::from_min_size(pos2(x + 16.0, row.top() + i as f32 * 37.0), vec2(56.0, 35.0));
                let response = ui.interact(r, id(("half", label)), Sense::click());
                let p = ui.painter();
                if clock.pm == pm {
                    p.rect_filled(r, 10.0, c.primary_soft);
                } else {
                    p.rect_stroke(r, 10.0, Stroke::new(1.0, c.outline), StrokeKind::Inside);
                }
                hover_veil(p, r, 10.0, c, &response);
                let fg = if clock.pm == pm { c.on_primary_soft } else { c.text_muted };
                text(p, r.center(), Align2::CENTER_CENTER, label, theme::button(), fg, 50.0);
                if response.clicked() {
                    clock.pm = pm;
                }
            }
        }
        let value = clock.value(h24);
        let (mut set, mut cancel) = (None, false);
        actions(ui, |ui| {
            if button(ui, c, crate::lang::t("Set"), None, ButtonKind::Primary, value.is_some()).clicked() || (enter && value.is_some()) {
                set = Some(value);
            }
            cancel = button(ui, c, crate::lang::t("Cancel"), None, ButtonKind::Text, true).clicked();
        });
        (set, cancel)
    });
    (set, cancel || outside)
}

// ---- New / edit list -----------------------------------------------------------------------

pub struct ListDialog {
    /// None: a new list.
    pub edited: Option<Id>,
    name: String,
    color: Rgba,
    first: bool,
}

pub enum ListOut {
    Close,
    Save(String, Rgba),
    Delete,
}

impl ListDialog {
    pub fn new(list: Option<&tasks::List>) -> ListDialog {
        ListDialog {
            edited: list.map(|l| l.id.clone()),
            name: list.map_or(String::new(), |l| l.name.clone()),
            color: list.map_or(LIST_COLORS[0], |l| l.color),
            first: true,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, c: &Colors) -> Option<ListOut> {
        let edited = self.edited.is_some();
        let (mut out, outside) = dialog(ctx, "task-list", c, 440.0, 18.0, |ui| {
            let mut out = None;
            heading(ui, c, if edited { crate::lang::t("Edit list") } else { crate::lang::t("New list") }, theme::dialog_title());
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
            let look = widgets::FieldLook {
                hint: crate::lang::t("List name"),
                font: Weight::Medium.at(16.0),
                radius: 14.0,
                icon: None,
                take_focus: std::mem::take(&mut self.first),
            };
            let enter = widgets::text_field(ui, rect, "list-name", c, &mut self.name, look);
            ui.label(RichText::new("COLOUR").font(theme::caps()).color(c.text_faint));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for rgba in LIST_COLORS {
                    let (r, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
                    let p = ui.painter();
                    if self.color == rgba {
                        p.circle_stroke(r.center(), 19.0, Stroke::new(2.0, color(rgba)));
                        p.circle_filled(r.center(), 15.0, color(rgba));
                    } else {
                        p.circle_filled(r.center(), 20.0, color(rgba));
                    }
                    if response.hovered() {
                        p.circle_stroke(r.center(), 22.0, Stroke::new(1.5, c.text_muted));
                    }
                    if response.clicked() {
                        self.color = rgba;
                    }
                }
            });
            let named = !self.name.trim().is_empty();
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 46.0), Layout::left_to_right(Align::Center), |ui| {
                if edited && button(ui, c, crate::lang::t("Delete list"), None, ButtonKind::Text, true).clicked() {
                    out = Some(ListOut::Delete);
                }
                actions(ui, |ui| {
                    let label = if edited { crate::lang::t("Save") } else { crate::lang::t("Create") };
                    if button(ui, c, label, None, ButtonKind::Primary, named).clicked() || (enter && named) {
                        out = Some(ListOut::Save(self.name.clone(), self.color));
                    }
                    if button(ui, c, crate::lang::t("Cancel"), None, ButtonKind::Text, true).clicked() {
                        out = Some(ListOut::Close);
                    }
                });
            });
            out
        });
        if out.is_none() && outside {
            out = Some(ListOut::Close);
        }
        out
    }
}

/// crate::lang::t("Move to list"). Some(None): close; Some(Some(list)): move there.
pub fn move_dialog(ctx: &egui::Context, c: &Colors, tasks: &Tasks, picked: Option<&str>) -> Option<Option<Option<Id>>> {
    let (moved, outside) = dialog(ctx, "task-move", c, 360.0, 2.0, |ui| {
        heading(ui, c, crate::lang::t("Move to list"), theme::dialog_title());
        ui.add_space(8.0);
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| list_items(ui, c, tasks, picked)).inner
    });
    match moved {
        Some(list) => Some(Some(list)),
        None => outside.then_some(None),
    }
}

// ---- Task details --------------------------------------------------------------------------

/// Everything about one task, on a sheet at the right.
pub struct Sheet {
    pub task: Id,
    /// Typed here and written when not empty.
    title: String,
    subtitles: HashMap<Id, String>,
    new_sub: String,
    picker: Option<DuePicker>,
}

pub enum SheetOut {
    Stay,
    Close,
    Delete,
    OpenPage(Link),
}

impl Sheet {
    pub fn new(t: &Task) -> Sheet {
        Sheet { task: t.id.clone(), title: t.title.clone(), subtitles: HashMap::new(), new_sub: String::new(), picker: None }
    }

    pub fn show(&mut self, ctx: &egui::Context, c: &Colors, tasks: &mut Tasks, lib: &Library) -> SheetOut {
        let Some(mut t) = tasks.get(&self.task).cloned() else { return SheetOut::Close };
        let screen = ctx.content_rect();
        let width = 460.0_f32.min(screen.width());
        let area = egui::Modal::default_area(id("task-sheet")).anchor(Align2::RIGHT_TOP, Vec2::ZERO);
        let frame = Frame::new()
            .fill(c.card)
            .stroke(Stroke::new(1.0, c.outline))
            .corner_radius(egui::CornerRadius { nw: 26, sw: 26, ne: 0, se: 0 })
            .shadow(Shadow { offset: [-4, 0], blur: 24, spread: 0, color: Color32::from_black_alpha(110) });
        let backdrop = if c.dark { Color32::from_black_alpha(0xA0) } else { c.scrim };
        let mut out = SheetOut::Stay;
        let modal = egui::Modal::new(id("task-sheet-modal")).area(area).frame(frame).backdrop_color(backdrop).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(width - 2.0, screen.height() - 2.0), Sense::hover());
            let head = Rect::from_min_size(rect.min, vec2(rect.width(), 68.0));
            let y = head.center().y;
            if circle(ui, c, pos2(head.left() + 36.0, y), 26.0, t.done, "sheet").clicked() {
                tasks.set_done(&t.id, !t.done, Now::local());
            }
            text(ui.painter(), pos2(head.left() + 62.0, y), Align2::LEFT_CENTER, crate::lang::t("Task details"), theme::dialog_title(), c.text, 300.0);
            let close = Rect::from_center_size(pos2(head.right() - 38.0, y), Vec2::splat(44.0));
            if widgets::icon_button(ui, close, "close-sheet", c, sym::Close, 22.0, c.text_muted, c.field, crate::lang::t("Close")).clicked() {
                out = SheetOut::Close;
            }
            ui.painter().hline(rect.x_range(), head.bottom(), Stroke::new(1.0, c.outline));
            let foot = rect.bottom() - 80.0;
            ui.painter().hline(rect.x_range(), foot, Stroke::new(1.0, c.outline));

            let middle = Rect::from_min_max(pos2(rect.left(), head.bottom() + 1.0), pos2(rect.right(), foot));
            ui.scope_builder(UiBuilder::new().max_rect(middle), |ui| {
                egui::ScrollArea::vertical().id_salt(("sheet", &t.id)).auto_shrink(false).show(ui, |ui| {
                    Frame::new().inner_margin(egui::Margin::symmetric(24, 20)).show(ui, |ui| {
                        ui.set_width(middle.width() - 48.0);
                        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                        if let Some(link) = self.body(ui, c, tasks, lib, &t) {
                            out = SheetOut::OpenPage(link);
                        }
                    });
                });
            });

            // Delete, at the bottom right.
            let label = crate::lang::t("Delete task");
            let w = 20.0 + 28.0 + widgets::text_width(ui.painter(), label, theme::button()) + 20.0;
            let pill = Rect::from_min_size(pos2(rect.right() - 16.0 - w, foot + 16.0), vec2(w, 48.0));
            let delete = ui.interact(pill, id("delete-task"), Sense::click());
            let p = ui.painter();
            p.rect_filled(pill, 24.0, c.field);
            hover_veil(p, pill, 24.0, c, &delete);
            icon(p, pos2(pill.left() + 30.0, pill.center().y), sym::Delete, 20.0, c.danger, false);
            text(p, pos2(pill.left() + 48.0, pill.center().y), Align2::LEFT_CENTER, label, theme::button(), c.danger, w);
            if delete.clicked() {
                out = SheetOut::Delete;
            }
        });

        // The picker lies over the sheet.
        if let Some(picker) = &mut self.picker {
            match picker.show(ctx, c) {
                Some(Picked::Due(day, minute)) => {
                    tasks.edit(&self.task, |t| {
                        t.due_day = day;
                        t.due_minute = minute.filter(|_| day.is_some());
                        if day.is_none() {
                            t.repeat = Repeat::None;
                        }
                    });
                    self.picker = None;
                }
                Some(Picked::Cancel) => self.picker = None,
                None => {}
            }
        } else if matches!(out, SheetOut::Stay) && modal.should_close() {
            out = SheetOut::Close;
        }
        t = match tasks.get(&self.task) {
            Some(t) => t.clone(),
            None => return SheetOut::Close,
        };
        // Title and notes are saved as they are typed; an emptied title keeps the old one.
        let typed = self.title.trim();
        if !typed.is_empty() && typed != t.title {
            tasks.edit(&self.task, |t| t.title = typed.into());
        }
        out
    }

    fn body(&mut self, ui: &mut Ui, c: &Colors, tasks: &mut Tasks, lib: &Library, t: &Task) -> Option<Link> {
        let width = ui.available_width();
        let now = Now::local();

        let key = id(("sheet-title", &t.id));
        let (rect, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
        boxed(ui, c, rect, 16.0, key);
        plain_field(ui, rect.shrink2(vec2(18.0, 8.0)), key, c, &mut self.title, crate::lang::t("Title"), Weight::SemiBold.at(18.0), false);

        caps(ui, c, crate::lang::t("Notes"));
        let key = id(("sheet-notes", &t.id));
        let lines = t.notes.lines().count() + 1;
        let (rect, _) = ui.allocate_exact_size(vec2(width, (lines as f32 * 20.0 + 32.0).max(110.0)), Sense::hover());
        boxed(ui, c, rect, 16.0, key);
        let mut notes = t.notes.clone();
        plain_field(ui, rect.shrink2(vec2(18.0, 16.0)), key, c, &mut notes, crate::lang::t("Add notes"), Weight::Normal.at(15.0), true);
        if notes != t.notes {
            tasks.edit(&t.id, |t| t.notes = notes);
        }

        caps(ui, c, crate::lang::t("Schedule"));
        ui.horizontal_wrapped(|ui| match t.due_day {
            Some(day) => {
                let label = tasks::day_and_time(day, t.due_minute, now.day);
                let w = 14.0 + 26.0 + widgets::text_width(ui.painter(), &label, theme::label_strong()) + 8.0 + 32.0 + 6.0;
                let (rect, response) = ui.allocate_exact_size(vec2(w, 44.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(rect, 22.0, c.primary_soft);
                hover_veil(p, rect, 22.0, c, &response);
                icon(p, pos2(rect.left() + 23.0, rect.center().y), sym::CalendarToday, 18.0, c.on_primary_soft, false);
                let at = pos2(rect.left() + 40.0, rect.center().y);
                text(p, at, Align2::LEFT_CENTER, &label, theme::label_strong(), c.on_primary_soft, w);
                if response.clicked() {
                    self.picker = Some(DuePicker::new(t.due_day, t.due_minute));
                }
                let x = Rect::from_center_size(pos2(rect.right() - 22.0, rect.center().y), Vec2::splat(32.0));
                let tint = c.on_primary_soft;
                if widgets::icon_button(ui, x, "no-date", c, sym::Close, 18.0, tint, Color32::TRANSPARENT, crate::lang::t("Remove the date")).clicked() {
                    tasks.edit(&t.id, |t| (t.due_day, t.due_minute, t.repeat) = (None, None, Repeat::None));
                }
                if t.due_minute.is_none() && chip(ui, c, crate::lang::t("Pick time"), false, Some(sym::Schedule)).clicked() {
                    self.picker = Some(DuePicker::new(t.due_day, t.due_minute));
                }
            }
            None => {
                if chip(ui, c, crate::lang::t("Pick date"), false, Some(sym::CalendarToday)).clicked() {
                    self.picker = Some(DuePicker::new(None, None));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for r in Repeat::ALL {
                let on = t.repeat == r;
                if chip(ui, c, r.label(), on, (on && r != Repeat::None).then_some(sym::Repeat)).clicked() {
                    tasks.edit(&t.id, |t| {
                        t.repeat = r;
                        t.due_day = t.due_day.or((r != Repeat::None).then_some(now.day));
                    });
                }
            }
        });

        caps(ui, c, crate::lang::t("List"));
        let pill = list_pill(ui, c, tasks, t.list_id.as_deref(), 46.0, false);
        menu(&pill, c, 240.0, |ui| {
            if let Some(list) = list_items(ui, c, tasks, t.list_id.as_deref()) {
                tasks.edit(&t.id, |t| t.list_id = list);
            }
        });

        let count = if t.subtasks.is_empty() { crate::lang::t("Subtasks").into() } else { format!("Subtasks ({}/{})", t.subtasks_done(), t.subtasks.len()) };
        caps(ui, c, &count);
        self.subtasks(ui, c, tasks, t);

        let link = t.link.as_ref()?;
        let label = link_label(lib, t)?;
        caps(ui, c, crate::lang::t("Linked page"));
        let (rect, _) = ui.allocate_exact_size(vec2(width, 60.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 16.0, c.field);
        let y = rect.center().y;
        icon(p, pos2(rect.left() + 27.0, y), sym::Description, 22.0, c.primary, false);
        let w = 16.0 + widgets::text_width(p, crate::lang::t("Open page"), theme::button()) + 24.0 + 16.0;
        let open = Rect::from_min_size(pos2(rect.right() - 10.0 - w, y - 20.0), vec2(w, 40.0));
        text(p, pos2(rect.left() + 50.0, y), Align2::LEFT_CENTER, &label, theme::label(), c.text, open.left() - rect.left() - 62.0);
        let response = ui.interact(open, id("open-page"), Sense::click());
        let p = ui.painter();
        p.rect_filled(open, 20.0, c.primary_soft);
        hover_veil(p, open, 20.0, c, &response);
        text(p, pos2(open.left() + 16.0, y), Align2::LEFT_CENTER, crate::lang::t("Open page"), theme::button(), c.on_primary_soft, w);
        icon(p, pos2(open.right() - 23.0, y), sym::ArrowForward, 18.0, c.on_primary_soft, false);
        response.clicked().then(|| link.clone())
    }

    fn subtasks(&mut self, ui: &mut Ui, c: &Colors, tasks: &mut Tasks, t: &Task) {
        let width = ui.available_width();
        for sub in &t.subtasks {
            let (rect, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
            let key = id(("subtask", &sub.id));
            boxed(ui, c, rect, 14.0, key);
            let y = rect.center().y;
            if circle(ui, c, pos2(rect.left() + 22.0, y), 22.0, sub.done, &sub.id).clicked() {
                tasks.edit(&t.id, |t| t.subtasks.iter_mut().filter(|s| s.id == sub.id).for_each(|s| s.done = !s.done));
            }
            let value = self.subtitles.entry(sub.id.clone()).or_insert_with(|| sub.title.clone());
            let line = Rect::from_min_max(pos2(rect.left() + 46.0, rect.top()), pos2(rect.right() - 44.0, rect.bottom()));
            plain_field(ui, line, key, c, value, crate::lang::t("Subtask"), theme::label(), false);
            if !value.trim().is_empty() && value.trim() != sub.title {
                let title = value.trim().to_owned();
                tasks.edit(&t.id, |t| t.subtasks.iter_mut().filter(|s| s.id == sub.id).for_each(|s| s.title = title.clone()));
            }
            if sub.done {
                let w = widgets::text_width(ui.painter(), value, theme::label()).min(line.width());
                ui.painter().hline(line.left()..=line.left() + w, y, Stroke::new(1.0, c.text_muted));
            }
            let x = Rect::from_center_size(pos2(rect.right() - 22.0, y), Vec2::splat(36.0));
            let tint = c.text_muted;
            if widgets::icon_button(ui, x, ("remove-sub", &sub.id), c, sym::Close, 18.0, tint, Color32::TRANSPARENT, crate::lang::t("Remove subtask")).clicked() {
                tasks.edit(&t.id, |t| t.subtasks.retain(|s| s.id != sub.id));
            }
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
        let key = id(("new-subtask", &t.id));
        boxed(ui, c, rect, 14.0, key);
        icon(ui.painter(), pos2(rect.left() + 26.0, rect.center().y), sym::Add, 20.0, c.primary, false);
        let line = Rect::from_min_max(pos2(rect.left() + 48.0, rect.top()), pos2(rect.right() - 16.0, rect.bottom()));
        let field = plain_field(ui, line, key, c, &mut self.new_sub, crate::lang::t("Add subtask"), theme::label(), false);
        if entered(ui, &field) && !self.new_sub.trim().is_empty() {
            let sub = Subtask { id: crate::model::new_id(), title: self.new_sub.trim().into(), done: false };
            tasks.edit(&t.id, |t| t.subtasks.push(sub));
            self.new_sub.clear();
            field.request_focus();
        }
    }
}

fn caps(ui: &mut Ui, c: &Colors, label: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(label.to_uppercase()).font(theme::caps()).color(c.text_faint));
}

// ---- Reminders -----------------------------------------------------------------------------

/// Banners for tasks whose time comes while the app runs. Silent, and gone when the app closes.
pub struct Reminders {
    since: Now,
    showing: Vec<Id>,
}

impl Default for Reminders {
    fn default() -> Self {
        Reminders { since: Now::local(), showing: vec![] }
    }
}

impl Reminders {
    /// Returns a task whose banner was clicked.
    pub fn show(&mut self, ctx: &egui::Context, c: &Colors, tasks: &mut Tasks, lib: &Library) -> Option<Id> {
        let now = Now::local();
        if now > self.since {
            for due in tasks.due_between(self.since, now) {
                self.showing.retain(|id| *id != due);
                self.showing.push(due);
            }
        }
        // A clock set back must not repeat what was shown.
        self.since = self.since.max(now);
        ctx.request_repaint_after(std::time::Duration::from_secs(5));
        self.showing.retain(|id| tasks.get(id).is_some_and(|t| !t.done && t.due_minute.is_some()));
        let mut open = None;
        let mut gone = None;
        let mut done = None;
        let screen = ctx.content_rect();
        for (i, task) in self.showing.iter().rev().take(3).enumerate() {
            let Some(t) = tasks.get(task) else { continue };
            let mut line = t.due_minute.map_or(crate::lang::t("Due today").into(), tasks::clock);
            if let Some(label) = link_label(lib, t) {
                line = format!("{line} · {label}");
            }
            let at = pos2(screen.center().x, screen.top() + 64.0 + i as f32 * 76.0);
            Area::new(id(("reminder", task))).order(Order::Foreground).pivot(Align2::CENTER_TOP).fixed_pos(at).show(ctx, |ui| {
                let (rect, body) = ui.allocate_exact_size(vec2(440.0, 68.0), Sense::click());
                let p = ui.painter();
                widgets::shadow(p, rect, 18.0, 20, Color32::from_black_alpha(110));
                p.rect(rect, 18.0, c.card, Stroke::new(1.5, c.primary), StrokeKind::Inside);
                hover_veil(p, rect, 18.0, c, &body);
                let y = rect.center().y;
                icon(p, pos2(rect.left() + 28.0, y), sym::Alarm, 24.0, c.primary, true);
                text(p, pos2(rect.left() + 52.0, y - 10.0), Align2::LEFT_CENTER, &t.title, theme::label_strong(), c.text, 230.0);
                text(p, pos2(rect.left() + 52.0, y + 11.0), Align2::LEFT_CENTER, &line, theme::meta(), c.text_muted, 230.0);
                let area = Rect::from_min_max(pos2(rect.left() + 290.0, rect.top() + 11.0), pos2(rect.right() - 8.0, rect.bottom() - 11.0));
                let mut end = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
                end.spacing_mut().item_spacing.x = 0.0;
                let (r, _) = end.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                if widgets::icon_button(&end, r, ("dismiss", task), c, sym::Close, 20.0, c.text_muted, Color32::TRANSPARENT, crate::lang::t("Close")).clicked() {
                    gone = Some(task.clone());
                }
                if button(&mut end, c, crate::lang::t("Mark done"), None, ButtonKind::Text, true).clicked() {
                    done = Some(task.clone());
                }
                if body.clicked() {
                    open = Some(task.clone());
                }
            });
        }
        if let Some(task) = &done {
            tasks.set_done(task, true, now);
        }
        for task in [done, gone, open.clone()].into_iter().flatten() {
            self.showing.retain(|id| *id != task);
        }
        open
    }

    /// For pictures: show the banner of a task right away.
    #[cfg(debug_assertions)]
    pub fn preview(&mut self, task: Id) {
        self.showing.push(task);
    }
}
