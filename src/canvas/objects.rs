//! Non-destructive page objects. Only the notebook stores the edit.
use super::*;
use crate::model::{Content, Object};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

enum Detected {
    Text(String),
    Shape(Object),
    Alternatives(Vec<String>),
}

pub(super) struct Draft {
    page: String,
    index: Option<usize>,
    pub(super) item: Object,
    reading: Option<Receiver<Option<Detected>>>,
    failed: bool,
    alternatives: Option<Vec<String>>,
}
struct Word {
    page: String,
    ink: Vec<Arc<Stroke>>,
    last: Instant,
}
#[derive(Default)]
pub(super) struct State {
    pub(super) draft: Option<Draft>,
    word: Option<Word>,
    waiting: std::collections::VecDeque<Word>,
    // A standalone loop stays a drawing unless another letter follows it.
    first_loop: Option<(String, std::sync::Weak<Stroke>, Instant)>,
    // Geometry of the last aligned ink word, valid only while its stroke is still on this page.
    line_anchor: Option<(std::sync::Weak<Stroke>, Object)>,
    busy: Option<(Word, Receiver<Option<crate::recognize::Words>>)>,
    error: bool,
}

fn object(r: [f32; 4], source: bool) -> Object {
    Object {
        original: vec![],
        source: source.then_some(r),
        asset: None,
        rect: r,
        kind: if source { Content::Picture } else { Content::Text },
        color: [30, 35, 48, 255],
        fill: [255, 255, 255, 0],
        background: [255; 4],
        width: 2.,
        text: String::new(),
    }
}
fn screen([x, y, w, h]: [f32; 4], origin: Pos2, k: f32) -> Rect {
    Rect::from_min_size(origin + vec2(x, y) * k, vec2(w, h) * k)
}
pub(super) fn handwriting(o: &Object) -> bool {
    o.kind == Content::Text && o.source.is_none()
}

// Test the entire swept disk, including a stationary tap and fast passes between packets.
pub(super) fn erased(o: &Object, from: [f32;2], to: [f32;2], radius: f32) -> bool {
    if !handwriting(o) { return false; }
    let rect = screen(o.rect, Pos2::ZERO, 1.);
    if !rect.expand(radius).intersects(Rect::from_two_pos(from.into(), to.into())) {
        return false;
    }
    let [x,y,w,h] = [rect.left(), rect.top(), rect.width(), rect.height()];
    rect.contains(from.into()) || [[x,y],[x+w,y],[x+w,y+h],[x,y+h],[x,y]].windows(2)
        .any(|edge| ink::segment_to_segment(from,to,edge[0],edge[1]) <= radius)
}

fn align_word(obj: &mut Object, previous: &[Object], profile:&tablet::Profile) {
    let [x,y,_,h] = obj.rect;
    let mut gap = f32::INFINITY;
    let mut target = None;
    for other in previous.iter().rev().filter(|o| handwriting(o)) {
        let [a,b,w,k] = other.rect;
        let dx = x - (a+w);
        let dy = (y + 0.5*h - (b + 0.5*k)).abs();
        if dx >= -0.25*k && dx <= 3.*k && dx < gap && dy <= 0.55*k
            && (0.55*k..=1.7*k).contains(&h) {
            gap = dx;
            target = Some((a+w,b,k));
        }
    }
    if let Some((right,top,height)) = target {
        let desired = if profile.personalize {profile.gap.clamp(0.1,0.7)} else {0.28};
        // Keep intentional column breaks. Correct only ordinary inter-word gaps.
        let natural = gap.clamp(0.12*height,0.65*height);
        let spacing = if profile.personalize {desired*height} else {0.5*(natural+desired*height)};
        obj.rect[0] = if gap>1.25*height {x} else {right+spacing};
        obj.rect[1] = top;
        obj.rect[3] = height;
    }
}

