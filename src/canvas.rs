//! The open notebook on screen: paper, scrolling and zoom, the drawing tools, undo and the ring.
//! No buttons here; the bars in `editor_ui.rs` call the public functions.
//!
//! Three kinds of coordinates:
//! - page: points, from a page's top left corner. Strokes are stored in these.
//! - world: points, all pages stacked (or the endless canvas itself).
//! - screen: egui's logical pixels. `View` turns world into screen.

mod objects;
mod pictures;
pub mod tablet;
use crate::gpu::{Batch, Renderer};
use crate::ink::{self, Bounds, HIGHLIGHTER_ALPHA, HIGHLIGHTER_WIDTHS, LineStyle, PenType, Pt, Rgba, Stroke, Tip};
use crate::model::{Kind, Notebook, Page, PageStyle, Template};
use crate::pdf::Pdfs;
use crate::pen::{Phase, Sample};
use crate::templates::{self, Mark, Shape};
use crate::theme::{Colors, Weight};
use eframe::egui::{self, Color32, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tool {
    #[default]
    Pen,
    Highlighter,
    Eraser,
    Lasso,
}

/// Three width circles, which one is picked, and a width outside them (from a favourite pen).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Widths {
    pub values: [f32; 3],
    pub selected: usize,
    pub custom: Option<f32>,
}

impl Widths {
    fn new(values: [f32; 3]) -> Widths {
        Widths { values, selected: 1, custom: None }
    }

    pub fn current(&self) -> f32 {
        self.custom.unwrap_or(self.values[self.selected.min(2)])
    }

    pub fn pick(&mut self, i: usize) {
        self.selected = i;
        self.custom = None;
    }

    /// Changes the picked circle's number.
    pub fn set_current(&mut self, width: f32) {
        match &mut self.custom {
            Some(c) => *c = width,
            None => self.values[self.selected.min(2)] = width,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PenSettings {
    pub color: Rgba,
    pub widths: Widths,
    pub pressure: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EraserFilter {
    #[default]
    All,
    InkOnly,
    HighlighterOnly,
}

/// Eraser radius on screen (the same at any zoom): small, medium, large.
pub const ERASER_RADII: [f32; 3] = [5.0, 11.0, 22.0];

pub const INK_LIGHT: [Rgba; 6] = [
    [0x1B, 0x1B, 0x1F, 255],
    [0x3B, 0x5B, 0xDB, 255],
    [0xE0, 0x31, 0x31, 255],
    [0x2F, 0x9E, 0x44, 255],
    [0xF5, 0x9F, 0x00, 255],
    [0x9C, 0x36, 0xB5, 255],
];
pub const INK_DARK: [Rgba; 6] = [
    [0xF1, 0xF3, 0xF5, 255],
    [0x74, 0xC0, 0xFC, 255],
    [0xFF, 0x87, 0x87, 255],
    [0x69, 0xDB, 0x7C, 255],
    [0xFF, 0xD4, 0x3B, 255],
    [0xDA, 0x77, 0xF2, 255],
];

/// A pen saved for one-tap reuse.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favourite {
    pub kind: PenType,
    pub color: Rgba,
    pub width: f32,
}

/// What the tools remember; saved with the app's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub tablet: tablet::Profile,
    pub turkish: bool,
    pub stabilize: u8,
    pub hold: bool,
    pub snap: bool,
    pub straight_marker: bool,
    pub shapes: bool,
    pub handwriting: bool,
    pub tool: Tool,
    pub pen: PenType,
    /// By `PenType as usize`.
    pub pens: [PenSettings; 4],
    pub line: LineStyle,
    /// The calligraphy nib, in degrees.
    pub nib: i32,
    pub highlighter_color: Rgba,
    pub highlighter_widths: Widths,
    pub eraser_whole: bool,
    pub eraser_size: usize,
    pub eraser_filter: EraserFilter,
    // Old releases persisted true even when the user never opted in.
    // Keep automatic return available as an explicit, persistent preference.
    #[serde(rename = "return_after_one_erase")]
    pub back_to_pen_after_erasing: bool,
    pub lasso_rectangle: bool,
    pub lasso_touch: bool,
    /// The colour swatches for light and for dark paper.
    pub palette_light: Vec<Rgba>,
    pub palette_dark: Vec<Rgba>,
    pub favourites: Vec<Favourite>,
}

impl Default for Tools {
    fn default() -> Self {
        Tools {
            tablet: Default::default(),
            turkish:false, stabilize:0, hold:true, snap:true, straight_marker:false, shapes:true, handwriting:false,
            tool: Tool::Pen,
            pen: PenType::Ballpoint,
            pens: PenType::ALL.map(|p| PenSettings { color: INK_LIGHT[0], widths: Widths::new(p.widths().2), pressure: p.start_pressure() }),
            line: LineStyle::Solid,
            nib: 45,
            highlighter_color: INK_LIGHT[4],
            highlighter_widths: Widths::new(HIGHLIGHTER_WIDTHS.2),
            eraser_whole: false,
            eraser_size: 1,
            eraser_filter: EraserFilter::All,
            back_to_pen_after_erasing: false,
            lasso_rectangle: false,
            lasso_touch: false,
            palette_light: INK_LIGHT.to_vec(),
            palette_dark: INK_DARK.to_vec(),
            favourites: vec![],
        }
    }
}

impl Tools {
    pub fn pen_settings(&mut self) -> &mut PenSettings {
        &mut self.pens[self.pen as usize]
    }

    fn eraser_radius(&self) -> f32 {
        ERASER_RADII[self.eraser_size.min(2)]
    }

    /// Tip, colour and width of the next stroke. A mouse has no pressure: it draws at full width.
    fn brush(&self, mouse: bool) -> (Tip, Rgba, f32) {
        if self.tool == Tool::Highlighter {
            let [r, g, b, _] = self.highlighter_color;
            return (Tip::Highlighter, [r, g, b, HIGHLIGHTER_ALPHA], self.highlighter_widths.current());
        }
        let p = &self.pens[self.pen as usize];
        let tip = Tip::Pen { kind: self.pen, line: self.line, pressure: if mouse { 0 } else { p.pressure }, nib: self.nib };
        (tip, p.color, p.widths.current())
    }
}

#[derive(Clone, Copy, Debug)]
struct View {
    /// Screen pixels per point.
    scale: f32,
    /// World point at the canvas's top left corner.
    origin: Vec2,
}

enum Undo {
    Strokes { page: String, strokes: Vec<Arc<Stroke>>, objects: Option<Vec<crate::model::Object>> },
    /// The whole page list (adding, deleting, new paper). Strokes are shared, so this is small.
    Pages(Vec<Page>),
}

enum Gesture {
    Draw { page: usize, stroke: Stroke, start_ms: f64, anchor: Vec2, since: std::time::Instant, held: bool, shape: Option<Vec<Pt>>, preview: Option<Arc<Stroke>> },
    Erase { page: usize, before: Vec<Arc<Stroke>>, objects: Option<Vec<crate::model::Object>>, last: [f32; 2], from_button: bool },
    Lasso { page: usize, points: Vec<[f32; 2]> },
    MoveSelection { last: Pos2 },
    MoveObject { last: Pos2 },
    /// Pulling a corner: `anchor` is the opposite corner, `grip` where the corner was. Both on screen.
    ScaleSelection { anchor: Pos2, grip: Pos2 },
    Pan { last: Pos2 },
}

pub struct Selection {
    pub page: usize,
    pub strokes: Vec<Arc<Stroke>>,
    /// Pictures of the page, by their place in its objects.
    pictures: Vec<usize>,
    bounds: Bounds,
    /// How far it has been dragged but not yet put down, in points.
    offset: Vec2,
    /// How much it is being enlarged, around this point of the page.
    scale: f32,
    anchor: Vec2,
}

impl Selection {
    fn is_moving(&self) -> bool {
        self.offset != Vec2::ZERO || self.scale != 1.0
    }

    /// Where a point of it is now, on its page.
    fn place(&self, x: f32, y: f32) -> Vec2 {
        self.anchor + (vec2(x, y) - self.anchor) * self.scale + self.offset
    }

    /// The stroke as it is now; `shift` takes it to another page.
    fn placed(&self, s: &Stroke, shift: Vec2) -> Stroke {
        let mut s = s.clone();
        for p in &mut s.pts {
            let to = self.place(p.x, p.y) + shift;
            (p.x, p.y) = (to.x, to.y);
        }
        s.width = (s.width * self.scale).clamp(0.05, 400.0);
        s.reshape();
        s
    }
}

/// What was copied here, for every open notebook.
static CLIPBOARD: Mutex<pictures::Copied> = Mutex::new(pictures::Copied::NONE);

/// Where a notebook was left. `x`, `y`: the point at the top left of the free area, from the corner of
/// `page` (None on the endless canvas). `zoom`: 1 = the page fits the width.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewState {
    pub page: Option<crate::model::Id>,
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
    pub zoom_locked: bool,
}

/// What the pointer did, from the pen or the mouse alike. Screen coordinates.
struct Input {
    phase: Phase,
    pos: Pos2,
    pressure: f32,
    erase: bool,
    mouse: bool,
    time_ms: f64,
}

const PAGE_GAP: f32 = 28.0;
/// Free space beside a page at 100 %, on screen.
const MARGIN: f32 = 24.0;
const MIN_ZOOM: f32 = 0.35;
const MAX_ZOOM: f32 = 6.0;
const UNDO_STEPS: usize = 200;

pub struct Canvas {
    pub tablet: tablet::State,
    objects:objects::State,
    pub book: Notebook,
    pub selection: Option<Selection>,
    /// Shown dark: light paper turns dark and dark ink light. Stored colours stay as they are.
    pub view_only: bool,
    pub zoom_locked: bool,
    /// When the view last moved (egui time), for the page/zoom chip.
    pub moved_at: f64,
    changed: bool,
    view: Option<View>,
    size: Vec2,
    top: f32,
    undo: Vec<Undo>,
    redo: Vec<Undo>,
    gesture: Option<Gesture>,
    /// The pen went down on a button, not on the paper: leave it alone until it lifts.
    pen_elsewhere: bool,
    /// The pen is touching. egui then reports a held mouse button too, which is not a mouse.
    pen_down: bool,
    tool_before_erasing: Option<Tool>,
    /// Takes the keys. With two notebooks side by side only one does.
    pub active: bool,
    /// Something went down on this paper since the last look.
    touched: bool,
    /// Where to start when it is first shown.
    restore: Option<ViewState>,
}

impl Canvas {
    #[cfg(feature="screenshots")]
    pub fn preview_region(&mut self){self.select_object(0,&[[110.,170.],[290.,310.]]);}

