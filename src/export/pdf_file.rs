//! The PDF writer. Ink and paper are vector paths; a page of an imported PDF is taken over as it
//! is (a form drawn under the ink), so its text stays text.

use super::outline::{self, Seg, Sub};
use super::{MAX_PAGE_SIDE, Mark, Sheet, paper_marks};
use crate::ink::{HIGHLIGHTER_ALPHA, Rgba};
use crate::model::{Notebook, PdfPage};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};
use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;

/// An imported PDF, and where its objects went in the new one.
struct Source {
    doc: Document,
    pages: Vec<ObjectId>,
    moved: HashMap<ObjectId, ObjectId>,
}

/// A page of a source PDF, ready to draw under the ink.
struct Under {
    /// The visible box in the page's own coordinates.
    frame: [f32; 4],
    /// Clockwise quarter turns, in degrees.
    rotate: i64,
    form: ObjectId,
    annotations: Vec<Object>,
    unit: Option<Object>,
}

impl Source {
    fn open(path: &Path) -> Option<Source> {
        // An owner password alone is undone by loading; anything still locked can't be copied.
        let doc = Document::load(path).ok().filter(|d| !d.is_encrypted())?;
        let pages = doc.page_iter().collect();
        Some(Source { doc, pages, moved: HashMap::new() })
    }

    fn resolve<'a>(&'a self, object: &'a Object) -> &'a Object {
        self.doc.dereference(object).map(|(_, o)| o).unwrap_or(object)
    }

    /// A page's entry, or the one it takes over from the page tree above it.
    fn inherited(&self, page: ObjectId, key: &[u8]) -> Option<&Object> {
        let mut at = self.doc.get_dictionary(page).ok()?;
        for _ in 0..64 {
            if let Ok(value) = at.get(key) {
                return Some(self.resolve(value));
            }
            at = self.doc.get_dictionary(at.get(b"Parent").ok()?.as_reference().ok()?).ok()?;
        }
        None
    }

    fn rectangle(&self, page: ObjectId, key: &[u8]) -> Option<[f32; 4]> {
        let values = self.inherited(page, key)?.as_array().ok()?;
        let v: Vec<f32> = values.iter().filter_map(|o| self.resolve(o).as_float().ok()).collect();
        let [a, b, c, d] = <[f32; 4]>::try_from(v).ok()?;
        Some([a.min(c), b.min(d), a.max(c), b.max(d)])
    }

    /// Copies an object and all it points to. Pages that aren't part of the export become null.
    fn copy(&mut self, out: &mut Document, object: &Object, depth: usize) -> Object {
        if depth > 200 {
            return Object::Null;
        }
        match object {
            Object::Reference(id) => {
                if let Some(new) = self.moved.get(id) {
                    return Object::Reference(*new);
                }
                let Ok(target) = self.doc.get_object(*id).cloned() else { return Object::Null };
                let kind = target.as_dict().ok().and_then(|d| d.get(b"Type").ok()?.as_name().ok());
                if matches!(kind, Some(b"Page" | b"Pages" | b"Catalog")) {
                    return Object::Null;
                }
                let new = out.new_object_id();
                self.moved.insert(*id, new);
                let copied = self.copy(out, &target, depth + 1);
                out.objects.insert(new, copied);
                Object::Reference(new)
            }
            Object::Array(list) => Object::Array(list.iter().map(|o| self.copy(out, o, depth + 1)).collect()),
            Object::Dictionary(d) => Object::Dictionary(self.copy_dictionary(out, d, depth + 1)),
            Object::Stream(s) => {
                let mut stream = s.clone();
                stream.dict = self.copy_dictionary(out, &s.dict, depth + 1);
                Object::Stream(stream)
            }
            other => other.clone(),
        }
    }

    fn copy_dictionary(&mut self, out: &mut Document, d: &Dictionary, depth: usize) -> Dictionary {
        let mut copied = Dictionary::new();
        for (key, value) in d.iter() {
            let value = self.copy(out, value, depth);
            copied.set(key.clone(), value);
        }
        copied
    }