fn color([r, g, b, a]: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

// Keep only textures visible in the current or preceding frame. Upload outside
// the memory lock, and reuse the texture when a word is moved without resizing.
#[derive(Default)]
struct WordTexture;
type TextureSlot = Arc<std::sync::OnceLock<Option<egui::TextureHandle>>>;
impl egui::cache::ComputerMut<egui::Id, TextureSlot> for WordTexture {
    fn compute(&mut self, _: egui::Id) -> TextureSlot { TextureSlot::default() }
}

fn paint_word(p: &egui::Painter, item: &Object, r: Rect, k: f32) -> bool {
    let [_, _, w, h] = item.rect;
    let density = (k * p.ctx().pixels_per_point() * 1.5).ceil().clamp(1., 32.);
    let id = egui::Id::unique((&item.text, item.original.is_empty(), item.color,
        w.to_bits(), h.to_bits(), density.to_bits()));
    type Cache = egui::cache::FrameCache<TextureSlot, WordTexture>;
    let slot = p.ctx().memory_mut(|m| m.caches.cache::<Cache>().get(id).clone());
    let Some(texture) = slot.get_or_init(|| {
        let pic = crate::export::word_image(item, density)?;
        let image = egui::ColorImage::from_rgba_premultiplied(
            [pic.width, pic.height], pic.pixels.as_flattened());
        Some(p.ctx().load_texture("handwriting", image, egui::TextureOptions::LINEAR))
    }) else { return false };
    let target = r.expand(0.15 * r.height());
    let scale = density.min(2048. / (w + 0.3*h)).min(512. / (1.3*h));
    let uv = Rect::from_min_size(Pos2::ZERO, target.size() * (scale / k) / texture.resolution_vec2());
    p.image(texture.id(), target, uv, Color32::WHITE);
    true
}

pub(super) fn paint(
    p: &egui::Painter,
    page: &Page,
    assets: &std::path::Path,
    origin: Pos2,
    k: f32,
    pdfs: &mut Pdfs,
    draft: Option<&Draft>,
    hidden: &[usize],
) {
    let draft = draft.filter(|d| d.page == page.id);
    let items = page
        .objects
        .iter()
        .enumerate()
        .filter(|(i, _)| draft.is_none_or(|d| d.index != Some(*i)) && !hidden.contains(i))
        .map(|(_, o)| o)
        .chain(draft.map(|d| &d.item));
    for item in items.clone() {
        if let Some(src) = item.source {
            p.rect_filled(screen(src, origin, k), 0., color(item.background));
        }
    }
    for item in items {
        let r = screen(item.rect, origin, k);
        if !r.intersects(p.clip_rect()) {
            continue;
        }
        let fg = color(item.color);
        let fill = color(item.fill);
        let stroke = egui::Stroke::new(item.width * k, fg);
        match item.kind {
            Content::Picture => {
                if let Some(asset) = &item.asset {
                    pdfs.paint(p, r, [item.rect[2], item.rect[3]], &assets.join(asset), 0, false);
                } else if let (Some(pdf), Some([x, y, w, h])) = (&page.pdf, item.source) {
                    let scale = r.size() / vec2(w, h);
                    let size = vec2(page.style.width, page.style.height);
                    let full = Rect::from_min_size(r.min - vec2(x, y) * scale, size * scale);
                    pdfs.paint(
                        &p.with_clip_rect(r.intersect(p.clip_rect())),
                        full,
                        [size.x, size.y],
                        &assets.join(&pdf.asset),
                        pdf.index,
                        false,
                    );
                }
            }
            Content::Text => {
                if handwriting(item) && paint_word(p, item, r, k) { continue; }
                let family = if item.original.is_empty() {
                    egui::FontFamily::Proportional
                } else {
                    egui::FontFamily::Name("handwriting".into())
                };
                let font = egui::FontId::new(32., family.clone());
                let sample = p.layout_no_wrap(item.text.clone(), font, fg);
                let factor = (r.width() / sample.size().x.max(1.)).min(r.height() / sample.size().y.max(1.));
                let font = egui::FontId::new((32. * factor).clamp(1., 256.), family);
                if handwriting(item) {
                    // Narrow words can have a smaller font. Anchor the glyph baseline, not the box centre.
                    let galley = p.layout_no_wrap(item.text.clone(), font, fg);
                    if let Some(row) = galley.rows.first() && let Some(glyph) = row.glyphs.first() {
                        let y = r.top() + 0.75*r.height() - row.pos.y - glyph.pos.y;
                        p.galley(pos2(r.left(), y), galley, fg);
                    }
                } else {
                    p.text(r.left_center(), egui::Align2::LEFT_CENTER, &item.text, font, fg);
                }
            }
            Content::Ellipse => {
                p.add(egui::Shape::ellipse_filled(r.center(), r.size() * 0.5, fill));
                p.add(egui::Shape::ellipse_stroke(r.center(), r.size() * 0.5, stroke));
            }
            Content::Rectangle => {
                p.rect(r, 0., fill, stroke, egui::StrokeKind::Inside);
            }
        }
    }
    if let Some(d) = draft {
        p.rect_stroke(
            screen(d.item.rect, origin, k).expand(3.),
            2.,
            egui::Stroke::new(1.5, crate::theme::PREVIEW),
            egui::StrokeKind::Outside,
        );
    }
}

impl Canvas {
    pub(super) fn select_object(&mut self, page: usize, points: &[[f32; 2]]) {
        let p = &self.book.pages[page];
        let mut rect = Rect::NOTHING;
        for &[x, y] in points {
            rect.extend_with(pos2(x, y));
        }
        if !rect.is_finite() {
            return;
        }
        let existing = p.objects.iter().enumerate().rev().filter(|(_, o)| !pictures::is_picture(o)).find(|(_, o)| {
            let b = screen(o.rect, Pos2::ZERO, 1.);
            b.contains(rect.center()) || rect.contains(b.center())
        });
        let (index, item) = if let Some((i, o)) = existing {
            (Some(i), o.clone())
        } else {
            if p.imported_pdf().is_none() {
                return;
            }
            rect = rect.intersect(Rect::from_min_size(Pos2::ZERO, vec2(p.style.width, p.style.height)));
            if rect.width() < 3. || rect.height() < 3. {
                return;
            }
            (None, object([rect.left(), rect.top(), rect.width(), rect.height()], true))
        };
        self.objects.draft = Some(Draft {
            page: p.id.clone(),
            index,
            item,
            reading: None,
            failed: false,
            alternatives: None,
        });
    }

    pub(super) fn draft_contains(&self, world: Vec2) -> bool {
        let Some(d) = &self.objects.draft else { return false };
        let Some(i) = self.book.pages.iter().position(|p| p.id == d.page) else {
            return false;
        };
        screen(d.item.rect, self.page_origin(i).to_pos2(), 1.).contains(world.to_pos2())
    }

    fn neighbours(a: Bounds, b: Bounds) -> bool {
        let h = (a.y1 - a.y0).max(b.y1 - b.y0);
        let gap = (a.x0 - b.x1).max(b.x0 - a.x1);
        let overlap = a.y1.min(b.y1) - a.y0.max(b.y0);
        let small = (a.y1 - a.y0).min(b.y1 - b.y0);
        gap < h * 0.95 && gap > -h * 0.6 && small >= h * 0.32 && overlap > small * 0.45
    }

    pub(super) fn near_writing(&self, page: usize, points: &[Pt]) -> bool {
        let mut b = Bounds::EMPTY;
        for p in points { b.add(p.x, p.y, 0.); }
        let id = &self.book.pages[page].id;
        self.objects.word.as_ref().filter(|w| &w.page == id).is_some_and(|w| {
            w.ink.iter().rev().take(12).any(|s| Self::neighbours(s.bounds, b))
        })
    }

    pub(super) fn remember_loop(&mut self, page: usize, s: &Arc<Stroke>) {
        self.objects.first_loop = Some((self.book.pages[page].id.clone(), Arc::downgrade(s), Instant::now()));
    }

    pub(super) fn queue_word(&mut self, page: usize, stroke: Arc<Stroke>) {
        let id = &self.book.pages[page].id;
        if self.objects.word.as_ref().is_none_or(|w| w.page != *id) {
            if let Some(previous) = self.objects.word.take() {
                self.objects.waiting.push_back(previous);
            }
            self.objects.word = Some(Word {
                page: id.clone(),
                ink: vec![],
                last: Instant::now(),
            });
        }
        let w = self.objects.word.as_mut().unwrap();
        if let Some((p, weak, at)) = self.objects.first_loop.take()
            && p == *id && at.elapsed() < Duration::from_millis(900)
            && let Some(first) = weak.upgrade()
            && Self::neighbours(first.bounds, stroke.bounds)
            && self.book.pages[page].strokes.iter().any(|s| Arc::ptr_eq(s, &first))
        {
            w.ink.push(first);
        }
        w.ink.push(stroke);
        w.last = Instant::now();
    }

    // Apply a moved or edited word at its visible position before starting an erase.
    pub(super) fn finish_word_draft(&mut self) {
        if !self.objects.draft.as_ref().is_some_and(|d| handwriting(&d.item)) { return; }
        let Some(d) = self.objects.draft.take() else { return };
        let Some(index) = d.index else { return };
        let Some(page) = self.book.pages.iter().position(|p|p.id==d.page) else { return };
        if d.item.text.trim().is_empty() {
            self.objects.draft=Some(d);
            return;
        }
        if self.book.pages[page].objects.get(index).is_some_and(|item|item!=&d.item) {
            self.remember_pages();
            self.book.pages[page].objects[index] = d.item;
            self.book.pages[page].dirty = true;
            self.touch();
        }
    }

    #[cfg(test)]
    pub(crate) fn check_recognized_eraser(ink:Vec<Arc<Stroke>>, words:crate::recognize::Words) {
        let mut page = Page::new(PageStyle::default());
        let id = page.id.clone();
        page.strokes = ink;
        let mut c = Canvas::new(Notebook {pages:vec![page],..Default::default()});
        c.view = Some(View {origin:c.page_origin(0),scale:1.});
        c.apply_words(id, words, &Default::default());
        let before = c.book.pages[0].objects.clone();
        assert!(!before.is_empty());
        let mut t=Tools{tool:Tool::Eraser,handwriting:true,back_to_pen_after_erasing:false,..Default::default()};
        for (phase,y) in [(Phase::Down,1.),(Phase::Move,24.),(Phase::Up,55.)] {
            c.handle(Input{phase,pos:pos2(30.,y),pressure:0.5,mouse:false,erase:false,time_ms:0.},&mut t);
        }
        assert_eq!(t.tool,Tool::Eraser);
        assert!(c.book.pages[0].objects.len()<before.len());
        assert!(!c.book.pages[0].strokes.is_empty());
        assert!(c.objects.word.is_none());
        c.undo();
        assert_eq!(c.book.pages[0].objects,before);
    }

    pub fn reset_recognition(&mut self) {
        self.objects.word = None;
        self.objects.first_loop = None;
        self.objects.waiting.clear();
        self.objects.busy = None;
        self.objects.error = false;
    }

    pub(super) fn update_objects(&mut self, ctx: &egui::Context, tools: &Tools) {
        if self.view_only {
            self.objects = State::default();
            return;
        }
        if !tools.handwriting {
            self.reset_recognition();
            return;
        }
        if self.gesture.is_some() || self.objects.draft.is_some() {
            return;
        }
        if let Some((word, rx)) = self.objects.busy.take() {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    self.objects.busy = Some((word, rx));
                    return;
                }
                Ok(Some(words)) => {
                    // The user may have added the dot or crossbar after the
                    // request started. Recognize the complete group together.
                    if let Some(next) = self.objects.word.as_mut()
                        && next.page == word.page && self.objects.waiting.is_empty()
                        && word.ink.last().zip(next.ink.first()).is_some_and(|(a,b)| {
                            let h = (a.bounds.y1-a.bounds.y0).max(b.bounds.y1-b.bounds.y0);
                            a.bounds.x1 + h >= b.bounds.x0 && b.bounds.x1 + h >= a.bounds.x0
                                && a.bounds.y1 + h >= b.bounds.y0 && b.bounds.y1 + h >= a.bounds.y0
                        })
                    {
                        next.ink.splice(..0, word.ink);
                    } else {
                        self.apply_words(word.page, words, &tools.tablet);
                    }
                }
                _ => self.objects.error = true,
            }
        }
        let Some(word) = self.objects.waiting.front().or(self.objects.word.as_ref()) else { return };
        let delay = Duration::from_millis(900);
        if word.last.elapsed() < delay {
            ctx.request_repaint_after(delay.saturating_sub(word.last.elapsed()));
            return;
        }
        let word = self.objects.waiting.pop_front().or_else(|| self.objects.word.take()).unwrap();
        let Some(p) = self.book.pages.iter().find(|p| p.id == word.page) else {
            ctx.request_repaint();
            return;
        };
        // Never feed erased samples back into Windows, even as context.
        let strokes: Vec<_> = word.ink.iter().filter(|s| p.strokes.iter().any(|k| Arc::ptr_eq(s,k))).cloned().collect();
        if strokes.is_empty() {
            ctx.request_repaint();
            return;
        }
        let tr = tools.turkish;
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::recognize::handwriting(&strokes, tr).ok());
            repaint.request_repaint();
        });
        self.objects.busy = Some((word, rx));
    }

    #[cfg(test)]
    fn apply_word(&mut self, word: Word, text: String) {
        self.apply_words(word.page, vec![(text,word.ink)], &Default::default());
    }

    fn apply_words(&mut self, page: String, mut words: crate::recognize::Words, profile:&tablet::Profile) {
        let Some(i) = self.book.pages.iter().position(|p| p.id == page) else { return };
        let p = &self.book.pages[i];
        // Stale results and standalone punctuation stay as the user's own ink.
        words.retain(|(text, ink)| {
            text.chars().any(char::is_alphanumeric) && !ink.is_empty()
                && ink.iter().all(|stroke| p.strokes.iter().any(|s| Arc::ptr_eq(s, stroke)))
        });
        if words.is_empty() { return; }
        // Windows may return the dotted or crossed word last. Align in
        // reading order independently of the order of the final strokes.
        words.sort_by(|a,b| {
            let left = |ink: &[Arc<Stroke>]| ink.iter().map(|s| s.bounds.x0).fold(f32::INFINITY, f32::min);
            left(&a.1).total_cmp(&left(&b.1))
        });
        self.remember_pages();
        self.selection = None;
        let p = &mut self.book.pages[i];
        for (text, ink) in words {
            let mut bounds = Bounds::EMPTY;
            for stroke in &ink { bounds.union(&stroke.bounds); }
            let w = (bounds.x1 - bounds.x0).max(6.);
            let h = (bounds.y1 - bounds.y0).max(6.);
            // A tall flourish must not inflate an entire word.
            let height = h.min((w * 3. / text.chars().count() as f32).max(0.8*h));
            if text.chars().count()>=2 {
                let width = crate::export::text_width(&text,height).max(1.);
                if self.tablet.measured.len()>=32 {self.tablet.measured.remove(0);}
                self.tablet.measured.push((height,w/width));
            }
            let height = if profile.personalize && profile.height>0. {
                profile.height.clamp(height*0.8,height*1.2)
            } else {height};
            let factor = if profile.personalize {profile.width.clamp(0.8,1.2)} else {1.};
            let natural = crate::export::text_width(&text,height)*factor;
            let width = natural.clamp(w*0.8,w*1.15);
            let mut obj = object([bounds.x0, bounds.y0 + (h-height)*0.5, width, height], false);
            align_word(&mut obj, &p.objects, profile);
            if profile.personalize && profile.keep_ink {
                if let Some((anchor, previous)) = &self.objects.line_anchor
                    && let Some(last) = anchor.upgrade()
                    && p.strokes.iter().any(|s| Arc::ptr_eq(s,&last))
                {
                    align_word(&mut obj, std::slice::from_ref(previous), profile);
                }
                let [x,y,target_w,target_h] = obj.rect;
                for s in &mut p.strokes {
                    if !ink.iter().any(|k| Arc::ptr_eq(k,s)) { continue; }
                    let points = s.pts.iter().map(|pt| Pt {
                        x: x + (pt.x-bounds.x0)*target_w/w,
                        y: y + (pt.y-bounds.y0)*target_h/h,
                        ..*pt
                    }).collect();
                    *s = Arc::new(Stroke::new(s.tip,s.color,s.width,points));
                    self.objects.line_anchor=Some((Arc::downgrade(s),obj.clone()));
                }
            } else {
                self.objects.line_anchor=None;
                obj.original = crate::model::encode(&ink);
                obj.text = text;
                obj.color = ink[0].color;
                p.strokes.retain(|s| !ink.iter().any(|k| Arc::ptr_eq(k, s)));
                p.objects.push(obj);
            }
        }
        p.dirty = true;
        self.touch();
    }
}

