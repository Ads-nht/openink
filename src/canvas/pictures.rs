//! Pictures put on a page: pasted from other programs, picked with the lasso, moved and sized with the ink.
//! They are `Object`s with a file of their own in the notebook's assets and lie under the ink.

use super::*;
use crate::model::{Content, Object};
use std::path::PathBuf;

/// What was copied in the app: ink, and pictures with the file each one shows.
#[derive(Clone)]
pub(super) struct Copied {
    pub strokes: Vec<Arc<Stroke>>,
    pub pictures: Vec<(Object, PathBuf)>,
    /// Windows' clipboard at that moment. If it has changed since, something newer was copied elsewhere.
    pub at: u32,
}

impl Copied {
    pub const NONE: Copied = Copied { strokes: vec![], pictures: vec![], at: 0 };

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty() && self.pictures.is_empty()
    }
}

pub(super) fn is_picture(o: &Object) -> bool {
    o.kind == Content::Picture && o.asset.is_some()
}

fn picture(asset: String, rect: [f32; 4]) -> Object {
    Object {
        original: vec![],
        source: None,
        asset: Some(asset),
        rect,
        kind: Content::Picture,
        text: String::new(),
        color: [0, 0, 0, 255],
        fill: [0; 4],
        background: [0; 4],
        width: 0.0,
    }
}

fn add([x, y, w, h]: [f32; 4], b: &mut Bounds) {
    b.add(x, y, 0.0);
    b.add(x + w, y + h, 0.0);
}

fn surrounds(points: &[[f32; 2]], [x, y]: [f32; 2]) -> bool {
    let mut inside = false;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
    }
    inside
}

impl Selection {
    /// Where a picture is now; `shift` takes it to another page.
    pub(super) fn placed_picture(&self, o: &Object, shift: Vec2) -> Object {
        let [x, y, w, h] = o.rect;
        let at = self.place(x, y) + shift;
        Object { rect: [at.x, at.y, w * self.scale, h * self.scale], ..o.clone() }
    }
}

