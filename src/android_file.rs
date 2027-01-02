//! Notebooks in the format of Openink for Android, so ink stays ink on both sides.
//!
//! Out: a zip with what Android's Openink calls a notes folder (`folder/NotesFolderEngine.kt`). Unpacked on
//! the tablet and chosen under Settings, Notes folder, its notebooks come into the library there.
//! In: such a zip, a zip of a tablet's own notes folder, or a single `notebook.openink`.
//!
//! ```text
//! Openink data (don't edit)/library.json
//! Openink data (don't edit)/notebooks/<id>/assets/<name>.pdf
//! Openink data (don't edit)/notebooks/<id>/notebook.openink   a zip: about.json, notebook.json,
//!                                                              pages/<id>.ink or tiles/<x>_<y>.ink
//! ```
//!
//! Plain pictures go both ways. What this app can't show (text, shapes, framed pictures) is kept in `<notebook>/android` and goes back out.

use crate::ink::{LineStyle, PenType, Pt, Stroke, Tip};
use crate::model::{Content, Id, Kind, Library, Notebook, NotebookMeta, Object, PAPER_SIZES, Page, PageStyle, PdfPage, Store, Template, new_id, now_ms};
use flate2::{Compression, Crc, read::DeflateDecoder, read::GzDecoder, write::DeflateEncoder, write::GzEncoder};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const DATA: &str = "Openink data (don't edit)";
const TILE: f32 = 512.0;
const INK: u32 = 0x544E_5047; // "TNPG"
/// Steps per point, second and full pressure in the coded samples.
const PLACE: f32 = 128.0;
const TIME: f32 = 1000.0;
const PRESSURE: f32 = 1024.0;
/// More than this in one file of a zip is damage or a trap.
const LIMIT: u64 = 1 << 30;

// ---- Zip ----------------------------------------------------------------------------------------

#[derive(Default)]
struct ZipWriter {
    out: Vec<u8>,
    list: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let mut crc = Crc::new();
        crc.update(bytes);
        let mut packer = DeflateEncoder::new(vec![], Compression::default());
        let packed = packer.write_all(bytes).and_then(|_| packer.finish()).map_err(|e| e.to_string())?;
        let at = u32::try_from(self.out.len()).map_err(|_| "The notebook is too big")?;
        let (size, small) = (u32::try_from(bytes.len()), u32::try_from(packed.len()));
        let (Ok(size), Ok(small)) = (size, small) else { return Err("The notebook is too big".into()) };
        // version, UTF-8 names, deflate, 1980-01-01, checksum, sizes, length of the name, nothing extra
        let mut head = vec![];
        for v in [20u16, 0x800, 8, 0, 0x21] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc.sum(), small, size] {
            head.extend(v.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        self.out.extend(b"PK\x03\x04");
        self.out.extend(&head);
        self.out.extend(name.as_bytes());
        self.out.extend(packed);
        self.list.extend(b"PK\x01\x02\x14\x00");
        self.list.extend(&head);
        self.list.extend([0; 10]);
        self.list.extend(at.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.count += 1;
        Ok(())
    }

    fn finish(mut self) -> Vec<u8> {
        let at = self.out.len() as u32;
        self.out.extend(&self.list);
        self.out.extend(b"PK\x05\x06\0\0\0\0");
        self.out.extend(self.count.to_le_bytes());
        self.out.extend(self.count.to_le_bytes());
        self.out.extend((self.list.len() as u32).to_le_bytes());
        self.out.extend(at.to_le_bytes());
        self.out.extend([0, 0]);
        self.out
    }
}

/// The files of a zip by name.
struct Zip<'a> {
    bytes: &'a [u8],
    files: BTreeMap<String, (u16, usize, usize)>,
}

impl<'a> Zip<'a> {
    fn open(bytes: &'a [u8]) -> Option<Zip<'a>> {
        let two = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize);
        let four = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize);
        let end = (bytes.len().saturating_sub(65_557)..=bytes.len().checked_sub(22)?).rev().find(|&i| bytes[i..].starts_with(b"PK\x05\x06"))?;
        let (count, mut at) = (two(end + 10)?, four(end + 16)?);
        let mut files = BTreeMap::new();
        for _ in 0..count {
            if !bytes.get(at..)?.starts_with(b"PK\x01\x02") {
                return None;
            }
            let (method, small, name, extra, note, local) = (two(at + 10)?, four(at + 20)?, two(at + 28)?, two(at + 30)?, two(at + 32)?, four(at + 42)?);
            let title = String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name)?).replace('\\', "/");
            if !title.ends_with('/') {
                files.insert(title, (method as u16, local, small));
            }
            at += 46 + name + extra + note;
        }
        Some(Zip { bytes, files })
    }

    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let &(method, at, small) = self.files.get(name)?;
        let two = |at: usize| Some(u16::from_le_bytes(self.bytes.get(at..at + 2)?.try_into().ok()?) as usize);
        let from = at + 30 + two(at + 26)? + two(at + 28)?;
        let packed = self.bytes.get(from..from.checked_add(small)?)?;
        match method {
            0 => Some(packed.to_vec()),
            8 => {
                let mut out = vec![];
                DeflateDecoder::new(packed).take(LIMIT).read_to_end(&mut out).ok()?;
                Some(out)
            }
            _ => None,
        }
    }
}