impl Canvas {
    pub(super) fn object_panel(&mut self, ctx: &egui::Context, tr: bool) {
        let l = |a: &'static str, b: &'static str| if tr { a } else { b };
        if self.objects.error {
            egui::Window::new(l("El yazısı", "Handwriting"))
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(l(
                        "Yazı tanınamadı. Özgün çizgiler korundu.",
                        "Could not recognize handwriting. Original ink kept.",
                    ));
                    if ui.button(l("Tamam", "OK")).clicked() {
                        self.objects.error = false;
                    }
                });
        }
        let Some(mut d) = self.objects.draft.take() else { return };
        let Some(page) = self.book.pages.iter().position(|p| p.id == d.page) else {
            return;
        };
        let p = &self.book.pages[page];
        let mut apply = false;
        let mut remove = false;
        let mut restore = false;
        let mut open = true;
        let mut cancel = false;
        if let Some(rx) = d.reading.take() {
            match rx.try_recv() {
                Ok(Some(Detected::Text(text))) if !text.trim().is_empty() => {
                    d.item.text = text;
                    d.item.kind = Content::Text;
                }
                Ok(Some(Detected::Alternatives(choices))) => d.alternatives = Some(choices),
                Ok(Some(Detected::Shape(shape))) => {
                    d.item = shape;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    d.reading = Some(rx);
                    ctx.request_repaint_after(Duration::from_millis(80));
                }
                _ => d.failed = true,
            }
        }
        let o = &mut d.item;
        egui::Window::new(l("Seçimi düzenle", "Edit selection"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(pos2(ctx.content_rect().right() - 315., 145.))
            .default_width(280.)
            .default_height(200.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.label(l("Taşımak için seçili alanı sürükle.", "Drag the selection to move it."));
                if let (Some(source), Some(pdf)) = (o.source, p.pdf.as_ref()) {
                    ui.horizontal_wrapped(|ui| {
                        for (kind, name) in [
                            (Content::Picture, l("Görüntü", "Image")),
                            (Content::Ellipse, l("Elips", "Ellipse")),
                            (Content::Rectangle, l("Dörtgen", "Box")),
                            (Content::Text, l("Metin", "Text")),
                        ] {
                            ui.selectable_value(&mut o.kind, kind, name);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(l("Eski alan", "Old area"));
                        ui.color_edit_button_srgba_unmultiplied(&mut o.background);
                    });
                    ui.horizontal(|ui| {
                        let read = ui
                            .add_enabled(d.reading.is_none(), egui::Button::new(l("Metni oku", "Read text")))
                            .clicked();
                        let detect = ui
                            .add_enabled(d.reading.is_none(), egui::Button::new(l("Şekli bul", "Detect shape")))
                            .clicked();
                        if read || detect {
                            let file = self.book.assets.join(&pdf.asset);
                            let size = [p.style.width, p.style.height];
                            let idx = pdf.index;
                            let (tx, rx) = mpsc::channel();
                            std::thread::spawn(move || {
                                let value = crate::pdf::region(&file, idx, size, source).and_then(|img| {
                                    if detect {
                                        detect_shape(&img, source).map(Detected::Shape)
                                    } else {
                                        crate::recognize::ocr(img, tr).ok().map(Detected::Text)
                                    }
                                });
                                let _ = tx.send(value);
                            });
                            d.failed = false;
                            d.reading = Some(rx);
                            ctx.request_repaint();
                        }
                        if d.reading.is_some() {
                            ui.spinner();
                        }
                    });
                    if d.failed {
                        ui.label(l(
                            "Algılanamadı. Türü ve içeriği elle seçebilirsin.",
                            "No match. Choose a type and edit manually.",
                        ));
                    }
                }
                if o.kind == Content::Text {
                    ui.text_edit_singleline(&mut o.text);
                    if handwriting(o) && !o.original.is_empty() {
                        if let Some(choices) = &d.alternatives {
                            ui.horizontal_wrapped(|ui| {
                                if choices.iter().all(|alt| alt == &o.text) {
                                    ui.label(l("Başka öneri yok.", "No other suggestions."));
                                }
                                for alt in choices {
                                    if alt != &o.text && ui.button(alt).clicked() {
                                        o.text.clone_from(alt);
                                    }
                                }
                            });
                        } else if d.reading.is_some() {
                            ui.spinner();
                        } else if ui.button(l("Diğer okumalar", "Other readings")).clicked() {
                            let original = o.original.clone();
                            let (tx,rx) = mpsc::channel();
                            let repaint = ctx.clone();
                            std::thread::spawn(move || {
                                let choices = crate::model::decode(&original).ok()
                                    .and_then(|ink| crate::recognize::alternatives(&ink,tr).ok())
                                    .unwrap_or_default();
                                let _ = tx.send(Some(Detected::Alternatives(choices)));
                                repaint.request_repaint();
                            });
                            d.reading = Some(rx);
                        }
                    }
                }
                if !o.original.is_empty() {
                    restore = ui.button(l("Özgün el yazısını geri getir", "Restore original ink")).clicked();
                }
                if o.kind != Content::Picture {
                    ui.horizontal(|ui| {
                        ui.label(l("Renk", "Color"));
                        ui.color_edit_button_srgba_unmultiplied(&mut o.color);
                        if o.kind != Content::Text {
                            ui.label(l("Dolgu", "Fill"));
                            let mut fill = o.fill[3] != 0;
                            if ui.checkbox(&mut fill, "").changed() {
                                o.fill[3] = if fill { 255 } else { 0 };
                            }
                            if fill {
                                ui.color_edit_button_srgba_unmultiplied(&mut o.fill);
                            }
                        }
                    });
                    if o.kind != Content::Text {
                        ui.add(egui::Slider::new(&mut o.width, 0.0..=30.).text(l("Kalınlık", "Width")));
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(l("Boyut", "Size"));
                    for dimension in &mut o.rect[2..] {
                        ui.add(egui::DragValue::new(dimension).speed(0.5).range(1.0..=20000.));
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            d.reading.is_none() && (o.kind != Content::Text || !o.text.trim().is_empty()),
                            egui::Button::new(l("Uygula", "Apply")),
                        )
                        .clicked()
                    {
                        apply = true;
                    }
                    cancel = ui.button(l("İptal", "Cancel")).clicked();
                    if d.index.is_some() {
                        remove = ui.button(l("Kaldır", "Remove")).clicked();
                    }
                });
            });
        if !open || cancel || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        if !apply && !remove && !restore {
            self.objects.draft = Some(d);
            return;
        }
        if d.index.is_some_and(|i| i >= p.objects.len()) {
            return;
        }
        self.remember_pages();
        let p = &mut self.book.pages[page];
        if let Some(i) = d.index {
            if restore {
                if let Ok(ink) = crate::model::decode(&d.item.original) {
                    p.strokes.extend(ink);
                    p.objects.remove(i);
                }
            } else if remove {
                p.objects.remove(i);
            } else {
                p.objects[i] = d.item;
            }
        } else {
            p.objects.push(d.item);
        }
        p.dirty = true;
        self.touch();
    }
}