impl Canvas {
    /// The pictures a lasso goes around (writing on a picture can be picked without it).
    pub(super) fn pictures_in(&self, page: usize, points: &[[f32; 2]]) -> Vec<usize> {
        let around = |o: &Object| {
            let [x, y, w, h] = o.rect;
            let corners = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];
            corners.iter().filter(|[a, b]| surrounds(points, [x + w * a, y + h * b])).count() >= 3
        };
        self.book.pages[page].objects.iter().enumerate().filter(|(_, o)| is_picture(o) && around(o)).map(|(i, _)| i).collect()
    }

    /// The picture under a tap or a small loop, if nothing else lies over it.
    pub(super) fn picture_at(&self, page: usize, points: &[[f32; 2]]) -> Option<usize> {
        let mut b = Bounds::EMPTY;
        points.iter().for_each(|p| b.add(p[0], p[1], 0.0));
        let (x, y) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
        let hit = |o: &Object| (o.rect[0]..=o.rect[0] + o.rect[2]).contains(&x) && (o.rect[1]..=o.rect[1] + o.rect[3]).contains(&y);
        let objects = &self.book.pages[page].objects;
        objects.iter().rposition(hit).filter(|i| is_picture(&objects[*i]))
    }

    pub(super) fn select_with(&mut self, page: usize, strokes: Vec<Arc<Stroke>>, pictures: Vec<usize>) {
        let mut bounds = Bounds::EMPTY;
        strokes.iter().for_each(|s| bounds.union(&s.bounds));
        pictures.iter().for_each(|i| add(self.book.pages[page].objects[*i].rect, &mut bounds));
        let some = !strokes.is_empty() || !pictures.is_empty();
        self.selection = some.then_some(Selection { page, strokes, pictures, bounds, offset: Vec2::ZERO, scale: 1.0, anchor: Vec2::ZERO });
    }

    /// Changes a page's ink and objects in one undo step.
    pub(super) fn replace_all(&mut self, page: usize, strokes: Vec<Arc<Stroke>>, objects: Vec<Object>) {
        let p = &mut self.book.pages[page];
        let strokes = std::mem::replace(&mut p.strokes, strokes);
        let objects = Some(std::mem::replace(&mut p.objects, objects));
        p.dirty = true;
        let page = p.id.clone();
        self.push_undo(Undo::Strokes { page, strokes, objects });
        self.touch();
    }

    pub(super) fn insert_with(&mut self, page: usize, strokes: Vec<Arc<Stroke>>, pictures: Vec<Object>, shift: Vec2) {
        let moved: Vec<_> = strokes
            .iter()
            .map(|s| {
                let mut s = (**s).clone();
                s.translate(shift.x, shift.y);
                Arc::new(s)
            })
            .collect();
        let p = &self.book.pages[page];
        let (mut ink, mut objects) = (p.strokes.clone(), p.objects.clone());
        ink.extend(moved.iter().cloned());
        let first = objects.len();
        objects.extend(pictures.into_iter().map(|mut o| {
            o.rect[0] += shift.x;
            o.rect[1] += shift.y;
            o
        }));
        let chosen = (first..objects.len()).collect();
        self.replace_all(page, ink, objects);
        self.select_with(page, moved, chosen);
    }

    pub(super) fn copied(&self) -> Option<Copied> {
        let s = self.selection.as_ref()?;
        let objects = &self.book.pages[s.page].objects;
        let pictures = s.pictures.iter().map(|i| &objects[*i]).filter_map(|o| Some((o.clone(), self.book.assets.join(o.asset.as_ref()?)))).collect();
        Some(Copied { strokes: s.strokes.clone(), pictures, at: crate::clipboard::sequence() })
    }

    /// Pastes what was copied last, here or in another program. False: there was nothing.
    pub(super) fn paste_at(&mut self, pointer: Option<Pos2>) -> bool {
        let own = CLIPBOARD.lock().unwrap().clone();
        if (own.is_empty() || own.at != crate::clipboard::sequence())
            && let Some(p) = crate::clipboard::picture()
        {
            return self.paste_picture(p, pointer);
        }
        // Another notebook has its own files.
        let mut pictures = vec![];
        for (o, file) in own.pictures {
            let Some(name) = &o.asset else { continue };
            let to = self.book.assets.join(name);
            if to.exists() || std::fs::create_dir_all(&self.book.assets).and_then(|_| std::fs::copy(&file, &to)).is_ok() {
                pictures.push(o);
            }
        }
        self.put(own.strokes, pictures, pointer)
    }

    pub(super) fn paste_picture(&mut self, p: image::DynamicImage, pointer: Option<Pos2>) -> bool {
        let Ok((name, [w, h])) = crate::clipboard::save(p, &self.book.assets) else { return false };
        // As big as on a normal screen, but it leaves room on the page.
        let style = &self.book.pages[self.current_page()].style;
        let most = if self.endless() { [480.0, 480.0] } else { [style.width * 0.7, style.height * 0.6] };
        let (w, h) = (w.max(1) as f32, h.max(1) as f32);
        let k = 0.75f32.min(most[0] / w).min(most[1] / h);
        self.put(vec![], vec![picture(name, [0.0, 0.0, w * k, h * k])], pointer)
    }

    /// Puts things down with their middle under `pointer` (from the canvas's corner), on the page that is
    /// there, or else in the middle of what is on screen.
    fn put(&mut self, strokes: Vec<Arc<Stroke>>, pictures: Vec<Object>, pointer: Option<Pos2>) -> bool {
        let Some(v) = self.view.filter(|_| !strokes.is_empty() || !pictures.is_empty()) else { return false };
        let mut b = Bounds::EMPTY;
        strokes.iter().for_each(|s| b.union(&s.bounds));
        pictures.iter().for_each(|o| add(o.rect, &mut b));
        let world = |p: Pos2| v.origin + p.to_vec2() / v.scale;
        let middle = world(pos2(self.size.x / 2.0, (self.top + self.size.y) / 2.0));
        let to = pointer.map(world).filter(|w| self.page_at(*w).is_some()).unwrap_or(middle);
        let page = self.nearest_page(to);
        let mut at = to - self.page_origin(page);
        if !self.endless() {
            // On the page as far as it fits.
            let style = &self.book.pages[page].style;
            let half = vec2(b.x1 - b.x0, b.y1 - b.y0) / 2.0;
            let inside = |v: f32, half: f32, size: f32| if 2.0 * half < size { v.clamp(half, size - half) } else { size / 2.0 };
            at = vec2(inside(at.x, half.x, style.width), inside(at.y, half.y, style.height));
        }
        self.insert_with(page, strokes, pictures, at - vec2((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0));
        true
    }

    /// The pictures being dragged, over every page.
    pub(super) fn paint_moving(&self, p: &egui::Painter, to_screen: impl Fn(Vec2) -> Pos2, scale: f32, pdfs: &mut Pdfs) {
        let Some(s) = self.selection.as_ref().filter(|s| s.is_moving()) else { return };
        let origin = self.page_origin(s.page);
        for i in &s.pictures {
            let o = s.placed_picture(&self.book.pages[s.page].objects[*i], Vec2::ZERO);
            let [x, y, w, h] = o.rect;
            let r = Rect::from_min_size(to_screen(origin + vec2(x, y)), vec2(w, h) * scale);
            if let Some(asset) = &o.asset {
                pdfs.paint(p, r, [w, h], &self.book.assets.join(asset), 0, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(name: &str) -> Canvas {
        let assets = std::env::temp_dir().join(format!("openink-test-{name}-{}", crate::model::new_id()));
        let mut c = Canvas::new(Notebook { pages: vec![Page::new(PageStyle::default()), Page::new(PageStyle::default())], assets, ..Default::default() });
        c.size = vec2(700.0, 900.0);
        c.view = Some(View { scale: 1.0, origin: c.page_origin(0) });
        c
    }

    fn drag(c: &mut Canvas, tools: &mut Tools, points: &[(f32, f32)]) {
        for (k, &(x, y)) in points.iter().enumerate() {
            let phase = if k == 0 { Phase::Down } else { Phase::Move };
            c.handle(Input { phase, pos: pos2(x, y), pressure: 0.5, erase: false, mouse: true, time_ms: k as f64 * 8.0 }, tools);
        }
        let &(x, y) = points.last().unwrap();
        c.handle(Input { phase: Phase::Up, pos: pos2(x, y), pressure: 0.5, erase: false, mouse: true, time_ms: 900.0 }, tools);
    }

    #[test]
    fn a_pasted_picture_is_moved_sized_copied_and_deleted() {
        let mut c = canvas("paste");
        let shot = image::RgbaImage::from_pixel(400, 200, image::Rgba([200, 30, 30, 255]));
        assert!(c.paste_picture(image::DynamicImage::ImageRgba8(shot), Some(pos2(300.0, 300.0))));
        let rect = |c: &Canvas, page: usize| c.book.pages[page].objects.iter().map(|o| o.rect).collect::<Vec<_>>();
        assert_eq!(rect(&c, 0), [[150.0, 225.0, 300.0, 150.0]]);
        let asset = c.book.pages[0].objects[0].asset.clone().unwrap();
        assert!(c.book.assets.join(&asset).exists());

        // Selected at once: it can be dragged, and a corner makes it bigger in proportion.
        let mut tools = Tools { tool: Tool::Lasso, ..Default::default() };
        drag(&mut c, &mut tools, &[(300.0, 300.0), (310.0, 340.0)]);
        assert_eq!(rect(&c, 0), [[160.0, 265.0, 300.0, 150.0]]);
        let frame = c.frame(Rect::from_min_size(Pos2::ZERO, c.size)).unwrap();
        let (a, b) = (frame.left_top(), frame.right_bottom());
        let to = a + (b - a) * 1.5;
        drag(&mut c, &mut tools, &[(b.x, b.y), (to.x, to.y)]);
        let [x, y, w, h] = rect(&c, 0)[0];
        assert!((w - 450.0).abs() < 2.0 && (h - w / 2.0).abs() < 0.01 && (x - 160.0).abs() < 0.01 && (y - 265.0).abs() < 0.01);
        c.undo();
        assert_eq!(rect(&c, 0), [[160.0, 265.0, 300.0, 150.0]]);

        // A tap picks it again; a loop around writing on it doesn't take it along.
        drag(&mut c, &mut tools, &[(200.0, 300.0)]);
        assert_eq!(c.selection.as_ref().unwrap().pictures, [0]);
        let pen = Tip::Pen { kind: PenType::Ballpoint, line: LineStyle::Solid, pressure: 0, nib: 45 };
        let pts = (0..9).map(|i| Pt { x: 300.0 + i as f32, y: 340.0, pressure: 0.5, t: i as f32 }).collect();
        c.book.pages[0].strokes.push(Arc::new(Stroke::new(pen, [0, 0, 0, 255], 1.0, pts)));
        c.selection = None;
        drag(&mut c, &mut tools, &[(280.0, 320.0), (330.0, 320.0), (330.0, 360.0), (280.0, 360.0), (280.0, 322.0)]);
        let s = c.selection.as_ref().unwrap();
        assert_eq!((s.strokes.len(), s.pictures.len()), (1, 0));
        c.selection = None;
        drag(&mut c, &mut tools, &[(140.0, 250.0), (480.0, 250.0), (480.0, 430.0), (140.0, 430.0), (140.0, 252.0)]);
        let s = c.selection.as_ref().unwrap();
        assert_eq!((s.strokes.len(), s.pictures.len()), (1, 1));

        // Another notebook gets the file too.
        let copied = c.copied().unwrap();
        let mut other = canvas("other");
        *CLIPBOARD.lock().unwrap() = copied;
        other.paste_at(None);
        assert_eq!((other.book.pages[0].objects.len(), other.book.pages[0].strokes.len()), (1, 1));
        assert!(other.book.assets.join(&asset).exists());

        // Down to the next page, ink and picture together, and back in one step.
        drag(&mut c, &mut tools, &[(300.0, 300.0), (300.0, 1180.0)]);
        assert_eq!((rect(&c, 0).len(), rect(&c, 1).len(), c.book.pages[1].strokes.len()), (0, 1, 1));
        c.undo();
        assert_eq!((rect(&c, 0).len(), rect(&c, 1).len(), c.book.pages[0].strokes.len()), (1, 0, 1));
        c.select_with(0, vec![], vec![0]);
        c.delete_selection();
        assert!(c.book.pages[0].objects.is_empty() && c.book.pages[0].strokes.len() == 1);
        c.undo();
        assert_eq!(rect(&c, 0).len(), 1);
        for dir in [&c.book.assets, &other.book.assets] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}