    /// A link whose page isn't exported would lead nowhere.
    fn dead_link(&self, annotation: &Object) -> bool {
        let Ok(d) = self.resolve(annotation).as_dict() else { return true };
        let destination = d.get(b"Dest").ok().or_else(|| {
            let action = self.resolve(d.get(b"A").ok()?).as_dict().ok()?;
            (action.get(b"S").ok()?.as_name().ok()? == b"GoTo").then(|| action.get(b"D").ok())?
        });
        let Some(destination) = destination else { return false };
        match self.resolve(destination).as_array().ok().and_then(|a| a.first()) {
            Some(Object::Reference(page)) => !self.moved.contains_key(page),
            // Named destinations aren't taken along.
            _ => true,
        }
    }

    /// Takes a page over into `out`. None: it can't be read, so the caller adds it as a picture.
    fn take(&mut self, out: &mut Document, index: u32) -> Option<Under> {
        let page = *self.pages.get(index as usize)?;
        let media = self.rectangle(page, b"MediaBox").unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let crop = self.rectangle(page, b"CropBox").map(|c| [c[0].max(media[0]), c[1].max(media[1]), c[2].min(media[2]), c[3].min(media[3])]);
        let frame = crop.filter(|c| c[2] > c[0] && c[3] > c[1]).unwrap_or(media);
        let rotate = self.inherited(page, b"Rotate").and_then(|o| o.as_i64().ok()).unwrap_or(0).rem_euclid(360) / 90 * 90;

        let dict = self.doc.get_dictionary(page).ok()?.clone();
        let streams: Vec<Stream> =
            self.doc.get_page_contents(page).into_iter().filter_map(|id| self.doc.get_object(id).ok()?.as_stream().ok().cloned()).collect();
        let mut form = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => frame.map(Object::from).to_vec(),
        };
        let content = match streams.as_slice() {
            // One stream goes over packed as it is.
            [one] => {
                for key in [b"Filter".as_slice(), b"DecodeParms"] {
                    if let Ok(value) = one.dict.get(key) {
                        let value = self.resolve(value).clone();
                        form.set(key, self.copy(out, &value, 0));
                    }
                }
                one.content.clone()
            }
            several => {
                let mut all = vec![];
                for s in several {
                    all.extend(s.get_plain_content().ok()?);
                    all.push(b'\n');
                }
                all
            }
        };
        let resources = self.inherited(page, b"Resources").cloned().unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
        form.set("Resources", self.copy(out, &resources, 0));
        if let Ok(group) = dict.get(b"Group") {
            form.set("Group", self.copy(out, group, 0));
        }
        let listed = dict.get(b"Annots").ok().and_then(|a| self.resolve(a).as_array().ok().cloned()).unwrap_or_default();
        let kept: Vec<Object> = listed.into_iter().filter(|a| !self.dead_link(a)).collect();
        let annotations = kept.iter().map(|a| self.copy(out, a, 0)).collect();
        let form = out.add_object(Stream::new(form, content));
        Some(Under { frame, rotate, form, annotations, unit: dict.get(b"UserUnit").ok().cloned() })
    }
}