    pub fn new(book: Notebook) -> Canvas {
        Canvas {
            book,
            tablet:Default::default(),
            objects:Default::default(),
            selection: None,
            view_only: false,
            zoom_locked: false,
            moved_at: f64::NEG_INFINITY,
            changed: false,
            view: None,
            size: Vec2::ZERO,
            top: 0.0,
            undo: vec![],
            redo: vec![],
            gesture: None,
            pen_elsewhere: false,
            pen_down: false,
            tool_before_erasing: None,
            active: true,
            touched: false,
            restore: None,
        }
    }

    // ---- For the bars -------------------------------------------------------------------------

    /// True once after something changed that needs saving.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    pub fn take_touched(&mut self) -> bool {
        std::mem::take(&mut self.touched)
    }

    /// Opens where it was left.
    pub fn start_at(&mut self, state: ViewState) {
        self.restore = Some(state);
    }

    pub fn view_state(&self) -> Option<ViewState> {
        // Never shown: then it is still where it was.
        let Some(v) = self.view else { return self.restore.clone() };
        let at = v.origin + vec2(0.0, self.top / v.scale);
        let i = if self.endless() { 0 } else { self.tops().iter().rposition(|t| *t <= at.y).unwrap_or(0) };
        let from = at - self.page_origin(i);
        let page = (!self.endless()).then(|| self.book.pages[i].id.clone());
        Some(ViewState { page, x: from.x, y: from.y, zoom: self.zoom(), zoom_locked: self.zoom_locked })
    }

    fn restored(&mut self, s: ViewState) -> Option<View> {
        let i = match &s.page {
            Some(id) => self.book.pages.iter().position(|p| p.id == *id)?,
            None if self.endless() => 0,
            None => return None,
        };
        if !(s.x.is_finite() && s.y.is_finite() && s.zoom.is_finite()) {
            return None;
        }
        self.zoom_locked = s.zoom_locked;
        let scale = s.zoom.clamp(MIN_ZOOM, MAX_ZOOM) * self.fit_scale();
        Some(View { scale, origin: self.page_origin(i) + vec2(s.x, s.y - self.top / scale) })
    }

    pub fn is_busy(&self) -> bool {
        self.gesture.is_some()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(u) = self.undo.pop() {
            let back = self.swap(u);
            self.redo.extend(back);
        }
    }

    pub fn redo(&mut self) {
        if let Some(r) = self.redo.pop() {
            let back = self.swap(r);
            self.undo.extend(back);
        }
    }

    /// 1.0 = the page fits the width.
    pub fn zoom(&self) -> f32 {
        self.view.map_or(1.0, |v| v.scale / self.fit_scale())
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom_at(pos2(self.size.x / 2.0, (self.top + self.size.y) / 2.0), zoom / self.zoom());
    }

    /// Shows the whole current page.
    pub fn fit_page(&mut self) {
        let i = self.current_page();
        let height = self.book.pages[i].style.height;
        let scale = ((self.size.y - self.top - 2.0 * MARGIN) / height).min(self.fit_scale());
        self.set_zoom(scale / self.fit_scale());
        self.go_to_page(i);
    }

    pub fn current_page(&self) -> usize {
        let Some(v) = self.view else { return 0 };
        let middle = v.origin.y + (self.top + self.size.y) / 2.0 / v.scale;
        let tops = self.tops();
        tops.iter().rposition(|t| *t - PAGE_GAP / 2.0 <= middle).unwrap_or(0)
    }

    pub fn go_to_page(&mut self, i: usize) {
        let tops = self.tops();
        if let (Some(v), Some(y)) = (&mut self.view, tops.get(i)) {
            v.origin.y = y - (self.top + 12.0) / v.scale;
        }
        self.keep_in_view();
    }

    /// Adds a page like page `after` right behind it.
    pub fn add_page(&mut self, after: usize) {
        self.remember_pages();
        let page = self.book.pages[after].like();
        self.book.pages.insert(after + 1, page);
        self.touch();
        self.go_to_page(after + 1);
    }

    /// A new empty page at position `at`, looking like the one before it. The view stays put.
    pub fn insert_page(&mut self, at: usize) {
        if self.endless() {
            return;
        }
        let at = at.min(self.book.pages.len());
        let page = self.book.pages[at.saturating_sub(1)].like();
        self.restructure(|pages| pages.insert(at, page));
    }

    /// A copy of page `i`, ink and all, right behind it.
    pub fn duplicate_page(&mut self, i: usize) {
        let Some(source) = self.book.pages.get(i) else { return };
        // Strokes of its own: they are told apart by their address.
        let strokes = source.strokes.iter().map(|s| Arc::new((**s).clone())).collect();
        let copy = Page { objects: source.objects.clone(), strokes, pdf: source.pdf.clone(), ..Page::new(source.style) };
        self.restructure(|pages| pages.insert(i + 1, copy));
    }

    /// Moves page `from` so that it ends up at position `to`.
    pub fn move_page(&mut self, from: usize, to: usize) {
        let n = self.book.pages.len();
        if from >= n || to >= n || from == to {
            return;
        }
        self.restructure(|pages| {
            let page = pages.remove(from);
            pages.insert(to, page);
        });
    }

    /// Moves the pages at `picked` together, to `at` among the pages that stay.
    pub fn move_pages(&mut self, picked: &[usize], at: usize) {
        let (mut moving, mut rest) = (vec![], vec![]);
        for (i, page) in self.book.pages.iter().enumerate() {
            if picked.contains(&i) { &mut moving } else { &mut rest }.push(page.clone());
        }
        let at = at.min(rest.len());
        rest.splice(at..at, moving);
        if rest.iter().zip(&self.book.pages).any(|(a, b)| a.id != b.id) {
            self.restructure(|pages| *pages = rest);
        }
    }

    /// Deletes several pages at once; one page always stays.
    pub fn delete_pages(&mut self, picked: &[usize]) {
        let doomed = (0..self.book.pages.len()).filter(|i| picked.contains(i)).count();
        if doomed == 0 || doomed == self.book.pages.len() {
            return;
        }
        self.restructure(|pages| {
            let mut i = 0;
            pages.retain(|_| {
                i += 1;
                !picked.contains(&(i - 1))
            });
        });
    }

    /// One undoable change to the page list; the page in view stays in view.
    fn restructure(&mut self, change: impl FnOnce(&mut Vec<Page>)) {
        let current = self.current_page();
        let id = self.book.pages[current].id.clone();
        self.remember_pages();
        self.selection = None;
        change(&mut self.book.pages);
        self.touch();
        match self.book.pages.iter().position(|p| p.id == id) {
            Some(now) if now != current => self.go_to_page(now),
            _ => self.keep_in_view(),
        }
    }

    /// Puts pages (of a PDF, say) behind page `after` and goes to the first of them.
    pub fn insert_pages(&mut self, after: usize, pages: Vec<Page>) {
        if self.endless() || pages.is_empty() {
            return;
        }
        self.remember_pages();
        self.book.pages.splice(after + 1..after + 1, pages);
        self.touch();
        self.go_to_page(after + 1);
    }

    pub fn delete_page(&mut self, i: usize) {
        if self.book.pages.len() < 2 || i >= self.book.pages.len() {
            return;
        }
        self.remember_pages();
        self.selection = None;
        self.book.pages.remove(i);
        self.touch();
        self.keep_in_view();
    }

    pub fn clear_page(&mut self, i: usize) {
        self.selection = None;
        self.remember_pages();
        self.objects=Default::default();
        let page=&mut self.book.pages[i];
        page.objects.clear();
        page.strokes.clear();
        page.dirty=true;
        self.touch();
    }

    /// Gives page `i` another look and size. An own template's background must be in the assets.
    pub fn set_page_style(&mut self, i: usize, style: PageStyle) {
        self.remember_pages();
        let assets = &self.book.assets;
        self.book.pages[i].restyle(style, false, assets);
        self.touch();
        self.keep_in_view();
    }

    /// Gives every page this look; imported PDF pages keep their size. `keep_sizes`: all do,
    /// because the look was made on a PDF page.
    pub fn set_all_page_styles(&mut self, style: PageStyle, keep_sizes: bool) {
        self.remember_pages();
        for p in &mut self.book.pages {
            p.restyle(style, keep_sizes, &self.book.assets);
        }
        self.touch();
        self.keep_in_view();
    }

    /// Selects everything on a page, so that a picture of the selection bar can be taken.
    #[cfg(any(debug_assertions, feature="screenshots"))]
    pub fn select_all(&mut self, page: usize) {
        let strokes = self.book.pages[page].strokes.clone();
        self.select(page, strokes);
    }

    pub fn toggle_bookmark(&mut self, i: usize) {
        self.book.pages[i].bookmarked ^= true;
        self.touch();
    }

    pub fn paper_is_dark(&self) -> bool {
        self.book.pages.get(self.current_page()).is_some_and(|p| p.style.is_dark())
    }

