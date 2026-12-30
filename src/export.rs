//! Export to PDF and PNG (export/PdfExporter.kt, PngExporter.kt, PageRanges.kt).
//! No UI here; `export_ui.rs` asks and shows progress.

mod outline;
mod pdf_file;
mod raster;
mod regions;
#[cfg(test)]
mod tests;

use crate::ink::{Bounds, Rgba, Stroke};
use crate::model::{Kind, Notebook, PageStyle, PdfPage, Template};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Space around the content of an endless canvas, points.
const MARGIN: f32 = 24.0;
/// Largest page side PDF viewers accept (200 inches).
const MAX_PAGE_SIDE: f32 = 14400.0;

/// Page numbers typed as "1-3, 5": the chosen pages, 1-based, in order. None if the text is empty,
/// isn't page numbers or names a page outside 1..=count. A range may run backwards.
pub fn parse_pages(text: &str, count: usize) -> Option<Vec<usize>> {
    let number = |s: &str| {
        let s = s.trim();
        let digits = !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit());
        s.parse::<usize>().ok().filter(|n| digits && (1..=count).contains(n))
    };
    let mut pages = std::collections::BTreeSet::new();
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once(['-', '–', '—']) {
            Some((a, b)) => (number(a)?, number(b)?),
            None => (number(part)?, number(part)?),
        };
        pages.extend(a.min(b)..=a.max(b));
    }
    (!pages.is_empty()).then(|| pages.into_iter().collect())
}

/// A notebook title as a file name Windows accepts.
pub fn file_stem(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).take(80).collect();
    let clean = clean.trim().trim_end_matches('.').trim_end();
    if clean.is_empty() {
        return "Notebook".into();
    }
    let first = clean.split('.').next().unwrap_or(clean).trim().to_ascii_uppercase();
    let device = matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (first.len() == 4 && (first.starts_with("COM") || first.starts_with("LPT")) && first.ends_with(|c: char| c.is_ascii_digit()));
    if device { format!("{clean}_") } else { clean.into() }
}

/// One line or dot of a paper's pattern, in page points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Line { from: [f32; 2], to: [f32; 2], width: f32 },
    Dot { at: [f32; 2], radius: f32 },
}

pub struct PaperMarks {
    pub color: Rgba,
    pub marks: Vec<Mark>,
}

/// The paper's pattern inside `area`, as `canvas::draw_paper` shows it. `endless`: the pattern
/// covers the whole canvas and has no page margins.
pub fn paper_marks(style: &PageStyle, area: Bounds, endless: bool) -> PaperMarks {
    let dark = style.is_dark();
    let (base, on_light, on_dark): (f32, Rgba, Rgba) = match style.template {
        Template::Blank => return PaperMarks { color: [0; 4], marks: vec![] },
        Template::Ruled => (24.0, [0xC9, 0xD6, 0xEA, 255], [0xB9, 0xC7, 0xE6, 0x66]),
        Template::Grid => (18.0, [0xDD, 0xE3, 0xEA, 255], [255, 255, 255, 0x40]),
        Template::Dotted => (18.0, [0xAE, 0xB8, 0xC6, 255], [255, 255, 255, 0x80]),
    };
    let step = style.spacing(base).max(3.0);
    let ruled = style.template == Template::Ruled;
    // Places of the pattern between `from` and `to`, counted from `first` and before `end`.
    let places = |from: f32, to: f32, first: f32, end: f32| {
        let k0 = ((from - first) / step).ceil();
        let k0 = if endless { k0 } else { k0.max(0.0) };
        (0..).map(move |k| first + (k0 + k as f32) * step).take_while(move |v| *v <= to && (endless || *v < end))
    };
    let top = if endless { 0.0 } else if ruled { 72.0 } else { step };
    let bottom = style.height - if ruled { 24.0 } else { 0.0 };
    let left = if endless { 0.0 } else { step };
    let mut marks = vec![];
    if style.template == Template::Dotted {
        let radius = style.stroke(0.9);
        for y in places(area.y0, area.y1, top, bottom) {
            marks.extend(places(area.x0, area.x1, left, style.width).map(|x| Mark::Dot { at: [x, y], radius }));
        }
    } else {
        let width = style.stroke(if ruled { 0.6 } else { 0.5 });
        marks.extend(places(area.y0, area.y1, top, bottom).map(|y| Mark::Line { from: [area.x0, y], to: [area.x1, y], width }));
        if style.template == Template::Grid {
            marks.extend(places(area.x0, area.x1, left, style.width).map(|x| Mark::Line { from: [x, area.y0], to: [x, area.y1], width }));
        }
    }
    PaperMarks { color: if dark { on_dark } else { on_light }, marks }
}

