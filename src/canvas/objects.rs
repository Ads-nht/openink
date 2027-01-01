//! Non-destructive page objects. Only the notebook stores the edit.
use super::*;
use crate::model::{Content, Object};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

enum Detected {
    Text(String),
    Shape(Object),
}

pub(super) struct Draft {
    page: String,
    index: Option<usize>,
    pub(super) item: Object,
    reading: Option<Receiver<Option<Detected>>>,
    failed: bool,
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
    busy: Option<(Word, Receiver<Option<String>>)>,
    error: bool,
}

fn object(r: [f32; 4], source: bool) -> Object {
    Object {
        original: vec![],
        source: source.then_some(r),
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
fn color([r, g, b, a]: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub(super) fn paint(
    p: &egui::Painter,
    page: &Page,
    assets: &std::path::Path,
    origin: Pos2,
    k: f32,
    pdfs: &mut Pdfs,
    draft: Option<&Draft>,
) {
    let draft = draft.filter(|d| d.page == page.id);
    let items = page
        .objects
        .iter()
        .enumerate()
        .filter(|(i, _)| draft.is_none_or(|d| d.index != Some(*i)))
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
                if let (Some(pdf), Some([x, y, w, h])) = (&page.pdf, item.source) {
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
                let family = if item.original.is_empty() {
                    egui::FontFamily::Proportional
                } else {
                    egui::FontFamily::Name("handwriting".into())
                };
                let font = egui::FontId::new(32., family.clone());
                let sample = p.layout_no_wrap(item.text.clone(), font, fg);
                let factor = (r.width() / sample.size().x.max(1.)).min(r.height() / sample.size().y.max(1.));
                p.text(
                    r.left_center(),
                    egui::Align2::LEFT_CENTER,
                    &item.text,
                    egui::FontId::new((32. * factor).clamp(1., 256.), family),
                    fg,
                );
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
        let existing = p.objects.iter().enumerate().rev().find(|(_, o)| {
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
        });
    }

    pub(super) fn draft_contains(&self, world: Vec2) -> bool {
        let Some(d) = &self.objects.draft else { return false };
        let Some(i) = self.book.pages.iter().position(|p| p.id == d.page) else {
            return false;
        };
        screen(d.item.rect, self.page_origin(i).to_pos2(), 1.).contains(world.to_pos2())
    }

    pub(super) fn queue_word(&mut self, page: usize, stroke: Arc<Stroke>) {
        let id = &self.book.pages[page].id;
        if self.objects.word.as_ref().is_none_or(|w| w.page != *id) {
            self.objects.word = Some(Word {
                page: id.clone(),
                ink: vec![],
                last: Instant::now(),
            });
        }
        let w = self.objects.word.as_mut().unwrap();
        w.ink.push(stroke);
        w.last = Instant::now();
    }

    pub(super) fn update_objects(&mut self, ctx: &egui::Context, tools: &Tools) {
        if self.view_only {
            self.objects = State::default();
            return;
        }
        if !tools.handwriting {
            self.objects.word = None;
            self.objects.busy = None;
            return;
        }
        if self.gesture.is_some() || self.objects.draft.is_some() {
            return;
        }
        if let Some((word, rx)) = self.objects.busy.take() {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    self.objects.busy = Some((word, rx));
                    ctx.request_repaint_after(Duration::from_millis(80));
                    return;
                }
                Ok(Some(text)) if !text.trim().is_empty() => self.apply_word(word, text),
                _ => self.objects.error = true,
            }
        }
        let Some(word) = &self.objects.word else { return };
        let delay = Duration::from_millis(1100);
        if word.last.elapsed() < delay {
            ctx.request_repaint_after(delay.saturating_sub(word.last.elapsed()));
            return;
        }
        let word = self.objects.word.take().unwrap();
        let strokes = word.ink.clone();
        let tr = tools.turkish;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::recognize::handwriting(&strokes, tr).ok());
        });
        self.objects.busy = Some((word, rx));
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn apply_word(&mut self, word: Word, text: String) {
        let Some(i) = self.book.pages.iter().position(|p| p.id == word.page) else {
            return;
        };
        let mut bounds = Bounds::EMPTY;
        let p = &self.book.pages[i];
        for stroke in &word.ink {
            if !p.strokes.iter().any(|s| Arc::ptr_eq(s, stroke)) {
                return;
            }
            bounds.union(&stroke.bounds);
        }
        let mut obj = object(
            [
                bounds.x0,
                bounds.y0,
                (bounds.x1 - bounds.x0).max(6.),
                (bounds.y1 - bounds.y0).max(6.),
            ],
            false,
        );
        obj.original = crate::model::encode(&word.ink);
        obj.text = text;
        obj.color = word.ink[0].color;
        self.remember_pages();
        self.selection = None;
        let p = &mut self.book.pages[i];
        p.strokes.retain(|s| !word.ink.iter().any(|k| Arc::ptr_eq(k, s)));
        p.objects.push(obj);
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
                    for i in 2..4 {
                        ui.add(egui::DragValue::new(&mut o.rect[i]).speed(0.5).range(1.0..=20000.));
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
