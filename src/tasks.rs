//! The to-do list (model/Tasks.kt, storage/TaskStore.kt, tasks/TaskFormat.kt), kept in
//! `<data>/tasks.json`. Days are counted from 1970-01-01 on the local calendar; every question
//! about "now" takes a [`Now`], so it can be asked about any moment.

use crate::ink::Rgba;
use crate::library_ui::time::{self, date, days};
use crate::model::{Id, Notebook, new_id, now_ms};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

/// A moment on the local calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Now {
    pub day: i64,
    pub minute: u32,
}

impl Now {
    pub fn local() -> Now {
        let (day, minute) = time::local_now_parts();
        Now { day, minute }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Repeat {
    #[default]
    None,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
}

/// 0 = Monday.
pub fn weekday(day: i64) -> usize {
    // 1970-01-01 was a Thursday.
    (day + 3).rem_euclid(7) as usize
}

/// The same day `months` later, or the month's last one if it is shorter.
fn add_months(day: i64, months: i64) -> i64 {
    let (y, m, d) = date(day);
    let total = y * 12 + (m - 1) + months;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    days(y, m, d.min(month_length(y, m)))
}

pub fn month_length(year: i64, month: i64) -> i64 {
    let next = if month == 12 { days(year + 1, 1, 1) } else { days(year, month + 1, 1) };
    next - days(year, month, 1)
}

impl Repeat {
    pub const ALL: [Repeat; 6] = [Repeat::None, Repeat::Daily, Repeat::Weekdays, Repeat::Weekly, Repeat::Monthly, Repeat::Yearly];

    pub fn label(self) -> &'static str {
        match self {
            Repeat::None => "None",
            Repeat::Daily => crate::lang::t("Daily"),
            Repeat::Weekdays => "Weekdays",
            Repeat::Weekly => crate::lang::t("Weekly"),
            Repeat::Monthly => crate::lang::t("Monthly"),
            Repeat::Yearly => "Yearly",
        }
    }

    /// The next due day after `from`.
    pub fn next(self, from: i64) -> i64 {
        match self {
            Repeat::None => from,
            Repeat::Daily => from + 1,
            Repeat::Weekdays => (from + 1..).find(|d| weekday(*d) < 5).unwrap_or(from + 1),
            Repeat::Weekly => from + 7,
            Repeat::Monthly => add_months(from, 1),
            Repeat::Yearly => add_months(from, 12),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Subtask {
    pub id: Id,
    pub title: String,
    pub done: bool,
}

/// Where a task came from: a notebook and one of its pages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Link {
    pub notebook_id: Id,
    #[serde(rename = "region", skip_serializing_if = "Option::is_none")]
    pub page_id: Option<Id>,
    /// The page's number when last seen (from 1; 0 = a canvas), for the label.
    #[serde(rename = "page")]
    pub page_number: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Task {
    pub id: Id,
    pub title: String,
    pub notes: String,
    pub done: bool,
    pub due_day: Option<i64>,
    /// Minutes after midnight; only with a date.
    pub due_minute: Option<u32>,
    pub repeat: Repeat,
    /// A list of the user's own; None = Inbox.
    pub list_id: Option<Id>,
    pub subtasks: Vec<Subtask>,
    pub link: Option<Link>,
    /// Order in the lists, smaller first.
    pub position: f64,
    pub created_at: u64,
    pub updated_at: u64,
    pub done_at: u64,
}

impl Task {
    pub fn overdue(&self, now: Now) -> bool {
        let Some(day) = self.due_day else { return false };
        !self.done && (day < now.day || (day == now.day && self.due_minute.is_some_and(|m| now.minute >= m)))
    }

    pub fn subtasks_done(&self) -> usize {
        self.subtasks.iter().filter(|s| s.done).count()
    }
}

/// A list of the user's own ("Exams").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct List {
    pub id: Id,
    pub name: String,
    pub color: Rgba,
    pub position: f64,
    pub updated_at: u64,
}

/// The places of the Tasks page: the smart lists and the user's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum View {
    Inbox,
    Today,
    Upcoming,
    Completed,
    List(Id),
}

/// Every task and list. `changed` is set by every edit; the app then writes the file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tasks {
    pub tasks: Vec<Task>,
    pub lists: Vec<List>,
    #[serde(skip)]
    pub changed: bool,
}

/// What a new task starts with.
#[derive(Default)]
pub struct NewTask {
    pub title: String,
    pub due_day: Option<i64>,
    pub due_minute: Option<u32>,
    pub list_id: Option<Id>,
    pub link: Option<Link>,
}

impl Tasks {
    pub fn get(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn list(&self, id: Option<&str>) -> Option<&List> {
        id.and_then(|id| self.lists.iter().find(|l| l.id == id))
    }

    pub fn sorted_lists(&self) -> Vec<&List> {
        let mut lists: Vec<&List> = self.lists.iter().collect();
        lists.sort_by(|a, b| a.position.total_cmp(&b.position).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        lists
    }

    pub fn open_count(&self) -> usize {
        self.tasks.iter().filter(|t| !t.done).count()
    }

    pub fn title(&self, view: &View) -> &str {
        match view {
            View::Inbox => crate::lang::t("Inbox"),
            View::Today => crate::lang::t("Today"),
            View::Upcoming => crate::lang::t("Upcoming"),
            View::Completed => crate::lang::t("Completed"),
            View::List(id) => self.list(Some(id)).map_or(crate::lang::t("List"), |l| &l.name),
        }
    }

    /// The open tasks of a view in order, and its finished ones, newest first.
    pub fn in_view(&self, view: &View, now: Now) -> (Vec<&Task>, Vec<&Task>) {
        let open = self.tasks.iter().filter(|t| !t.done);
        let finished = self.tasks.iter().filter(|t| t.done);
        let (mut open, mut finished): (Vec<&Task>, Vec<&Task>) = match view {
            View::Inbox => (open.filter(|t| t.list_id.is_none()).collect(), finished.filter(|t| t.list_id.is_none()).collect()),
            View::Today => (
                open.filter(|t| t.due_day.is_some_and(|d| d <= now.day)).collect(),
                finished.filter(|t| time::local_day(t.done_at) == now.day).collect(),
            ),
            View::Upcoming => (open.filter(|t| t.due_day.is_some_and(|d| d > now.day)).collect(), vec![]),
            View::Completed => (vec![], finished.collect()),
            View::List(id) => {
                let mine = |t: &&Task| t.list_id.as_ref() == Some(id);
                (open.filter(mine).collect(), finished.filter(mine).collect())
            }
        };
        match view {
            View::Today | View::Upcoming => sort_by_due(&mut open),
            _ => open.sort_by(|a, b| a.position.total_cmp(&b.position).then(a.created_at.cmp(&b.created_at))),
        }
        finished.sort_by_key(|t| Reverse(t.done_at));
        (open, finished)
    }

    pub fn count(&self, view: &View, now: Now) -> usize {
        match view {
            View::Completed => self.tasks.iter().filter(|t| t.done).count(),
            _ => self.in_view(view, now).0.len(),
        }
    }

    /// Puts a task above the others.
    pub fn add(&mut self, new: NewTask) -> Id {
        let id = new_id();
        let first = self.tasks.iter().map(|t| t.position).fold(0.0, f64::min);
        let now = now_ms();
        self.tasks.push(Task {
            id: id.clone(),
            title: new.title.trim().into(),
            due_day: new.due_day,
            due_minute: new.due_minute.filter(|_| new.due_day.is_some()),
            list_id: new.list_id,
            link: new.link,
            position: first - 1.0,
            created_at: now,
            updated_at: now,
            ..Default::default()
        });
        self.changed = true;
        id
    }

    pub fn edit(&mut self, id: &str, change: impl FnOnce(&mut Task)) {
        let Some(task) = self.tasks.iter_mut().find(|t| t.id == id) else { return };
        let before = task.clone();
        change(task);
        if *task != before {
            task.updated_at = now_ms();
            self.changed = true;
        }
    }

    /// Ticks or unticks a task. A repeating one isn't finished: it moves to its next date and
    /// its subtasks start over.
    pub fn set_done(&mut self, id: &str, done: bool, now: Now) {
        self.edit(id, |t| match t.due_day {
            Some(due) if done && t.repeat != Repeat::None => {
                let mut next = t.repeat.next(due);
                // An old repeating task lands on its next real date.
                while next < now.day {
                    next = t.repeat.next(next);
                }
                t.due_day = Some(next);
                t.subtasks.iter_mut().for_each(|s| s.done = false);
            }
            _ => {
                t.done = done;
                t.done_at = if done { now_ms() } else { 0 };
            }
        });
    }

    /// Takes a task out and returns it, for Undo.
    pub fn delete(&mut self, id: &str) -> Option<Task> {
        let at = self.tasks.iter().position(|t| t.id == id)?;
        self.changed = true;
        Some(self.tasks.remove(at))
    }

    pub fn restore(&mut self, task: Task) {
        self.tasks.retain(|t| t.id != task.id);
        self.tasks.push(task);
        self.changed = true;
    }

    pub fn duplicate(&mut self, id: &str) {
        let Some(mut copy) = self.get(id).cloned() else { return };
        copy.id = new_id();
        copy.done = false;
        copy.done_at = 0;
        copy.position += 0.5;
        copy.created_at = now_ms();
        copy.updated_at = copy.created_at;
        copy.subtasks.iter_mut().for_each(|s| s.id = new_id());
        self.tasks.push(copy);
        self.changed = true;
    }

    /// Removes the finished tasks among `ids`.
    pub fn clear_completed(&mut self, ids: &[Id]) {
        self.tasks.retain(|t| !(t.done && ids.contains(&t.id)));
        self.changed = true;
    }

    /// Puts the tasks shown as `ids` in that order; the others keep theirs.
    pub fn reorder(&mut self, ids: &[Id]) {
        let base = ids.iter().filter_map(|id| self.get(id)).map(|t| t.position).fold(f64::INFINITY, f64::min);
        for (i, id) in ids.iter().enumerate() {
            self.edit(id, |t| t.position = base + i as f64);
        }
    }

    pub fn add_list(&mut self, name: &str, color: Rgba) -> Id {
        let id = new_id();
        let last = self.lists.iter().map(|l| l.position).fold(0.0, f64::max);
        self.lists.push(List { id: id.clone(), name: name.trim().into(), color, position: last + 1.0, updated_at: now_ms() });
        self.changed = true;
        id
    }

    pub fn edit_list(&mut self, id: &str, name: &str, color: Rgba) {
        if let Some(l) = self.lists.iter_mut().find(|l| l.id == id) {
            (l.name, l.color, l.updated_at) = (name.trim().into(), color, now_ms());
            self.changed = true;
        }
    }

    /// Deletes a list; its tasks move to Inbox.
    pub fn delete_list(&mut self, id: &str) {
        self.lists.retain(|l| l.id != id);
        for t in self.tasks.iter_mut().filter(|t| t.list_id.as_deref() == Some(id)) {
            t.list_id = None;
            t.updated_at = now_ms();
        }
        self.changed = true;
    }

    /// Brings the page numbers of a notebook's links up to date.
    pub fn refresh_page_numbers(&mut self, book: &Notebook) {
        for t in &mut self.tasks {
            let Some(link) = t.link.as_mut().filter(|l| l.notebook_id == book.id) else { continue };
            let Some(at) = book.pages.iter().position(|p| Some(&p.id) == link.page_id.as_ref()) else { continue };
            if link.page_number != at + 1 {
                link.page_number = at + 1;
                self.changed = true;
            }
        }
    }

    /// Open tasks whose time came after `since` and no later than `now`, earliest first.
    pub fn due_between(&self, since: Now, now: Now) -> Vec<Id> {
        let mut due: Vec<(Now, Id)> = self
            .tasks
            .iter()
            .filter(|t| !t.done)
            .filter_map(|t| Some((Now { day: t.due_day?, minute: t.due_minute? }, t.id.clone())))
            .filter(|(at, _)| *at > since && *at <= now)
            .collect();
        due.sort();
        due.into_iter().map(|d| d.1).collect()
    }
}

pub fn sort_by_due(list: &mut [&Task]) {
    list.sort_by(|a, b| {
        let key = |t: &Task| (t.due_day.unwrap_or(i64::MAX), t.due_minute.unwrap_or(u32::MAX));
        key(a).cmp(&key(b)).then(a.position.total_cmp(&b.position))
    });
}

// ---- Words -------------------------------------------------------------------------------------

pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// "6:00 pm" or "18:00", as Windows is set.
pub fn clock(minute: u32) -> String {
    clock_as(minute, time::uses_24_hours())
}

fn clock_as(minute: u32, h24: bool) -> String {
    let (h, m) = (minute / 60, minute % 60);
    if h24 {
        format!("{h:02}:{m:02}")
    } else {
        format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "am" } else { "pm" })
    }
}

/// "Today", "Tomorrow", "Yesterday", "Friday" (within a week), "12 Dec" or "12 Dec 2027".
pub fn day_name(day: i64, today: i64) -> String {
    match day - today {
        0 => crate::lang::t("Today").into(),
        1 => crate::lang::t("Tomorrow").into(),
        -1 => crate::lang::t("Yesterday").into(),
        2..=6 => crate::lang::t(WEEKDAYS[weekday(day)]).into(),
        _ => {
            let (year, month, d) = date(day);
            let month = &MONTHS[month as usize - 1][..3];
            if year == date(today).0 { format!("{d} {month}") } else { format!("{d} {month} {year}") }
        }
    }
}

/// "Today · 6:00 pm".
pub fn day_and_time(day: i64, minute: Option<u32>, today: i64) -> String {
    let mut s = day_name(day, today);
    if let Some(m) = minute {
        s = format!("{s} · {}", clock(m));
    }
    s
}

/// The due line of a task, with "Overdue" for an earlier day.
pub fn due_text(t: &Task, now: Now) -> Option<String> {
    let day = t.due_day?;
    let s = day_and_time(day, t.due_minute, now.day);
    Some(if day < now.day && !t.done { format!("{s} · Overdue") } else { s })
}

/// "Physics notes · p. 12", "Calculus · Canvas", or the title alone.
pub fn link_label(title: &str, link: &Link) -> String {
    match page_label(link) {
        Some(page) => format!("{title} · {page}"),
        None => title.into(),
    }
}

/// Inside its notebook: "p. 12" or "Canvas".
pub fn page_label(link: &Link) -> Option<String> {
    link.page_id.as_ref()?;
    Some(if link.page_number > 0 { format!("p. {}", link.page_number) } else { crate::lang::t("Canvas").into() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;

    fn at(day: i64, hour: u32, minute: u32) -> Now {
        Now { day, minute: hour * 60 + minute }
    }

    fn day(y: i64, m: i64, d: i64) -> i64 {
        days(y, m, d)
    }

    fn add(tasks: &mut Tasks, title: &str, due_day: Option<i64>, due_minute: Option<u32>) -> Id {
        tasks.add(NewTask { title: title.into(), due_day, due_minute, ..Default::default() })
    }

    #[test]
    fn repeats_find_the_next_date() {
        let fri = day(2027, 1, 1);
        assert_eq!(weekday(fri), 4);
        assert_eq!(Repeat::Daily.next(fri), fri + 1);
        assert_eq!(Repeat::Weekdays.next(fri), day(2027, 1, 4));
        assert_eq!(Repeat::Weekly.next(fri), day(2027, 1, 8));
        assert_eq!(Repeat::Monthly.next(day(2027, 1, 31)), day(2027, 2, 28));
        assert_eq!(Repeat::Monthly.next(day(2026, 12, 15)), day(2027, 1, 15));
        assert_eq!(Repeat::Yearly.next(day(2028, 2, 29)), day(2029, 2, 28));
    }

    #[test]
    fn a_repeating_task_moves_on_instead_of_finishing() {
        let mut tasks = Tasks::default();
        let today = day(2027, 1, 20);
        let id = add(&mut tasks, "Water the plants", Some(day(2027, 1, 1)), None);
        tasks.edit(&id, |t| {
            t.repeat = Repeat::Weekly;
            t.subtasks.push(Subtask { id: "s".into(), title: "balcony".into(), done: true });
        });
        tasks.set_done(&id, true, at(today, 9, 0));
        let t = tasks.get(&id).unwrap();
        assert_eq!((t.done, t.due_day, t.subtasks[0].done), (false, Some(day(2027, 1, 22)), false));
    }

    #[test]
    fn due_groups_change_at_midnight() {
        let mut tasks = Tasks::default();
        let d = day(2026, 12, 31);
        let late = add(&mut tasks, "late", Some(d), Some(23 * 60 + 59));
        let next = add(&mut tasks, "next", Some(d + 1), Some(0));
        let whole = add(&mut tasks, "whole day", Some(d), None);
        let ids = |v: Vec<&Task>| v.iter().map(|t| t.id.clone()).collect::<Vec<_>>();

        let before = at(d, 23, 58);
        assert_eq!(ids(tasks.in_view(&View::Today, before).0), [late.clone(), whole.clone()]);
        assert_eq!(ids(tasks.in_view(&View::Upcoming, before).0), [next.clone()]);
        assert!(!tasks.get(&late).unwrap().overdue(before));
        assert!(tasks.get(&late).unwrap().overdue(at(d, 23, 59)));
        assert!(!tasks.get(&whole).unwrap().overdue(at(d, 23, 59)));

        let after = at(d + 1, 0, 0);
        assert_eq!(ids(tasks.in_view(&View::Today, after).0), [late.clone(), whole.clone(), next.clone()]);
        assert!(tasks.in_view(&View::Upcoming, after).0.is_empty());
        assert!(tasks.get(&whole).unwrap().overdue(after));
        assert_eq!(due_text(tasks.get(&whole).unwrap(), after).as_deref(), Some("Yesterday · Overdue"));
    }

    #[test]
    fn reminders_fire_once_and_only_with_a_time() {
        let mut tasks = Tasks::default();
        let d = day(2027, 1, 1);
        let timed = add(&mut tasks, "timed", Some(d), Some(0));
        add(&mut tasks, "no time", Some(d), None);
        assert!(tasks.due_between(at(d - 1, 23, 58), at(d - 1, 23, 59)).is_empty());
        assert_eq!(tasks.due_between(at(d - 1, 23, 59), at(d, 0, 0)), [timed.clone()]);
        assert!(tasks.due_between(at(d, 0, 0), at(d, 0, 1)).is_empty());
        tasks.set_done(&timed, true, at(d, 0, 1));
        assert!(tasks.due_between(at(d - 1, 0, 0), at(d, 1, 0)).is_empty());
    }

    #[test]
    fn days_and_times_read_like_openink() {
        let today = day(2026, 12, 31);
        assert_eq!(day_name(today + 1, today), crate::lang::t("Tomorrow"));
        assert_eq!(day_name(today + 2, today), "Saturday");
        assert_eq!(day_name(day(2026, 12, 3), today), "3 Dec");
        assert_eq!(day_name(day(2027, 3, 3), today), "3 Mar 2027");
        assert_eq!(clock_as(18 * 60, false), "6:00 pm");
        assert_eq!(clock_as(5, false), "12:05 am");
        assert_eq!(clock_as(5, true), "00:05");
    }

    #[test]
    fn tasks_are_saved_and_read_back() {
        let root = std::env::temp_dir().join(format!("openink-tasks-{}", new_id()));
        let store = Store::new(root.clone()).unwrap();
        let mut tasks = Tasks::default();
        let list = tasks.add_list("Exams", [1, 2, 3, 255]);
        let link = Link { notebook_id: "nb".into(), page_id: Some("p2".into()), page_number: 2 };
        let id = tasks.add(NewTask { title: " Revise ".into(), due_day: Some(20000), due_minute: Some(1080), list_id: Some(list), link: Some(link) });
        tasks.edit(&id, |t| {
            t.notes = "chapter 3".into();
            t.repeat = Repeat::Monthly;
        });
        store.save("tasks.json", &tasks).unwrap();
        let mut back: Tasks = store.load("tasks.json");
        tasks.changed = false;
        assert_eq!(back, tasks);
        assert_eq!(back.get(&id).unwrap().title, "Revise");
        let text = std::fs::read_to_string(root.join("tasks.json")).unwrap();
        assert!(text.contains("\"dueDay\"") && text.contains("\"MONTHLY\"") && text.contains("\"region\""));
        let gone = back.delete(&id).unwrap();
        assert!(back.get(&id).is_none());
        back.restore(gone);
        assert_eq!(back.get(&id), tasks.get(&id));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn deleting_a_list_and_reordering_keep_the_tasks() {
        let mut tasks = Tasks::default();
        let list = tasks.add_list(crate::lang::t("Home"), [0; 4]);
        let a = tasks.add(NewTask { title: "a".into(), list_id: Some(list.clone()), ..Default::default() });
        let b = add(&mut tasks, "b", None, None);
        tasks.delete_list(&list);
        tasks.reorder(&[a.clone(), b.clone()]);
        let (open, _) = tasks.in_view(&View::Inbox, at(0, 0, 0));
        assert_eq!(open.iter().map(|t| &t.id).collect::<Vec<_>>(), [&a, &b]);
    }
}