/// One page of the result: a notebook page, or everything on an endless canvas.
struct Sheet<'a> {
    size: [f32; 2],
    /// The part of the page (or canvas) that is shown.
    area: Bounds,
    endless: bool,
    style: PageStyle,
    pdf: Option<&'a PdfPage>,
    objects: &'a [crate::model::Object],
    strokes: &'a [Arc<Stroke>],
}

impl Sheet<'_> {
    fn of(book: &Notebook, page: usize) -> Sheet<'_> {
        let p = &book.pages[page];
        let endless = book.kind == Kind::Canvas;
        let area = if endless {
            content(&p.strokes, &p.objects)
        } else {
            Bounds { x0: 0.0, y0: 0.0, x1: p.style.width, y1: p.style.height }
        };
        let size = [area.x1 - area.x0, area.y1 - area.y0];
        Sheet { size, area, endless, style: p.style, pdf: p.pdf.as_ref(), objects: &p.objects, strokes: &p.strokes }
    }

    /// Highlighter fills, one per colour, then the ink, stroke by stroke. A colour is filled once,
    /// so it never builds up where it crosses itself (as on screen).
    fn fills(&self) -> (Vec<(Rgba, Vec<outline::Sub>)>, Vec<(Rgba, Vec<outline::Sub>)>) {
        let mut marker: Vec<(Rgba, Vec<outline::Sub>)> = vec![];
        let mut ink = vec![];
        for s in self.strokes {
            let paths = outline::outlines(&s.shape);
            if paths.is_empty() {
                continue;
            }
            if !s.is_highlighter() {
                ink.push((s.color, paths));
            } else if let Some((_, all)) = marker.iter_mut().find(|(c, _)| *c == s.color) {
                all.extend(paths);
            } else {
                marker.push((s.color, paths));
            }
        }
        (marker, ink)
    }
}

/// The canvas around its ink, or a blank A4 sheet.
fn content(strokes: &[Arc<Stroke>], objects: &[crate::model::Object]) -> Bounds {
    let mut b = Bounds::EMPTY;
    for o in objects {
        let [x,y,w,h]=o.rect;
        b.add(x,y,o.width);
        b.add(x+w,y+h,o.width);
    }
    for v in strokes.iter().flat_map(|s| &s.shape.vertices) {
        b.add(v.pos[0], v.pos[1], v.radius);
    }
    if b.is_empty() {
        return Bounds { x0: 0.0, y0: 0.0, x1: 595.0, y1: 842.0 };
    }
    Bounds { x0: b.x0 - MARGIN, y0: b.y0 - MARGIN, x1: b.x1 + MARGIN, y1: b.y1 + MARGIN }
}

/// The chosen pages (indices into the notebook) as one PDF. `progress(done)` is called before each
/// page; returning false stops the export with an error.
pub fn pdf(book: &Notebook, pages: &[usize], background: bool, progress: &mut dyn FnMut(usize) -> bool) -> Result<Vec<u8>, String> {
    pdf_file::write(book, pages, background, progress)
}

/// One page (or the whole canvas) as a PNG, two pixels per point. Without background it is
/// see-through, except for a page of a PDF, which is a sheet of its own.
pub fn png(book: &Notebook, page: usize, background: bool) -> Result<Vec<u8>, String> {
    raster::png(&Sheet::of(book, page), &book.assets, background)
}

/// Writes under a temporary name and moves into place, so a failure leaves no half file.
pub fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.part", crate::model::new_id()));
    let part = path.with_file_name(name);
    let result = std::fs::File::create_new(&part)
        .and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all()))
        .and_then(|_| std::fs::rename(&part, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// "name.ext" in `dir`, or "name (2).ext" and so on if that is taken.
pub fn free_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut path = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    path
}