/// A number as PDF writes it.
fn n(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn color([r, g, b, _]: Rgba, op: &str) -> String {
    let k = |v: u8| n(v as f32 / 255.0);
    format!("{} {} {} {op}\n", k(r), k(g), k(b))
}

fn path(out: &mut String, paths: &[Sub]) {
    let p = |p: [f32; 2]| format!("{} {}", n(p[0]), n(p[1]));
    for sub in paths {
        let _ = writeln!(out, "{} m", p(sub.start));
        for seg in &sub.segs {
            let _ = match *seg {
                Seg::Line(to) => writeln!(out, "{} l", p(to)),
                Seg::Curve(a, b, to) => writeln!(out, "{} {} {} c", p(a), p(b), p(to)),
            };
        }
        out.push_str("h\n");
    }
}

/// Transparency and blending, by name in the page's resources.
#[derive(Default)]
struct States(Dictionary);

impl States {
    fn set(&mut self, out: &mut String, alpha: u8, blend: &str) {
        let name = format!("{blend}{alpha}");
        let state = dictionary! { "Type" => "ExtGState", "ca" => alpha as f32 / 255.0, "CA" => alpha as f32 / 255.0, "BM" => blend };
        self.0.set(name.clone(), state);
        let _ = writeln!(out, "/{name} gs");
    }
}

fn paper(out: &mut String, states: &mut States, sheet: &Sheet) {
    let a = sheet.area;
    *out += &color(sheet.style.paper, "rg");
    let _ = writeln!(out, "{} {} {} {} re f", n(a.x0), n(a.y0), n(a.x1 - a.x0), n(a.y1 - a.y0));
    let paper = paper_marks(&sheet.style, a, sheet.endless);
    if paper.marks.is_empty() {
        return;
    }
    out.push_str("q\n");
    states.set(out, paper.color[3], "Normal");
    *out += &color(paper.color, "RG");
    *out += &color(paper.color, "rg");
    let mut dots = vec![];
    for mark in paper.marks {
        match mark {
            Mark::Line { from, to, width } => {
                let _ = writeln!(out, "{} w {} {} m {} {} l S", n(width), n(from[0]), n(from[1]), n(to[0]), n(to[1]));
            }
            Mark::Dot { at, radius } => dots.push(outline::circle(at, radius)),
        }
    }
    if !dots.is_empty() {
        path(out, &dots);
        out.push_str("f\n");
    }
    out.push_str("Q\n");
}

fn ink(out: &mut String, states: &mut States, sheet: &Sheet, blend: &str) {
    let (marker, ink) = sheet.fills();
    let mut fill = |out: &mut String, c: Rgba, alpha: u8, blend: &str, paths: &[Sub]| {
        out.push_str("q\n");
        states.set(out, alpha, blend);
        *out += &color(c, "rg");
        path(out, paths);
        out.push_str("f\nQ\n");
    };
    for (c, paths) in &marker {
        fill(out, *c, HIGHLIGHTER_ALPHA, blend, paths);
    }
    for (c, paths) in &ink {
        fill(out, *c, c[3], "Normal", paths);
    }
}

/// Maps page points as shown (top left, y down) into the coordinates of a PDF page.
fn placement(frame: [f32; 4], rotate: i64, size: [f32; 2]) -> [f32; 6] {
    let [x0, y0, x1, y1] = frame;
    let (w, h) = if rotate % 180 == 0 { (x1 - x0, y1 - y0) } else { (y1 - y0, x1 - x0) };
    let [a, b, c, d, e, f] = match rotate {
        90 => [0.0, 1.0, 1.0, 0.0, x0, y0],
        180 => [-1.0, 0.0, 0.0, 1.0, x1, y0],
        270 => [0.0, -1.0, -1.0, 0.0, x1, y1],
        _ => [1.0, 0.0, 0.0, -1.0, x0, y1],
    };
    let (sx, sy) = (w / size[0], h / size[1]);
    [a * sx, b * sx, c * sy, d * sy, e, f]
}

/// The page of a PDF that can't be copied, as a picture three pixels per point.
fn picture(out: &mut Document, assets: &Path, pdf: &PdfPage, size: [f32; 2]) -> Result<ObjectId, String> {
    let image = crate::pdf::render_page(&assets.join(&pdf.asset), pdf.index, (size[0] * 3.0).round().clamp(1.0, 4096.0) as u32)?;
    Ok(embed(out,&image))
}

fn embed(out:&mut Document,image:&eframe::egui::ColorImage)->ObjectId {
    let data = image.pixels().iter().flat_map(|p| {
        let white=255-p.a();
        [p.r().saturating_add(white),p.g().saturating_add(white),p.b().saturating_add(white)]
    }).collect();
    let dict = dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
        "Width" => image.resolution()[0] as i64, "Height" => image.resolution()[1] as i64,
    };
    out.add_object(Stream::new(dict, data))
}

