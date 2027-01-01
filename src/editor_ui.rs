//! The notebook editor's bars and cards (docs/spec-editor.md), over the paper drawn by `canvas.rs`.

mod cards;
mod chip;
mod colours;
mod icons;
mod organizer;
mod panels;
mod settings_bar;
mod tablet;
mod tasks_panel;
pub(crate) mod widgets;

use crate::canvas::{Canvas, Tool};
use crate::gpu::{Batch, Renderer};
use crate::ink::{Pt, Rgba, Stroke, Tip};
use crate::model::{Id, Kind};
use crate::template_ui::TemplateEditor;
use crate::theme::{self, Colors, round_button};
use crate::{Action, Cx, sym};
use eframe::egui::{self, Align2, Area, Color32, Id as UiId, Margin, Painter, Rect, Sense, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;
use widgets::{Place, divider, popup, surface};

/// How much of the paper area the bars cover at the top.
pub const BAR_SPAN: f32 = 52.0;
const EDGE: f32 = 6.0;
const GAP: f32 = 12.0;

/// The menu or card that is open; each keeps the button it hangs from.
#[derive(Clone, Copy, Default, PartialEq)]
enum Popup {
    #[default]
    None,
    SwitchNotebook(Rect),
    PenMenu(Rect),
    LineMenu(Rect),
    Card(Tool, Rect),
    Width(Rect),
    More(Rect),
    GoToPage(Rect),
    Zoom(Rect),
    SelectionColour(Rect),
    SelectionWidth(Rect),
    PageMenu(usize, Rect),
}

#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Clear(usize),
    Delete(usize),
}

#[derive(Default)]
pub struct EditorUi {
    /// The notebook the state below belongs to.
    book: Id,
    popup: Popup,
    picker: Option<colours::Picker>,
    editing_palette: bool,
    /// The template editor, and the page it is for.
    template: Option<(Id, TemplateEditor)>,
    organizer: Option<organizer::Organizer>,
    /// "Save page as template": the page, the name typed, and whether the field wants the focus.
    save_page: Option<(Id, String, bool)>,
    /// A passing line at the bottom, and when it appeared.
    notice: Option<(String, f64)>,
    confirm: Option<Confirm>,
    pages_open: bool,
    /// With two notebooks side by side: the paper the bars work on. Set by `main.rs`.
    pub pane: Option<Rect>,
    /// The Tasks panel, when open.
    tasks: Option<tasks_panel::Panel>,
    /// The page the Pages bar last scrolled to.
    pages_followed: Option<usize>,
    /// The last click on a tool, to catch a second quick one.
    tool_click: Option<(Tool, f64)>,
    /// Sizes the bars had last frame, for placing them.
    left_end: f32,
    right_start: f32,
    dock_width: f32,
    tablet_tab: usize,
    samples: HashMap<String, Arc<Stroke>>,
    #[cfg(any(debug_assertions, feature="screenshots"))]
    debug: debug::Debug,
}

