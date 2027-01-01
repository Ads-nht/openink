//! Open notebooks: the tabs above the editor, two notebooks side by side, and where each notebook was
//! left. After ui/TabStrip.kt, ui/SplitEditor.kt and storage/{OpenTabs,SplitStates,ViewStates}.kt.
//! `main.rs` holds the notebooks themselves; this file says which ones and draws the parts around them.

use crate::canvas::ViewState;
use crate::editor_ui::widgets::{self, Place};
use crate::model::{Id, Kind, Library};
use crate::sym;
use crate::theme::{self, Colors, Weight, icon, round_button, text};
use eframe::egui::{self, Align2, Area, Color32, Margin, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const STRIP: f32 = 40.0;
/// Between two notebooks side by side.
const GAP: f32 = 10.0;
const MOST: usize = 10;

/// What is beside a notebook, on which side, and how much of the window the notebook itself takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Split {
    pub other: Option<Id>,
    pub swapped: bool,
    pub fraction: f32,
}

impl Default for Split {
    fn default() -> Self {
        Split { other: None, swapped: false, fraction: 0.5 }
    }
}

/// Kept in `<data>/open.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tabs {
    /// In the order they are shown.
    pub ids: Vec<Id>,
    /// The same ones, the one used last first.
    used: Vec<Id>,
    pub splits: HashMap<Id, Split>,
    pub views: HashMap<Id, ViewState>,
}

impl Tabs {
    /// The notebook is on screen: it gets a tab at the end if it has none. Too many: the one unused for
    /// longest closes.
    pub fn opened(&mut self, id: &str) {
        self.used.retain(|u| u != id);
        self.used.insert(0, id.into());
        if !self.ids.iter().any(|i| i == id) {
            self.ids.push(id.into());
        }
        self.used.truncate(MOST);
        self.ids.retain(|i| self.used.contains(i));
    }

    pub fn close(&mut self, id: &str) {
        self.ids.retain(|i| i != id);
        self.used.retain(|i| i != id);
    }

    /// What to show when the tab on screen closes: the notebook used before it.
    pub fn after(&self, id: &str) -> Option<Id> {
        self.used.iter().find(|u| *u != id).cloned()
    }

    fn move_to(&mut self, id: &str, to: usize) {
        if let Some(from) = self.ids.iter().position(|i| i == id) {
            let id = self.ids.remove(from);
            self.ids.insert(to.min(self.ids.len()), id);
        }
    }

    /// Forgets notebooks that are gone, also where they were beside another one.
    pub fn keep_existing(&mut self, library: &Library) {
        let there = |id: &Id| library.notebooks.iter().any(|n| n.id == *id);
        self.ids.retain(there);
        self.used.retain(there);
        self.views.retain(|id, _| there(id));
        self.splits.retain(|id, _| there(id));
        for s in self.splits.values_mut() {
            s.other = s.other.take().filter(there);
        }
        // A damaged file must not leave a tab that can't be closed.
        for id in &self.ids {
            if !self.used.contains(id) {
                self.used.push(id.clone());
            }
        }
    }
}

pub enum Ask {
    Open(Id),
    Close(Id),
    CloseOthers(Id),
    /// Show this notebook beside the one on screen; None closes the second side.
    Beside(Option<Id>),
}

#[derive(Default)]
pub struct TabsUi {
    menu: Option<(Id, Rect)>,
    /// The notebook picker; true: for the side beside this one.
    picker: Option<bool>,
    search: String,
    dragging: Option<Id>,
}

impl TabsUi {
    /// The picker for "Open beside this one".
    pub fn pick_beside(&mut self) {
        self.open_picker(true);
    }

    fn open_picker(&mut self, beside: bool) {
        self.picker = Some(beside);
        self.search.clear();
    }