pub(super) fn write(book: &Notebook, pages: &[usize], background: bool, progress: &mut dyn FnMut(usize) -> bool) -> Result<Vec<u8>, String> {
    let mut out = Document::with_version("1.7");
    let tree = out.new_object_id();
    let ids: Vec<ObjectId> = pages.iter().map(|_| out.new_object_id()).collect();
    let mut sources: HashMap<String, Option<Source>> = HashMap::new();
    // Every source is opened first, so links between exported pages can be kept.
    for (&i, &id) in pages.iter().zip(&ids) {
        let Some(pdf) = &book.pages[i].pdf else { continue };
        if crate::pdf::is_picture(Path::new(&pdf.asset)){continue;}
        let source = sources.entry(pdf.asset.clone()).or_insert_with(|| Source::open(&book.assets.join(&pdf.asset)));
        if let Some(s) = source
            && let Some(&old) = s.pages.get(pdf.index as usize)
        {
            s.moved.entry(old).or_insert(id);
        }
    }
    let mut layers = None;
    for (done, (&i, &id)) in pages.iter().zip(&ids).enumerate() {
        if !progress(done) {
            return Err("Cancelled".into());
        }
        let sheet = Sheet::of(book, i);
        let [width, height] = sheet.size;
        let mut states = States::default();
        let mut content = String::new();
        let mut objects = Dictionary::new();
        let mut page = dictionary! {
            "Type" => "Page",
            "Parent" => tree,
            "Group" => dictionary! { "S" => "Transparency", "CS" => "DeviceRGB" },
        };
        let under = match sheet.pdf {
            Some(pdf) => sources.get_mut(&pdf.asset).and_then(Option::as_mut).and_then(|s| {
                let under = s.take(&mut out, pdf.index)?;
                // Hidden layers of the source stay hidden.
                if layers.is_none() {
                    let found = s.doc.catalog().ok().and_then(|c| c.get(b"OCProperties").ok().cloned());
                    layers = found.map(|o| s.copy(&mut out, &o, 0));
                }
                Some(under)
            }),
            None => None,
        };
        // Points of the sheet to the page's own coordinates.
        let matrix = match under {
            Some(u) => {
                objects.set("Bg", u.form);
                content.push_str("q /Bg Do Q\n");
                page.set("MediaBox", u.frame.map(Object::from).to_vec());
                page.set("Rotate", u.rotate);
                if !u.annotations.is_empty() {
                    page.set("Annots", u.annotations);
                }
                if let Some(unit) = u.unit {
                    page.set("UserUnit", unit);
                }
                placement(u.frame, u.rotate, sheet.size)
            }
            None => {
                let k = (MAX_PAGE_SIDE / width.max(height)).min(1.0);
                page.set("MediaBox", vec![0.into(), 0.into(), (width * k).into(), (height * k).into()]);
                [k, 0.0, 0.0, -k, -sheet.area.x0 * k, sheet.area.y1 * k]
            }
        };
        content.push_str("q\n");
        let _ = writeln!(content, "{} cm", matrix.map(n).join(" "));
        match sheet.pdf {
            Some(pdf) if !objects.has(b"Bg") => {
                objects.set("Bg", picture(&mut out, &book.assets, pdf, sheet.size)?);
                let _ = writeln!(content, "q {} 0 0 {} 0 {} cm /Bg Do Q", n(width), n(-height), n(height));
            }
            None if background => paper(&mut content, &mut states, &sheet),
            _ => {}
        }
        use super::regions::Layer;
        for (j,layer) in super::regions::layers(&sheet,&book.assets)?.into_iter().enumerate(){
            match layer{
                Layer::Fill(c,paths) if c[3]!=0=>{
                    content.push_str("q\n");
                    states.set(&mut content,c[3],"Normal");
                    content+=&color(c,"rg");
                    path(&mut content,&paths);
                    content.push_str("f\nQ\n");
                }
                Layer::Region([x,y,w,h],img)=>{
                    objects.set(format!("Region{j}"),embed(&mut out,&img));
                    let _=writeln!(content,"q {} 0 0 {} {} {} cm /Region{j} Do Q",n(w),n(-h),n(x),n(y+h));
                }
                _=>{}
            }
        }
        let dark = background && sheet.pdf.is_none() && sheet.style.is_dark();
        ink(&mut content, &mut states, &sheet, if dark { "Screen" } else { "Multiply" });
        content.push_str("Q\n");
        page.set("Contents", out.add_object(Stream::new(Dictionary::new(), content.into_bytes())));
        let mut resources = Dictionary::new();
        resources.set("ExtGState", states.0);
        resources.set("XObject", objects);
        page.set("Resources", resources);
        out.objects.insert(id, page.into());
    }
    let kids: Vec<Object> = ids.iter().map(|&id| id.into()).collect();
    let count = kids.len() as i64;
    out.objects.insert(tree, dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }.into());
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => tree };
    if let Some(layers) = layers {
        catalog.set("OCProperties", layers);
    }
    let catalog = out.add_object(catalog);
    out.trailer.set("Root", catalog);
    out.compress();
    let mut bytes = vec![];
    out.save_to(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}