// ---- Pen samples: Google Ink's CodedStrokeInputBatch, gzipped -------------------------------------

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Differences from sample to sample, in steps of `1 / steps`.
fn run(out: &mut Vec<u8>, field: u8, values: impl Iterator<Item = i32>, steps: f32) {
    let mut deltas = vec![];
    let mut last = 0;
    for v in values {
        let d = v.wrapping_sub(last);
        varint(&mut deltas, ((d << 1) ^ (d >> 31)) as u32 as u64);
        last = v;
    }
    let mut body = vec![0x0A];
    varint(&mut body, deltas.len() as u64);
    body.extend(deltas);
    body.push(0x15);
    body.extend((1.0 / steps).to_le_bytes());
    out.push(field << 3 | 2);
    varint(out, body.len() as u64);
    out.extend(body);
}

fn encode_samples(pts: &[Pt]) -> Vec<u8> {
    // Ink refuses a batch in which time runs backwards or two samples are the same.
    let mut samples: Vec<[i32; 4]> = vec![];
    for p in pts {
        let time = (p.t / 1000.0 * TIME).round() as i32;
        let time = samples.last().map_or(time.max(0), |l| time.max(l[2]));
        let s = [(p.x * PLACE).round() as i32, (p.y * PLACE).round() as i32, time, (p.pressure.clamp(0.0, 1.0) * PRESSURE).round() as i32];
        if samples.last().is_none_or(|l| l[..3] != s[..3]) {
            samples.push(s);
        }
    }
    let mut out = vec![];
    for (i, steps) in [PLACE, PLACE, TIME, PRESSURE].into_iter().enumerate() {
        run(&mut out, i as u8 + 1, samples.iter().map(|s| s[i]), steps);
    }
    out.extend([7 << 3, 3]); // a stylus
    let mut gz = GzEncoder::new(vec![], Compression::default());
    gz.write_all(&out).and_then(|_| gz.finish()).unwrap_or_default()
}

/// The fields of a protobuf message: number, plain value, bytes.
fn fields(mut b: &[u8]) -> Option<Vec<(u64, u64, &[u8])>> {
    let mut out = vec![];
    while !b.is_empty() {
        let key = take_varint(&mut b)?;
        let (value, bytes) = match key & 7 {
            0 => (take_varint(&mut b)?, &b[..0]),
            2 => {
                let n = usize::try_from(take_varint(&mut b)?).ok()?;
                let (a, rest) = b.split_at_checked(n)?;
                b = rest;
                (0, a)
            }
            kind @ (1 | 5) => {
                let (a, rest) = b.split_at_checked(if kind == 1 { 8 } else { 4 })?;
                b = rest;
                (0, a)
            }
            _ => return None,
        };
        out.push((key >> 3, value, bytes));
    }
    Some(out)
}

fn take_varint(b: &mut &[u8]) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = b.split_first()?;
        *b = rest;
        v |= u64::from(byte & 0x7F) << shift;
        if byte < 0x80 {
            return Some(v);
        }
    }
    None
}

fn numbers(b: &[u8]) -> Option<Vec<f32>> {
    let (mut scale, mut offset, mut deltas) = (1.0f32, 0.0f32, vec![]);
    for (field, value, mut bytes) in fields(b)? {
        let mut add = |v: u64| deltas.push((v as u32 >> 1) as i32 ^ -((v & 1) as i32));
        match field {
            // Packed, or one by one.
            1 if bytes.is_empty() => add(value),
            1 => {
                while !bytes.is_empty() {
                    add(take_varint(&mut bytes)?);
                }
            }
            2 => scale = f32::from_le_bytes(bytes.try_into().ok()?),
            3 => offset = f32::from_le_bytes(bytes.try_into().ok()?),
            _ => {}
        }
    }
    let mut sum = 0i64;
    Some(deltas.into_iter().map(|d| { sum += i64::from(d); (f64::from(offset) + f64::from(scale) * sum as f64) as f32 }).collect())
}