    /// Where the selection is on screen, for the bar beside it.
    pub fn selection_rect(&self, canvas: Rect) -> Option<Rect> {
        let (s, v) = (self.selection.as_ref()?, self.view?);
        let page = self.page_origin(s.page);
        let b = s.bounds;
        let to = |x: f32, y: f32| canvas.min + (page + s.place(x, y) - v.origin) * v.scale;
        Some(Rect::from_min_max(to(b.x0, b.y0), to(b.x1, b.y1)))
    }

    pub fn delete_selection(&mut self) {
        if let Some(s) = self.selection.take() {
            let left = self.without(&s);
            if s.pictures.is_empty() {
                self.replace_strokes(s.page, left);
            } else {
                let objects = self.book.pages[s.page].objects.iter().enumerate().filter(|(i, _)| !s.pictures.contains(i)).map(|(_, o)| o.clone()).collect();
                self.replace_all(s.page, left, objects);
            }
        }
    }

    pub fn copy_selection(&mut self) {
        if let Some(copied) = self.copied() {
            *CLIPBOARD.lock().unwrap() = copied;
        }
    }

    pub fn can_paste(&self) -> bool {
        !CLIPBOARD.lock().unwrap().is_empty() || crate::clipboard::has_picture()
    }

    /// Pastes in the middle of what is on screen.
    pub fn paste(&mut self) {
        self.paste_at(None);
    }

    pub fn duplicate_selection(&mut self) {
        if let Some(s) = &self.selection {
            let (page, copies) = (s.page, s.strokes.clone());
            let pictures = s.pictures.iter().map(|i| self.book.pages[page].objects[*i].clone()).collect();
            self.insert_with(page, copies, pictures, vec2(12.0, 12.0));
        }
    }

    /// Changes every selected stroke, e.g. its colour. The strokes get their shape rebuilt.
    pub fn edit_selection(&mut self, change: impl Fn(&mut Stroke)) {
        let Some(s) = self.selection.take_if(|s| !s.strokes.is_empty()) else { return };
        let mut chosen = vec![];
        let list = self.book.pages[s.page]
            .strokes
            .iter()
            .map(|old| {
                if !s.strokes.iter().any(|k| Arc::ptr_eq(k, old)) {
                    return old.clone();
                }
                let mut new = (**old).clone();
                change(&mut new);
                new.reshape();
                let new = Arc::new(new);
                chosen.push(new.clone());
                new
            })
            .collect();
        self.replace_strokes(s.page, list);
        self.select_with(s.page, chosen, s.pictures);
    }

    pub fn resize_selection(&mut self,factor:f32) {
        let Some(s)=&self.selection else{return};
        let b=s.bounds;
        if self.view_only || (b.x1-b.x0).max(b.y1-b.y0)*factor>50000. {return}
        let center=vec2(b.x0+b.x1,b.y0+b.y1)*0.5;
        if !s.pictures.is_empty() {
            if let Some(s)=&mut self.selection {(s.anchor,s.scale)=(center,factor);}
            self.drop_selection();
            return;
        }
        self.edit_selection(|stroke|{
            for p in &mut stroke.pts{
                let v=center+(vec2(p.x,p.y)-center)*factor;
                p.x=v.x;p.y=v.y;
            }
            stroke.width=(stroke.width*factor).clamp(0.1,200.);
        });
    }

    pub fn recolor_selection(&mut self, color: Rgba) {
        self.edit_selection(|s| {
            let alpha = s.color[3];
            s.color = [color[0], color[1], color[2], alpha];
        });
    }

    // ---- Changes ------------------------------------------------------------------------------

    fn touch(&mut self) {
        self.changed = true;
    }

    fn push_undo(&mut self, u: Undo) {
        self.undo.push(u);
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn remember_pages(&mut self) {
        self.push_undo(Undo::Pages(self.book.pages.clone()));
    }

    /// Puts an old state back and returns the one it replaced.
    fn swap(&mut self, u: Undo) -> Option<Undo> {
        self.selection = None;
        self.gesture = None;
        self.objects=Default::default();
        self.touch();
        match u {
            Undo::Strokes { page, strokes, objects } => {
                let p = self.book.pages.iter_mut().find(|p| p.id == page)?;
                p.dirty = true;
                let objects = objects.map(|old| std::mem::replace(&mut p.objects, old));
                Some(Undo::Strokes { page, strokes: std::mem::replace(&mut p.strokes, strokes), objects })
            }
            Undo::Pages(mut pages) => {
                // A page that comes back may have lost its file since.
                pages.iter_mut().for_each(|p| p.dirty = true);
                Some(Undo::Pages(std::mem::replace(&mut self.book.pages, pages)))
            }
        }
    }

    fn replace_strokes(&mut self, page: usize, strokes: Vec<Arc<Stroke>>) {
        let Some(p) = self.book.pages.get_mut(page) else { return };
        let before = std::mem::replace(&mut p.strokes, strokes);
        p.dirty = true;
        let page = p.id.clone();
        self.push_undo(Undo::Strokes { page, strokes: before, objects: None });
        self.touch();
    }

    fn without(&self, s: &Selection) -> Vec<Arc<Stroke>> {
        let page = &self.book.pages[s.page];
        page.strokes.iter().filter(|k| !s.strokes.iter().any(|c| Arc::ptr_eq(c, k))).cloned().collect()
    }

    #[cfg(any(test, debug_assertions, feature="screenshots"))]
    fn select(&mut self, page: usize, strokes: Vec<Arc<Stroke>>) {
        self.select_with(page, strokes, vec![]);
    }

    /// Puts a dragged selection down where it is now.
    fn drop_selection(&mut self) {
        let Some(s) = self.selection.take_if(|s| s.is_moving()) else { return };
        let (a, b) = (s.place(s.bounds.x0, s.bounds.y0), s.place(s.bounds.x1, s.bounds.y1));
        let from = self.page_origin(s.page);
        // It belongs to the page its middle is on.
        let page = self.nearest_page(from + (a + b) / 2.0);
        let shift = from - self.page_origin(page);
        let mut placed = vec![];
        let pictures;
        let mut place = |old: &Arc<Stroke>| {
            let new = Arc::new(s.placed(old, shift));
            placed.push(new.clone());
            new
        };
        if page == s.page {
            // In place, so that what was under other ink stays under it.
            let chosen = |k: &Arc<Stroke>| s.strokes.iter().any(|c| Arc::ptr_eq(c, k));
            let list = self.book.pages[page].strokes.iter().map(|k| if chosen(k) { place(k) } else { k.clone() }).collect();
            if s.pictures.is_empty() {
                self.replace_strokes(page, list);
            } else {
                let objects = self.book.pages[page].objects.iter().enumerate();
                let objects = objects.map(|(i, o)| if s.pictures.contains(&i) { s.placed_picture(o, shift) } else { o.clone() }).collect();
                self.replace_all(page, list, objects);
            }
            pictures = s.pictures;
        } else {
            let left = self.without(&s);
            let new: Vec<_> = s.strokes.iter().map(place).collect();
            self.remember_pages();
            self.book.pages[s.page].strokes = left;
            self.book.pages[s.page].dirty = true;
            let mut moved = vec![];
            for i in s.pictures.iter().rev() {
                moved.insert(0, s.placed_picture(&self.book.pages[s.page].objects.remove(*i), shift));
            }
            let to = &mut self.book.pages[page];
            pictures = (to.objects.len()..to.objects.len() + moved.len()).collect();
            to.strokes.extend(new);
            to.objects.extend(moved);
            to.dirty = true;
            self.touch();
        }
        self.select_with(page, placed, pictures);
    }

    /// The selection's frame with its corners, from the canvas's corner. Never too small to grab.
    fn frame(&self, canvas: Rect) -> Option<Rect> {
        let r = self.selection_rect(canvas)?.expand(6.0);
        Some(r.expand2((Vec2::splat(44.0) - r.size()).max(Vec2::ZERO) / 2.0))
    }

    /// While something is dragged to the top or bottom edge, the pages scroll under it.
    fn scroll_at_edge(&mut self, ui: &egui::Ui) {
        const ROOM: f32 = 48.0;
        let Some(Gesture::MoveSelection { last }) = &self.gesture else { return };
        let past = (last.y - (self.size.y - ROOM)).clamp(0.0, ROOM) - (self.top + ROOM - last.y).clamp(0.0, ROOM);
        if past == 0.0 {
            return;
        }
        let before = self.view.map(|v| v.origin).unwrap_or_default();
        self.pan(vec2(0.0, -past / ROOM * 900.0 * ui.input(|i| i.stable_dt).min(0.05)));
        let moved = self.view.map(|v| v.origin).unwrap_or_default() - before;
        if let Some(s) = self.selection.as_mut().filter(|_| moved != Vec2::ZERO) {
            s.offset += moved;
            ui.ctx().request_repaint();
        }
    }

    // ---- Layout -------------------------------------------------------------------------------

    fn endless(&self) -> bool {
        self.book.kind == Kind::Canvas
    }

    fn fit_scale(&self) -> f32 {
        if self.endless() {
            return 1.0;
        }
        let widest = self.book.pages.iter().map(|p| p.style.width).fold(1.0, f32::max);
        ((self.size.x - 2.0 * MARGIN) / widest).max(0.05)
    }

    /// World y of every page's top edge.
    fn tops(&self) -> Vec<f32> {
        let mut y = 0.0;
        self.book
            .pages
            .iter()
            .map(|p| {
                let top = y;
                y += p.style.height + PAGE_GAP;
                top
            })
            .collect()
    }

    /// Pages are centred on world x = 0.
    fn page_origin(&self, i: usize) -> Vec2 {
        if self.endless() {
            return Vec2::ZERO;
        }
        vec2(-self.book.pages[i].style.width / 2.0, self.tops()[i])
    }

    fn page_at(&self, world: Vec2) -> Option<usize> {
        if self.endless() {
            return Some(0);
        }
        let tops = self.tops();
        self.book.pages.iter().enumerate().position(|(i, p)| {
            world.x.abs() <= p.style.width / 2.0 && world.y >= tops[i] && world.y <= tops[i] + p.style.height
        })
    }

    /// The page at a point, or the closest one.
    fn nearest_page(&self, world: Vec2) -> usize {
        if self.endless() {
            return 0;
        }
        let tops = self.tops();
        let away = |i: usize| (tops[i] - world.y).max(world.y - tops[i] - self.book.pages[i].style.height).max(0.0);
        (0..tops.len()).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0)
    }