    /// The strip, shown with two or more notebooks open.
    pub fn strip(&mut self, ui: &mut egui::Ui, rect: Rect, tabs: &mut Tabs, current: &str, library: &Library, c: &Colors) -> Option<Ask> {
        let mut ask = None;
        ui.painter().rect_filled(rect, 0.0, c.sidebar);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, c.outline));
        let title = |id: &str| library.notebook(id).map(|n| if n.title.is_empty() { "Untitled".into() } else { n.title.clone() }).unwrap_or_default();
        let paired = |id: &Id| tabs.splits.get(id).and_then(|s| s.other.clone());
        let room = rect.width() - 6.0 - 40.0;
        let widths: Vec<f32> = tabs
            .ids
            .iter()
            .map(|id| {
                let (least, most) = if paired(id).is_some() { (208.0, 304.0) } else { (160.0, 232.0) };
                (room / tabs.ids.len() as f32).clamp(least, most)
            })
            .collect();
        // Too many for the window: all get narrower, the names are cut.
        let squeeze = (room / widths.iter().sum::<f32>()).min(1.0);
        let mut x = rect.left() + 6.0;
        let mut drop_at = None;
        for (i, id) in tabs.ids.iter().enumerate() {
            let width = widths[i] * squeeze;
            let slot = Rect::from_min_size(pos2(x, rect.top()), vec2(width, STRIP));
            x += width;
            let on = id == current;
            let response = ui.interact(slot, ui.scope_id().with(("tab", id)), Sense::click_and_drag());
            let r = slot.shrink2(vec2(2.0, 4.0));
            let p = ui.painter();
            let lifted = self.dragging.as_ref() == Some(id);
            let fill = if on { c.primary_soft } else if lifted { c.card } else if response.hovered() { c.field } else { Color32::TRANSPARENT };
            p.rect(r, 10.0, fill, if on { Stroke::NONE } else { Stroke::new(1.0, c.outline) }, StrokeKind::Inside);
            let color = if on { c.on_primary_soft } else { c.text };
            let quiet = if on { c.on_primary_soft } else { c.text_muted };
            let symbol = if library.notebook(id).is_some_and(|n| n.kind == Kind::Canvas) { sym::AllInclusive } else { sym::Description };
            icon(p, pos2(r.left() + 18.0, r.center().y), symbol, 16.0, quiet, on);
            let font = if on { Weight::SemiBold } else { Weight::Medium }.at(13.0);
            let (left, right) = (r.left() + 32.0, r.right() - 34.0);
            let first = match paired(id) {
                Some(other) => {
                    let half = ((right - left - 13.0) / 2.0).max(0.0);
                    let middle = left + half + 6.5;
                    p.vline(middle, r.center().y - 7.0..=r.center().y + 7.0, Stroke::new(1.0, quiet));
                    text(p, pos2(middle + 6.5, r.center().y), Align2::LEFT_CENTER, &title(&other), font.clone(), color, half);
                    half
                }
                None => right - left,
            };
            text(p, pos2(left, r.center().y), Align2::LEFT_CENTER, &title(id), font, color, first.max(0.0));

            let cross = Rect::from_min_max(pos2(r.right() - 34.0, r.top()), r.max);
            let close = ui.interact(cross, ui.scope_id().with(("close tab", id)), Sense::click());
            if close.hovered() {
                ui.painter().circle_filled(cross.center(), 11.0, if on { c.primary.gamma_multiply(0.25) } else { c.outline });
            }
            icon(ui.painter(), cross.center(), sym::Close, 16.0, quiet, false);
            if close.on_hover_text("Close tab").clicked() || response.middle_clicked() {
                ask = Some(Ask::Close(id.clone()));
            } else if response.clicked() && !on {
                ask = Some(Ask::Open(id.clone()));
            } else if response.secondary_clicked() {
                self.menu = Some((id.clone(), slot));
            }
            if response.dragged() {
                self.dragging = Some(id.clone());
            }
            if self.dragging.is_some() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| slot.x_range().contains(p.x)) {
                drop_at = Some(i);
            }
        }
        if let Some(id) = self.dragging.clone() {
            // The others make room at once, as in a browser.
            if let Some(to) = drop_at {
                tabs.move_to(&id, to);
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.dragging = None;
            }
        }
        let plus = Rect::from_min_size(pos2(x, rect.top()), Vec2::splat(STRIP));
        ui.scope_builder(egui::UiBuilder::new().max_rect(plus), |ui| {
            if round_button(ui, c, 40.0, sym::Add, 21.0, false, true, "Open another notebook").clicked() {
                self.open_picker(false);
            }
        });
        if let Some((id, anchor)) = self.menu.clone() {
            let mut done = false;
            let outside = widgets::popup(ui.ctx(), "tab menu", Place::Below(anchor), None, |ui| {
                widgets::menu(ui, c, 236.0, |ui| {
                    let mut row = |symbol: &str, label: &str, make: &dyn Fn() -> Ask| {
                        if widgets::menu_row(ui, c, 38.0, false, label, "", 20.0, |p, r, color| icon(p, r.center(), symbol, 20.0, color, false)).clicked() {
                            ask = Some(make());
                            done = true;
                        }
                    };
                    row(sym::Close, "Close", &|| Ask::Close(id.clone()));
                    if tabs.ids.len() > 1 {
                        row(sym::LayersClear, "Close the others", &|| Ask::CloseOthers(id.clone()));
                    }
                    if id != current {
                        row(sym::SplitscreenRight, "Open beside this one", &|| Ask::Beside(Some(id.clone())));
                    }
                });
            });
            if done || outside {
                self.menu = None;
            }
        }
        ask
    }

    /// The bar between the two sides (drag it) and the pill of the second one. `whole`: the window below
    /// the strip.
    pub fn around_split(&mut self, ctx: &egui::Context, whole: Rect, second: Rect, split: &mut Split, name: &str, c: &Colors) -> Option<Ask> {
        let mut ask = None;
        let share = if split.swapped { 1.0 - split.fraction } else { split.fraction };
        let x = whole.left() + whole.width() * share;
        let hold = Rect::from_center_size(pos2(x, whole.center().y), vec2(24.0, 200.0));
        Area::new(egui::Id::unique("split divider")).fixed_pos(hold.min).show(ctx, |ui| {
            let (r, response) = ui.allocate_exact_size(hold.size(), Sense::drag());
            let lit = response.dragged() || response.hovered();
            ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(5.0, 56.0)), 3.0, if lit { c.primary } else { c.text_faint });
            if let Some(p) = response.interact_pointer_pos().filter(|_| response.dragged()) {
                let share = ((p.x - whole.left()) / whole.width()).clamp(0.25, 0.75);
                split.fraction = if split.swapped { 1.0 - share } else { share };
            }
        });
        Area::new(egui::Id::unique("split pill")).pivot(Align2::RIGHT_BOTTOM).fixed_pos(second.max - Vec2::splat(8.0)).show(ctx, |ui| {
            widgets::surface(c, 26.0, 14.0, Margin::symmetric(6, 4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let font = Weight::SemiBold.at(13.0);
                    let width = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), c.text).size().x.min(150.0);
                    let (r, response) = ui.allocate_exact_size(vec2(10.0 + 18.0 + 6.0 + width + 6.0 + 18.0 + 6.0, 36.0), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(r, 18.0, c.field);
                    }
                    let p = ui.painter();
                    icon(p, pos2(r.left() + 19.0, r.center().y), sym::Description, 18.0, c.text_muted, false);
                    text(p, pos2(r.left() + 34.0, r.center().y), Align2::LEFT_CENTER, name, font, c.text, 150.0);
                    icon(p, pos2(r.right() - 15.0, r.center().y), sym::ExpandMore, 18.0, c.text_muted, false);
                    if response.on_hover_text("Choose what's shown here").clicked() {
                        self.open_picker(true);
                    }
                    if round_button(ui, c, 40.0, sym::SwapHoriz, 20.0, false, true, "Swap sides").clicked() {
                        split.swapped = !split.swapped;
                    }
                    if round_button(ui, c, 40.0, sym::Close, 20.0, false, true, "Close side by side").clicked() {
                        ask = Some(Ask::Beside(None));
                    }
                });
            });
        });
        ask
    }

    /// The notebook picker, when it is open. `shown`: the ones on screen, which it leaves out.
    pub fn picker(&mut self, ctx: &egui::Context, library: &Library, shown: &[Id], c: &Colors) -> Option<Ask> {
        let beside = self.picker?;
        let mut picked = None;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let outside = widgets::popup(ctx, "notebook picker", Place::Centre, Some(c.scrim), |ui| {
            let name = if beside { "Open beside this one" } else { "Open another notebook" };
            close |= widgets::card(ui, c, sym::MenuBook, name, |ui| {
                let field = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 42.0));
                ui.allocate_rect(field, Sense::hover());
                ui.painter().rect_filled(field, 21.0, c.field);
                icon(ui.painter(), pos2(field.left() + 22.0, field.center().y), sym::Search, 20.0, c.text_muted, false);
                let inner = Rect::from_min_max(field.min + vec2(42.0, 10.0), field.max - vec2(14.0, 8.0));
                let edit = egui::TextEdit::singleline(&mut self.search).frame(egui::Frame::NONE).font(theme::body()).hint_text("Search titles");
                ui.place(inner, edit).request_focus();
                let wanted = self.search.trim().to_lowercase();
                let mut books: Vec<_> = library.notebooks.iter().filter(|n| !shown.contains(&n.id) && n.title.to_lowercase().contains(&wanted)).collect();
                books.sort_by_key(|n| std::cmp::Reverse(n.modified));
                if books.is_empty() {
                    widgets::hint(ui, c, if wanted.is_empty() { "There is no other notebook yet." } else { "Nothing matches." });
                }
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for n in books {
                        let folder = n.folder.as_ref().and_then(|f| library.folder(f)).map_or("Not in a folder", |f| f.name.as_str());
                        let symbol = if n.kind == Kind::Canvas { sym::AllInclusive } else { sym::Description };
                        let title = if n.title.is_empty() { "Untitled" } else { &n.title };
                        let row = widgets::menu_row(ui, c, 50.0, false, title, folder, 20.0, |p, r, color| icon(p, r.center(), symbol, 20.0, color, false));
                        if row.clicked() {
                            picked = Some(n.id.clone());
                        }
                    }
                });
            });
        });
        if picked.is_some() || close || outside {
            self.picker = None;
        }
        picked.map(|id| if beside { Ask::Beside(Some(id)) } else { Ask::Open(id) })
    }
}