/// The samples, and whether they are a pen's (a finger's or a mouse's have no pressure).
fn decode_samples(gz: &[u8]) -> Option<(Vec<Pt>, bool)> {
    let mut raw = vec![];
    GzDecoder::new(gz).take(LIMIT).read_to_end(&mut raw).ok()?;
    let mut runs: [Vec<f32>; 4] = Default::default();
    let mut tool = 0;
    for (field, value, bytes) in fields(&raw)? {
        match field {
            1..=4 => runs[field as usize - 1] = numbers(bytes)?,
            7 => tool = value,
            _ => {}
        }
    }
    let [x, y, t, pressure] = runs;
    if y.len() != x.len() || t.len() != x.len() {
        return None;
    }
    let pen = tool == 3 && pressure.len() == x.len();
    let pts = (0..x.len()).map(|i| Pt { x: x[i], y: y[i], pressure: if pen { pressure[i] } else { 0.5 }, t: t[i] * 1000.0 }).collect::<Vec<_>>();
    pts.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.t.is_finite() && p.pressure.is_finite()).then_some((pts, pen))
}

// ---- `.ink` files (StrokeCodec), big endian -------------------------------------------------------

fn key(tip: Tip) -> String {
    let Tip::Pen { kind, line, pressure, nib } = tip else { return "highlighter".into() };
    let name = match (kind, line) {
        (PenType::Ballpoint, LineStyle::Solid) => "pen".into(),
        (PenType::Ballpoint, LineStyle::Dashed) => "pen-dashed".into(),
        (PenType::Ballpoint, LineStyle::LongDash) => "pen-longdash".into(),
        (PenType::Ballpoint, LineStyle::Dotted) => "pen-dotted".into(),
        (PenType::Calligraphy, _) => format!("calligraphy-{}", nib.rem_euclid(180)),
        (PenType::Fountain, _) => "fountain".into(),
        (PenType::Brush, _) => "brush".to_string(),
    };
    match pressure.min(10) {
        p if p == kind.start_pressure() => name,
        0 if kind == PenType::Ballpoint => name + "-even",
        p => format!("{name}-p{p}"),
    }
}

fn tip(key: &str) -> Tip {
    if key == "highlighter" {
        return Tip::Highlighter;
    }
    let level = key.rsplit_once("-p").and_then(|(name, p)| Some((name, p.parse::<u8>().ok()?.min(10))));
    let (name, level) = match level {
        Some((name, p)) => (name, Some(p)),
        None => key.strip_suffix("-even").map_or((key, None), |name| (name, Some(0))),
    };
    let (kind, line, nib) = match name {
        "pen-dashed" => (PenType::Ballpoint, LineStyle::Dashed, 45),
        "pen-longdash" => (PenType::Ballpoint, LineStyle::LongDash, 45),
        "pen-dotted" => (PenType::Ballpoint, LineStyle::Dotted, 45),
        "fountain" => (PenType::Fountain, LineStyle::Solid, 45),
        "brush" => (PenType::Brush, LineStyle::Solid, 45),
        _ => match name.strip_prefix("calligraphy") {
            Some(nib) => (PenType::Calligraphy, LineStyle::Solid, nib.trim_start_matches('-').parse().unwrap_or(45)),
            None => (PenType::Ballpoint, LineStyle::Solid, 45),
        },
    };
    Tip::Pen { kind, line, pressure: level.unwrap_or(kind.start_pressure()), nib }
}

fn encode_ink<'a>(strokes: impl Iterator<Item = &'a Arc<Stroke>>) -> Vec<u8> {
    let strokes: Vec<_> = strokes.filter(|s| !s.pts.is_empty()).collect();
    let mut out = vec![];
    for v in [INK, 1, strokes.len() as u32] {
        out.extend(v.to_be_bytes());
    }
    for s in strokes {
        let key = key(s.tip);
        out.extend((key.len() as u16).to_be_bytes());
        out.extend(key.as_bytes());
        let [r, g, b, a] = s.color;
        out.extend([a, r, g, b]);
        out.extend(s.width.max(0.05).to_be_bytes());
        out.extend(0.02f32.to_be_bytes());
        let samples = encode_samples(&s.pts);
        out.extend((samples.len() as u32).to_be_bytes());
        out.extend(samples);
    }
    out
}