impl EditorUi {
    /// The part of the window the paper gets (all of it below the tab strip, when there is one).
    pub fn paper_rect(&self, window: Rect) -> Rect {
        let mut r = window;
        if self.pages_open {
            r.min.x += panels::PAGES_WIDTH;
        }
        r
    }

    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, canvas: &mut Canvas, cx: &mut Cx) -> Option<Action> {
        if self.book != canvas.book.id {
            *self = EditorUi {
                book: canvas.book.id.clone(),
                samples: std::mem::take(&mut self.samples),
                pages_open: self.pages_open,
                pane: self.pane,
                ..Default::default()
            };
        }
        #[cfg(any(debug_assertions, feature="screenshots"))]
        self.debug_step(ui, canvas, cx);
        let ctx = ui.ctx().clone();
        // The canvas takes Escape for itself, so look at what the window got.
        if ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. }))) {
            self.close_top();
        }
        let c = cx.colors;
        let paper = self.pane.unwrap_or_else(|| self.paper_rect(rect));
        if canvas.view_only {
            canvas.selection = None;
        }
        if self.pages_open {
            self.pages_panel(&ctx, rect, canvas, cx);
        }
        let mut action = None;
        self.left_cluster(&ctx, rect, canvas, &c, &mut action);
        self.right_cluster(&ctx, rect, canvas, &c);
        if !canvas.view_only {
            let dock = self.dock(&ctx, rect, canvas, cx);
            if !cx.settings.tool_bar_closed {
                self.settings_bar(&ctx, rect, dock, canvas, cx);
            }
            self.selection_bar(&ctx, paper, canvas, cx);
        }
        self.viewport_chip(&ctx, paper, canvas, &c);
        self.tasks_panel(&ctx, rect, canvas, cx, &mut action);
        self.popups(&ctx, canvas, cx, &mut action);
        self.organizer(&ctx, canvas, cx);
        self.template_dialog(&ctx, canvas, cx);
        self.save_page_dialog(&ctx, canvas, cx);
        self.confirm_dialog(&ctx, canvas, &c);
        self.picker_dialog(&ctx, canvas, cx);
        self.tablet_controls(&ctx, rect, canvas, cx);
        action
    }

    fn close_top(&mut self) {
        if self.picker.take().is_some() || self.confirm.take().is_some() || self.save_page.take().is_some() {
            return;
        }
        if let Some((_, editor)) = &mut self.template {
            if !editor.back() {
                self.template = None;
            }
        } else if let Some(o) = &mut self.organizer {
            if !o.back() {
                self.organizer = None;
            }
        } else if self.popup != Popup::None {
            self.popup = Popup::None;
        } else if let Some(panel) = &mut self.tasks
            && panel.sheet.take().is_none()
        {
            self.tasks = None;
        }
    }

    /// A floating bar. `pivot` says which point of it sits at `at`.
    fn bar<R>(ctx: &egui::Context, name: &str, at: egui::Pos2, pivot: Align2, c: &Colors, dock: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> (Rect, R) {
        let (radius, elevation, margin, spacing, height) =
            if dock { (26.0, 14.0, Margin::symmetric(7, 5), 2.0, 40.0) } else { (22.0, 10.0, Margin::symmetric(7, 4), 4.0, 32.0) };
        let r = Area::new(UiId::unique(name)).movable(false).pivot(pivot).fixed_pos(at).show(ctx, |ui| {
            surface(c, radius, elevation, margin)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = spacing;
                        ui.set_height(height);
                        add(ui)
                    })
                    .inner
                })
                .inner
        });
        (r.response.rect, r.inner)
    }

    fn left_cluster(&mut self, ctx: &egui::Context, rect: Rect, canvas: &Canvas, c: &Colors, action: &mut Option<Action>) {
        let paged = canvas.book.kind == Kind::Pages;
        let (area, ()) = Self::bar(ctx, "left", rect.min + Vec2::splat(EDGE), Align2::LEFT_TOP, c, true, |ui| {
            if round_button(ui, c, 40.0, sym::ArrowBack, 20.0, false, true, crate::lang::t("Back to library")).clicked() {
                *action = Some(Action::BackToLibrary);
            }
            divider(ui, c, 20.0);
            if paged && round_button(ui, c, 40.0, sym::ThumbnailBar, 20.0, self.pages_open, true, crate::lang::t("Pages")).clicked() {
                self.pages_open = !self.pages_open;
                self.pages_followed = None;
            }
            let switch = round_button(ui, c, 40.0, sym::MenuBook, 20.0, matches!(self.popup, Popup::SwitchNotebook(_)), true, crate::lang::t("Switch notebook"));
            self.debug_anchor("switch", switch.rect);
            if switch.clicked() {
                self.popup = Popup::SwitchNotebook(switch.rect);
            }
        });
        self.left_end = area.right();
    }

    fn right_cluster(&mut self, ctx: &egui::Context, rect: Rect, canvas: &mut Canvas, c: &Colors) {
        let at = pos2(rect.right() - EDGE, rect.top() + EDGE);
        let (area, ()) = Self::bar(ctx, "right", at, Align2::RIGHT_TOP, c, true, |ui| {
            let tip = if canvas.view_only { crate::lang::t("View only is on: tap to edit") } else { crate::lang::t("View only") };
            if round_button(ui, c, 40.0, sym::Visibility, 20.0, canvas.view_only, true, tip).clicked() {
                canvas.view_only = !canvas.view_only;
            }
            divider(ui, c, 20.0);
            let more = round_button(ui, c, 40.0, sym::MoreHoriz, 20.0, matches!(self.popup, Popup::More(_)), true, crate::lang::t("More options"));
            self.debug_anchor("more", more.rect);
            if more.clicked() {
                self.popup = Popup::More(more.rect);
            }
        });
        self.right_start = area.left();
    }

    /// Returns the dock's centre line, under which the settings bar hangs.
    fn dock(&mut self, ctx: &egui::Context, rect: Rect, canvas: &mut Canvas, cx: &mut Cx) -> f32 {
        let c = cx.colors;
        let half = self.dock_width / 2.0;
        let low = self.left_end + GAP + half;
        let high = self.right_start - GAP - half;
        let centre = if low < high { rect.center().x.clamp(low, high) } else { rect.center().x };
        let (area, ()) = Self::bar(ctx, "dock", pos2(centre, rect.top() + EDGE), Align2::CENTER_TOP, &c, true, |ui| {
            for (symbol, tip, enabled, redo) in
                [(sym::Undo, crate::lang::t("Undo"), canvas.can_undo(), false), (sym::Redo, crate::lang::t("Redo"), canvas.can_redo(), true)]
            {
                if round_button(ui, &c, 40.0, symbol, 20.0, false, enabled, tip).clicked() {
                    if redo { canvas.redo() } else { canvas.undo() }
                }
            }
            divider(ui, &c, 20.0);
            for tool in [Tool::Pen, Tool::Highlighter, Tool::Eraser, Tool::Lasso] {
                self.tool_button(ui, tool, cx);
            }
            let t = &mut cx.settings.tools;
            let tip = match (t.turkish,t.handwriting) {
                (true,true) => "Yazı düzeltmeyi kapat",
                (true,false) => "Yazı düzeltmeyi aç",
                (false,true) => "Disable handwriting correction",
                (false,false) => "Enable handwriting correction",
            };
            if round_button(ui,&c,40.,sym::AutoFixHigh,21.,t.handwriting,true,tip).clicked() {
                t.handwriting = !t.handwriting;
                canvas.reset_recognition();
                self.popup=Popup::None;
            }
            if round_button(ui,&c,40.,sym::Settings,20.,canvas.tablet.settings,true,
                if t.turkish {"Kalem ve tablet"} else {"Pen and tablet"}).clicked() {
                canvas.tablet.settings = !canvas.tablet.settings;
                self.popup=Popup::None;
            }
            divider(ui, &c, 20.0);
            let open = !cx.settings.tool_bar_closed;
            let (r, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
            if open {
                ui.painter().circle_filled(r.center(), 16.0, c.primary_soft);
            }
            if response.hovered() {
                ui.painter().circle_stroke(r.center(), 16.0, egui::Stroke::new(1.0, if open { c.primary } else { c.outline }));
                if !open {
                    ui.painter().circle_filled(r.center(), 16.0, c.field);
                }
            }
            let color = if open { c.on_primary_soft } else { c.text_muted };
            theme::icon(ui.painter(), r.center(), if open { sym::ExpandLess } else { sym::ExpandMore }, 20.0, color, false);
            if response.on_hover_text(if open { crate::lang::t("Hide tool settings") } else { crate::lang::t("Show tool settings") }).clicked() {
                cx.settings.tool_bar_closed = open;
            }
        });
        self.dock_width = area.width();
        area.center().x
    }

    fn tool_button(&mut self, ui: &mut egui::Ui, tool: Tool, cx: &mut Cx) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        let on = t.tool == tool;
        let (r, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
        if on {
            ui.painter().circle(r.center(), 19.5, c.primary_soft, egui::Stroke::new(1.0, c.primary));
        } else if response.hovered() {
            ui.painter().circle_filled(r.center(), 20.0, c.field);
        }
        let line = if on { c.on_primary_soft } else { c.text };
        let p = ui.painter();
        let name = match tool {
            Tool::Pen => {
                icons::pen(p, r.center(), 23.0, t.pen, line, opaque(t.pens[t.pen as usize].color));
                crate::lang::t("Pen")
            }
            Tool::Highlighter => {
                icons::highlighter(p, r.center(), 23.0, line, opaque(t.highlighter_color));
                crate::lang::t("Highlighter")
            }
            Tool::Eraser => {
                icons::eraser(p, r.center(), 23.0, line);
                if t.eraser_filter != Default::default() {
                    let dot = r.center() + vec2(10.0, -10.0);
                    p.circle(dot, 3.5, c.primary, egui::Stroke::new(1.0, c.card));
                }
                crate::lang::t("Eraser")
            }
            Tool::Lasso => {
                icons::lasso(p, r.center(), 23.0, line);
                crate::lang::t("Lasso select")
            }
        };
        self.debug_anchor(name, r);
        if response.on_hover_text(name).clicked() {
            let now = ui.input(|i| i.time);
            if on && self.tool_click.is_some_and(|(last, at)| last == tool && now - at <= 0.4) {
                self.popup = Popup::Card(tool, r);
                self.tool_click = None;
            } else {
                t.tool = tool;
                self.tool_click = Some((tool, now));
            }
        }
    }

    fn popups(&mut self, ctx: &egui::Context, canvas: &mut Canvas, cx: &mut Cx, action: &mut Option<Action>) {
        match self.popup {
            Popup::None => {}
            Popup::SwitchNotebook(a) => self.switch_menu(ctx, a, canvas, cx, action),
            Popup::PenMenu(a) => self.pen_menu(ctx, a, cx),
            Popup::LineMenu(a) => self.line_menu(ctx, a, cx),
            Popup::Card(tool, a) => self.tool_card(ctx, tool, a, canvas, cx),
            Popup::Width(a) => self.width_popup(ctx, a, cx),
            Popup::More(a) => self.more_panel(ctx, a, canvas, cx, action),
            Popup::GoToPage(a) => self.go_to_menu(ctx, a, canvas, &cx.colors),
            Popup::Zoom(a) => self.zoom_menu(ctx, a, canvas, &cx.colors),
            Popup::SelectionColour(a) => self.selection_colours(ctx, a, canvas, cx),
            Popup::SelectionWidth(a) => self.selection_widths(ctx, a, canvas, cx),
            Popup::PageMenu(page, a) => self.page_menu(ctx, a, page, canvas, cx),
        }
    }

    /// Shows the open popup and closes it on a click beside it.
    fn show_popup(&mut self, ctx: &egui::Context, place: Place, add: impl FnOnce(&mut Self, &mut egui::Ui)) {
        if popup(ctx, "popup", place, None, |ui| add(self, ui)) && self.picker.is_none() {
            self.popup = Popup::None;
            self.editing_palette = false;
        }
    }

    /// A short line of ink as this pen would write it, `width` in screen pixels.
    #[allow(clippy::too_many_arguments)]
    fn ink_sample(&mut self, painter: &Painter, gpu: &Renderer, rect: Rect, clip: Rect, tip: Tip, color: Rgba, width: f32) {
        let key = format!("sample {tip:?} {color:?} {width} {} {}", rect.width(), rect.height());
        let stroke = self
            .samples
            .entry(key.clone())
            .or_insert_with(|| {
                let inner = rect.shrink2(vec2(width / 2.0 + 1.0, 0.0));
                let pts = icons::sample_path(Rect::from_center_size(egui::Pos2::ZERO, inner.size()), 40)
                    .enumerate()
                    .map(|(i, (p, pressure))| Pt { x: p.x, y: p.y, pressure, t: i as f32 * 8.0 })
                    .collect();
                Arc::new(Stroke::new(tip, color, width, pts))
            })
            .clone();
        let ppp = painter.ctx().pixels_per_point();
        let clip = clip.intersect(painter.clip_rect());
        let batch = Batch {
            key: format!("{key} {:?}", rect.min),
            strokes: vec![stroke],
            offset: [rect.center().x * ppp, rect.center().y * ppp],
            scale: ppp,
            clip: [clip.min.x * ppp, clip.min.y * ppp, clip.max.x * ppp, clip.max.y * ppp],
            dark_paper: false,
        };
        gpu.paint(painter, rect, vec![batch]);
    }
}

fn opaque([r, g, b, _]: Rgba) -> Color32 {
    Color32::from_rgb(r, g, b)
}

#[cfg(any(debug_assertions, feature="screenshots"))]
mod debug;

#[cfg(not(any(debug_assertions, feature="screenshots")))]
impl EditorUi {
    fn debug_anchor(&mut self, _: &str, _: Rect) {}
}