    /// Stops the pages from being scrolled off the screen.
    fn keep_in_view(&mut self) {
        if self.endless() {
            return;
        }
        let widest = self.book.pages.iter().map(|p| p.style.width).fold(1.0, f32::max);
        let height = self.tops().last().copied().unwrap_or(0.0) + self.book.pages.last().map_or(0.0, |p| p.style.height);
        let (size, top) = (self.size, self.top);
        let Some(v) = &mut self.view else { return };
        let shown = size / v.scale;
        let side = MARGIN / v.scale;
        v.origin.x = if widest + 2.0 * side <= shown.x + 0.5 {
            -shown.x / 2.0
        } else {
            v.origin.x.clamp(-widest / 2.0 - side, widest / 2.0 + side - shown.x)
        };
        let first = -(top + 12.0) / v.scale;
        // Room under the last page for the crate::lang::t("Add page") button.
        let last = (height + 110.0 / v.scale - shown.y).max(first);
        v.origin.y = v.origin.y.clamp(first, last);
    }

    fn zoom_at(&mut self, at: Pos2, factor: f32) {
        if self.zoom_locked {
            return;
        }
        let fit = self.fit_scale();
        let Some(v) = &mut self.view else { return };
        let scale = (v.scale * factor).clamp(MIN_ZOOM * fit, MAX_ZOOM * fit);
        v.origin += at.to_vec2() / v.scale - at.to_vec2() / scale;
        v.scale = scale;
        self.keep_in_view();
    }

    fn pan(&mut self, by: Vec2) {
        if let Some(v) = &mut self.view {
            v.origin -= by / v.scale;
        }
        self.keep_in_view();
    }

    // ---- One frame ----------------------------------------------------------------------------

    /// Handles input and draws. `top`: how much of `rect` the bars cover at the top. `pen` holds the
    /// packets since the last frame. Returns whether the pointer is over the paper area.
    pub fn show(&mut self, ui: &mut egui::Ui, rect: Rect, top: f32, tools: &mut Tools, pen: &[Sample], c: &Colors, gpu: &Renderer, pdfs: &mut Pdfs) -> bool {
        let new_size = rect.size() != self.size;
        let zoom = self.zoom();
        (self.size, self.top) = (rect.size(), top);
        match self.view {
            None => {
                let scale = self.fit_scale();
                let origin = if self.endless() { Vec2::ZERO } else { vec2(0.0, -(top + 12.0) / scale) };
                let left_at = self.restore.take().and_then(|s| self.restored(s));
                self.view = Some(left_at.unwrap_or(View { scale, origin }));
                self.keep_in_view();
            }
            // Keep the zoom relative to the window when that is resized.
            Some(ref mut v) if new_size => {
                let old = v.scale;
                let scale = zoom * self.fit_scale();
                let v = self.view.as_mut().unwrap();
                v.origin.y = (v.origin.y + top / old) - top / scale;
                v.scale = scale;
                self.keep_in_view();
            }
            _ => {}
        }

        let response = ui.interact(rect, ui.scope_id().with(("canvas", &self.book.id)), egui::Sense::click_and_drag());
        let over = response.contains_pointer();
        let before = self.view.map(|v| (v.scale, v.origin));

        if self.active && self.objects.draft.is_none() {
            self.keys(ui, rect, tools);
        }
        self.wheel(ui, rect, over);
        self.tablet.observe(pen,ui.ctx().pixels_per_point());
        if self.active && !self.view_only && self.objects.draft.is_none() && !self.is_busy() &&
            (response.secondary_clicked() || (!ui.ctx().egui_wants_keyboard_input() && ui.input(|i|i.key_pressed(Key::R)))) {
            self.tablet.wheel=Some(ui.input(|i|i.pointer.hover_pos()).unwrap_or(rect.center()));
        }
        let mut raw=pen.iter();
        for input in self.inputs(ui, rect, &response, pen) {
            let sample=raw.find(|s|s.phase==input.phase && s.time_ms as f64==input.time_ms);
            self.tablet_input(input,sample,tools,rect);
        }
        self.tablet_frame(ui.ctx(),tools);
        self.update_objects(ui.ctx(),tools);
        self.scroll_at_edge(ui);
        if self.view.map(|v| (v.scale, v.origin)) != before {
            self.moved_at = ui.input(|i| i.time);
        }

        if let Some(Gesture::Draw{stroke,anchor,since,held,shape,preview,..})=&mut self.gesture
            && stroke.tip!=Tip::Highlighter && !*held && shape.is_none() && (tools.hold||tools.shapes) {
            let delay=std::time::Duration::from_millis(380);
            if since.elapsed()<delay {ui.ctx().request_repaint_after(delay.saturating_sub(since.elapsed()));}
            else {
                let scale=self.view.unwrap().scale;
                if tools.shapes {*shape=crate::assist::guess(&stroke.pts,scale);}
                if shape.is_some() { *preview=None; }
                let p=stroke.pts[0];
                *held=shape.is_none() && tools.hold && crate::assist::line_like(&stroke.pts) && (*anchor-vec2(p.x,p.y)).length()*scale>=40.;
                if *held { *preview=None; }
            }
        }
        self.draw(ui, rect, tools, c, gpu, pdfs);
        self.add_page_button(ui, rect, c);
        self.object_panel(ui.ctx(),tools.turkish);
        over
    }