fn decode_ink(mut b: &[u8]) -> Option<Vec<Arc<Stroke>>> {
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (a, rest) = b.split_at_checked(n)?;
        *b = rest;
        Some(a)
    }
    fn four(b: &mut &[u8]) -> Option<[u8; 4]> {
        take(b, 4)?.try_into().ok()
    }
    if u32::from_be_bytes(four(&mut b)?) != INK || u32::from_be_bytes(four(&mut b)?) > 1 {
        return None;
    }
    let count = u32::from_be_bytes(four(&mut b)?);
    let mut out = vec![];
    for _ in 0..count {
        let n = u16::from_be_bytes(take(&mut b, 2)?.try_into().ok()?) as usize;
        let mut tip = tip(&String::from_utf8_lossy(take(&mut b, n)?));
        let [a, r, g, bl] = four(&mut b)?;
        let width = f32::from_be_bytes(four(&mut b)?);
        four(&mut b)?;
        let n = u32::from_be_bytes(four(&mut b)?) as usize;
        let (pts, pen) = decode_samples(take(&mut b, n)?)?;
        if let (Tip::Pen { pressure, .. }, false) = (&mut tip, pen) {
            *pressure = 0;
        }
        if !width.is_finite() {
            return None;
        }
        out.push(Arc::new(Stroke::new(tip, [r, g, bl, a], width, pts)));
    }
    Some(out)
}

// ---- Looks ----------------------------------------------------------------------------------------

fn style_json(s: &PageStyle) -> Value {
    let [r, g, b, a] = s.paper;
    let mut o = json!({
        "template": s.template.label().to_uppercase(), "size": "A4", "paper": i32::from_be_bytes([a, r, g, b]),
        "density": s.density, "lineWidth": s.line_width, "landscape": s.width > s.height,
    });
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    let (short, long) = (s.width.min(s.height), s.width.max(s.height));
    match PAPER_SIZES.iter().find(|(_, w, h)| near(*w, short) && near(*h, long)) {
        Some((name, ..)) => o["size"] = name.to_uppercase().into(),
        None => {
            o["size"] = "CUSTOM".into();
            (o["customWidth"], o["customHeight"]) = (s.width.into(), s.height.into());
        }
    }
    o
}

fn style(o: &Value) -> PageStyle {
    let number = |k: &str| o[k].as_f64().unwrap_or(0.0) as f32;
    let level = |k: &str, usual: u64| o[k].as_u64().unwrap_or(usual).clamp(1, 10) as u8;
    let named = |k: &str| o[k].as_str().unwrap_or_default().to_owned();
    let (_, w, h) = *PAPER_SIZES.iter().find(|p| p.0.eq_ignore_ascii_case(&named("size"))).unwrap_or(&PAPER_SIZES[1]);
    let (width, height) = match (number("customWidth"), number("customHeight")) {
        (w, h) if w > 0.0 && h > 0.0 => (w, h),
        _ if o["landscape"].as_bool() == Some(true) => (h, w),
        _ => (w, h),
    };
    let [a, r, g, b] = (o["paper"].as_i64().unwrap_or(-1) as i32).to_be_bytes();
    let template = Template::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(&named("template"))).unwrap_or_default();
    PageStyle { template, width, height, paper: [r, g, b, a], density: level("density", 5), line_width: level("lineWidth", 3), ..PageStyle::default() }
}

// ---- Pictures (ElementCodec) ------------------------------------------------------------------------

/// A picture as Openink writes it: a box around its middle.
fn picture_json(o: &Object) -> Option<Value> {
    let [x, y, w, h] = o.rect;
    let asset = o.asset.as_ref().filter(|_| o.kind == Content::Picture)?;
    Some(json!({ "id": new_id(), "cx": x + w / 2.0, "cy": y + h / 2.0, "w": w, "h": h, "rot": 0.0, "type": "image", "asset": asset }))
}

/// None: something else, or a picture with a look this app doesn't know (turned, cut, framed).
fn picture(e: &Value) -> Option<Object> {
    let asset = e["asset"].as_str().filter(|a| e["type"] == "image" && safe(a) && crate::pdf::is_picture(Path::new(a)))?;
    let number = |k: &str, usual: f64| e[k].as_f64().unwrap_or(usual);
    let crop: Vec<f64> = e["crop"].as_array().map_or(vec![0.0, 0.0, 1.0, 1.0], |c| c.iter().filter_map(Value::as_f64).collect());
    let plain = [("rot", 0.0), ("borderWidth", 0.0), ("cornerRadius", 0.0), ("opacity", 1.0)].iter().all(|(k, v)| (number(k, *v) - v).abs() < 0.001)
        && crop == [0.0, 0.0, 1.0, 1.0]
        && e["mirrored"] != true;
    let [cx, cy, w, h] = ["cx", "cy", "w", "h"].map(|k| number(k, f64::NAN) as f32);
    let sound = [cx, cy, w, h].iter().all(|v| v.is_finite()) && w > 0.0 && h > 0.0;
    (plain && sound).then(|| Object {
        original: vec![],
        source: None,
        asset: Some(asset.into()),
        rect: [cx - w / 2.0, cy - h / 2.0, w, h],
        kind: Content::Picture,
        text: String::new(),
        color: [0, 0, 0, 255],
        fill: [0; 4],
        background: [0; 4],
        width: 0.0,
    })
}

