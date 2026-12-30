//! The editor's Tasks panel (ui/TasksPanel.kt): this notebook's tasks or all of them, and an add
//! field that links new tasks to the page on screen.

use super::{BAR_SPAN, EditorUi};
use crate::canvas::Canvas;
use crate::library_ui::widgets::{self, hover_veil};
use crate::model::Kind;
use crate::tasks::{self, Link, NewTask, Now, Task, Tasks};
use crate::tasks_ui::{self, RowAct, RowLook, Sheet, SheetOut, Undo};
use crate::theme::{self, Colors, Weight, icon, text};
use crate::{Action, Cx, sym};
use eframe::egui::{self, Area, Id as UiId, Order, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};

const WIDTH: f32 = 400.0;

#[derive(Default)]
pub struct Panel {
    all: bool,
    text: String,
    show_done: bool,
    pub sheet: Option<Sheet>,
    moving: Option<String>,
    undo: Undo,
}

impl EditorUi {
    pub(super) fn tasks_panel(&mut self, ctx: &egui::Context, window: Rect, canvas: &mut Canvas, cx: &mut Cx, action: &mut Option<Action>) {
        let Some(panel) = &mut self.tasks else { return };
        let c = cx.colors;
        let settings_open = !canvas.view_only && !cx.settings.tool_bar_closed;
        let top = window.top() + 6.0 + BAR_SPAN + if settings_open { BAR_SPAN } else { 0.0 };
        let width = WIDTH.min(window.width() - 24.0);
        let rect = Rect::from_min_max(pos2(window.right() - 12.0 - width, top), window.max - vec2(12.0, 12.0));
        let book = canvas.book.id.clone();
        let here = canvas.current_page();
        let mut close = false;
        let mut jump = None;
        Area::new(UiId::unique("tasks-panel")).order(Order::Middle).movable(false).fixed_pos(rect.min).show(ctx, |ui| {
            // Takes the clicks and the wheel, so the paper behind gets none.
            let (_, _) = ui.allocate_exact_size(rect.size(), Sense::click_and_drag());
            let p = ui.painter();
            widgets::shadow(p, rect, 26.0, 20, egui::Color32::from_black_alpha(90));
            p.rect(rect, 26.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);

            let title = cx.library.notebook(&book).map_or_else(|| "this notebook".to_owned(), |n| n.title.clone());
            let mine = |t: &&Task| panel.all || t.link.as_ref().is_some_and(|l| l.notebook_id == book);
            let y = rect.top() + 34.0;
            let tile = Rect::from_center_size(pos2(rect.left() + 38.0, y), Vec2::splat(40.0));
            ui.painter().rect_filled(tile, 12.0, c.primary_soft);
            icon(ui.painter(), tile.center(), sym::Checklist, 22.0, c.on_primary_soft, false);
            let drawn = text(ui.painter(), pos2(tile.right() + 12.0, y), egui::Align2::LEFT_CENTER, crate::lang::t("Tasks"), Weight::DisplaySemiBold.at(19.8), c.text, 160.0);
            let open = cx.tasks.tasks.iter().filter(mine).filter(|t| !t.done).count();
            if open > 0 {
                let at = pos2(drawn.right() + 12.0, y + 1.0);
                text(ui.painter(), at, egui::Align2::LEFT_CENTER, &open.to_string(), theme::count(), c.text_faint, 40.0);
            }
            let x = Rect::from_center_size(pos2(rect.right() - 32.0, y), Vec2::splat(40.0));
            close = widgets::icon_button(ui, x, "close-tasks", &c, sym::Close, 22.0, c.text_muted, c.field, crate::lang::t("Close")).clicked();
            ui.painter().hline(rect.x_range(), rect.top() + 66.0, Stroke::new(1.0, c.outline));

            let body = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top() + 67.0), rect.max - vec2(16.0, 8.0));
            ui.scope_builder(UiBuilder::new().id_salt("panel-body").max_rect(body), |ui| {
                ui.set_clip_rect(body);
                egui::ScrollArea::vertical().id_salt("panel-tasks").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 12.0);
                    ui.set_width(body.width());
                    ui.add_space(4.0);
                    let places = [(None, crate::lang::t("This notebook")), (None, crate::lang::t("All tasks"))];
                    if let Some(i) = widgets::segmented(ui, &c, 46.0, &places, usize::from(panel.all)) {
                        panel.all = i == 1;
                    }
                    let link = (canvas.book.kind == Kind::Pages)
                        .then(|| Link { notebook_id: book.clone(), page_id: Some(canvas.book.pages[here].id.clone()), page_number: here + 1 })
                        .unwrap_or_else(|| Link { notebook_id: book.clone(), ..Default::default() });
                    panel.add_field(ui, &c, cx.tasks, &title, link);
                    jump = panel.list(ui, cx, &book);
                });
            });
            panel.undo.show(ui.ctx(), &c, cx.tasks, pos2(rect.center().x, rect.bottom() - 16.0), rect.width() - 40.0);
        });

        if let Some(sheet) = &mut panel.sheet {
            match sheet.show(ctx, &c, cx.tasks, cx.library) {
                SheetOut::Stay => {}
                SheetOut::Close => panel.sheet = None,
                SheetOut::Delete => {
                    panel.undo.delete(ctx, cx.tasks, &sheet.task);
                    panel.sheet = None;
                }
                SheetOut::OpenPage(link) => {
                    jump = Some(link);
                    panel.sheet = None;
                }
            }
        }
        if let Some(task) = panel.moving.clone() {
            let picked = cx.tasks.get(&task).and_then(|t| t.list_id.clone());
            if let Some(moved) = tasks_ui::move_dialog(ctx, &c, cx.tasks, picked.as_deref()) {
                if let Some(list) = moved {
                    cx.tasks.edit(&task, |t| t.list_id = list);
                }
                panel.moving = None;
            }
        }
        if close {
            self.tasks = None;
        }
        if let Some(link) = jump {
            if link.notebook_id == book {
                let found = canvas.book.pages.iter().position(|p| Some(&p.id) == link.page_id.as_ref());
                if let Some(page) = found {
                    canvas.go_to_page(page);
                }
            } else if cx.library.notebook(&link.notebook_id).is_some() {
                *action = Some(Action::OpenAt(link));
            }
        }
    }
}