    fn keys(&mut self, ui: &egui::Ui, rect: Rect, tools: &mut Tools) {
        let paste = crate::pen::take_paste();
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let pressed = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        if pressed(Modifiers::CTRL | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::CTRL, Key::Y) {
            self.redo();
        }
        if pressed(Modifiers::CTRL, Key::Z) {
            self.undo();
        }
        if pressed(Modifiers::CTRL, Key::Num0) {
            self.set_zoom(1.0);
        }
        if pressed(Modifiers::CTRL, Key::D) {
            self.duplicate_selection();
        }
        // egui sends Ctrl+C and Ctrl+X as these events, not as keys.
        let (mut copy, mut cut) = (false, false);
        ui.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Copy => copy = true,
                    egui::Event::Cut => cut = true,
                    _ => {}
                }
            }
        });
        if copy || cut {
            self.copy_selection();
        }
        if (cut || pressed(Modifiers::NONE, Key::Delete)) && !self.view_only {
            self.delete_selection();
        }
        if paste && !self.view_only && self.paste_at(ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p)).map(|p| p - rect.min.to_vec2())) {
            // So that it can be moved right away.
            tools.tool = Tool::Lasso;
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.selection = None;
        }
        for (key, tool) in [(Key::P, Tool::Pen), (Key::H, Tool::Highlighter), (Key::E, Tool::Eraser), (Key::L, Tool::Lasso)] {
            if pressed(Modifiers::NONE, key) {
                tools.tool = tool;
            }
        }
        let page = self.size.y - self.top;
        for (key, by) in [(Key::PageDown, -0.9 * page), (Key::PageUp, 0.9 * page), (Key::ArrowDown, -60.0), (Key::ArrowUp, 60.0)] {
            if pressed(Modifiers::NONE, key) {
                self.pan(vec2(0.0, by));
            }
        }
        if !self.endless() {
            if pressed(Modifiers::NONE, Key::Home) {
                self.go_to_page(0);
            }
            if pressed(Modifiers::NONE, Key::End) {
                self.go_to_page(self.book.pages.len() - 1);
            }
        }
    }

    fn wheel(&mut self, ui: &egui::Ui, rect: Rect, over: bool) {
        if !over || self.gesture.is_some() {
            return;
        }
        let (scroll, zoom, at) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
        if zoom != 1.0 {
            self.zoom_at(at.unwrap_or(rect.center()) - rect.min.to_vec2(), zoom);
        } else if scroll != Vec2::ZERO {
            self.pan(scroll);
        }
    }

    /// Pen packets if there are any, else what the mouse did.
    fn inputs(&mut self, ui: &egui::Ui, rect: Rect, response: &egui::Response, pen: &[Sample]) -> Vec<Input> {
        let ppp = ui.ctx().pixels_per_point();
        let now = ui.input(|i| i.time) * 1000.0;
        if let Some(last) = pen.last() {
            self.pen_down = matches!(last.phase, Phase::Down | Phase::Move);
            return pen
                .iter()
                .map(|s| Input {
                    phase: s.phase,
                    pos: pos2(s.x / ppp, s.y / ppp) - rect.min.to_vec2(),
                    pressure: s.pressure,
                    erase: s.barrel || s.eraser,
                    mouse: false,
                    time_ms: s.time_ms as f64,
                })
                .filter(|i| {
                    // A pen that goes down on a bar or in a menu belongs to that.
                    if i.phase == Phase::Down {
                        let layer = ui.ctx().layer_id_at(i.pos + rect.min.to_vec2());
                        self.pen_elsewhere = layer.is_some_and(|l| l != ui.layer_id()) || !Rect::from_min_size(Pos2::ZERO, rect.size()).contains(i.pos);
                    }
                    let mine = !self.pen_elsewhere;
                    if matches!(i.phase, Phase::Up | Phase::Leave) {
                        self.pen_elsewhere = false;
                    }
                    mine
                })
                .collect();
        }
        if self.pen_down {
            return vec![];
        }
        let Some(pos) = response.interact_pointer_pos().map(|p| p - rect.min.to_vec2()) else { return vec![] };
        let space = ui.input(|i| i.key_down(Key::Space));
        let input = |phase| Input { phase, pos, pressure: 0.5, erase: false, mouse: true, time_ms: now };
        if response.dragged_by(PointerButton::Middle) || (space && response.dragged_by(PointerButton::Primary) && !matches!(self.gesture, Some(Gesture::Draw { .. }))) {
            let by = response.drag_delta();
            self.pan(by);
            return vec![];
        }
        let (down, held, up) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released()));
        let mut out = vec![];
        if down {
            out.push(input(Phase::Down));
        } else if held {
            out.push(input(Phase::Move));
        }
        if up {
            out.push(input(Phase::Up));
        }
        out
    }

    fn handle(&mut self, i: Input, tools: &mut Tools) {
        let Some(v) = self.view else { return };
        let world = v.origin + i.pos.to_vec2() / v.scale;
        match i.phase {
            Phase::Down => {
                self.touched = true;
                self.finish(tools);
                self.start(&i, world, tools);
            }
            Phase::Move => self.go_on(&i, world, tools),
            Phase::Up | Phase::Leave => {
                if i.phase == Phase::Up {
                    self.go_on(&i, world, tools);
                }
                self.finish(tools);
            }
            Phase::Hover => {}
        }
    }

    fn start(&mut self, i: &Input, world: Vec2, tools: &mut Tools) {
        if (i.erase || tools.tool == Tool::Eraser) && !self.view_only {
            self.finish_word_draft();
        }
        if self.objects.draft.is_some() {
            if !self.view_only && self.draft_contains(world){self.gesture=Some(Gesture::MoveObject{last:i.pos});}
            return;
        }
        // The selection comes first: its frame can reach over the edge of the page.
        if tools.tool == Tool::Lasso
            && !i.erase
            && !self.view_only
            && let Some(frame) = self.frame(Rect::from_min_size(Pos2::ZERO, self.size))
        {
            let corners = [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom()];
            let corner = (0..4).find(|k| corners[*k].distance(i.pos) <= 16.0).filter(|_| !frame.shrink(10.0).contains(i.pos));
            if let (Some(k), Some(s)) = (corner, &mut self.selection) {
                let b = s.bounds;
                s.anchor = [vec2(b.x1, b.y1), vec2(b.x0, b.y1), vec2(b.x0, b.y0), vec2(b.x1, b.y0)][k];
                self.gesture = Some(Gesture::ScaleSelection { anchor: corners[(k + 2) % 4], grip: i.pos });
                return;
            }
            if frame.contains(i.pos) {
                self.gesture = Some(Gesture::MoveSelection { last: i.pos });
                return;
            }
        }
        // Dragging beside the page scrolls.
        let Some(page) = self.page_at(world).filter(|_| !self.view_only) else {
            self.selection = None;
            self.gesture = Some(Gesture::Pan { last: i.pos });
            return;
        };
        let at = world - self.page_origin(page);
        if i.erase && tools.tool != Tool::Eraser {
            self.tool_before_erasing = Some(tools.tool);
        }
        if i.erase || tools.tool == Tool::Eraser {
            self.selection = None;
            let before = self.book.pages[page].strokes.clone();
            self.gesture = Some(Gesture::Erase { page, before, objects: None, last: [at.x, at.y], from_button: i.erase });
            self.erase(page, [at.x, at.y], [at.x, at.y], tools);
            return;
        }
        if tools.tool == Tool::Lasso {
            self.selection = None;
            self.gesture = Some(Gesture::Lasso { page, points: vec![[at.x, at.y]] });
            return;
        }
        self.selection = None;
        let (tip, color, width) = tools.brush(i.mouse);
        let first = Pt { x: at.x, y: at.y, pressure: i.pressure, t: 0.0 };
        self.gesture = Some(Gesture::Draw { page, stroke: Stroke::new(tip, color, width, vec![first]), start_ms: i.time_ms, anchor:at, since:std::time::Instant::now(), held:false, shape:None, preview:None });
    }

    fn go_on(&mut self, i: &Input, world: Vec2, tools: &Tools) {
        let scale = self.view.map_or(1.0, |v| v.scale);
        let origin = match &self.gesture {
            Some(Gesture::Draw { page, .. } | Gesture::Erase { page, .. } | Gesture::Lasso { page, .. }) => self.page_origin(*page),
            _ => Vec2::ZERO,
        };
        let at = world - origin;
        match &mut self.gesture {
            Some(Gesture::Draw { stroke, start_ms, anchor,since,held,shape,preview,.. }) => {
                if shape.is_some(){return}
                if !*held && (at-*anchor).length()*scale>4. {
                    *anchor=at;
                    *since=std::time::Instant::now();
                }
                let last = *stroke.pts.last().unwrap();
                // Packets closer than half a pixel only add noise; keep the harder press.
                if (at.x - last.x).hypot(at.y - last.y) * scale < 0.5 {
                    let p = stroke.pts.last_mut().unwrap();
                    if i.pressure > p.pressure { p.pressure = i.pressure; *preview = None; }
                    return;
                }
                let p=Pt { x: at.x, y: at.y, pressure: i.pressure, t: (i.time_ms - *start_ms).max(0.0) as f32 };
                let p=if i.phase==Phase::Up || *held || stroke.tip==Tip::Highlighter {p}else{crate::assist::smooth(last,p,tools.stabilize,scale)};
                stroke.pts.push(p);
                *preview = None;
            }
            Some(Gesture::Erase { page, last, .. }) => {
                let (page, from) = (*page, *last);
                *last = [at.x, at.y];
                self.erase(page, from, [at.x, at.y], tools);
            }
            Some(Gesture::Lasso { points, .. }) => {
                if tools.lasso_rectangle {
                    let a = points[0];
                    *points = vec![a, [at.x, a[1]], [at.x, at.y], [a[0], at.y]];
                } else {
                    points.push([at.x, at.y]);
                }
            }
            Some(Gesture::MoveObject{last})=>{
                let by=(i.pos-*last)/scale;
                *last=i.pos;
                if let Some(d)=&mut self.objects.draft{d.item.rect[0]+=by.x;d.item.rect[1]+=by.y;}
            }
            Some(Gesture::MoveSelection { last }) => {
                let by = (i.pos - *last) / scale;
                *last = i.pos;
                if let Some(s) = &mut self.selection {
                    s.offset += by;
                }
            }
            Some(Gesture::ScaleSelection { anchor, grip }) => {
                let whole = *grip - *anchor;
                let factor = (i.pos - *anchor).dot(whole) / whole.length_sq().max(1.0);
                if let Some(s) = &mut self.selection {
                    s.scale = factor.clamp(0.1, 12.0);
                }
            }
            Some(Gesture::Pan { last }) => {
                let by = i.pos - *last;
                *last = i.pos;
                self.pan(by);
            }
            None => {}
        }
    }

    fn finish(&mut self, tools: &mut Tools) {
        match self.gesture.take() {
            Some(Gesture::Draw { page, mut stroke, held,shape,.. }) => {
                let scale = self.view.map_or(1., |v| v.scale);
                let pen = !stroke.is_highlighter();
                if pen && tools.tablet.scratch && self.scratch_out(page,&stroke.pts,scale) {return;}
                // Zooming in to form small letters must not turn every "o" into a circle.
                let auto_scale = if tools.handwriting { scale.min(1.5) } else { scale };
                let closed = (tools.shapes || tools.handwriting || held || tools.straight_marker)
                    && crate::assist::drawing_loop(&stroke.pts, auto_scale);
                // A closed letter inside a word is not a shape. Preserve its
                // samples for the recognizer; explicit hold still wins.
                let letter = closed && tools.handwriting && pen && shape.is_none()
                    && self.near_writing(page, &stroke.pts);
                let shape = shape.or_else(|| {
                    if pen && closed && !letter && tools.shapes { crate::assist::guess(&stroke.pts, scale) } else { None }
                });
                let held = held && !closed && crate::assist::line_like(&stroke.pts);
                let recognize = tools.handwriting && pen && (!closed || letter) && !held && shape.is_none();
                if let Some(points)=shape {stroke.pts=points;}
                else if held || (stroke.tip==Tip::Highlighter && tools.straight_marker && !closed) {
                    stroke.pts=crate::assist::line(&stroke.pts,tools.snap,!held);
                }
                stroke.reshape();
                let mut list = self.book.pages[page].strokes.clone();
                let stroke=Arc::new(stroke);
                if recognize {
                    self.queue_word(page, stroke.clone());
                } else if pen && closed && !held && tools.handwriting {
                    self.remember_loop(page, &stroke);
                }
                list.push(stroke);
                self.replace_strokes(page, list);
            }
            Some(Gesture::Erase { page, before, objects, from_button, .. }) => {
                let p = &mut self.book.pages[page];
                let same = before.len() == p.strokes.len() && before.iter().zip(&p.strokes).all(|(a, b)| Arc::ptr_eq(a, b));
                if !same || objects.is_some() {
                    p.dirty = true;
                    let page = p.id.clone();
                    self.push_undo(Undo::Strokes { page, strokes: before, objects });
                    self.touch();
                    if !from_button && tools.back_to_pen_after_erasing {
                        tools.tool = Tool::Pen;
                    }
                }
                self.tool_before_erasing = None;
            }
            Some(Gesture::Lasso { page, points }) => {
                let hit = |s: &Stroke| {
                    ink::inside(s, &points)
                        || tools.lasso_touch && points.windows(2).any(|w| ink::touches(s, w[0], w[1], 0.0))
                };
                let chosen: Vec<_> = self.book.pages[page].strokes.iter().filter(|s| hit(s)).cloned().collect();
                let mut pictures = self.pictures_in(page, &points);
                if chosen.is_empty() && pictures.is_empty() {
                    pictures.extend(self.picture_at(page, &points));
                }
                self.select_with(page, chosen, pictures);
                if self.selection.is_none(){self.select_object(page,&points);}
            }
            Some(Gesture::MoveSelection { .. } | Gesture::ScaleSelection { .. }) => self.drop_selection(),
            Some(Gesture::MoveObject { .. }) | Some(Gesture::Pan { .. }) | None => {}
        }
    }

    fn erase(&mut self, page: usize, from: [f32; 2], to: [f32; 2], tools: &Tools) {
        let r = tools.eraser_radius() / self.view.map_or(1.0, |v| v.scale);
        let p = &mut self.book.pages[page];
        if tools.eraser_filter != EraserFilter::HighlighterOnly
            && let Some(Gesture::Erase { objects, .. }) = &mut self.gesture
        {
            for i in (0..p.objects.len()).rev() {
                let o = &p.objects[i];
                if !objects::erased(o,from,to,r) { continue; }
                if !tools.eraser_whole {
                    let ink = crate::export::word_ink(o);
                    if !ink.iter().any(|s| ink::touches(s,from,to,r)) { continue; }
                    p.strokes.extend(ink);
                }
                objects.get_or_insert_with(|| p.objects.clone());
                p.objects.remove(i);
            }
        }
        let strokes = &mut self.book.pages[page].strokes;
        let may = |s: &Stroke| match tools.eraser_filter {
            EraserFilter::All => true,
            EraserFilter::InkOnly => !s.is_highlighter(),
            EraserFilter::HighlighterOnly => s.is_highlighter(),
        };
        if !strokes.iter().any(|s| may(s) && ink::touches(s, from, to, r)) {
            return;
        }
        let mut left = Vec::with_capacity(strokes.len() + 4);
        for s in strokes.iter() {
            if !may(s) {
                left.push(s.clone());
            } else if tools.eraser_whole {
                if !ink::touches(s, from, to, r) {
                    left.push(s.clone());
                }
            } else {
                match ink::cut(s, from, to, r) {
                    None => left.push(s.clone()),
                    Some(pieces) => left.extend(pieces.into_iter().map(Arc::new)),
                }
            }
        }
        *strokes = left;
    }

    // ---- Drawing ------------------------------------------------------------------------------

    fn draw(&mut self, ui: &egui::Ui, rect: Rect, tools: &Tools, c: &Colors, gpu: &Renderer, pdfs: &mut Pdfs) {
        let v = self.view.unwrap();
        let ppp = ui.ctx().pixels_per_point();
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, if c.dark { c.sidebar } else { c.bg });
        let to_screen = |w: Vec2| rect.min + (w - v.origin) * v.scale;
        let mut batches = vec![];
        let since_move = ui.input(|i| i.time) - self.moved_at;
        let resting = since_move > 0.15;
        if !resting {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(160));
        }
        for i in 0..self.book.pages.len() {
            let origin = self.page_origin(i);
            let page = &self.book.pages[i];
            let paper = if self.endless() {
                rect
            } else {
                Rect::from_min_size(to_screen(origin), vec2(page.style.width, page.style.height) * v.scale)
            };
            if !paper.intersects(rect) {
                continue;
            }
            draw_paper(&painter, paper, to_screen(origin), v.scale, &page.style, self.endless());
            if let Some(pdf) = &page.pdf {
                pdfs.paint(&painter, paper, [page.style.width, page.style.height], &self.book.assets.join(&pdf.asset), pdf.index, resting);
            }
            if page.imported_pdf().is_some() {
                draw_lines(&painter, paper, to_screen(origin), v.scale, &page.style, false);
            }
            let hidden: &[usize] = self.selection.as_ref().filter(|s| s.page == i && s.is_moving()).map_or(&[], |s| &s.pictures);
            objects::paint(&painter.with_clip_rect(rect.intersect(paper)),page,&self.book.assets,to_screen(origin),v.scale,pdfs,self.objects.draft.as_ref(),hidden);
            if page.bookmarked {
                ribbon(&painter, paper);
            }
            let clip = paper.intersect(rect);
            let batch = |key: String, strokes: Vec<Arc<Stroke>>, shift: Vec2| {
                let at = to_screen(origin + shift);
                Batch {
                    key,
                    strokes,
                    offset: [at.x * ppp, at.y * ppp],
                    scale: v.scale * ppp,
                    clip: [clip.min.x * ppp, clip.min.y * ppp, clip.max.x * ppp, clip.max.y * ppp],
                    dark_paper: page.style.is_dark(),
                }
            };
            match &self.selection {
                Some(s) if s.page == i && s.is_moving() => batches.push(batch(page.id.clone(), self.without(s), Vec2::ZERO)),
                _ => batches.push(batch(page.id.clone(), page.strokes.clone(), Vec2::ZERO)),
            }
            if let Some(Gesture::Draw { page: p, stroke, held, shape, preview, .. }) = &mut self.gesture
                && *p == i
            {
                // Reuse both the geometry and GPU buffer on frames without a changed sample.
                let live = preview.get_or_insert_with(|| {
                    let pts = if let Some(points) = shape {
                        points.clone()
                    } else if (*held && crate::assist::line_like(&stroke.pts))
                        || (stroke.is_highlighter() && tools.straight_marker && !crate::assist::drawing_loop(&stroke.pts,v.scale)) {
                        crate::assist::line(&stroke.pts, tools.snap, !*held)
                    } else {
                        let mut points=stroke.pts.clone();
                        if !*held && self.tablet.prediction_deadline.is_some() {
                            points.extend(tablet::predict(&stroke.pts,v.scale));
                        }
                        points
                    };
                    Arc::new(Stroke::new(stroke.tip, stroke.color, stroke.width, pts))
                });
                batches.push(batch(format!("live {}", self.book.id), vec![live.clone()], Vec2::ZERO));
            }
        }
        // What is being moved lies over every page, so it stays in sight on its way to another one.
        if let Some(s) = self.selection.as_ref().filter(|s| s.is_moving()) {
            let at = to_screen(self.page_origin(s.page) + s.place(0.0, 0.0));
            let middle = (s.place(s.bounds.x0, s.bounds.y0) + s.place(s.bounds.x1, s.bounds.y1)) / 2.0;
            let over = self.nearest_page(self.page_origin(s.page) + middle);
            batches.push(Batch {
                key: format!("selection {}", self.book.id),
                strokes: s.strokes.clone(),
                offset: [at.x * ppp, at.y * ppp],
                scale: v.scale * s.scale * ppp,
                clip: [rect.min.x * ppp, rect.min.y * ppp, rect.max.x * ppp, rect.max.y * ppp],
                dark_paper: self.book.pages[over].style.is_dark(),
            });
        }
        self.paint_moving(&painter, to_screen, v.scale, pdfs);
        gpu.paint(&painter, rect, batches);

        let accent = egui::Stroke::new(1.5, c.primary);
        if let Some(Gesture::Lasso { page, points }) = &self.gesture {
            let origin = self.page_origin(*page);
            let mut line: Vec<Pos2> = points.iter().map(|p| to_screen(origin + vec2(p[0], p[1]))).collect();
            if tools.lasso_rectangle {
                line.extend(line.first().copied());
            }
            painter.extend(egui::Shape::dashed_line(&line, accent, 6.0, 4.0));
        }
        if let Some(r) = self.frame(rect) {
            let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(egui::Shape::dashed_line(&corners, accent, 6.0, 4.0));
            for at in &corners[..4] {
                painter.circle(*at, 5.0, Color32::WHITE, accent);
            }
        }
    }

    fn add_page_button(&mut self, ui: &mut egui::Ui, rect: Rect, c: &Colors) {
        if self.endless() || self.view_only {
            return;
        }
        let v = self.view.unwrap();
        let last = self.book.pages.len() - 1;
        let bottom = self.page_origin(last).y + self.book.pages[last].style.height;
        let y = rect.min.y + (bottom - v.origin.y) * v.scale + 52.0;
        let button = Rect::from_center_size(pos2(rect.center().x, y), vec2(148.0, 44.0));
        if !rect.contains_rect(button) {
            return;
        }
        let r = ui.interact(button, ui.scope_id().with(("add page", &self.book.id)), egui::Sense::click());
        let p = ui.painter();
        p.rect(button, 22.0, if r.hovered() { c.field } else { c.card }, egui::Stroke::new(1.0, c.outline), egui::StrokeKind::Inside);
        crate::theme::icon(p, pos2(button.left() + 28.0, y), crate::sym::Add, 20.0, c.primary, false);
        p.text(pos2(button.left() + 46.0, y), egui::Align2::LEFT_CENTER, crate::lang::t("Add page"), crate::theme::button(), c.text);
        if r.clicked() {
            self.add_page(last);
        }
    }

    /// The hollow ring that stands in for the mouse arrow. None: the pen is touching the paper.
    /// Gives radius and whether it lies on something dark.
    pub fn ring(&self, tools: &Tools, pos: Pos2, rect: Rect, c: &Colors, erase_button: bool) -> Option<(f32, bool)> {
        let v = self.view?;
        let page = self.page_at(v.origin + (pos - rect.min) / v.scale);
        let dark = page.map_or(c.dark, |i| self.book.pages[i].style.is_dark());
        let erasing = matches!(self.gesture, Some(Gesture::Erase { .. })) || (erase_button && tools.tablet.barrel==tablet::Button::Erase) || tools.tool == Tool::Eraser;
        match &self.gesture {
            Some(Gesture::Draw { .. }) => None,
            _ if erasing && page.is_some() && !self.view_only => Some((tools.eraser_radius(), dark)),
            _ => Some((RING_RADIUS, dark)),
        }
    }
}