/// The two sides: the notebook of the tab first, then the one beside it.
pub fn sides(whole: Rect, split: &Split) -> [Rect; 2] {
    let share = if split.swapped { 1.0 - split.fraction } else { split.fraction };
    let cut = whole.left() + whole.width() * share.clamp(0.25, 0.75);
    let left = Rect::from_min_max(whole.min, pos2(cut - GAP / 2.0, whole.bottom()));
    let right = Rect::from_min_max(pos2(cut + GAP / 2.0, whole.top()), whole.max);
    if split.swapped { [right, left] } else { [left, right] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NotebookMeta;

    #[test]
    fn tabs_open_close_and_come_back() {
        let mut t = Tabs::default();
        for id in ["a", "b", "c", "a"] {
            t.opened(id);
        }
        assert_eq!(t.ids, ["a", "b", "c"]);
        assert_eq!(t.after("a").as_deref(), Some("c"));
        t.close("a");
        assert_eq!((t.ids.len(), t.after("c").as_deref()), (2, Some("b")));
        t.move_to("c", 0);
        assert_eq!(t.ids, ["c", "b"]);
        // The eleventh pushes out the one unused for longest.
        (0..9).for_each(|i| t.opened(&format!("n{i}")));
        assert_eq!(t.ids.len(), MOST);
        assert!(!t.ids.iter().any(|i| i == "b"));
    }

    #[test]
    fn deleted_notebooks_leave_nothing_behind() {
        let mut t = Tabs::default();
        t.opened("a");
        t.opened("b");
        t.splits.insert("a".into(), Split { other: Some("b".into()), ..Default::default() });
        t.views.insert("b".into(), ViewState::default());
        let library = Library { notebooks: vec![NotebookMeta { id: "a".into(), ..Default::default() }], ..Default::default() };
        t.keep_existing(&library);
        assert_eq!(t.ids, ["a"]);
        assert!(t.splits["a"].other.is_none() && t.views.is_empty() && t.after("a").is_none());
    }

    #[test]
    fn swapped_sides_change_places_and_keep_their_width() {
        let whole = Rect::from_min_size(pos2(0.0, 40.0), vec2(1000.0, 600.0));
        let [a, b] = sides(whole, &Split { fraction: 0.3, ..Default::default() });
        assert_eq!((a.left(), a.right(), b.left(), b.right()), (0.0, 295.0, 305.0, 1000.0));
        let [a, b] = sides(whole, &Split { fraction: 0.3, swapped: true, ..Default::default() });
        assert!(a.left() > b.right() && (a.width() - 295.0).abs() < 0.01);
    }
}
