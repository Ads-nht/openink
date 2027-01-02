//! Adapter for pre-existing 0.1.1 regions. Both exporters use the same paint order.
use super::{
    Sheet,
    outline::{Point, Seg, Sub},
};
use crate::{
    ink::Rgba,
    model::{Content, Object},
};
use std::path::Path;

pub(super) enum Layer {
    Fill(Rgba, Vec<Sub>),
    Region([f32; 4], eframe::egui::ColorImage),
}

fn contour([x, y, w, h]: [f32; 4], ellipse: bool, reverse: bool) -> Sub {
    let mut vertices = if ellipse {
        (0..96)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 96.;
                [x + w * (1. + a.cos()) / 2., y + h * (1. + a.sin()) / 2.]
            })
            .collect()
    } else {
        vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
    };
    if reverse {
        vertices.reverse();
    }
    Sub {
        start: vertices[0],
        segs: vertices.into_iter().skip(1).map(Seg::Line).collect(),
    }
}

struct Letters {
    paths: Vec<Sub>,
    origin: Point,
    scale: f32,
    last: Point,
}
impl Letters {
    fn pos(&self, x: f32, y: f32) -> Point {
        [self.origin[0] + x * self.scale, self.origin[1] - y * self.scale]
    }
    fn push(&mut self, s: Seg, point: Point) {
        if let Some(sub) = self.paths.last_mut() {
            sub.segs.push(s);
        }
        self.last = point;
    }
}
impl ttf_parser::OutlineBuilder for Letters {
    fn move_to(&mut self, x: f32, y: f32) {
        self.last = self.pos(x, y);
        self.paths.push(Sub {
            start: self.last,
            segs: vec![],
        });
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.pos(x, y);
        self.push(Seg::Line(p), p);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let c = self.pos(x1, y1);
        let p = self.pos(x, y);
        let control = |a: Point| [(a[0] + 2. * c[0]) / 3., (a[1] + 2. * c[1]) / 3.];
        self.push(Seg::Curve(control(self.last), control(p), p), p);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p = self.pos(x, y);
        self.push(Seg::Curve(self.pos(x1, y1), self.pos(x2, y2), p), p);
    }
    fn close(&mut self) {}
}

// Font line spacing includes empty leading. Fit the visible ink instead,
// reserving the same baseline for ascenders, accents and descenders.
fn handwriting_scale(font: &ttf_parser::Face<'_>, text: &str, height: f32) -> f32 {
    let mut scale = height / f32::from(font.units_per_em());
    for bounds in text.chars().filter_map(|c| font.glyph_bounding_box(font.glyph_index(c)?)) {
        scale = scale.min(0.75 * height / f32::from(bounds.y_max).max(1.))
            .min(0.25 * height / (-f32::from(bounds.y_min)).max(1.));
    }
    scale
}

pub(super) fn letters(o: &Object, hand: Option<&[u8]>) -> Result<Vec<Sub>, String> {
    let font = if o.original.is_empty() { None } else { hand }
        .and_then(|bytes| ttf_parser::Face::parse(bytes, 0).ok())
        .or_else(|| ttf_parser::Face::parse(include_bytes!("../../assets/inter_variable.ttf"), 0).ok())
        .ok_or("Missing font")?;
    let glyphs: Vec<_> = o
        .text
        .chars()
        .map(|c| {
            let id = font.glyph_index(c).unwrap_or(ttf_parser::GlyphId(0));
            (id, font.glyph_hor_advance(id).unwrap_or(0) as f32)
        })
        .collect();
    let [x, y, w, h] = o.rect;
    let height = font.height() as f32;
    let fit = if o.source.is_none() { handwriting_scale(&font, &o.text, h) } else { h / height.max(1.) };
    let scale = (w / glyphs.iter().map(|g| g.1).sum::<f32>().max(1.)).min(fit);
    let mut out = Letters {
        paths: vec![],
        origin: [x, if o.source.is_none() {
            y + 0.75*h
        } else {
            y + (h - scale * height) / 2. + scale * font.ascender() as f32
        }],
        scale,
        last: [0.; 2],
    };
    for (id, advance) in glyphs {
        font.outline_glyph(id, &mut out);
        out.origin[0] += scale * advance;
    }
    Ok(out.paths)
}

pub(super) fn hand_font() -> Option<&'static [u8]> {
    static FONT: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| std::env::var_os("WINDIR")
        .and_then(|dir| std::fs::read(Path::new(&dir).join("Fonts/segoepr.ttf")).ok())).as_deref()
}