// ---- Out --------------------------------------------------------------------------------------------

/// The files under `dir`, as "a/b.c".
fn files_in(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = vec![];
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if f.path().is_dir() {
            out.extend(files_in(&f.path()).into_iter().map(|(n, p)| (format!("{name}/{n}"), p)));
        } else if !name.ends_with(".tmp") {
            out.push((name, f.path()));
        }
    }
    out.sort();
    out
}

/// A notes folder with this notebook in it, zipped.
pub fn export(book: &Notebook, meta: &NotebookMeta) -> Result<Vec<u8>, String> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| e.to_string());
    let assets = files_in(&book.assets);
    let names: Vec<String> = assets.iter().map(|(n, _)| format!("assets/{n}")).collect();
    let canvas = book.kind == Kind::Canvas;
    let kind = if canvas { "CANVAS" } else { "PAGES" };
    let look = book.pages.first().map(|p| p.style).unwrap_or_default();
    let listed = json!({
        "id": meta.id, "title": meta.title, "folderId": null, "createdAt": meta.created, "modifiedAt": meta.modified,
        "template": look.template.label().to_uppercase(), "kind": kind, "viewOnly": false, "nightMode": meta.night,
        "favorite": meta.favorite, "locked": false, "position": 0, "tags": [],
    });
    let pages: Vec<Value> = book.pages.iter().filter(|_| !canvas).map(|p| {
        let mut o = style_json(&p.style);
        o["id"] = p.id.clone().into();
        if p.bookmarked {
            o["bookmarked"] = true.into();
        }
        if let Some(pdf) = &p.pdf {
            o["pdf"] = json!({ "asset": pdf.asset, "page": pdf.index });
        }
        o
    }).collect();

    let mut inner = ZipWriter::default();
    let text = |v: &Value| v.to_string().into_bytes();
    inner.add("about.json", &text(&json!({ "version": 1, "folders": [], "notebooks": [listed], "tags": [], "files": names })))?;
    inner.add("notebook.json", &text(&json!({ "version": 3, "kind": kind, "style": style_json(&look), "pages": pages })))?;
    for p in &book.pages {
        if canvas {
            let mut tiles: BTreeMap<(i32, i32), Vec<&Arc<Stroke>>> = BTreeMap::new();
            for s in &p.strokes {
                if let Some(a) = s.pts.first() {
                    tiles.entry(((a.x / TILE).floor() as i32, (a.y / TILE).floor() as i32)).or_default().push(s);
                }
            }
            for ((x, y), strokes) in tiles {
                inner.add(&format!("tiles/{x}_{y}.ink"), &encode_ink(strokes.into_iter()))?;
            }
        } else {
            inner.add(&format!("pages/{}.ink", p.id), &encode_ink(p.strokes.iter()))?;
        }
    }
    let mut objects: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for p in &book.pages {
        for (o, e) in p.objects.iter().filter_map(|o| Some((o, picture_json(o)?))) {
            let [x, y] = [o.rect[0] + o.rect[2] / 2.0, o.rect[1] + o.rect[3] / 2.0].map(|v| (v / TILE).floor() as i32);
            let name = if canvas { format!("tiles/{x}_{y}.objects.json") } else { format!("pages/{}.objects.json", p.id) };
            objects.entry(name).or_default().push(e);
        }
    }
    for (name, path) in files_in(&book.assets.with_file_name("android")) {
        let bytes = read(&path)?;
        // Kept text and shapes lie over the pictures.
        let kept = objects.get_mut(&name).zip(serde_json::from_slice::<Value>(&bytes).ok());
        match kept {
            Some((list, kept)) => list.extend(kept["elements"].as_array().into_iter().flatten().cloned()),
            None => inner.add(&name, &bytes)?,
        }
    }
    for (name, elements) in objects {
        inner.add(&name, &text(&json!({ "version": 1, "elements": elements })))?;
    }

    let mut out = ZipWriter::default();
    let saved = json!({ meta.id.clone(): { "title": meta.title, "modifiedAt": meta.modified, "files": names, "pdf": null, "pdfWanted": null, "pdfOf": -1 } });
    let library = json!({
        "version": 1, "folders": [], "notebooks": [listed], "tags": [], "format": 1, "device": "openink-windows",
        "deviceName": "Openink for Windows", "saved": saved, "pdfFolders": [], "savedAt": now_ms(),
    });
    out.add(&format!("{DATA}/library.json"), &text(&library))?;
    let dir = format!("{DATA}/notebooks/{}", meta.id);
    for (name, path) in &assets {
        out.add(&format!("{dir}/assets/{name}"), &read(path)?)?;
    }
    out.add(&format!("{dir}/notebook.openink"), &inner.finish())?;
    Ok(out.finish())
}

