//! "My templates" (storage/TemplateStore.kt): `<data>/templates/templates.json` and the backgrounds
//! beside it. A background is a one-page PDF, so a page shows it like any PDF page.

use crate::ink::{Stroke, Vertex};
use crate::model::{Page, PageStyle, Template, now_ms, template_asset, write_atomically};
use crate::templates::{self, Mark, Shape};
use image::{ImageDecoder, ImageReader};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::f32::consts::TAU;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OwnKind {
    /// Just a style.
    Settings,
    Picture,
    /// A page of a notebook, paper, lines and ink.
    Page,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnTemplate {
    pub id: u64,
    pub name: String,
    pub kind: OwnKind,
    /// With a background: `style.own` is `id` and the size is the background's.
    pub style: PageStyle,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    templates: Vec<OwnTemplate>,
}

/// Longest side of a stored picture, in pixels.
const MAX_PX: u32 = 2800;
/// The smallest and largest custom page: 50 and 600 mm.
pub const MIN_PT: f32 = 50.0 / 25.4 * 72.0;
pub const MAX_PT: f32 = 600.0 / 25.4 * 72.0;

fn folder(root: &Path) -> PathBuf {
    root.join("templates")
}

fn background(root: &Path, id: u64) -> PathBuf {
    folder(root).join(format!("{id}.pdf"))
}

/// Copies a template's background into a notebook's assets, if it isn't there yet. A template that
/// is gone does nothing.
pub fn place(root: &Path, id: u64, assets: &Path) -> io::Result<()> {
    let (source, target) = (background(root, id), assets.join(template_asset(id)));
    if target.exists() || !source.exists() {
        return Ok(());
    }
    fs::create_dir_all(assets)?;
    write_atomically(&target, &fs::read(source)?)
}

#[derive(Clone)]
pub struct OwnTemplates {
    root: PathBuf,
    /// Oldest first.
    pub list: Vec<OwnTemplate>,
}

impl OwnTemplates {
    pub fn load(root: &Path) -> OwnTemplates {
        let path = folder(root).join("templates.json");
        let list = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Index>(&bytes).map(|i| i.templates).unwrap_or_else(|_| {
                // Keep a damaged list, never overwrite it.
                let _ = fs::copy(&path, path.with_extension(format!("{}.damaged", now_ms())));
                vec![]
            }),
            Err(_) => vec![],
        };
        OwnTemplates { root: root.to_owned(), list }
    }

    fn save(&self) -> Result<(), String> {
        let write = || {
            fs::create_dir_all(folder(&self.root))?;
            let bytes = serde_json::to_vec_pretty(&Index { templates: self.list.clone() })?;
            write_atomically(&folder(&self.root).join("templates.json"), &bytes)
        };
        write().map_err(|e: io::Error| e.to_string())
    }

    pub fn file(&self, id: u64) -> PathBuf {
        background(&self.root, id)
    }

    fn new_id(&self) -> u64 {
        now_ms().max(self.list.iter().map(|t| t.id + 1).max().unwrap_or(1))
    }

    fn add(&mut self, t: OwnTemplate) -> Result<OwnTemplate, String> {
        self.list.push(t.clone());
        self.save()?;
        Ok(t)
    }

    /// The pattern, colours, lines and size in `style`.
    pub fn add_style(&mut self, name: &str, style: PageStyle) -> Result<OwnTemplate, String> {
        let style = PageStyle { own: 0, ..style };
        self.add(OwnTemplate { id: self.new_id(), name: name.into(), kind: OwnKind::Settings, style })
    }

    fn add_background(&mut self, name: &str, kind: OwnKind, paper: [u8; 4], size: (f32, f32), pdf: Vec<u8>) -> Result<OwnTemplate, String> {
        let id = self.new_id();
        fs::create_dir_all(folder(&self.root))
            .and_then(|_| write_atomically(&self.file(id), &pdf))
            .map_err(|e| e.to_string())?;
        let style = PageStyle { template: Template::Blank, width: size.0, height: size.1, paper, own: id, ..Default::default() };
        self.add(OwnTemplate { id, name: name.into(), kind, style })
    }

    /// A picture fills the page, which gets its shape (its short side as long as A4's).
    pub fn add_picture(&mut self, name: &str, path: &Path) -> Result<OwnTemplate, String> {
        let read = || -> image::ImageResult<image::RgbImage> {
            let mut decoder = ImageReader::open(path)?.with_guessed_format()?.into_decoder()?;
            let turn = decoder.orientation()?;
            let mut picture = image::DynamicImage::from_decoder(decoder)?;
            picture.apply_orientation(turn);
            if picture.width().max(picture.height()) > MAX_PX {
                picture = picture.resize(MAX_PX, MAX_PX, image::imageops::FilterType::Triangle);
            }
            // See-through parts become white.
            let mut flat = image::RgbImage::new(picture.width(), picture.height());
            for (to, from) in flat.pixels_mut().zip(picture.to_rgba8().pixels()) {
                let a = from[3] as u32;
                to.0 = std::array::from_fn(|i| ((from[i] as u32 * a + 255 * (255 - a)) / 255) as u8);
            }
            Ok(flat)
        };
        let flat = read().map_err(|e| format!("The picture couldn't be read: {e}"))?;
        let mut jpeg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&flat).map_err(|e| e.to_string())?;
        let (pw, ph) = (flat.width() as f32, flat.height() as f32);
        // A very long strip would make a page nobody can write on.
        let scale = (595.0 / pw.min(ph)).min(MAX_PT / pw.max(ph));
        let size = ((pw * scale).max(MIN_PT), (ph * scale).max(MIN_PT));
        let pdf = picture_pdf(&jpeg, flat.width(), flat.height(), size);
        self.add_background(name, OwnKind::Picture, [255; 4], size, pdf)
    }

    /// A page as it looks: paper, lines and ink. Not for pages that already show a PDF.
    pub fn add_page(&mut self, name: &str, page: &Page) -> Result<OwnTemplate, String> {
        if page.pdf.is_some() {
            return Err("A page with a PDF or picture behind it can't be saved as a template.".into());
        }
        let size = (page.style.width, page.style.height);
        let bytes = if page.objects.is_empty() {
            page_pdf(page)
        } else {
            let book=crate::model::Notebook{ pages:vec![page.clone()], ..Default::default() };
            crate::export::pdf(&book,&[0],true,&mut |_|true)?
        };
        self.add_background(name, OwnKind::Page, page.style.paper, size, bytes)
    }

    pub fn rename(&mut self, id: u64, name: &str) -> Result<(), String> {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            t.name = name.into();
        }
        self.save()
    }

    /// Pages that use it keep their own copy of the background.
    pub fn delete(&mut self, id: u64) -> Result<(), String> {
        self.list.retain(|t| t.id != id);
        self.save()?;
        match fs::remove_file(self.file(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

// ---- A very small PDF writer ---------------------------------------------------------------------

/// One page. `objects` follow the content stream and are numbered from 5.
fn pdf(size: (f32, f32), resources: &str, content: &[u8], objects: &[Vec<u8>]) -> Vec<u8> {
    let page = format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<<{resources}>>/Contents 4 0 R>>", size.0, size.1);
    let mut all = vec![b"<</Type/Catalog/Pages 2 0 R>>".to_vec(), b"<</Type/Pages/Kids[3 0 R]/Count 1>>".to_vec(), page.into_bytes()];
    all.push(stream("", content));
    all.extend_from_slice(objects);
    let mut out = b"%PDF-1.5\n".to_vec();
    let mut starts = vec![];
    for (i, body) in all.iter().enumerate() {
        starts.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(body);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", all.len() + 1).bytes());
    for at in starts {
        out.extend(format!("{at:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n", all.len() + 1).bytes());
    out
}

fn stream(dictionary: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<<{dictionary}/Length {}>>\nstream\n", data.len()).into_bytes();
    out.extend(data);
    out.extend(b"\nendstream");
    out
}

fn picture_pdf(jpeg: &[u8], width: u32, height: u32, size: (f32, f32)) -> Vec<u8> {
    let image = stream(
        &format!("/Type/XObject/Subtype/Image/Width {width}/Height {height}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode"),
        jpeg,
    );
    let content = format!("q {} 0 0 {} 0 0 cm /P Do Q", size.0, size.1);
    pdf(size, "/XObject<</P 5 0 R>>", content.as_bytes(), &[image])
}

struct Content {
    text: Vec<u8>,
    /// Graphics states used: alpha, and a blend mode.
    states: BTreeSet<(u8, &'static str)>,
}

impl Content {
    fn op(&mut self, op: std::fmt::Arguments) {
        let mut line = String::new();
        let _ = writeln!(line, "{op}");
        self.text.extend(line.bytes());
    }

    fn state(&mut self, alpha: u8, blend: &'static str) {
        self.states.insert((alpha, blend));
        self.op(format_args!("/G{alpha}{blend} gs"));
    }

    fn color(&mut self, [r, g, b, a]: [u8; 4]) {
        let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        self.state(a, "Normal");
        self.op(format_args!("{r:.3} {g:.3} {b:.3} rg {r:.3} {g:.3} {b:.3} RG"));
    }

    fn polyline(&mut self, points: impl Iterator<Item = [f32; 2]>) {
        for (i, [x, y]) in points.enumerate() {
            self.op(format_args!("{x:.2} {y:.2} {}", if i == 0 { "m" } else { "l" }));
        }
    }

    fn mark(&mut self, m: &Mark) {
        self.color(m.color);
        self.op(format_args!("{:.3} w", m.width));
        match &m.shape {
            Shape::Line(a, b) => {
                self.polyline([*a, *b].into_iter());
                self.op(format_args!("S"));
            }
            Shape::Arc { centre, radius, start, sweep } => {
                let n = ((sweep * radius / 3.0).ceil() as usize).clamp(12, 360);
                self.polyline((0..=n).map(|i| {
                    let a = start + sweep * i as f32 / n as f32;
                    [centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]
                }));
                self.op(format_args!("S"));
            }
            Shape::Box { min: [x0, y0], max: [x1, y1], radius } => {
                let (r, k) = (*radius, radius * 0.45);
                self.op(format_args!("{:.2} {y0:.2} m {:.2} {y0:.2} l", x0 + r, x1 - r));
                self.op(format_args!("{:.2} {y0:.2} {x1:.2} {:.2} {x1:.2} {:.2} c {x1:.2} {:.2} l", x1 - k, y0 + k, y0 + r, y1 - r));
                self.op(format_args!("{x1:.2} {:.2} {:.2} {y1:.2} {:.2} {y1:.2} c {:.2} {y1:.2} l", y1 - k, x1 - k, x1 - r, x0 + r));
                self.op(format_args!("{:.2} {y1:.2} {x0:.2} {:.2} {x0:.2} {:.2} c {x0:.2} {:.2} l", x0 + k, y1 - k, y1 - r, y0 + r));
                self.op(format_args!("{x0:.2} {:.2} {:.2} {y0:.2} {:.2} {y0:.2} c S", y0 + k, x0 + k, x0 + r));
            }
            // A line of no length with round ends is a dot.
            Shape::Dot([x, y]) => self.op(format_args!("1 J {x:.2} {y:.2} m {x:.2} {y:.2} l S 0 J")),
            Shape::Text { at: [x, y], text, size, align, bold } => {
                // Helvetica is about this wide.
                let wide = text.chars().count() as f32 * size * 0.52;
                let x = x - wide * (*align as f32 + 1.0) / 2.0;
                let font = if *bold { "B" } else { "F" };
                self.op(format_args!("BT /{font} {size:.2} Tf 1 0 0 -1 {x:.2} {y:.2} Tm"));
                self.text.push(b'(');
                for ch in text.chars() {
                    if matches!(ch, '(' | ')' | '\\') {
                        self.text.push(b'\\');
                    }
                    self.text.push(u8::try_from(ch as u32).unwrap_or(b'?'));
                }
                self.text.extend(b") Tj ET\n");
            }
        }
    }

    /// The outline of a stroke as one filled path, so it never darkens where it crosses itself.
    fn stroke(&mut self, s: &Stroke, dark_paper: bool) {
        let [r, g, b, a] = s.color;
        if s.is_highlighter() {
            // As on screen: the darker (on dark paper the lighter) of paper and marker.
            let k = a as f32 / 255.0;
            let mix = |v: u8| if dark_paper { v as f32 * k } else { 255.0 - (255.0 - v as f32) * k } / 255.0;
            self.state(255, if dark_paper { "Lighten" } else { "Darken" });
            self.op(format_args!("{:.3} {:.3} {:.3} rg", mix(r), mix(g), mix(b)));
        } else {
            self.color(s.color);
        }
        let at = |v: &Vertex| [v.pos[0] + v.normal[0] * v.side * v.radius, v.pos[1] + v.normal[1] * v.side * v.radius];
        let shape = &s.shape;
        for t in shape.indices.chunks_exact(3) {
            let v = [t[0], t[1], t[2]].map(|i| &shape.vertices[i as usize]);
            if v.iter().any(|v| v.along != 0.0) {
                continue;
            }
            let [p, mut q, mut r] = v.map(at);
            // All turn the same way, else overlaps would cancel out.
            if (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) < 0.0 {
                std::mem::swap(&mut q, &mut r);
            }
            self.polyline([p, q, r].into_iter());
            self.op(format_args!("h"));
        }
        // Round ends.
        for v in shape.vertices.iter().filter(|v| v.along != 0.0 && v.side < 0.0) {
            self.polyline((0..16).map(|i| {
                let a = TAU * i as f32 / 16.0;
                [v.pos[0] + v.radius * a.cos(), v.pos[1] + v.radius * a.sin()]
            }));
            self.op(format_args!("h"));
        }
        self.op(format_args!("f"));
    }
}

/// A page as a PDF of the same size.
fn page_pdf(page: &Page) -> Vec<u8> {
    let style = &page.style;
    let (w, h) = (style.width, style.height);
    let mut c = Content { text: vec![], states: BTreeSet::new() };
    // Page coordinates have y down.
    c.op(format_args!("1 0 0 -1 0 {h} cm"));
    c.color(style.paper);
    c.op(format_args!("0 0 {w} {h} re f"));
    templates::page(style, 0.0).iter().for_each(|m| c.mark(m));
    for highlighter in [true, false] {
        for s in page.strokes.iter().filter(|s| s.is_highlighter() == highlighter) {
            c.stroke(s, style.is_dark());
        }
    }
    let states: String = c
        .states
        .iter()
        .map(|(a, blend)| {
            let k = *a as f32 / 255.0;
            format!("/G{a}{blend}<</ca {k:.3}/CA {k:.3}/BM/{blend}>>")
        })
        .collect();
    let font = |name: &str, base: &str| format!("/{name}<</Type/Font/Subtype/Type1/BaseFont/{base}/Encoding/WinAnsiEncoding>>");
    let resources = format!("/ExtGState<<{states}>>/Font<<{}{}>>", font("F", "Helvetica"), font("B", "Helvetica-Bold"));
    pdf((w, h), &resources, &c.text, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ink::{LineStyle, PenType, Pt, Tip};
    use std::sync::Arc;

    fn root() -> PathBuf {
        std::env::temp_dir().join(format!("openink-test-own-{}", crate::model::new_id()))
    }

    #[test]
    fn own_templates_are_kept_renamed_and_deleted() {
        let dir = root();
        let mut own = OwnTemplates::load(&dir);
        let style = PageStyle { template: Template::Cornell, mirrored: true, ..Default::default() };
        let a = own.add_style("Mine", style).unwrap();
        let mut page = Page::new(PageStyle { template: Template::Smith, width: 420.0, height: 595.0, ..Default::default() });
        let pts = (0..20).map(|i| Pt { x: 10.0 + i as f32 * 8.0, y: 50.0, pressure: 0.5, t: i as f32 * 5.0 }).collect::<Vec<_>>();
        let pen = Tip::Pen { kind: PenType::Fountain, line: LineStyle::Solid, pressure: 5, nib: 45 };
        page.strokes = vec![Arc::new(Stroke::new(pen, [0, 0, 0, 255], 2.0, pts.clone())), Arc::new(Stroke::new(Tip::Highlighter, [255, 200, 0, 96], 12.0, pts))];
        let b = own.add_page("Chart", &page).unwrap();
        assert_eq!((b.style.own, b.style.width, b.style.template), (b.id, 420.0, Template::Blank));
        let size = crate::pdf::page_sizes(&own.file(b.id)).unwrap();
        assert!((size[0][0] - 420.0).abs() < 1.0 && (size[0][1] - 595.0).abs() < 1.0);

        own.rename(a.id, "Cornell right").unwrap();
        let assets = dir.join("assets");
        let mut used = Page::new(PageStyle::default());
        place(&dir, b.id, &assets).unwrap();
        used.restyle(b.style, false, &assets);
        assert_eq!(used.pdf.as_ref().unwrap().asset, template_asset(b.id));
        assert!(used.imported_pdf().is_none() && used.like().pdf == used.pdf);

        own.delete(b.id).unwrap();
        let again = OwnTemplates::load(&dir);
        assert_eq!(again.list.len(), 1);
        assert_eq!((again.list[0].name.as_str(), again.list[0].style.mirrored), ("Cornell right", true));
        // The notebook keeps its copy, and another look takes the background away.
        assert!(assets.join(template_asset(b.id)).exists());
        used.restyle(style, false, &assets);
        assert!(used.pdf.is_none() && used.style.own == 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_picture_becomes_a_page_of_its_shape() {
        let dir = root();
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("wide.png");
        image::RgbaImage::from_pixel(400, 200, image::Rgba([0, 80, 200, 128])).save(&source).unwrap();
        let mut own = OwnTemplates::load(&dir);
        let t = own.add_picture("Wide", &source).unwrap();
        assert_eq!((t.style.width, t.style.height), (1190.0, 595.0));
        let size = crate::pdf::page_sizes(&own.file(t.id)).unwrap();
        assert!((size[0][0] - 1190.0).abs() < 1.0);
        assert!(own.add_picture("No", &dir.join("missing.png")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