pub(crate) fn text_width(text: &str, height: f32) -> f32 {
    let Some(font) = hand_font().and_then(|bytes| ttf_parser::Face::parse(bytes, 0).ok())
        .or_else(|| ttf_parser::Face::parse(include_bytes!("../../assets/inter_variable.ttf"), 0).ok()) else {
        return height * 0.5 * text.chars().count() as f32;
    };
    let advance = text.chars().filter_map(|c| font.glyph_hor_advance(font.glyph_index(c)?))
        .map(f32::from).sum::<f32>();
    handwriting_scale(&font, text, height) * advance
}

// Cut the same outlines used for export into ordinary, serializable pen strokes.
// Only touched words pay this cost. Winding counts preserve counters in letters such as "o".
pub(crate) fn word_ink(o: &Object) -> Vec<std::sync::Arc<crate::ink::Stroke>> {
    use crate::ink::{Tip, LineStyle, PenType, Pt, Stroke};
    let Ok(paths) = letters(o, hand_font()) else { return vec![] };
    let mut edges = Vec::new();
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for sub in &paths {
        let mut points = super::outline::flatten(sub, 0.06);
        points.push(sub.start);
        for w in points.windows(2) {
            let (a,b) = (w[0],w[1]);
            if a[1] == b[1] { continue; }
            min = min.min(a[1]);
            max = max.max(a[1]);
            edges.push((a,b));
        }
    }
    if !(max > min && max.is_finite() && min.is_finite()) { return vec![]; }
    let count = ((max-min)/0.32).ceil().clamp(1.,160.) as usize;
    let step = (max-min)/count as f32;
    let tip = Tip::Pen {kind:PenType::Ballpoint,line:LineStyle::Solid,pressure:0,nib:45};
    let mut result = Vec::new();
    let mut crossings = Vec::new();
    for j in 0..count {
        let y = min + (j as f32 + 0.5)*step;
        crossings.clear();
        for &(a,b) in &edges {
            if (a[1] > y) == (b[1] > y) { continue; }
            let x = a[0] + (b[0]-a[0])*(y-a[1])/(b[1]-a[1]);
            crossings.push((x,if b[1]>a[1] {1} else {-1}));
        }
        crossings.sort_unstable_by(|a,b| a.0.total_cmp(&b.0));
        let (mut winding, mut left) = (0,0.);
        for &(right,sign) in &crossings {
            if winding == 0 { left = right; }
            winding += sign;
            if winding != 0 || right-left < 0.01 { continue; }
            let width = (step*1.08).min(right-left).max(0.05);
            let inset = (width*0.5).min((right-left)*0.48);
            let pts = [left+inset,right-inset].map(|x| Pt{x,y,pressure:0.5,t:0.});
            result.push(std::sync::Arc::new(Stroke::new(tip,o.color,width,pts.to_vec())));
        }
    }
    result
}

pub(super) fn layers(sheet: &Sheet, assets: &Path, background: bool) -> Result<Vec<Layer>, String> {
    let mut result = vec![];
    if background && sheet.style.own == 0 {
        for mark in super::paper_marks(&sheet.style, sheet.area, sheet.endless) {
            let c = mark.color;
            let paths = paper_paths(mark)?;
            match result.last_mut() {
                Some(Layer::Fill(last, prev)) if *last == c && prev.len() < 4096 => prev.extend(paths),
                _ => result.push(Layer::Fill(c, paths)),
            }
        }
    }
    let hand = if sheet.objects.iter().any(|o| !o.original.is_empty()) {
        std::env::var_os("WINDIR").and_then(|dir| std::fs::read(Path::new(&dir).join("Fonts/segoepr.ttf")).ok())
    } else {
        None
    };
    for o in sheet.objects {
        if let Some(src) = o.source {
            result.push(Layer::Fill(o.background, vec![contour(src, false, false)]));
        }
    }
    for o in sheet.objects {
        match o.kind {
            Content::Text => result.push(Layer::Fill(o.color, letters(o, hand.as_deref())?)),
            Content::Picture if o.asset.is_some() => {
                let file = assets.join(o.asset.as_deref().unwrap_or_default());
                result.push(Layer::Region(o.rect, crate::pdf::render_page(&file, 0, (o.rect[2] * 3.).clamp(1., 2400.) as u32)?));
            }
            Content::Picture => {
                let pdf = sheet.pdf.ok_or("Missing source document")?;
                let src = o.source.ok_or("Missing source region")?;
                let pixels = crate::pdf::region(&assets.join(&pdf.asset), pdf.index, sheet.size, src)
                    .ok_or("Cannot read source region")?;
                result.push(Layer::Region(o.rect, pixels));
            }
            Content::Ellipse | Content::Rectangle => {
                let ellipse = o.kind == Content::Ellipse;
                let [x, y, w, h] = o.rect;
                let d = o.width.min(w.min(h)).max(0.);
                let k = if ellipse { d / 2. } else { 0. };
                result.push(Layer::Fill(o.fill, vec![contour(o.rect, ellipse, false)]));
                if d > 0. {
                    let mut ring = vec![contour([x - k, y - k, w + 2. * k, h + 2. * k], ellipse, false)];
                    let inset = d - k;
                    if w.min(h) > 2. * inset {
                        ring.push(contour([x + inset, y + inset, w - 2. * inset, h - 2. * inset], ellipse, true));
                    }
                    result.push(Layer::Fill(o.color, ring));
                }
            }
        }
    }
    Ok(result)
}