/// Test the outer silhouette against a box and an ellipse, allowing for JPEG noise.
/// The user must select one isolated object on a nearly uniform background.
fn detect_shape(img: &egui::ColorImage, source: [f32; 4]) -> Option<Object> {
    let [w, h] = img.resolution();
    if w < 10 || h < 10 {
        return None;
    }
    let at = |x: usize, y: usize| img.pixels()[y * w + x];
    let bg = at(0, 0);
    let differs = |a: Color32, b: Color32| a.r().abs_diff(b.r()).max(a.g().abs_diff(b.g())).max(a.b().abs_diff(b.b())) > 45;
    let mut rows = vec![];
    let (mut left, mut right) = (w, 0);
    for y in 0..h {
        let mut xs = (0..w).filter(|x| differs(at(*x, y), bg));
        if let Some(a) = xs.next() {
            let b = xs.next_back().unwrap_or(a);
            left = left.min(a);
            right = right.max(b);
            rows.push((y, a, b));
        }
    }
    let top = rows.first()?.0;
    let bottom = rows.last()?.0;
    if bottom - top < 8 || right - left < 8 || rows.len() * 10 < (bottom - top) * 9 {
        return None;
    }
    let dx = (right - left) as f32;
    let dy = (bottom - top) as f32;
    let mut rect_error = 0.;
    let mut ellipse_error = 0.;
    for &(y, a, b) in &rows {
        let off = 2. * (y - top) as f32 / dy - 1.;
        let expected = (1. - off * off).max(0.).sqrt();
        for span in [(a - left) as f32, (right - b) as f32] {
            let r = 1. - 2. * span / dx;
            rect_error += (1. - r).abs();
            ellipse_error += (expected - r).abs();
        }
    }
    if rect_error.min(ellipse_error) > 0.19 * rows.len() as f32 {
        return None;
    }
    let sx = source[2] / w as f32;
    let sy = source[3] / h as f32;
    let mut obj = object(source, true);
    obj.rect = [
        source[0] + left as f32 * sx,
        source[1] + top as f32 * sy,
        (dx + 1.) * sx,
        (dy + 1.) * sy,
    ];
    obj.kind = if rect_error < ellipse_error {
        Content::Rectangle
    } else {
        Content::Ellipse
    };
    let y = (top + bottom) / 2;
    let mid = (left + right) / 2;
    let center = at(mid, y);
    let edge = at(left + 1, y);
    let width = (left..mid).take_while(|x| differs(at(*x, y), center)).count();
    obj.color = edge.to_array();
    obj.background = bg.to_array();
    if differs(center, bg) {
        obj.fill = center.to_array();
    }
    obj.width = (width as f32 * sx).clamp(0.5, 30.);
    Some(obj)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn circle_and_box() {
        for circle in [true, false] {
            let mut img = egui::ColorImage::filled([100, 100], Color32::WHITE);
            for x in 10..=90 {
                for y in 10..=90 {
                    if !circle || (x as f32 - 50.).hypot(y as f32 - 50.) <= 40. {
                        img.pixels_mut()[y * 100 + x] = Color32::RED;
                    }
                }
            }
            let obj = detect_shape(&img, [0., 0., 100., 100.]).unwrap();
            assert_eq!(obj.kind, if circle { Content::Ellipse } else { Content::Rectangle });
            assert_eq!(obj.fill, Color32::RED.to_array());
        }
    }
    #[test]
    fn duplicated_pages_keep_independent_regions(){
        let mut p=Page::new(PageStyle::default());
        let mut o=object([10.,20.,180.,44.],false);
        o.text="Özgün".into();
        p.objects.push(o);
        let mut canvas=Canvas::new(Notebook{pages:vec![p],..Default::default()});
        canvas.duplicate_page(0);
        assert_eq!(canvas.book.pages[0].objects,canvas.book.pages[1].objects);
        canvas.book.pages[1].objects[0].text="Kopya".into();
        assert_eq!(canvas.book.pages[0].objects[0].text,"Özgün");
        canvas.clear_page(1);
        assert!(canvas.book.pages[1].objects.is_empty());
        canvas.undo();
        assert_eq!(canvas.book.pages[1].objects[0].text,"Kopya");
    }

    fn writing_canvas() -> (Canvas, Tools) {
        let mut c = Canvas::new(Notebook {
            pages: vec![Page::new(PageStyle::default())], ..Default::default()
        });
        c.size = vec2(1200., 800.);
        c.view = Some(View { scale: 1., origin: Vec2::ZERO });
        (c, Tools { handwriting: true, ..Default::default() })
    }

    pub(super) fn write(c: &mut Canvas, text: &str, x: f32, y: f32) {
        let (tip, color, width) = Tools::default().brush(true);
        let pts = [(x,y), (x+24.,y+19.), (x+55.,y)].map(|(x,y)| Pt{x,y,pressure:0.5,t:0.});
        let stroke = Arc::new(Stroke::new(tip,color,width,pts.to_vec()));
        c.book.pages[0].strokes.push(stroke.clone());
        c.apply_word(Word {page:c.book.pages[0].id.clone(), ink:vec![stroke], last:Instant::now()}, text.into());
    }

    #[test]
    fn aligned_sentence_keeps_second_line_separate() {
        let (mut c,_) = writing_canvas();
        for (x,y,s) in [(30.,50.,"ahmet"), (100.,58.,"bize"), (170.,45.,"geldi."), (30.,85.,"Yeni")] {
            write(&mut c,s,x,y);
        }
        let words = &c.book.pages[0].objects;
        assert_eq!(words.len(),4);
        for w in &words[1..3] {
            assert_eq!(w.rect[1],words[0].rect[1]);
            assert_eq!(w.rect[3],words[0].rect[3]);
        }
        assert_ne!(words[3].rect[1],words[0].rect[1]);
    }

    #[test]
    fn personal_ink_mode_preserves_pressure_and_aligns_real_strokes() {
        let (mut c,tools)=writing_canvas();
        let profile=tablet::Profile {personalize:true,keep_ink:true,height:21.,gap:0.35,..Default::default()};
        let (tip,color,width)=tools.brush(false);
        let id=c.book.pages[0].id.clone();
        for (x,y,text) in [(50.,50.,"ahmet"),(118.,59.,"bize")] {
            let pts=vec![Pt{x,y,pressure:0.2,t:0.},Pt{x:x+55.,y:y+19.,pressure:0.8,t:45.}];
            let s=Arc::new(Stroke::new(tip,color,width,pts));
            c.book.pages[0].strokes.push(s.clone());
            c.apply_words(id.clone(),vec![(text.into(),vec![s])],&profile);
        }
        let p=&c.book.pages[0];
        assert!(p.objects.is_empty());
        assert_eq!(p.strokes.len(),2);
        assert!((p.strokes[0].pts[0].y-p.strokes[1].pts[0].y).abs()<0.01);
        assert_eq!(p.strokes[1].pts[1].pressure,0.8);
        assert_eq!(p.strokes[1].pts[1].t,45.);
        c.undo();
        assert_eq!(c.book.pages[0].strokes[1].pts[0].y,59.);
    }

    #[test]
    fn round_letters_join_the_adjacent_strokes_in_both_orders() {
        for first in [true, false] {
            let (mut c,mut t) = writing_canvas();
            c.view = Some(View { scale: 1., origin: c.page_origin(0) });
            for oval in [first, !first] {
                let x = if oval == first { 50. } else { 95. };
                let path = if oval {
                    (0..=40).map(|i| pos2(x+16., 90.) + Vec2::angled(i as f32*std::f32::consts::TAU/40.)*vec2(16.,22.)).collect()
                } else {vec![pos2(x,65.),pos2(x,112.)]};
                for (i,pos) in path.iter().enumerate() {
                    let phase = if i == 0 {Phase::Down} else if i+1==path.len() {Phase::Up} else {Phase::Move};
                    c.handle(Input{phase, pos:*pos, pressure:0.5, mouse:false, erase:false, time_ms:0.}, &mut t);
                }
            }
            assert_eq!(c.objects.word.unwrap().ink.len(),2);
        }
    }

    #[test]
    fn late_result_after_erase_cannot_restore_a_word() {
        let (mut c, mut t) = writing_canvas();
        write(&mut c, "deneme", 50., 50.);
        c.undo();
        let page = &c.book.pages[0];
        let word = Word { page: page.id.clone(), ink: page.strokes.clone(), last: Instant::now() };
        let (tx,rx) = mpsc::channel();
        let result = vec![("deneme".into(),word.ink.clone())];
        c.objects.busy = Some((word, rx));
        t.tool = Tool::Eraser;
        c.view = Some(View { scale: 1., origin: c.page_origin(0) });
        for (phase,y) in [(Phase::Down,40.),(Phase::Up,95.)] {
            c.handle(Input{phase, pos:pos2(74.,y), pressure:0.5, mouse:false, erase:false, time_ms:0.}, &mut t);
        }
        tx.send(Some(result)).unwrap();
        c.update_objects(&egui::Context::default(), &t);
        assert!(c.book.pages[0].objects.is_empty());
        assert!(!c.book.pages[0].strokes.is_empty());
        assert!(c.objects.busy.is_none());
    }

    #[test]
    fn explicit_one_use_eraser_survives_restart() {
        let (mut c, mut t) = writing_canvas();
        t.tool = Tool::Eraser;
        t.back_to_pen_after_erasing = true;
        let mut t: Tools = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        write(&mut c, "ışık", 60., 60.);
        c.view = Some(View { scale: 1., origin: c.page_origin(0) });
        for (phase,x) in [(Phase::Down,25.),(Phase::Up,150.)] {
            c.handle(Input{phase, pos:pos2(x,70.), pressure:0.5, mouse:false, erase:false, time_ms:0.}, &mut t);
        }
        assert!(c.book.pages[0].objects.is_empty());
        assert_eq!(t.tool, Tool::Pen);
    }

    #[test]
    fn visible_turkish_glyphs_match_erasable_ink() {
        for text in ["Çığ, göl, üzüm, ışık", "İĞÜŞÖÇ ığüşöç", "REHBER", "English"] {
            let mut o = object([32., 56., 350., 64.],false);
            o.original = crate::model::encode(&[]);
            o.text = text.into();
            let ink = crate::export::word_ink(&o);
            let mut checked = 0;
            for density in [1., 3., 5.] {
                let image = crate::export::word_image(&o,density).unwrap();
                for (i,px) in image.pixels.iter().enumerate().step_by(13) {
                    if px[3] < 180 { continue; }
                    let at = [32. - 9.6 + ((i%image.width) as f32 + 0.5)/density,
                              56. - 9.6 + ((i/image.width) as f32 + 0.5)/density];
                    assert!(erased(&o,at,at,1.) && ink.iter().any(|s| ink::touches(s,at,at,1.)), "{text} {at:?}");
                    checked += 1;
                }
            }
            assert!(checked>50);
        }
    }

    #[test]
    fn consecutive_eraser_passes_never_write_or_requeue_text() {
        for mouse in [false, true] {
            let (mut c, _) = writing_canvas();
            let mut t: Tools = serde_json::from_str(r#"{"back_to_pen_after_erasing":true}"#).unwrap();
            t.handwriting = true;
            t.tool = Tool::Eraser;
            t.eraser_size = 0;
            write(&mut c, "REHBER", 40., 50.);
            c.book.pages[0].objects[0].rect = [40., 50., 360., 90.];
            let old = c.book.pages[0].objects.clone();
            let glyphs = crate::export::word_ink(&old[0]);
            c.view = Some(View { scale: 2., origin: c.page_origin(0) });
            for target in [130., 185.] {
                let x = glyphs.iter().map(|s|s.pts[0].x)
                    .min_by(|a,b|(a-target).abs().total_cmp(&(b-target).abs())).unwrap();
                for (phase,y) in [(Phase::Down,35.),(Phase::Move,89.),(Phase::Up,150.)] {
                    c.handle(Input{phase, pos:pos2(x*2.,y*2.),pressure:0.5,erase:false,mouse,time_ms:0.},&mut t);
                }
                assert_eq!(t.tool, Tool::Eraser);
                assert!(c.objects.word.is_none());
                let p = &c.book.pages[0];
                assert!(p.objects.is_empty() && !p.strokes.is_empty());
                assert!(p.strokes.iter().all(|s| !ink::touches(s,[x,35.],[x,150.],1.)));
            }
            c.undo();
            assert!(c.book.pages[0].objects.is_empty());
            c.undo();
            assert_eq!(c.book.pages[0].objects, old);
            c.redo();
            c.redo();
            assert!(c.book.pages[0].objects.is_empty());
        }
    }

    #[test]
    fn toolbar_partial_eraser_after_reopen_becomes_normal_ink() {
        use crate::model::{Store,Library};
        let path=std::env::temp_dir().join(format!("openink-cut-{}",crate::model::new_id()));
        let store=Store::new(path.clone()).unwrap();
        let id=store.create(&mut Library::default(),"ink",None,Kind::Pages,PageStyle::default()).unwrap();
        let (mut c,mut t)=writing_canvas();
        c.book=store.open(&id).unwrap();
        write(&mut c,"ahmet",50.,50.);
        write(&mut c,"bize",120.,51.);
        store.save_notebook(&mut c.book).unwrap();
        c.book=store.open(&id).unwrap();
        let old=c.book.pages[0].objects.clone();
        t.tool=Tool::Eraser;
        t.eraser_size=0;
        c.view=Some(View{scale:2.5,origin:c.page_origin(0)});
        let erase=|c:&mut Canvas,t:&mut Tools,x:f32| {
            for (y,phase) in [(40.,Phase::Down),(87.,Phase::Up)] {
                c.handle(Input{pos:pos2(x*2.5,y*2.5),phase,erase:false,pressure:0.5,mouse:false,time_ms:0.},t);
            }
        };
        erase(&mut c,&mut t,67.);
        let p=&c.book.pages[0];
        assert_eq!(p.objects.len(),1);
        assert_eq!(p.objects[0].text,"bize");
        assert!(p.strokes.iter().any(|s|s.bounds.x0<60.));
        assert!(p.strokes.iter().any(|s|s.bounds.x1>74.));
        assert!(p.strokes.iter().all(|s|!ink::touches(s,[67.,40.],[67.,87.],1.)));
        c.undo();
        assert_eq!(c.book.pages[0].objects,old);
        assert!(c.book.pages[0].strokes.is_empty());
        c.redo();
        store.save_notebook(&mut c.book).unwrap();
        c.book=store.open(&id).unwrap();
        assert!(!c.book.pages[0].strokes.is_empty());
        t.tool=Tool::Eraser;
        t.eraser_whole=true;
        erase(&mut c,&mut t,124.);
        assert!(c.book.pages[0].objects.is_empty());
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn scratch_jeton_from_every_direction_and_undo() {
        for degree in (0..360).step_by(5) {
            for zoom in [0.5, 1., 3.] {
                let (mut c,mut t)=writing_canvas();
                t.tablet.scratch=true;
                write(&mut c,"jeton",60.,60.);
                write(&mut c,"bize",128.,60.);
                let before=c.book.pages[0].objects.clone();
                let dir=Vec2::angled((degree as f32).to_radians());
                c.view=Some(View{scale:zoom,origin:c.page_origin(0)});
                for (i,phase) in [Phase::Down,Phase::Move,Phase::Move,Phase::Up].into_iter().enumerate() {
                    let sign=if i%2==0 {-1.} else {1.};
                    let v=vec2(87.,69.) + dir*(sign*21.) + dir.rot90()*(i as f32-1.5);
                    c.handle(Input{phase,pos:(v*zoom).to_pos2(),pressure:0.5,mouse:false,erase:false,time_ms:i as f64*35.},&mut t);
                }
                let p=&c.book.pages[0];
                assert_eq!(p.objects.len(),1,"{degree}° zoom={zoom}");
                assert_eq!(p.objects[0].text,"bize");
                assert!(p.strokes.is_empty() && c.objects.word.is_none());
                c.undo();
                assert_eq!(c.book.pages[0].objects,before);
                c.redo();
                assert_eq!(c.book.pages[0].objects.len(),1);
            }
        }
    }

    #[test]
    fn scratch_removes_only_crossed_words_and_is_reversible() {
        let (mut c,_)=writing_canvas();
        write(&mut c,"ahmet",50.,50.);
        write(&mut c,"bize",120.,51.);
        let stroke:Vec<_>=(0..6).map(|i|Pt{x:if i%2==0 {47.} else {105.},y:54.+i as f32*2.,pressure:0.5,t:i as f32}).collect();
        assert!(!c.scratch_out(0,&stroke[..3],1.));
        assert!(c.scratch_out(0,&stroke,1.));
        assert_eq!(c.book.pages[0].objects.len(),1);
        assert_eq!(c.book.pages[0].objects[0].text,"bize");
        c.undo();
        assert_eq!(c.book.pages[0].objects.len(),2);
    }

    #[test]
    fn eraser_sweep_and_undo_preserve_imports() {
        let (mut c,mut tools) = writing_canvas();
        write(&mut c,"ahmet",50.,50.);
        let p=&mut c.book.pages[0];
        p.objects.push(object([50.,50.,30.,30.],true));
        let origin=c.page_origin(0);
        let sweep=|c:&mut Canvas, tools:&mut Tools| {
            for (x,phase) in [(15.,Phase::Down),(145.,Phase::Up)] {
                c.handle(Input{pos:pos2(x,60.)+origin,phase,erase:true,pressure:0.5,mouse:false,time_ms:0.},tools);
            }
        };
        tools.eraser_filter=EraserFilter::HighlighterOnly;
        sweep(&mut c,&mut tools);
        assert_eq!(c.book.pages[0].objects.len(),2);
        tools.eraser_filter=EraserFilter::InkOnly;
        sweep(&mut c,&mut tools);
        assert_eq!(c.book.pages[0].objects.len(),1);
        assert!(c.book.pages[0].objects[0].source.is_some());
        c.undo();
        assert_eq!(c.book.pages[0].objects[0].text,"ahmet");
        c.redo();
        assert_eq!(c.book.pages[0].objects.len(),1);
    }

    #[test]
    fn closed_drawing_never_becomes_text_or_a_dot() {
        for held in [false,true] {
            let (mut c,mut tools) = writing_canvas();
            for (x,y) in [(50.,50.),(160.,52.),(158.,152.),(51.,149.),(50.,50.)] {
                let phase=if c.gesture.is_none(){Phase::Down}else{Phase::Move};
                c.handle(Input{pos:pos2(x,y),phase,erase:false,pressure:0.5,mouse:false,time_ms:0.},&mut tools);
            }
            if let Some(Gesture::Draw{held:h,..})=&mut c.gesture {*h=held;}
            c.finish(&mut tools);
            let s=&c.book.pages[0].strokes[0];
            assert!(s.bounds.x1-s.bounds.x0>95. && s.bounds.y1-s.bounds.y0>95.);
            assert!(c.objects.word.is_none());
            assert!(s.pts.len()>50);
        }
    }

    #[test]
    fn punctuation_and_stale_recognition_keep_ink() {
        let (mut c, _) = writing_canvas();
        write(&mut c, ".", 60., 70.);
        let page = c.book.pages[0].id.clone();
        assert!(c.book.pages[0].objects.is_empty());
        let ink = std::mem::take(&mut c.book.pages[0].strokes);
        assert_eq!(ink.len(),1);
        c.apply_words(page, vec![("ghost".into(), ink)], &Default::default());
        assert!(c.book.pages[0].objects.is_empty());
    }

    #[test]
    fn word_is_reversible() {
        let mut c = Canvas::new(Notebook {
            pages: vec![Page::new(PageStyle::default())],
            ..Default::default()
        });
        let (tip, color, width) = Tools::default().brush(true);
        let ink = vec![Arc::new(Stroke::new(
            tip,
            color,
            width,
            vec![Pt {
                x: 1.,
                y: 2.,
                pressure: 0.5,
                t: 0.,
            }],
        ))];
        c.book.pages[0].strokes = ink.clone();
        c.apply_word(
            Word {
                page: c.book.pages[0].id.clone(),
                ink,
                last: Instant::now(),
            },
            "rehber".into(),
        );
        let p = &c.book.pages[0];
        assert_eq!(p.objects[0].text, "rehber");
        assert_eq!(crate::model::decode(&p.objects[0].original).unwrap().len(), 1);
        c.undo();
        assert_eq!(c.book.pages[0].strokes.len(), 1);
        assert!(c.book.pages[0].objects.is_empty());
    }
}

#[test]
#[ignore]
fn make_assist_demo() {
    use crate::model::{Library, Store};
    let store = Store::new(std::env::var_os("OPENINK_DATA").unwrap().into()).unwrap();
    let mut lib = store.load::<Library>("library.json");
    let id = store
        .create(&mut lib, "Kalem", None, Kind::Pages, PageStyle::default())
        .unwrap();
    let mut c = Canvas::new(store.open(&id).unwrap());
    let mut t = Tools::default();
    let (tip, ink, width) = t.brush(true);
    let pt = |x, y| Pt {
        x,
        y,
        pressure: 0.6,
        t: 1.,
    };
    let outline = |x: f32, y: f32, r: f32| {
        (0..=100)
            .map(|i| {
                let v = Vec2::angled(i as f32 * std::f32::consts::TAU / 100.) * r;
                pt(x + v.x, y + v.y)
            })
            .collect::<Vec<_>>()
    };
    let steps = outline(110., 270., 58.);
    let mut add = |pts: Vec<Pt>, color: Rgba| {
        c.book.pages[0]
            .strokes
            .push(Arc::new(Stroke::new(tip, color, width * 2., pts)))
    };
    add(crate::assist::guess(&steps, 1.).unwrap(), [42, 88, 192, 255]);
    add(
        crate::assist::guess(
            &[pt(218., 212.), pt(335., 214.), pt(334., 327.), pt(217., 328.), pt(218., 212.)],
            1.,
        )
        .unwrap(),
        [15, 142, 119, 255],
    );
    add(crate::assist::line(&[pt(405., 325.), pt(520., 205.)], true, false), ink);
    let text = "Rehber   Çığ, göl, üzüm, ışık";
    let mut obj = object([50., 90., 490., 70.], false);
    obj.original = crate::model::encode(&[]);
    obj.text = text.into();
    c.book.pages[0].objects.push(obj);
    for (x,y,text) in [(50.,370.,"ahmet"),(120.,378.,"bize"),(190.,365.,"geldi.")] {
        tests::write(&mut c, text, x, y);
    }
    t.tool = Tool::Highlighter;
    let (marker, color, _) = t.brush(true);
    c.book.pages[0].strokes.push(Arc::new(Stroke::new(
        marker,
        color,
        14.,
        crate::assist::line(&[pt(50., 172.), pt(540., 178.)], true, true),
    )));
    c.book.pages[0].dirty = true;
    store.save_notebook(&mut c.book).unwrap();
}