impl Panel {
    fn add_field(&mut self, ui: &mut Ui, c: &Colors, tasks: &mut Tasks, title: &str, link: Link) {
        let (rect, whole) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
        let key = UiId::unique("panel-add");
        let focused = ui.memory(|m| m.has_focus(key));
        let p = ui.painter();
        p.rect_filled(rect, 16.0, c.field);
        hover_veil(p, rect, 16.0, c, &whole);
        p.rect_stroke(rect, 16.0, Stroke::new(1.0, if focused { c.primary } else { c.outline }), StrokeKind::Inside);
        let line = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top()), pos2(rect.right() - 50.0, rect.bottom()));
        let hint = format!("Add a task for {title}…");
        let room = widgets::text_width(ui.painter(), &hint, theme::label()) > line.width();
        let hint = if room { crate::lang::t("Add a task…").to_owned() } else { hint };
        let field = tasks_ui::plain_field(ui, line, key, c, &mut self.text, &hint, theme::label(), false);
        if whole.clicked() {
            field.request_focus();
        }
        let ready = !self.text.trim().is_empty();
        let centre = pos2(rect.right() - 25.0, rect.center().y);
        let button = ui.interact(Rect::from_center_size(centre, Vec2::splat(38.0)), UiId::unique("panel-add-button"), Sense::click());
        let p = ui.painter();
        p.circle_filled(centre, 19.0, if ready { c.primary } else { c.outline });
        if ready {
            hover_veil(p, Rect::from_center_size(centre, Vec2::splat(38.0)), 19.0, c, &button);
        }
        icon(p, centre, sym::Add, 22.0, if ready { c.on_primary } else { c.text_faint }, false);
        let entered = tasks_ui::entered(ui, &field);
        if entered {
            field.request_focus();
        }
        if ready && (entered || button.on_hover_text(crate::lang::t("Add task")).clicked()) {
            tasks.add(NewTask { title: std::mem::take(&mut self.text), link: Some(link), ..Default::default() });
        }
    }

    /// The open tasks as cards, then the finished ones. Returns a page to show.
    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, book: &str) -> Option<Link> {
        let c = cx.colors;
        let now = Now::local();
        let tasks: &Tasks = cx.tasks;
        let all = self.all;
        let mine: Vec<&Task> = tasks.tasks.iter().filter(|t| all || t.link.as_ref().is_some_and(|l| l.notebook_id == book)).collect();
        let mut open: Vec<&Task> = mine.iter().copied().filter(|t| !t.done).collect();
        tasks::sort_by_due(&mut open);
        let mut finished: Vec<&Task> = mine.iter().copied().filter(|t| t.done).collect();
        finished.sort_by_key(|t| std::cmp::Reverse(t.done_at));
        let pill = |t: &Task| {
            let link = t.link.as_ref()?;
            if link.notebook_id == book { tasks::page_label(link) } else { tasks_ui::link_label(cx.library, t) }
        };
        let mut acts = vec![];
        if open.is_empty() {
            let words = if all { crate::lang::t("No open tasks.") } else { "No tasks for this notebook yet. Add one above." };
            ui.label(egui::RichText::new(words).font(theme::body()).color(c.text_muted));
        }
        for t in open {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tasks_ui::row_height(true)), Sense::hover());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            ui.painter().rect(rect, 16.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
            let label = pill(t);
            let look = RowLook { compact: true, show_list: all, link: label.as_deref(), ..Default::default() };
            let (act, _) = tasks_ui::row(ui, &c, tasks, t, rect, look, now);
            acts.extend(act.map(|a| (t.id.clone(), a)));
        }
        if !finished.is_empty() {
            let step = tasks_ui::row_height(true);
            let rows = if self.show_done { finished.len() } else { 0 };
            let (card, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0 + rows as f32 * step), Sense::hover());
            ui.painter().rect_stroke(card, 16.0, Stroke::new(1.0, c.outline), StrokeKind::Inside);
            let head = Rect::from_min_size(card.min, vec2(card.width(), 52.0));
            let toggle = ui.interact(head, UiId::unique("panel-completed"), Sense::click());
            hover_veil(ui.painter(), head, 16.0, &c, &toggle);
            let chevron = if self.show_done { sym::ExpandMore } else { sym::ChevronRight };
            icon(ui.painter(), pos2(head.left() + 24.0, head.center().y), chevron, 20.0, c.text_muted, false);
            let label = format!("Completed ({})", finished.len());
            let at = pos2(head.left() + 44.0, head.center().y);
            text(ui.painter(), at, egui::Align2::LEFT_CENTER, &label, theme::label_strong(), c.text_muted, 240.0);
            if toggle.clicked() {
                self.show_done = !self.show_done;
            }
            for (i, t) in finished.iter().take(rows).enumerate() {
                let rect = Rect::from_min_size(pos2(card.left(), head.bottom() + i as f32 * step), vec2(card.width(), step));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let label = pill(t);
                let look = RowLook { compact: true, show_list: all, link: label.as_deref(), ..Default::default() };
                let (act, _) = tasks_ui::row(ui, &c, tasks, t, rect, look, now);
                acts.extend(act.map(|a| (t.id.clone(), a)));
            }
        }
        let mut jump = None;
        for (id, act) in acts {
            match act {
                RowAct::Toggle => {
                    let done = cx.tasks.get(&id).is_some_and(|t| t.done);
                    cx.tasks.set_done(&id, !done, now);
                }
                RowAct::Open => self.sheet = cx.tasks.get(&id).map(Sheet::new),
                RowAct::Link => jump = cx.tasks.get(&id).and_then(|t| t.link.clone()),
                RowAct::Move => self.moving = Some(id),
                RowAct::Duplicate => cx.tasks.duplicate(&id),
                RowAct::Delete => self.undo.delete(ui.ctx(), cx.tasks, &id),
            }
        }
        jump
    }
}