// Shapes are emitted as closed paths for both the PDF nonzero rule and PNG coverage.
fn paper_paths(mark: crate::templates::Mark) -> Result<Vec<Sub>, String> {
    use crate::templates::Shape;
    use std::f32::consts::FRAC_PI_2;
    let mut paths = Vec::new();
    let half = mark.width / 2.;
    let mut segment = |a: Point, b: Point| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        if len == 0. {
            return;
        }
        let (x, y) = (-dy * half / len, dx * half / len);
        paths.push(Sub {
            start: [a[0] + x, a[1] + y],
            segs: vec![
                Seg::Line([a[0] - x, a[1] - y]),
                Seg::Line([b[0] - x, b[1] - y]),
                Seg::Line([b[0] + x, b[1] + y]),
            ],
        });
    };
    let arc = |center: Point, r: f32, start: f32, sweep: f32| {
        let n = ((r * sweep.abs() / 2.).ceil() as usize).clamp(6, 512);
        (0..=n).map(move |i| {
            let a = start + sweep * i as f32 / n as f32;
            [center[0] + r * a.cos(), center[1] + r * a.sin()]
        })
    };
    match mark.shape {
        Shape::Line(a, b) => segment(a, b),
        Shape::Dot(at) => paths.push(super::outline::circle(at, half)),
        Shape::Arc {
            centre,
            radius,
            start,
            sweep,
        } => {
            let points: Vec<_> = arc(centre, radius, start, sweep).collect();
            for p in points.windows(2) {
                segment(p[0], p[1]);
            }
        }
        Shape::Box {
            min: [x, y],
            max: [u, v],
            radius: r,
        } => {
            let mut points = vec![];
            for (i, c) in [[u - r, y + r], [u - r, v - r], [x + r, v - r], [x + r, y + r]]
                .into_iter()
                .enumerate()
            {
                points.extend(arc(c, r, (i as f32 - 1.) * FRAC_PI_2, FRAC_PI_2));
            }
            points.push(points[0]);
            for p in points.windows(2) {
                segment(p[0], p[1]);
            }
        }
        Shape::Text {
            at,
            text,
            size,
            align,
            bold,
        } => {
            let mut font = ttf_parser::Face::parse(include_bytes!("../../assets/inter_variable.ttf"), 0)
                .map_err(|_| "Missing template font")?;
            if bold {
                font.set_variation(ttf_parser::Tag::from_bytes(b"wght"), 650.);
            }
            let scale = size / font.units_per_em() as f32;
            let glyphs: Vec<_> = text
                .chars()
                .filter_map(|ch| font.glyph_index(ch))
                .map(|id| (id, font.glyph_hor_advance(id).unwrap_or(0) as f32 * scale))
                .collect();
            let w = glyphs.iter().map(|g| g.1).sum::<f32>();
            let mut out = Letters {
                paths,
                scale,
                last: [0.; 2],
                origin: [at[0] - w * (align as f32 + 1.) * 0.5, at[1]],
            };
            for (id, advance) in glyphs {
                font.outline_glyph(id, &mut out);
                out.origin[0] += advance;
            }
            paths = out.paths;
        }
    }
    Ok(paths)
}