pub const RING_RADIUS: f32 = 4.0;

/// Draws the ring so that it can be seen on any background.
pub fn paint_ring(painter: &egui::Painter, at: Pos2, radius: f32, on_dark: bool) {
    let (line, halo) = if on_dark {
        (Color32::from_gray(240), Color32::from_black_alpha(90))
    } else {
        (Color32::from_gray(40), Color32::from_white_alpha(130))
    };
    painter.circle_stroke(at, radius, egui::Stroke::new(3.0, halo));
    painter.circle_stroke(at, radius, egui::Stroke::new(1.3, line));
}

/// A bookmarked page has a small red ribbon outside the paper, where it covers no writing.
fn ribbon(p: &egui::Painter, paper: Rect) {
    let (x, y) = (paper.right() + 3.0, paper.top() + 14.0);
    let points = vec![pos2(x, y), pos2(x + 12.0, y), pos2(x + 12.0, y + 26.0), pos2(x + 6.0, y + 20.0), pos2(x, y + 26.0)];
    p.add(egui::Shape::Path(egui::epaint::PathShape {
        points,
        closed: true,
        fill: crate::theme::BOOKMARK,
        stroke: egui::Stroke::NONE.into(),
    }));
}

pub fn paint_objects(p:&egui::Painter,page:&Page,assets:&std::path::Path,origin:Pos2,scale:f32,pdfs:&mut Pdfs){
    objects::paint(p,page,assets,origin,scale,pdfs,None,&[]);
}

