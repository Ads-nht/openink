//! The Graph page (ui/GraphScreen.kt): dots and lines to pan, zoom, filter and click through.

use super::covers::{self, Covers};
use super::dialogs::Dialog;
use super::widgets::{self, FieldLook, Kind as ButtonKind, button, hit, hover_veil};
use super::{Cmd, Target, color, path_text, plural, time};
use crate::graph::{self, Content, Dot, DotKind, Filters, LineKind};
use crate::model::{Id, Kind, Library};
use crate::theme::{self, Colors, Weight, icon, text};
use crate::{Cx, sym, tasks_ui};
use eframe::egui::{self, Align, Align2, Color32, Layout, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc;

const PAD: f32 = 32.0;
const MIN_ZOOM: f32 = 0.12;
const MAX_ZOOM: f32 = 3.0;
const DETAILS: f32 = 344.0;
/// The colour of a tag without one.
const TAG_ORANGE: Color32 = Color32::from_rgb(0xFF, 0x9F, 0x43);

/// A graph with its dots placed.
#[derive(Default)]
struct Drawn {
    content: Content,
    at: Vec<Vec2>,
}

struct Working {
    content: Content,
    places: mpsc::Receiver<Vec<(f32, f32)>>,
    view: View,
    signature: u64,
}

/// What decides whether the whole graph is shown again.
type View = (Option<Id>, usize, Option<Id>);

#[derive(Default)]
pub struct GraphPage {
    filters: Filters,
    focus: Option<Id>,
    /// 1 or 2 notebooks away, when focused.
    two_steps: bool,
    search: String,
    searched: String,
    /// The dot and the line clicked.
    selected: Option<String>,
    line: Option<usize>,
    /// Places of the whole graph's dots, kept while the app runs.
    places: HashMap<String, (f32, f32)>,
    drawn: Drawn,
    signature: u64,
    working: Option<Working>,
    view: Option<View>,
    zoom: f32,
    pan: Vec2,
    fit: bool,
    /// Bring the selected dot into view.
    reveal: bool,
    dragged: Option<usize>,
    scope_open: bool,
    unconnected_open: bool,
}

fn signature(lib: &Library, filters: &Filters, focus: Option<&str>, two: bool) -> u64 {
    let mut h = DefaultHasher::new();
    for n in &lib.notebooks {
        (&n.id, &n.title, &n.folder, &n.tags).hash(&mut h);
    }
    for t in &lib.tags {
        (&t.id, &t.name, t.color).hash(&mut h);
    }
    for f in &lib.folders {
        (&f.id, &f.name, &f.parent, f.color, &f.tags).hash(&mut h);
    }
    (filters.tags, filters.folders, &filters.scope, focus, two).hash(&mut h);
    // Never the "nothing yet" value.
    h.finish() | 1
}

/// Height of a dot's shape, without its name.
fn dot_height(d: &Dot, selected: bool, zoom: f32) -> f32 {
    match d.kind {
        DotKind::Notebook => ((24.0 + d.size * 18.0) * zoom.clamp(0.5, 1.3)).clamp(14.0, 66.0) + if selected { 14.0 } else { 0.0 },
        DotKind::Tag => 32.0,
        DotKind::Folder => 30.0,
    }
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = if d.length_sq() == 0.0 { 0.0 } else { ((p - a).dot(d) / d.length_sq()).clamp(0.0, 1.0) };
    (p - (a + d * t)).length()
}

/// A card of the graph that clicks and the wheel must not pass through.
fn blocker(ui: &Ui, rect: Rect, name: &str) {
    ui.interact(rect, egui::Id::unique(("graph-block", name)), Sense::click_and_drag());
}

/// A 40-high pill of the top row. Returns its response; `x` moves past it.
fn pill(ui: &Ui, c: &Colors, at: &mut Pos2, symbol: &str, label: &str, chevron: bool, key: &str) -> Response {
    let font = Weight::SemiBold.at(13.0);
    let width = 12.0 + 24.0 + widgets::text_width(ui.painter(), label, font.clone()) + if chevron { 24.0 } else { 0.0 } + 12.0;
    let rect = Rect::from_min_size(*at, vec2(width, 40.0));
    let response = hit(ui, rect, ("graph-pill", key));
    let p = ui.painter();
    p.rect(rect, 20.0, c.field, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    hover_veil(p, rect, 20.0, c, &response);
    let y = rect.center().y;
    let tint = if chevron { c.primary } else { c.text_muted };
    icon(p, pos2(rect.left() + 21.0, y), symbol, 18.0, tint, false);
    text(p, pos2(rect.left() + 36.0, y), Align2::LEFT_CENTER, label, font, c.text, width);
    if chevron {
        icon(p, pos2(rect.right() - 21.0, y), sym::ExpandMore, 18.0, c.text_muted, false);
    }
    at.x = rect.right() + 8.0;
    response
}

impl GraphPage {
    /// OPENINK_VIEW=graph:<folders|filters|unconnected|a notebook's or tag's name>.
    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub fn debug(&mut self, lib: &Library, arg: &str) {
        match arg {
            "folders" => self.filters.folders = true,
            "unconnected" => self.unconnected_open = true,
            _ => {
                if let Some(n) = lib.notebooks.iter().find(|n| n.title == arg) {
                    self.selected = Some(graph::notebook_dot(&n.id));
                } else if let Some(t) = lib.tags.iter().find(|t| t.name == arg) {
                    self.selected = Some(format!("t:{}", t.id));
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, rect: Rect, cx: &mut Cx, covers: &mut Covers) -> Option<Cmd> {
        let c = cx.colors;
        let ctx = ui.ctx().clone();
        if self.zoom == 0.0 {
            self.zoom = 1.0;
        }
        if self.focus.as_deref().is_some_and(|f| cx.library.notebook(f).is_none()) {
            self.focus = None;
        }
        self.refresh(&ctx, cx.library);
        let mut cmd = None;

        let selected = self.selected.as_ref().and_then(|s| self.drawn.content.dots.iter().position(|d| d.id == *s));
        if selected.is_none() && self.working.is_none() {
            self.selected = None;
        }
        // The details stand beside the graph, which gets the rest.
        let mut area = rect;
        if selected.is_some() {
            area.max.x -= DETAILS + 20.0;
        }
        let ready = !self.drawn.content.dots.is_empty();
        if self.fit && ready && self.working.is_none() {
            self.zoom_to_fit(area);
            self.fit = false;
        }
        ui.set_clip_rect(rect);
        if ready {
            self.canvas(ui, area, &c);
        } else if self.working.is_none() {
            cmd = self.nothing(ui, area, cx);
        }
        cmd = self.controls(ui, area, cx).or(cmd);
        if ready {
            self.zoom_bar(ui, area, &c);
            self.line_card(ui, area, &c, cx.library, &mut cmd);
        }
        if let Some(i) = selected {
            let card = Rect::from_min_max(pos2(rect.right() - DETAILS - 20.0, rect.top() + 20.0), rect.max - vec2(20.0, 20.0));
            self.details(ui, card, i, cx, covers, &mut cmd);
        }
        if self.unconnected_open {
            cmd = self.unconnected(&ctx, cx).or(cmd);
        }
        cmd
    }

    /// Rebuilds the graph after a change; the dots are placed on another thread.
    fn refresh(&mut self, ctx: &egui::Context, lib: &Library) {
        let wanted = signature(lib, &self.filters, self.focus.as_deref(), self.two_steps);
        let asked = self.working.as_ref().map_or(self.signature, |w| w.signature);
        if wanted != asked {
            let content = graph::build(lib, &self.filters, self.focus.as_deref(), 1 + usize::from(self.two_steps));
            let ids: Vec<String> = content.dots.iter().map(|d| d.id.clone()).collect();
            let lines: Vec<(usize, usize)> = content.lines.iter().map(|l| (l.from, l.to)).collect();
            // The focused view gets a layout of its own; the whole graph keeps its places.
            let start = if self.focus.is_none() { self.places.clone() } else { HashMap::new() };
            let (done, places) = mpsc::channel();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let _ = done.send(graph::layout(&ids, &lines, &start));
                repaint.request_repaint();
            });
            let view = (self.focus.clone(), usize::from(self.two_steps && self.focus.is_some()), self.filters.scope.clone());
            self.working = Some(Working { content, places, view, signature: wanted });
        }
        let Some(working) = &self.working else { return };
        // Small graphs are placed at once, so nothing flickers.
        let wait = std::time::Duration::from_millis(if working.content.dots.len() < 150 { 200 } else { 0 });
        let Ok(places) = working.places.recv_timeout(wait) else { return };
        let Some(Working { content, view, signature, .. }) = self.working.take() else { return };
        if self.view.as_ref() != Some(&view) || self.drawn.content.dots.is_empty() {
            self.fit = true;
            self.view = Some(view);
        }
        if self.focus.is_none() {
            self.places.extend(content.dots.iter().zip(&places).map(|(d, p)| (d.id.clone(), *p)));
        }
        self.line = None;
        self.dragged = None;
        self.signature = signature;
        self.drawn = Drawn { at: places.into_iter().map(|p| vec2(p.0, p.1)).collect(), content };
    }

    /// Where on screen a place of the graph is.
    fn on_screen(&self, area: Rect, at: Vec2) -> Pos2 {
        area.min + at * self.zoom + self.pan
    }

    fn zoom_to_fit(&mut self, area: Rect) {
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for p in &self.drawn.at {
            (min, max) = (min.min(*p), max.max(*p));
        }
        let span = (max - min).max(Vec2::splat(160.0));
        // The free part: under the controls, above the zoom bar.
        let (header, footer, margin) = (108.0, 84.0, 80.0);
        let free = vec2(area.width() - 2.0 * margin, area.height() - header - footer - margin).max(Vec2::splat(margin));
        self.zoom = (free.x / span.x).min(free.y / span.y).clamp(MIN_ZOOM, 1.2);
        self.pan = vec2(area.width() / 2.0, header + margin / 2.0 + free.y / 2.0) - (min + max) / 2.0 * self.zoom;
    }

    fn zoom_around(&mut self, area: Rect, at: Pos2, factor: f32) {
        let to = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let from = at - area.min;
        self.pan = from - (from - self.pan) * (to / self.zoom);
        self.zoom = to;
    }

    fn dot_at(&self, area: Rect, pos: Pos2) -> Option<usize> {
        let dots = &self.drawn.content.dots;
        (0..dots.len())
            .map(|i| (i, (self.on_screen(area, self.drawn.at[i]) - pos).length()))
            .filter(|(i, far)| *far <= (dot_height(&dots[*i], false, self.zoom) / 2.0 + 6.0).max(18.0))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|d| d.0)
    }

    fn line_at(&self, area: Rect, pos: Pos2) -> Option<usize> {
        let at = |i: usize| self.on_screen(area, self.drawn.at[i]);
        self.drawn
            .content
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| (i, segment_distance(pos, at(l.from), at(l.to))))
            .filter(|d| d.1 <= 8.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|d| d.0)
    }

    fn canvas(&mut self, ui: &mut Ui, area: Rect, c: &Colors) {
        let response = ui.interact(area, egui::Id::unique("graph-canvas"), Sense::click_and_drag());
        if response.contains_pointer() {
            let (scroll, zoom, at) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            let at = at.unwrap_or(area.center());
            // The wheel zooms around the pointer; a sideways wheel moves.
            let factor = zoom * (scroll.y * 0.002).exp();
            if factor != 1.0 {
                self.zoom_around(area, at, factor);
            }
            self.pan.x += scroll.x;
        }
        if response.drag_started() {
            self.dragged = ui.input(|i| i.pointer.press_origin()).and_then(|p| self.dot_at(area, p));
        }
        if response.dragged() {
            match self.dragged {
                Some(i) => {
                    self.drawn.at[i] += response.drag_delta() / self.zoom;
                    if self.focus.is_none() {
                        let at = self.drawn.at[i];
                        self.places.insert(self.drawn.content.dots[i].id.clone(), (at.x, at.y));
                    }
                }
                None => self.pan += response.drag_delta(),
            }
        }
        if response.drag_stopped() {
            self.dragged = None;
        }
        let hover = response.hover_pos();
        let over_dot = self.dragged.or_else(|| hover.and_then(|p| self.dot_at(area, p)));
        let over_line = hover.filter(|_| over_dot.is_none()).and_then(|p| self.line_at(area, p));
        if response.clicked()
            && let Some(p) = response.interact_pointer_pos()
        {
            match (self.dot_at(area, p), self.line_at(area, p)) {
                (Some(i), _) => self.select(Some(self.drawn.content.dots[i].id.clone())),
                (None, Some(l)) => (self.line, self.selected) = (Some(l), None),
                (None, None) => (self.line, self.selected) = (None, None),
            }
        }
        if std::mem::take(&mut self.reveal)
            && let Some(i) = self.drawn.content.dots.iter().position(|d| Some(&d.id) == self.selected.as_ref())
        {
            let inner = Rect::from_min_max(area.min + vec2(96.0, 160.0), area.max - vec2(96.0, 110.0));
            let p = self.on_screen(area, self.drawn.at[i]);
            if inner.is_positive() {
                self.pan += p.clamp(inner.min, inner.max) - p;
            }
        }
        self.search_jump(area);
        self.paint(&ui.painter().with_clip_rect(area), area, c, over_dot, over_line);
    }

    fn select(&mut self, dot: Option<String>) {
        self.selected = dot;
        self.line = None;
        self.reveal = true;
    }

    /// Searching brings the first match into view.
    fn search_jump(&mut self, area: Rect) {
        let query = self.search.trim().to_lowercase();
        if query == self.searched {
            return;
        }
        self.searched = query.clone();
        if query.chars().count() < 2 {
            return;
        }
        let found = self
            .drawn
            .content
            .dots
            .iter()
            .enumerate()
            .filter(|(_, d)| d.label.to_lowercase().contains(&query))
            .min_by_key(|(_, d)| !d.label.to_lowercase().starts_with(&query));
        if let Some((i, _)) = found {
            self.pan = vec2(area.width() / 2.0, area.height() * 0.4) - self.drawn.at[i] * self.zoom;
        }
    }

    fn paint(&self, p: &egui::Painter, area: Rect, c: &Colors, over_dot: Option<usize>, over_line: Option<usize>) {
        let content = &self.drawn.content;
        let zoom = self.zoom;
        let selected = self.selected.as_ref().and_then(|s| content.dots.iter().position(|d| d.id == *s));
        // The neighbourhood of what is picked stands out.
        let mut near: Option<Vec<bool>> = None;
        if let Some(i) = selected {
            let mut set = vec![false; content.dots.len()];
            set[i] = true;
            for l in &content.lines {
                if l.from == i || l.to == i {
                    (set[l.from], set[l.to]) = (true, true);
                }
            }
            near = Some(set);
        } else if let Some(l) = self.line.and_then(|l| content.lines.get(l)) {
            let mut set = vec![false; content.dots.len()];
            (set[l.from], set[l.to]) = (true, true);
            near = Some(set);
        }
        let query = self.search.trim().to_lowercase();
        let hits: Vec<bool> = content.dots.iter().map(|d| !query.is_empty() && d.label.to_lowercase().contains(&query)).collect();
        let searching = hits.iter().any(|h| *h);

        for (i, l) in content.lines.iter().enumerate() {
            let (a, b) = (self.on_screen(area, self.drawn.at[l.from]), self.on_screen(area, self.drawn.at[l.to]));
            if !area.intersects(Rect::from_two_pos(a, b).expand(2.0)) {
                continue;
            }
            let picked = self.line == Some(i);
            let lit = picked || (near.is_none() && query.is_empty()) || selected.is_some_and(|s| l.from == s || l.to == s);
            let color = if picked {
                c.primary
            } else {
                match l.kind {
                    LineKind::Tag => {
                        let tag = [l.from, l.to].into_iter().map(|d| &content.dots[d]).find(|d| d.kind == DotKind::Tag);
                        tag.and_then(|t| t.color).map_or(TAG_ORANGE, color)
                    }
                    LineKind::Folder => c.text_faint,
                }
            };
            let color = color.gamma_multiply(if lit { 0.95 } else { 0.18 });
            let width = if picked { 3.0 } else { 1.4 + l.strength * 1.1 } + if over_line == Some(i) { 2.0 } else { 0.0 };
            match l.kind {
                LineKind::Tag => {
                    p.line_segment([a, b], Stroke::new(width, color));
                }
                LineKind::Folder => {
                    p.extend(Shape::dashed_line(&[a, b], Stroke::new(width, color), 2.0, 4.0));
                }
            }
        }

        // A small graph has room for every name, even when it's zoomed out.
        let small = content.dots.len() <= 40;
        let far = zoom < if small { 0.25 } else { 0.65 };
        let close = zoom >= if small { 0.3 } else { 1.4 };
        let lifted = |i: usize| Some(i) == selected || near.as_ref().is_some_and(|n| n[i]);
        let order = (0..content.dots.len()).filter(|i| !lifted(*i)).chain((0..content.dots.len()).filter(|i| lifted(*i)));
        for i in order {
            let d = &content.dots[i];
            let at = self.on_screen(area, self.drawn.at[i]);
            if !area.expand(100.0).contains(at) {
                continue;
            }
            let on = Some(i) == selected;
            let dimmed = !hits[i] && near.as_ref().map_or(searching, |n| !n[i]);
            let fade = |color: Color32| if dimmed { color.gamma_multiply(0.25) } else { color };
            let label = on
                || hits[i]
                || Some(i) == over_dot
                || d.hub
                || close
                || (!far && (d.kind != DotKind::Notebook || d.lines >= 2 || near.as_ref().is_some_and(|n| n[i])));
            let dot_color = d.color.map_or(if d.kind == DotKind::Tag { TAG_ORANGE } else { c.primary }, color);
            let half = dot_height(d, on, zoom) / 2.0;
            if Some(i) == over_dot {
                p.circle_stroke(at, half + 4.0, Stroke::new(1.5, c.text_muted));
            }
            let mut below = at.y + half + 4.0;
            match d.kind {
                DotKind::Notebook => {
                    let r = half - if on { 7.0 } else { 0.0 };
                    if on || hits[i] {
                        p.circle(at, r + 6.0, fade(c.primary_soft), Stroke::new(2.0, fade(c.primary)));
                    }
                    p.circle(at, r - 1.0, fade(dot_color), Stroke::new(2.0, fade(if on { Color32::WHITE } else { c.card })));
                    if r >= 17.0 {
                        icon(p, at, sym::Description, r * 0.9, fade(Color32::WHITE), on);
                    }
                }
                DotKind::Tag => {
                    let ring = if on { c.primary } else { dot_color };
                    p.circle(at, 15.0, fade(if on { c.primary_soft } else { c.card }), Stroke::new(2.0, fade(ring)));
                    icon(p, at, sym::Sell, 15.0, fade(dot_color), true);
                }
                DotKind::Folder => {
                    let font = Weight::Normal.at(11.5);
                    let name = if label { widgets::text_width(p, &d.label, font.clone()).min(150.0) + 5.0 } else { 0.0 };
                    let chip = Rect::from_center_size(at, vec2(35.0 + name, 30.0));
                    p.rect_filled(chip, 10.0, fade(if on { c.primary_soft } else { c.field }));
                    widgets::dashed(p, chip, 10.0, fade(dot_color));
                    icon(p, pos2(chip.left() + 17.5, at.y), sym::Folder, 15.0, fade(dot_color), true);
                    if label {
                        let start = pos2(chip.left() + 30.0, at.y);
                        text(p, start, Align2::LEFT_CENTER, &d.label, font, fade(c.text), 150.0);
                    }
                    continue;
                }
            }
            if label {
                let font = Weight::Normal.at(if on { 13.0 } else { 11.5 });
                if on {
                    let w = widgets::text_width(p, &d.label, font.clone()).min(190.0);
                    let pill = Rect::from_min_size(pos2(at.x - w / 2.0 - 8.0, below), vec2(w + 16.0, 22.0));
                    p.rect(pill, 11.0, c.card, Stroke::new(1.2, c.primary), StrokeKind::Inside);
                    below += 3.0;
                }
                text(p, pos2(at.x, below), Align2::CENTER_TOP, &d.label, font, fade(c.text), 190.0);
            }
        }
    }

    /// The empty states.
    fn nothing(&mut self, ui: &mut Ui, area: Rect, cx: &Cx) -> Option<Cmd> {
        let c = cx.colors;
        let off = !self.filters.tags && !self.filters.folders;
        let (symbol, bg, fg, title, hint) = if cx.library.notebooks.is_empty() {
            let hint = "Create your first notebook or canvas to see how your ideas connect here.";
            (sym::Hub, c.primary_soft, c.on_primary_soft, crate::lang::t("No notes in your library yet"), hint)
        } else if off {
            let hint = "Turn on Tags or Folders in Filters to show connections.";
            (sym::Tune, c.field, c.text_muted, crate::lang::t("All filters are off"), hint)
        } else {
            let hint = if crate::lang::TR.get(){"Bağlantıları görmek için defterlere etiket ekle veya filtrelerden Klasörler’i aç."}else{"Add tags to notebooks, or turn on Folders in Filters, to see how they connect."};
            (sym::Link, c.field, c.primary, crate::lang::t("No connections yet"), hint)
        };
        let mid = area.center();
        let p = ui.painter();
        let tile = Rect::from_center_size(mid - vec2(0.0, 60.0), Vec2::splat(64.0));
        p.rect_filled(tile, 20.0, bg);
        icon(p, tile.center(), symbol, 34.0, fg, true);
        text(p, mid, Align2::CENTER_CENTER, title, Weight::DisplaySemiBold.at(18.9), c.text, area.width() - 48.0);
        text(p, mid + vec2(0.0, 28.0), Align2::CENTER_CENTER, hint, theme::body(), c.text_muted, area.width() - 48.0);
        let buttons = Rect::from_center_size(mid + vec2(0.0, 76.0), vec2(260.0, 46.0));
        let mut row = ui.new_child(UiBuilder::new().id_salt("graph-empty").max_rect(buttons).layout(Layout::top_down(Align::Center)));
        let mut cmd = None;
        if cx.library.notebooks.is_empty() {
            if button(&mut row, &c, crate::lang::t("New notebook"), Some(sym::Add), ButtonKind::Primary, true).clicked() {
                cmd = Some(Cmd::Show(Dialog::new_notebook(Kind::Pages)));
            }
        } else if off && button(&mut row, &c, crate::lang::t("Reset filters"), None, ButtonKind::Secondary, true).clicked() {
            self.filters = Filters::default();
        }
        cmd
    }

    /// Search, filters and the line under them: the legend, or what is focused.
    fn controls(&mut self, ui: &mut Ui, area: Rect, cx: &Cx) -> Option<Cmd> {
        let c = cx.colors;
        let mut at = area.min + vec2(PAD, 20.0);
        let field = Rect::from_min_size(at, vec2(224.0, 40.0));
        blocker(ui, field, "search");
        let tint = if self.search.is_empty() { c.text_muted } else { c.primary };
        let look =
            FieldLook { hint: crate::lang::t("Search dot or note…"), font: theme::label(), radius: 20.0, icon: Some((sym::Search, tint, false)), take_focus: false };
        widgets::text_field(ui, field, "graph-search", &c, &mut self.search, look);
        at.x = field.right() + 8.0;

        let on = usize::from(self.filters.tags) + usize::from(self.filters.folders);
        let filters = pill(ui, &c, &mut at, sym::Tune, &if crate::lang::TR.get(){format!("Filtreler · {on} açık")}else{format!("Filters · {on} on")}, true, "filters");
        self.filter_card(&filters, &c, cx.library);
        let n = self.drawn.content.unconnected.len();
        if pill(ui, &c, &mut at, sym::LinkOff, &if crate::lang::TR.get(){format!("Bağlantısız ({n})")}else{format!("Unconnected ({n})")}, false, "unconnected").clicked() {
            self.unconnected_open = true;
        }

        let top = area.min.y + 70.0;
        if let Some(focus) = self.focus.clone() {
            self.focus_pill(ui, pos2(area.left() + PAD, top), &c, cx.library, &focus);
        } else if !self.drawn.content.dots.is_empty() {
            // The legend.
            let entries: Vec<(&str, Color32, &str)> = [(sym::Sell, TAG_ORANGE, "Tag"), (sym::Folder, c.text_muted, crate::lang::t("Folder"))]
                .into_iter()
                .filter(|e| if e.2 == "Tag" { self.filters.tags } else { self.filters.folders })
                .collect();
            if !entries.is_empty() {
                let width: f32 = 16.0 + entries.iter().map(|e| 21.0 + widgets::text_width(ui.painter(), e.2, theme::meta()) + 8.0).sum::<f32>();
                let card = Rect::from_min_size(pos2(area.left() + PAD, top), vec2(width, 28.0));
                let p = ui.painter();
                p.rect(card, 14.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
                let mut x = card.left() + 12.0;
                for (symbol, tint, label) in entries {
                    icon(p, pos2(x + 6.5, card.center().y), symbol, 13.0, tint, true);
                    x += 21.0;
                    x = text(p, pos2(x, card.center().y), Align2::LEFT_CENTER, label, theme::meta(), c.text_muted, 80.0).right() + 8.0;
                }
            }
        }
        None
    }

    fn filter_card(&mut self, button: &Response, c: &Colors, lib: &Library) {
        if button.clicked() {
            self.scope_open = false;
        }
        let frame = egui::Frame::new()
            .fill(c.card)
            .stroke(Stroke::new(1.0, c.outline))
            .corner_radius(20)
            .inner_margin(16)
            .shadow(theme::shadow(16.0));
        egui::Popup::menu(button).frame(frame).gap(10.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(292.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
            widgets::caps(ui.painter(), head.left_center(), Align2::LEFT_CENTER, crate::lang::t("SHOW CONNECTIONS"), 12.0, c.text_muted);
            let x = Rect::from_center_size(pos2(head.right() - 14.0, head.center().y), Vec2::splat(28.0));
            if widgets::icon_button(ui, x, "close-filters", c, sym::Close, 16.0, c.text_muted, c.field, crate::lang::t("Close filters")).clicked() {
                ui.close();
            }
            let rows = [
                (sym::Sell, TAG_ORANGE, crate::lang::t("Tags · Solid line"), &mut self.filters.tags),
                (sym::Folder, c.text_muted, crate::lang::t("Folders · Grouping"), &mut self.filters.folders),
            ];
            for (symbol, tint, label, value) in rows {
                let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                hover_veil(ui.painter(), row, 10.0, c, &response);
                icon(ui.painter(), pos2(row.left() + 9.0, row.center().y), symbol, 18.0, tint, false);
                let at = pos2(row.left() + 28.0, row.center().y);
                text(ui.painter(), at, Align2::LEFT_CENTER, label, Weight::Medium.at(13.5), c.text, 200.0);
                let place = Rect::from_min_size(pos2(row.right() - 44.0, row.center().y - 13.0), vec2(44.0, 26.0));
                let mut side = ui.new_child(UiBuilder::new().id_salt(label).max_rect(place));
                let switch = widgets::switch(&mut side, c, *value);
                if response.clicked() || switch.clicked() {
                    *value = !*value;
                }
            }
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(line, 0.0, c.outline);
            let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
            hover_veil(ui.painter(), row, 10.0, c, &response);
            text(ui.painter(), row.left_center(), Align2::LEFT_CENTER, crate::lang::t("Scope"), theme::label(), c.text_muted, 80.0);
            let name = self.filters.scope.as_deref().and_then(|s| lib.folder(s)).map_or(crate::lang::t("All folders"), |f| &f.name);
            let font = Weight::SemiBold.at(12.5);
            let w = widgets::text_width(ui.painter(), name, font.clone()).min(180.0) + 44.0;
            let chip = Rect::from_min_size(pos2(row.right() - w, row.top()), vec2(w, 32.0));
            ui.painter().rect_filled(chip, 16.0, c.field);
            let at = pos2(chip.left() + 12.0, chip.center().y);
            text(ui.painter(), at, Align2::LEFT_CENTER, name, font, c.text, 180.0);
            icon(ui.painter(), pos2(chip.right() - 18.0, chip.center().y), sym::ExpandMore, 16.0, c.text_muted, false);
            if response.clicked() {
                self.scope_open = !self.scope_open;
            }
            if self.scope_open {
                let mut folders: Vec<_> = lib.folders.iter().collect();
                folders.sort_by_key(|f| f.name.to_lowercase());
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let all = std::iter::once((None, crate::lang::t("All folders")));
                    for (id, name) in all.chain(folders.iter().map(|f| (Some(f.id.clone()), f.name.as_str()))) {
                        let selected = self.filters.scope == id;
                        let item = widgets::Item { label: name, icon: Some(sym::Folder), selected, ..Default::default() };
                        if widgets::menu_item(ui, c, item) {
                            self.filters.scope = id;
                            self.scope_open = false;
                        }
                    }
                });
            }
        });
    }

    fn focus_pill(&mut self, ui: &mut Ui, at: Pos2, c: &Colors, lib: &Library, focus: &str) {
        let title = format!("Focused: {}", lib.notebook(focus).map_or(crate::lang::t("Notebook"), |n| &n.title));
        let font = Weight::SemiBold.at(13.0);
        let name = widgets::text_width(ui.painter(), &title, font.clone()).min(240.0);
        let card = Rect::from_min_size(at, vec2(12.0 + 25.0 + name + 8.0 + 124.0 + 8.0 + 104.0 + 6.0, 40.0));
        blocker(ui, card, "focus");
        ui.painter().rect(card, 20.0, c.card, Stroke::new(1.2, c.primary), StrokeKind::Inside);
        let y = card.center().y;
        icon(ui.painter(), pos2(card.left() + 21.0, y), sym::Hub, 17.0, c.primary, false);
        text(ui.painter(), pos2(card.left() + 37.0, y), Align2::LEFT_CENTER, &title, font, c.text, 240.0);
        let mut x = card.left() + 37.0 + name + 8.0;
        for (label, two) in [("1 step", false), ("2 steps", true)] {
            let r = Rect::from_min_size(pos2(x, y - 14.0), vec2(60.0, 28.0));
            let response = hit(ui, r, label);
            let p = ui.painter();
            let on = self.two_steps == two;
            p.rect_filled(r, 14.0, if on { c.primary_soft } else { c.field });
            hover_veil(p, r, 14.0, c, &response);
            let fg = if on { c.on_primary_soft } else { c.text_muted };
            text(p, r.center(), Align2::CENTER_CENTER, label, Weight::Normal.at(12.0), fg, 60.0);
            if response.clicked() {
                self.two_steps = two;
            }
            x += 62.0;
        }
        let r = Rect::from_min_size(pos2(x + 6.0, y - 14.0), vec2(104.0, 28.0));
        let response = hit(ui, r, "whole-graph");
        let p = ui.painter();
        p.rect_filled(r, 14.0, c.field);
        hover_veil(p, r, 14.0, c, &response);
        text(p, r.center(), Align2::CENTER_CENTER, crate::lang::t("Whole graph"), Weight::SemiBold.at(12.0), c.primary, 100.0);
        if response.clicked() {
            self.focus = None;
        }
    }

    fn zoom_bar(&mut self, ui: &mut Ui, area: Rect, c: &Colors) {
        let card = Rect::from_min_size(pos2(area.left() + PAD, area.bottom() - 64.0), vec2(186.0, 40.0));
        blocker(ui, card, "zoom");
        let p = ui.painter();
        widgets::shadow(p, card, 20.0, 12, Color32::from_black_alpha(90));
        p.rect(card, 20.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        let y = card.center().y;
        let fit = Rect::from_min_size(pos2(card.left() + 10.0, y - 13.0), vec2(52.0, 26.0));
        let response = hit(ui, fit, "graph-fit");
        let p = ui.painter();
        hover_veil(p, fit, 12.0, c, &response);
        icon(p, pos2(fit.left() + 15.0, y), sym::FitScreen, 18.0, c.text_muted, false);
        let font = Weight::SemiBold.at(12.5);
        text(p, pos2(fit.left() + 28.0, y), Align2::LEFT_CENTER, crate::lang::t("Fit"), font.clone(), c.text, 30.0);
        p.vline(fit.right() + 8.0, (y - 8.0)..=(y + 8.0), Stroke::new(1.0, c.outline));
        let percent = format!("{}%", (self.zoom * 100.0).round());
        text(p, pos2(card.left() + 133.0, y), Align2::CENTER_CENTER, &percent, font, c.text, 50.0);
        if response.clicked() {
            self.zoom_to_fit(area);
        }
        for (x, symbol, tip, factor) in [(91.0, sym::Remove, crate::lang::t("Zoom out"), 0.8), (166.0, sym::Add, crate::lang::t("Zoom in"), 1.25)] {
            let r = Rect::from_center_size(pos2(card.left() + x, y), Vec2::splat(28.0));
            if widgets::icon_button(ui, r, tip, c, symbol, 17.0, c.text_muted, Color32::TRANSPARENT, tip).clicked() {
                self.zoom_around(area, area.center(), factor);
            }
        }
    }

    /// Why two dots are joined, with the way into the notebook.
    fn line_card(&mut self, ui: &mut Ui, area: Rect, c: &Colors, lib: &Library, cmd: &mut Option<Cmd>) {
        let Some(line) = self.line.and_then(|l| self.drawn.content.lines.get(l)) else { return };
        let notebook = [line.from, line.to]
            .into_iter()
            .map(|d| &self.drawn.content.dots[d])
            .find(|d| d.kind == DotKind::Notebook)
            .and_then(|d| lib.notebook(d.item()));
        let height = if notebook.is_some() { 92.0 } else { 54.0 };
        let card = Rect::from_min_size(pos2(area.center().x - 150.0, area.bottom() - 24.0 - height), vec2(300.0, height));
        blocker(ui, card, "line");
        let p = ui.painter();
        widgets::shadow(p, card, 18.0, 16, Color32::from_black_alpha(100));
        p.rect(card, 18.0, c.card, Stroke::new(1.5, c.primary), StrokeKind::Inside);
        let y = card.top() + 27.0;
        text(p, pos2(card.left() + 14.0, y), Align2::LEFT_CENTER, &line.reason, Weight::SemiBold.at(14.0), c.text, 240.0);
        let x = Rect::from_center_size(pos2(card.right() - 27.0, y), Vec2::splat(26.0));
        if widgets::icon_button(ui, x, "close-line", c, sym::Close, 16.0, c.text_muted, c.field, crate::lang::t("Close")).clicked() {
            self.line = None;
        }
        if let Some(n) = notebook {
            let row = Rect::from_min_size(card.min + vec2(14.0, 46.0), vec2(272.0, 36.0));
            let response = hit(ui, row, "line-open");
            let p = ui.painter();
            p.rect_filled(row, 10.0, c.field);
            hover_veil(p, row, 10.0, c, &response);
            let at = pos2(row.left() + 12.0, row.center().y);
            text(p, at, Align2::LEFT_CENTER, &n.title, Weight::SemiBold.at(13.0), c.text, 220.0);
            icon(p, pos2(row.right() - 20.0, row.center().y), sym::OpenInNew, 16.0, c.primary, false);
            if response.clicked() {
                *cmd = Some(Cmd::Open(n.id.clone()));
            }
        }
    }

    /// The card of the picked dot.
    fn details(&mut self, ui: &mut Ui, card: Rect, i: usize, cx: &mut Cx, covers: &mut Covers, cmd: &mut Option<Cmd>) {
        let c = cx.colors;
        let Some(dot) = self.drawn.content.dots.get(i).cloned() else { return };
        blocker(ui, card, "details");
        ui.painter().rect(card, 22.0, c.card, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        let inner = card.shrink(16.0);
        let lib: &Library = cx.library;
        let close = Rect::from_center_size(pos2(inner.right() - 16.0, inner.top() + 16.0), Vec2::splat(32.0));
        if widgets::icon_button(ui, close, "close-details", &c, sym::Close, 18.0, c.text_muted, c.field, crate::lang::t("Close")).clicked() {
            self.selected = None;
        }
        let notebook = (dot.kind == DotKind::Notebook).then(|| lib.notebook(dot.item())).flatten();
        let shown: Vec<&str> = self.drawn.content.dots.iter().map(|d| d.id.as_str()).collect();
        let mut pick = None;

        let head;
        if let Some(n) = notebook {
            head = 60.0;
            let thumb = Rect::from_min_size(inner.min, vec2(46.0, 60.0));
            ui.painter().rect_filled(thumb, 8.0, c.desk);
            let at = covers::Fit::Top(Vec2::ZERO);
            covers::paint(covers, ui, cx.store, cx.gpu, cx.pdfs, n, thumb, 8.0, at, c.card, crate::model::now_ms());
            ui.painter().rect_stroke(thumb, 8.0, Stroke::new(1.0, c.outline), StrokeKind::Inside);
            let x = thumb.right() + 12.0;
            let room = close.left() - x - 8.0;
            text(ui.painter(), pos2(x, inner.top() + 2.0), Align2::LEFT_TOP, &n.title, Weight::DisplaySemiBold.at(17.0), c.text, room);
            let folder = path_text(lib, n.folder.as_deref()).unwrap_or_else(|| crate::lang::t("Not in a folder").into());
            text(ui.painter(), pos2(x, inner.top() + 28.0), Align2::LEFT_TOP, &folder, theme::meta(), c.text_muted, room);
        } else {
            head = 40.0;
            let tile = Rect::from_min_size(inner.min, Vec2::splat(40.0));
            ui.painter().rect_filled(tile, 12.0, c.primary_soft);
            let symbol = if dot.kind == DotKind::Folder { sym::Folder } else { sym::Sell };
            icon(ui.painter(), tile.center(), symbol, 20.0, dot.color.map_or(c.on_primary_soft, color), true);
            let x = tile.right() + 10.0;
            text(ui.painter(), pos2(x, inner.top()), Align2::LEFT_TOP, &dot.label, Weight::DisplaySemiBold.at(17.0), c.text, 220.0);
            let what = if dot.kind == DotKind::Folder { crate::lang::t("Folder") } else { "Tag" };
            let sub = format!("{what} · {}", plural(members(lib, &dot).len(), "note"));
            text(ui.painter(), pos2(x, inner.top() + 22.0), Align2::LEFT_TOP, &sub, theme::meta(), c.text_muted, 220.0);
        }

        let buttons = if notebook.is_some() { 58.0 } else { 0.0 };
        let body = Rect::from_min_max(pos2(inner.left(), inner.top() + head + 12.0), pos2(inner.right(), inner.bottom() - buttons));
        ui.scope_builder(UiBuilder::new().id_salt("graph-details").max_rect(body), |ui| {
            egui::ScrollArea::vertical().id_salt(&dot.id).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 8.0);
                if let Some(n) = notebook {
                    let kind = if n.kind == Kind::Canvas { crate::lang::t("Canvas").into() } else { plural(n.pages, "page") };
                    let links = plural(dot.lines, "connection");
                    let now = crate::model::now_ms();
                    let changed = time::relative(n.modified, now);
                    let created = time::relative(n.created, now);
                    let lines = [format!("{kind} · {links}"), format!("Changed {changed} · Created {created}")];
                    for line in lines {
                        ui.label(egui::RichText::new(line).font(theme::meta()).color(c.text_muted));
                    }
                    let tags: Vec<_> = n.tags.iter().filter_map(|t| lib.tag(t)).collect();
                    if !tags.is_empty() {
                        caps(ui, &c, &format!("TAGS ({})", tags.len()));
                        ui.horizontal_wrapped(|ui| {
                            for t in tags {
                                let used = lib.notebooks.iter().filter(|n| n.tags.contains(&t.id)).count();
                                let label = format!("{} · {}", t.name, plural(used, "note"));
                                let tint = t.color.map_or(c.primary, color);
                                if widgets::chip(ui, &c, &label, Some(tint), false, false).clicked() {
                                    let dot = format!("t:{}", t.id);
                                    pick = shown.contains(&dot.as_str()).then_some(dot);
                                }
                            }
                        });
                    }
                } else {
                    let found = members(lib, &dot);
                    caps(ui, &c, &format!("NOTEBOOKS & PAGES ({})", found.len()));
                    for n in found {
                        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::click());
                        let p = ui.painter();
                        p.rect_filled(row, 12.0, c.field);
                        hover_veil(p, row, 12.0, &c, &response);
                        p.circle_filled(pos2(row.left() + 16.0, row.center().y), 4.5, lib.tag_color(&n.tags).map_or(c.primary, |t| color(t.1)));
                        let x = row.left() + 31.0;
                        let room = row.right() - x - 48.0;
                        text(p, pos2(x, row.center().y - 9.0), Align2::LEFT_CENTER, &n.title, Weight::SemiBold.at(13.5), c.text, room);
                        let folder = path_text(lib, n.folder.as_deref()).unwrap_or_else(|| crate::lang::t("Not in a folder").into());
                        text(p, pos2(x, row.center().y + 10.0), Align2::LEFT_CENTER, &folder, theme::meta(), c.text_muted, room);
                        let open = Rect::from_center_size(pos2(row.right() - 23.0, row.center().y), Vec2::splat(38.0));
                        let tip = format!("Open {}", n.title);
                        let key = ("open-note", &n.id);
                        if widgets::icon_button(ui, open, key, &c, sym::OpenInNew, 17.0, c.text_muted, Color32::TRANSPARENT, &tip).clicked() {
                            *cmd = Some(Cmd::Open(n.id.clone()));
                        } else if response.clicked() {
                            let dot = graph::notebook_dot(&n.id);
                            if shown.contains(&dot.as_str()) {
                                pick = Some(dot);
                            } else {
                                *cmd = Some(Cmd::Open(n.id.clone()));
                            }
                        }
                    }
                }
            });
        });
        if let Some(n) = notebook {
            let row = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 46.0), inner.max);
            let mut left = ui.new_child(UiBuilder::new().id_salt("graph-buttons").max_rect(row).layout(Layout::left_to_right(Align::Center)));
            if button(&mut left, &c, crate::lang::t("Open"), Some(sym::OpenInNew), ButtonKind::Primary, true).clicked() {
                *cmd = Some(Cmd::Open(n.id.clone()));
            }
            if button(&mut left, &c, crate::lang::t("Focus"), Some(sym::Hub), ButtonKind::Secondary, true).clicked() {
                self.focus = Some(n.id.clone());
                self.selected = None;
            }
        }
        if let Some(dot) = pick {
            self.select(Some(dot));
        }
    }

    /// Notebooks nothing connects, each with a way to tag it.
    fn unconnected(&mut self, ctx: &egui::Context, cx: &Cx) -> Option<Cmd> {
        let c = cx.colors;
        let lib: &Library = cx.library;
        let notes: Vec<_> = self.drawn.content.unconnected.iter().filter_map(|id| lib.notebook(id)).collect();
        let (mut out, outside) = tasks_ui::dialog(ctx, "graph-unconnected", &c, 500.0, 14.0, |ui| {
            let mut out = None;
            let title = format!("Unconnected notes ({})", notes.len());
            ui.label(egui::RichText::new(title).font(theme::dialog_title()).color(c.text));
            if notes.is_empty() {
                let words = "Every notebook in your library has at least one connection.";
                ui.label(egui::RichText::new(words).font(theme::body()).color(c.text_muted));
            } else {
                let height = (ui.ctx().content_rect().height() - 260.0).min(360.0);
                egui::ScrollArea::vertical().max_height(height).show_rows(ui, 54.0, notes.len(), |ui, range| {
                    for n in &notes[range] {
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(row, 12.0, c.field);
                        let x = row.left() + 12.0;
                        text(p, pos2(x, row.center().y - 9.0), Align2::LEFT_CENTER, &n.title, Weight::SemiBold.at(13.5), c.text, 320.0);
                        let folder = path_text(lib, n.folder.as_deref()).unwrap_or_else(|| crate::lang::t("Not in a folder").into());
                        text(p, pos2(x, row.center().y + 10.0), Align2::LEFT_CENTER, &folder, theme::meta(), c.text_muted, 320.0);
                        let add = Rect::from_min_size(pos2(row.right() - 86.0, row.center().y - 15.0), vec2(74.0, 30.0));
                        let response = hit(ui, add, ("add-tag", &n.id));
                        let p = ui.painter();
                        p.rect_filled(add, 15.0, c.card);
                        hover_veil(p, add, 15.0, &c, &response);
                        text(p, add.center(), Align2::CENTER_CENTER, crate::lang::t("Add tag"), Weight::SemiBold.at(12.0), c.text, 70.0);
                        if response.clicked() {
                            out = Some(Cmd::Show(Dialog::PickTags(Target::Notebook(n.id.clone()))));
                        }
                    }
                });
            }
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 46.0), Layout::right_to_left(Align::Center), |ui| {
                if button(ui, &c, crate::lang::t("Done"), None, ButtonKind::Primary, true).clicked() {
                    self.unconnected_open = false;
                }
            });
            out
        });
        if outside || out.is_some() {
            self.unconnected_open = false;
        }
        out.take()
    }
}

/// The notebooks with this tag or in this folder.
fn members<'a>(lib: &'a Library, dot: &Dot) -> Vec<&'a crate::model::NotebookMeta> {
    let item = dot.item();
    lib.notebooks
        .iter()
        .filter(|n| match dot.kind {
            DotKind::Folder => n.folder.as_deref() == Some(item),
            _ => n.tags.iter().any(|t| t == item),
        })
        .collect()
}

fn caps(ui: &mut Ui, c: &Colors, label: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(label).font(Weight::SemiBold.at(11.0)).color(c.text_muted));
}