// ---- In ---------------------------------------------------------------------------------------------

#[derive(Default, Debug)]
pub struct Imported {
    pub made: Vec<Id>,
    /// Already here in the same version.
    pub same: usize,
    /// Have text, shapes or pictures, which this app keeps but doesn't show.
    pub hidden: bool,
}

fn safe(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.ends_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Brings every notebook of the file into the library. Nothing that is there is replaced.
pub fn import(store: &Store, library: &mut Library, folder: Option<Id>, source: &Path) -> Result<Imported, String> {
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let zip = Zip::open(&bytes).ok_or("The file is damaged or not complete")?;
    let mut done = Imported::default();
    if zip.files.contains_key("notebook.json") {
        one(store, library, &folder, &zip, |_| None, &mut done)?;
    } else {
        let books: Vec<&String> = zip.files.keys().filter(|n| *n == "notebook.openink" || n.ends_with("/notebook.openink")).collect();
        if books.is_empty() {
            return Err("There are no Openink notes in this file".into());
        }
        for name in books {
            let inner = zip.read(name).ok_or("The file is damaged")?;
            let inner = Zip::open(&inner).ok_or("The file is damaged")?;
            let dir = name.strip_suffix("notebook.openink").unwrap_or_default();
            one(store, library, &folder, &inner, |path| zip.read(&format!("{dir}{path}")), &mut done)?;
        }
    }
    store.save("library.json", library).map_err(|e| e.to_string())?;
    Ok(done)
}

fn one(store: &Store, library: &mut Library, folder: &Option<Id>, zip: &Zip, asset: impl Fn(&str) -> Option<Vec<u8>>, done: &mut Imported) -> Result<(), String> {
    let parse = |name: &str| zip.read(name).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let doc = parse("notebook.json").ok_or("The notebook is damaged")?;
    let about = parse("about.json").unwrap_or_default();
    let listed = &about["notebooks"][0];
    let modified = listed["modifiedAt"].as_u64().unwrap_or_else(now_ms);
    let mut title = listed["title"].as_str().unwrap_or("Notebook").to_owned();
    let mut id = listed["id"].as_str().filter(|i| safe(i)).map_or_else(new_id, str::to_owned);
    if let Some(here) = library.notebook(&id) {
        if here.modified == modified {
            done.same += 1;
            return Ok(());
        }
        id = new_id();
        title += " (from tablet)";
    } else if store.assets(&id).parent().is_some_and(Path::exists) {
        id = new_id();
    }

    let ink = |name: &str| match zip.read(name) {
        Some(b) => decode_ink(&b).ok_or_else(|| format!("“{title}” has ink that can't be read")),
        None if zip.files.contains_key(name) => Err(format!("“{title}” is damaged")),
        None => Ok(vec![]),
    };
    let kind = if doc["kind"] == "CANVAS" { Kind::Canvas } else { Kind::Pages };
    let mut pages = vec![];
    if kind == Kind::Canvas {
        let mut page = Page::new(style(&doc["style"]));
        for name in zip.files.keys().filter(|n| n.starts_with("tiles/") && n.ends_with(".ink")) {
            page.strokes.extend(ink(name)?);
        }
        pages.push(page);
    }
    for o in doc["pages"].as_array().into_iter().flatten().filter(|_| kind == Kind::Pages) {
        let mut page = Page::new(style(o));
        if let Some(own) = o["id"].as_str().filter(|i| safe(i)) {
            page.id = own.into();
        }
        page.bookmarked = o["bookmarked"].as_bool() == Some(true);
        page.pdf = o["pdf"]["asset"].as_str().filter(|a| safe(a)).map(|a| PdfPage { asset: a.into(), index: o["pdf"]["page"].as_u64().unwrap_or(0) as u32 });
        page.strokes = ink(&format!("pages/{}.ink", page.id))?;
        pages.push(page);
    }
    if pages.is_empty() {
        pages.push(Page::new(style(&doc["style"])));
    }

    let assets = store.assets(&id);
    let dir = assets.with_file_name("android");
    let write = |path: PathBuf, bytes: &[u8]| {
        path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, bytes)).map_err(|e| e.to_string())
    };
    for name in about["files"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let Some(file) = name.strip_prefix("assets/").filter(|f| safe(f)) else { continue };
        if let Some(bytes) = asset(name) {
            write(assets.join(file), &bytes)?;
        }
    }
    for name in zip.files.keys() {
        let known = ["about.json", "notebook.json", "thumb.png", "recordings.json"].contains(&name.as_str());
        let ours = (name.starts_with("pages/") || name.starts_with("tiles/")) && name.ends_with(".ink");
        if known || ours || !name.split('/').all(safe) {
            continue;
        }
        let Some(mut bytes) = zip.read(name) else { continue };
        if let Some(stem) = name.strip_suffix(".objects.json")
            && let Ok(mut doc) = serde_json::from_slice::<Value>(&bytes)
            && let Some(elements) = doc["elements"].as_array_mut()
        {
            let page = if kind == Kind::Canvas { pages.first_mut() } else { pages.iter_mut().find(|p| stem == format!("pages/{}", p.id)) };
            if let Some(page) = page {
                elements.retain(|e| picture(e).map(|o| page.objects.push(o)).is_none());
            }
            if elements.is_empty() {
                continue;
            }
            bytes = doc.to_string().into_bytes();
        }
        write(dir.join(name), &bytes)?;
        done.hidden |= name.ends_with(".objects.json");
    }
    let count = pages.len();
    let mut book = Notebook { id: id.clone(), kind, pages, assets };
    store.save_notebook(&mut book).map_err(|e| e.to_string())?;
    library.notebooks.push(NotebookMeta {
        id: id.clone(),
        title,
        folder: folder.clone(),
        created: listed["createdAt"].as_u64().unwrap_or(modified),
        modified,
        kind,
        favorite: listed["favorite"].as_bool() == Some(true),
        night: listed["nightMode"].as_bool() == Some(true),
        pages: count,
        ..Default::default()
    });
    done.made.push(id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pen(kind: PenType, line: LineStyle, pressure: u8, nib: i32) -> Tip {
        Tip::Pen { kind, line, pressure, nib }
    }

    fn stroke(tip: Tip, x: f32) -> Arc<Stroke> {
        let pts = (0..40).map(|i| Pt { x: x + i as f32 * 1.5, y: 90.25 - i as f32, pressure: i as f32 / 64.0, t: i as f32 * 4.0 }).collect();
        Arc::new(Stroke::new(tip, [10, 20, 200, 255], 1.35, pts))
    }

    #[test]
    fn pens_keep_their_names() {
        for (t, k) in [
            (pen(PenType::Ballpoint, LineStyle::Solid, 5, 45), "pen"),
            (pen(PenType::Ballpoint, LineStyle::Dashed, 0, 45), "pen-dashed-even"),
            (pen(PenType::Fountain, LineStyle::Solid, 7, 45), "fountain-p7"),
            (pen(PenType::Calligraphy, LineStyle::Solid, 0, 30), "calligraphy-30"),
            (pen(PenType::Brush, LineStyle::Solid, 0, 45), "brush-p0"),
            (Tip::Highlighter, "highlighter"),
        ] {
            assert_eq!(key(t), k);
            assert_eq!(tip(k), t);
        }
    }

    #[test]
    fn samples_are_what_google_ink_expects() {
        // Two equal samples and a clock that jumps back would make Ink refuse the whole page.
        let at = |x, t| Pt { x, y: 0.0, pressure: 0.5, t };
        let (pts, is_pen) = decode_samples(&encode_samples(&[at(-1.0, 0.0), at(-1.0, 0.0), at(2.0, 8.0), at(3.0, 4.0)])).unwrap();
        assert!(is_pen);
        assert_eq!(pts.iter().map(|p| (p.x, p.t.round())).collect::<Vec<_>>(), [(-1.0, 0.0), (2.0, 8.0), (3.0, 8.0)]);
        // A run written by hand from the .proto: 10 + 0.5 * (2, 1, 4).
        assert_eq!(numbers(&[0x0A, 3, 4, 1, 6, 0x15, 0, 0, 0, 0x3F, 0x1D, 0, 0, 0x20, 0x41]).unwrap(), [11.0, 10.5, 12.0]);
    }

    #[test]
    fn a_notebook_goes_to_the_tablet_and_back() {
        for kind in [Kind::Pages, Kind::Canvas] {
            let root = std::env::temp_dir().join(format!("openink-test-android-{}", new_id()));
            let (a, b) = (Store::new(root.join("a")).unwrap(), Store::new(root.join("b")).unwrap());
            let mut lib = Library::default();
            let look = PageStyle { template: Template::Grid, width: 842.0, height: 595.0, paper: [22, 23, 27, 255], ..Default::default() };
            let id = a.create(&mut lib, "Matematik ğüş", None, kind, look).unwrap();
            let mut book = a.open(&id).unwrap();
            book.pages[0].strokes = vec![stroke(pen(PenType::Brush, LineStyle::Solid, 7, 45), 20.0), stroke(Tip::Highlighter, 700.0)];
            let image = json!({ "type": "image", "asset": "a.png", "cx": 600.0, "cy": 90.0, "w": 200.0, "h": 100.0, "rot": 0.0 });
            book.pages[0].objects.push(picture(&image).unwrap());
            assert!(picture(&json!({ "type": "image", "asset": "a.png", "cx": 6, "cy": 9, "w": 2, "h": 1, "rot": 30 })).is_none());
            book.pages[0].dirty = true;
            if kind == Kind::Pages {
                std::fs::create_dir_all(&book.assets).unwrap();
                std::fs::write(book.assets.join("x.pdf"), b"pdf").unwrap();
                std::fs::create_dir_all(book.assets.with_file_name("android").join("pages")).unwrap();
                let note = format!(r#"{{"version":1,"elements":[{{"id":"t","type":"text","text":"a"}}]}}"#);
                std::fs::write(book.assets.with_file_name("android").join(format!("pages/{}.objects.json", book.pages[0].id)), note).unwrap();
                book.pages.push(Page { pdf: Some(PdfPage { asset: "x.pdf".into(), index: 3 }), bookmarked: true, ..Page::new(PageStyle { width: 400.0, height: 200.0, ..Default::default() }) });
            }
            a.save_notebook(&mut book).unwrap();
            let file = root.join("out.zip");
            std::fs::write(&file, export(&book, lib.notebook(&id).unwrap()).unwrap()).unwrap();

            let mut other = Library::default();
            let done = import(&b, &mut other, None, &file).unwrap();
            assert_eq!(done.made, [id.clone()]);
            let back = b.open(&id).unwrap();
            assert_eq!((other.notebooks[0].title.as_str(), back.kind, back.pages.len()), ("Matematik ğüş", kind, book.pages.len()));
            assert_eq!(done.hidden, kind == Kind::Pages);
            for (p, q) in book.pages.iter().zip(&back.pages) {
                assert_eq!(p.objects, q.objects);
                assert_eq!((p.style, p.bookmarked, &p.pdf, p.strokes.len()), (q.style, q.bookmarked, &q.pdf, q.strokes.len()));
                for (s, t) in p.strokes.iter().zip(&q.strokes) {
                    assert_eq!((s.tip, s.color, s.width, s.pts.len()), (t.tip, t.color, t.width, t.pts.len()));
                    assert!(s.pts.iter().zip(&t.pts).all(|(u, v)| (u.x - v.x).abs() < 0.01 && (u.pressure - v.pressure).abs() < 0.001 && (u.t - v.t).abs() < 0.6));
                }
            }
            assert_eq!(back.assets.join("x.pdf").exists(), kind == Kind::Pages);
            // The same again changes nothing; another version comes beside it.
            assert_eq!(import(&b, &mut other, None, &file).unwrap().same, 1);
            other.notebooks[0].modified += 1;
            import(&b, &mut other, None, &file).unwrap();
            assert_eq!(other.notebooks[1].title, "Matematik ğüş (from tablet)");
            // Cut off on the way: an error, not a crash.
            let bytes = std::fs::read(&file).unwrap();
            for n in (0..bytes.len()).step_by(37) {
                std::fs::write(&file, &bytes[..n]).unwrap();
                assert!(import(&b, &mut other, None, &file).is_err());
            }
            std::fs::remove_dir_all(&root).unwrap();
        }
    }

    /// Not a check: writes the zip of a notebook in OPENINK_DATA to OPENINK_OUT, to look at with other tools.
    #[test]
    #[ignore]
    fn make_android_zip() {
        let s = Store::new(std::env::var_os("OPENINK_DATA").unwrap().into()).unwrap();
        let lib = s.load::<Library>("library.json");
        let meta = lib.notebooks.iter().find(|n| n.title == "Demo").unwrap();
        std::fs::write(std::env::var_os("OPENINK_OUT").unwrap(), export(&s.open(&meta.id).unwrap(), meta).unwrap()).unwrap();
    }
}