/// A whole page in small: paper, PDF and ink. `paper` has the page's proportions; `key` names the
/// ink's buffers on the graphics card.
pub fn paint_page(p: &egui::Painter, paper: Rect, page: &Page, assets: &std::path::Path, key: String, gpu: &Renderer, pdfs: &mut Pdfs) {
    let p = p.with_clip_rect(paper.intersect(p.clip_rect()));
    let (ppp, style) = (p.ctx().pixels_per_point(), &page.style);
    let scale = paper.width() / style.width;
    draw_paper(&p, paper, paper.min, scale, style, false);
    if let Some(pdf) = &page.pdf {
        pdfs.paint(&p, paper, [style.width, style.height], &assets.join(&pdf.asset), pdf.index, false);
    }
    if page.imported_pdf().is_some() {
        draw_lines(&p, paper, paper.min, scale, style, false);
    }
    objects::paint(&p,page,assets,paper.min,scale,pdfs,None,&[]);
    let batch = Batch {
        key,
        strokes: page.strokes.clone(),
        offset: [paper.min.x * ppp, paper.min.y * ppp],
        scale: scale * ppp,
        clip: [paper.min.x * ppp, paper.min.y * ppp, paper.max.x * ppp, paper.max.y * ppp],
        dark_paper: style.is_dark(),
    };
    gpu.paint(&p, paper, vec![batch]);
}

/// Paper colour and lines (canvas/PagePainter.kt). `origin`: page point 0,0 on screen.
pub fn draw_paper(p: &egui::Painter, paper: Rect, origin: Pos2, scale: f32, style: &PageStyle, endless: bool) {
    let [r, g, b, _] = style.paper;
    p.rect_filled(paper, 0.0, Color32::from_rgb(r, g, b));
    draw_lines(p, paper, origin, scale, style, endless);
}

/// The lines alone: over an imported PDF page, which hides those drawn with the paper.
pub(crate) fn draw_lines(p: &egui::Painter, paper: Rect, origin: Pos2, scale: f32, style: &PageStyle, endless: bool) {
    if style.template == Template::Blank {
        return;
    }
    let shown = paper.intersect(p.clip_rect());
    if !shown.is_positive() {
        return;
    }
    let p = p.with_clip_rect(shown);
    if endless {
        let area = [shown.left() - origin.x, shown.top() - origin.y, shown.right() - origin.x, shown.bottom() - origin.y];
        for m in templates::endless(style, area.map(|v| v / scale), 12.0 / scale) {
            draw_mark(&p, shown, origin, scale, &m);
        }
    } else {
        for m in templates::cached(style, 3.0 / scale).iter() {
            draw_mark(&p, shown, origin, scale, m);
        }
    }
}

