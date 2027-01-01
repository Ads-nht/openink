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

fn letters(o: &Object, hand: Option<&[u8]>) -> Result<Vec<Sub>, String> {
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
    let scale = (w / glyphs.iter().map(|g| g.1).sum::<f32>().max(1.)).min(h / height.max(1.));
    let mut out = Letters {
        paths: vec![],
        origin: [x, y + (h - scale * height) / 2. + scale * font.ascender() as f32],
        scale,
        last: [0.; 2],
    };
    for (id, advance) in glyphs {
        font.outline_glyph(id, &mut out);
        out.origin[0] += scale * advance;
    }
    Ok(out.paths)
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