/// One mark of a template, if any of it can be seen.
fn draw_mark(p: &egui::Painter, shown: Rect, origin: Pos2, scale: f32, m: &Mark) {
    let [r, g, b, a] = m.color;
    let color = Color32::from_rgba_unmultiplied(r, g, b, a);
    let at = |[x, y]: [f32; 2]| origin + vec2(x, y) * scale;
    // Lines stay at least a pixel wide however far out we zoom.
    let width = (m.width * scale).max(1.0);
    let line = egui::Stroke::new(width, color);
    let seen = |r: Rect| r.expand(width).intersects(shown);
    match &m.shape {
        Shape::Line(a, b) => {
            let (a, b) = (at(*a), at(*b));
            if !seen(Rect::from_two_pos(a, b)) {
            } else if a.y == b.y {
                p.hline(a.x..=b.x, a.y, line);
            } else if a.x == b.x {
                p.vline(a.x, a.y..=b.y, line);
            } else {
                p.line_segment([a, b], line);
            }
        }
        Shape::Arc { centre, radius, start, sweep } => {
            let (centre, radius) = (at(*centre), radius * scale);
            if !seen(Rect::from_center_size(centre, Vec2::splat(2.0 * radius))) {
            } else if *sweep == std::f32::consts::TAU {
                p.circle_stroke(centre, radius, line);
            } else {
                let n = ((sweep * radius / 5.0).ceil() as usize).clamp(6, 128);
                let points = (0..=n).map(|i| centre + Vec2::angled(start + sweep * i as f32 / n as f32) * radius).collect();
                p.add(egui::Shape::line(points, line));
            }
        }
        Shape::Box { min, max, radius } => {
            let r = Rect::from_min_max(at(*min), at(*max));
            if seen(r) {
                p.rect_stroke(r, radius * scale, line, egui::StrokeKind::Middle);
            }
        }
        Shape::Dot(centre) => {
            let (centre, radius) = (at(*centre), (m.width * scale / 2.0).max(0.6));
            if seen(Rect::from_center_size(centre, Vec2::splat(2.0 * radius))) {
                p.circle_filled(centre, radius, color);
            }
        }
        Shape::Text { at: base, text, size, align, bold } => {
            let size = size * scale;
            let base = at(*base);
            // Too small to read, or far off screen.
            if size < 2.0 || base.y < shown.top() - size || base.y > shown.bottom() + 2.0 * size {
                return;
            }
            let anchor = match align {
                -1 => egui::Align2::LEFT_BOTTOM,
                1 => egui::Align2::RIGHT_BOTTOM,
                _ => egui::Align2::CENTER_BOTTOM,
            };
            let weight = if *bold { Weight::SemiBold } else { Weight::Normal };
            // Anchored a descender below the baseline.
            p.text(base + vec2(0.0, 0.24 * size), anchor, text, weight.at(size), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas() -> Canvas {
        let mut c = Canvas::new(Notebook { id: "t".into(), pages: vec![Page::new(PageStyle::default())], ..Default::default() });
        c.size = vec2(1200.0, 800.0);
        c.view = Some(View { scale: 1.0, origin: Vec2::ZERO });
        c
    }

    fn drag(c: &mut Canvas, tools: &mut Tools, points: &[(f32, f32)], erase: bool) {
        let last = points.len() - 1;
        for (k, &(x, y)) in points.iter().enumerate() {
            let phase = if k == 0 { Phase::Down } else if k == last { Phase::Up } else { Phase::Move };
            c.handle(Input { phase, pos: pos2(x, y), pressure: 0.5, erase, mouse: false, time_ms: k as f64 * 4.0 }, tools);
        }
    }

    #[test]
    fn draw_erase_undo_redo() {
        let (mut c, mut t) = (canvas(), Tools::default());
        drag(&mut c, &mut t, &[(10.0, 100.0), (100.0, 100.0), (200.0, 100.0)], false);
        assert_eq!(c.book.pages[0].strokes.len(), 1);
        // The side button erases while the pen tool stays picked.
        drag(&mut c, &mut t, &[(100.0, 50.0), (100.0, 100.0), (100.0, 150.0)], true);
        assert_eq!(c.book.pages[0].strokes.len(), 2);
        assert_eq!(t.tool, Tool::Pen);
        c.undo();
        assert_eq!(c.book.pages[0].strokes.len(), 1);
        c.undo();
        assert!(c.book.pages[0].strokes.is_empty() && !c.can_undo());
        c.redo();
        c.redo();
        assert_eq!(c.book.pages[0].strokes.len(), 2);
        assert!(c.take_changed() && c.book.pages[0].dirty);
    }

    #[test]
    fn lasso_moves_what_it_picked() {
        let (mut c, mut t) = (canvas(), Tools::default());
        drag(&mut c, &mut t, &[(50.0, 100.0), (60.0, 100.0), (70.0, 100.0)], false);
        drag(&mut c, &mut t, &[(50.0, 400.0), (60.0, 400.0), (70.0, 400.0)], false);
        t.tool = Tool::Lasso;
        t.lasso_rectangle = true;
        drag(&mut c, &mut t, &[(30.0, 80.0), (60.0, 90.0), (90.0, 120.0)], false);
        assert_eq!(c.selection.as_ref().unwrap().strokes.len(), 1);
        drag(&mut c, &mut t, &[(60.0, 100.0), (80.0, 100.0), (60.0, 130.0)], false);
        let first = c.book.pages[0].strokes[0].pts[0];
        assert_eq!((first.x, first.y), (50.0 + 297.5, 130.0));
        c.delete_selection();
        assert_eq!(c.book.pages[0].strokes.len(), 1);
    }

    fn ids(c: &Canvas) -> Vec<String> {
        c.book.pages.iter().map(|p| p.id.clone()).collect()
    }

    #[test]
    fn pages_are_reordered_copied_and_deleted_with_undo() {
        let mut c = canvas();
        let mut t = Tools::default();
        drag(&mut c, &mut t, &[(10.0, 100.0), (100.0, 100.0), (200.0, 100.0)], false);
        for at in 1..5 {
            c.insert_page(at);
        }
        let start = ids(&c);
        assert_eq!(start.len(), 5);
        c.move_page(0, 3);
        assert_eq!(ids(&c), [1, 2, 3, 0, 4].map(|i| start[i].clone()));
        c.undo();
        assert_eq!(ids(&c), start);
        // Pages 1 and 3 together, after the last of the others.
        c.move_pages(&[0, 2], 3);
        assert_eq!(ids(&c), [1, 3, 4, 0, 2].map(|i| start[i].clone()));
        c.undo();
        c.move_pages(&[3, 4], 0);
        assert_eq!(ids(&c), [3, 4, 0, 1, 2].map(|i| start[i].clone()));
        c.undo();
        c.duplicate_page(0);
        assert_eq!(c.book.pages.len(), 6);
        assert_eq!(c.book.pages[1].strokes.len(), 1);
        assert!(c.book.pages[1].id != start[0] && !Arc::ptr_eq(&c.book.pages[0].strokes[0], &c.book.pages[1].strokes[0]));
        c.undo();
        assert_eq!(ids(&c), start);
        c.redo();
        assert_eq!(c.book.pages.len(), 6);
        c.undo();
        c.delete_pages(&[0, 1, 2, 3, 4]); // one page must stay
        assert_eq!(c.book.pages.len(), 5);
        c.delete_pages(&[1, 3]);
        assert_eq!(ids(&c), [0, 2, 4].map(|i| start[i].clone()));
        c.undo();
        assert_eq!(ids(&c), start);
    }

    #[test]
    fn hold_in_canvas(){
        let (mut c,mut t)=(canvas(),Tools::default());
        let ctx=egui::Context::default();
        let mut pdfs=Pdfs::new(ctx.clone());
        let rect=Rect::from_min_size(Pos2::ZERO,c.size);
        let input=|phase,x,y|Input{phase,pos:pos2(x,y),pressure:0.5,erase:false,mouse:false,time_ms:x as f64};
        c.handle(input(Phase::Down,50.,100.),&mut t);
        c.handle(input(Phase::Move,80.,155.),&mut t);
        c.handle(input(Phase::Move,150.,202.),&mut t);
        if let Some(Gesture::Draw{since,..})=&mut c.gesture{*since-=std::time::Duration::from_secs(1);}
        let mut frame=ctx.run_ui(egui::RawInput{screen_rect:Some(rect),..Default::default()},|ui|{
            c.show(ui,rect,0.,&mut t,&[],&crate::theme::LIGHT,&Renderer::default(),&mut pdfs);
        });
        frame.textures_delta.clear();
        c.handle(input(Phase::Up,150.,202.),&mut t);
        let pts=&c.book.pages[0].strokes[0].pts;
        assert!(pts.len()>10);
        assert!(pts.iter().all(|p|((p.x-pts[0].x)-(p.y-pts[0].y)).abs()<0.001));
        pdfs.finish();
    }

    #[test]
    fn straight_marker_and_resize(){
        let (mut c,mut t)=(canvas(),Tools::default());
        t.tool=Tool::Highlighter;t.straight_marker=true;
        drag(&mut c,&mut t,&[(50.,100.),(90.,123.),(150.,103.)],false);
        let s=c.book.pages[0].strokes[0].clone();
        assert!(s.pts.iter().all(|p|p.y==100.));
        c.select(0,vec![s.clone()]);c.resize_selection(1.5);
        let pts=&c.book.pages[0].strokes[0].pts;
        assert!((pts.last().unwrap().x-pts[0].x-150.).abs()<0.01);
        c.undo();
        assert_eq!(c.book.pages[0].strokes[0].pts,s.pts);
    }

    #[test]
    fn a_deleted_page_comes_back_with_undo() {
        let mut c = canvas();
        c.add_page(0);
        assert_eq!(c.book.pages.len(), 2);
        c.delete_page(0);
        c.delete_page(0); // the last page stays
        assert_eq!(c.book.pages.len(), 1);
        c.undo();
        c.undo();
        assert_eq!(c.book.pages.len(), 1);
        assert!(!c.can_undo());
    }

    /// Frames without packets come between the pen's; the held button egui reports then is no mouse.
    #[test]
    fn a_held_pen_is_not_a_mouse() {
        let (mut c, mut t, gpu) = (canvas(), Tools::default(), Renderer::default());
        let ctx = egui::Context::default();
        let mut pdfs = Pdfs::new(ctx.clone());
        let rect = Rect::from_min_size(Pos2::ZERO, c.size);
        let press = |pressed| egui::Event::PointerButton { pos: pos2(100.0, 300.0), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let sample = |phase, x| Sample { phase, x, y: 300.0, pressure: 0.9, tilt_x: 0.0, tilt_y: 0.0, barrel: false, eraser: false, time_ms: x as u32 };
        let mut frame = |events: Vec<egui::Event>, pen: Vec<Sample>| {
            let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                c.show(ui, rect, 0.0, &mut t, &pen, &crate::theme::LIGHT, &gpu, &mut pdfs);
            });
            out.textures_delta.clear();
        };
        frame(vec![], vec![]);
        frame(vec![egui::Event::PointerMoved(pos2(100.0, 300.0))], vec![sample(Phase::Hover, 99.0)]);
        frame(vec![press(true)], vec![sample(Phase::Down, 100.0)]);
        for k in 1..6 {
            let x = 100.0 + 10.0 * k as f32;
            frame(vec![egui::Event::PointerMoved(pos2(x + 5.0, 300.0))], vec![]);
            frame(vec![], vec![sample(Phase::Move, x)]);
        }
        frame(vec![press(false)], vec![sample(Phase::Up, 150.0)]);
        frame(vec![], vec![]);
        let strokes: Vec<_> = c.book.pages.iter().flat_map(|p| &p.strokes).collect();
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].pts.len(), 6);
        assert!(strokes[0].pts.iter().all(|p| p.pressure == 0.9));
    }

    #[test]
    fn a_selection_dragged_to_the_next_page_goes_there() {
        let (mut c, mut t) = (canvas(), Tools::default());
        c.add_page(0);
        c.view = Some(View { scale: 1.0, origin: vec2(-600.0, 500.0) });
        drag(&mut c, &mut t, &[(400.0, 200.0), (430.0, 210.0), (460.0, 200.0)], false);
        assert_eq!((c.book.pages[0].strokes.len(), c.book.pages[1].strokes.len()), (1, 0));
        let from = c.book.pages[0].strokes[0].pts[0];
        t.tool = Tool::Lasso;
        t.lasso_rectangle = true;
        drag(&mut c, &mut t, &[(380.0, 180.0), (400.0, 190.0), (480.0, 230.0)], false);
        // The gap between the pages is 842..870; 300 down is well inside the second one.
        drag(&mut c, &mut t, &[(430.0, 205.0), (430.0, 300.0), (430.0, 505.0)], false);
        assert_eq!((c.book.pages[0].strokes.len(), c.book.pages[1].strokes.len()), (0, 1));
        let to = c.book.pages[1].strokes[0].pts[0];
        assert!((to.x - from.x).abs() < 0.01 && (to.y - (from.y + 300.0 - 870.0)).abs() < 0.01);
        assert_eq!(c.selection.as_ref().unwrap().page, 1);
        assert!(c.book.pages[0].dirty && c.book.pages[1].dirty);
        // One step back undoes both sides of the move.
        c.undo();
        assert_eq!((c.book.pages[0].strokes.len(), c.book.pages[1].strokes.len()), (1, 0));
    }

    #[test]
    fn pulling_a_corner_enlarges_the_selection() {
        let (mut c, mut t) = (canvas(), Tools::default());
        drag(&mut c, &mut t, &[(100.0, 100.0), (150.0, 120.0), (200.0, 200.0)], false);
        let before = c.book.pages[0].strokes[0].clone();
        t.tool = Tool::Lasso;
        t.lasso_rectangle = true;
        drag(&mut c, &mut t, &[(80.0, 80.0), (100.0, 100.0), (220.0, 220.0)], false);
        let frame = c.frame(Rect::from_min_size(Pos2::ZERO, c.size)).unwrap();
        let (a, b) = (frame.right_bottom(), frame.right_bottom() + frame.size());
        drag(&mut c, &mut t, &[(a.x, a.y), (b.x - 10.0, b.y - 10.0), (b.x, b.y)], false);
        let after = &c.book.pages[0].strokes[0];
        let span = |s: &Stroke| s.pts.last().unwrap().x - s.pts[0].x;
        assert!((span(after) / span(&before) - 2.0).abs() < 0.01);
        assert!((after.width / before.width - 2.0).abs() < 0.01);
        c.undo();
        assert_eq!(c.book.pages[0].strokes[0].pts, before.pts);
    }

    #[test]
    fn copied_ink_goes_to_another_notebook_under_the_pointer() {
        let (mut c, mut t) = (canvas(), Tools::default());
        drag(&mut c, &mut t, &[(100.0, 100.0), (120.0, 110.0), (140.0, 120.0)], false);
        let all = c.book.pages[0].strokes.clone();
        c.select(0, all);
        c.copy_selection();
        let mut other = canvas();
        assert!(other.can_paste());
        other.paste_at(Some(pos2(50.0, 400.0)));
        let b = other.selection.as_ref().unwrap().bounds;
        let middle = vec2(b.x0 + b.x1, b.y0 + b.y1) / 2.0;
        assert!((middle - vec2(50.0 + 297.5, 400.0)).length() < 0.01);
        assert_eq!(c.book.pages[0].strokes.len(), 1);
    }

    #[test]
    fn a_notebook_opens_where_it_was_left() {
        let mut c = canvas();
        c.add_page(0);
        c.set_zoom(2.0);
        c.pan(vec2(0.0, -700.0));
        c.zoom_locked = true;
        let left = c.view_state().unwrap();
        let mut again = canvas();
        again.book = c.book.clone();
        again.view = None;
        // Never shown: it still knows.
        again.start_at(left.clone());
        assert_eq!(again.view_state().as_ref(), Some(&left));
        let view = again.restored(left.clone()).unwrap();
        assert!((view.origin - c.view.unwrap().origin).length() < 0.01 && again.zoom_locked);
        // Its page is gone: start at the top.
        assert!(again.restored(ViewState { page: Some("gone".into()), ..left }).is_none());
    }
}
