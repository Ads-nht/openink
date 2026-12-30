//! PDF pages as pictures, made by Windows' own PDF reader (Windows.Data.Pdf) on a worker thread.
//!
//! Every page gets a picture as wide as it is on screen, up to `LARGEST`. Zoomed in further, the
//! visible part is drawn once more at full sharpness as soon as the view rests.

use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Vec2, pos2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::core::HSTRING;

/// Picture widths in pixels; the smallest one that is wide enough is used.
const WIDTHS: [u32; 4] = [256, 768, 1536, LARGEST];
const LARGEST: u32 = 2560;
/// Windows measures pages in 1/96 inch, we in 1/72.
const POINTS: f32 = 0.75;

pub(crate) fn is_picture(file:&Path)->bool {matches!(file.extension().and_then(|s|s.to_str()),Some("png"|"jpg"|"jpeg"))}
fn load_picture(path:&Path)->image::ImageResult<image::DynamicImage>{
    let mut reader=image::ImageReader::open(path)?;
    let mut limits=image::Limits::default();
    limits.max_image_width=Some(16384);limits.max_image_height=Some(16384);limits.max_alloc=Some(256*1024*1024);
    reader.limits(limits);
    reader.decode()
}
fn open(path: &Path) -> windows::core::Result<PdfDocument> {
    #[cfg(test)]
    crate::quick_exit::install();
    // Windows wants a full path with backslashes here.
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    PdfDocument::LoadFromFileAsync(&file)?.join()
}

/// Width and height of every page, in points. Err: a message for the user.
pub fn page_sizes(path: &Path) -> Result<Vec<[f32; 2]>, String> {
    if is_picture(path){
        let img=load_picture(path).map_err(|e|e.to_string())?;
        let k=800./img.width().max(img.height()) as f32;
        return Ok(vec![[img.width() as f32*k,img.height() as f32*k]]);
    }
    const WRONG_PASSWORD: i32 = 0x8007052Bu32 as i32;
    let read = || {
        let pdf = open(path)?;
        (0..pdf.PageCount()?)
            .map(|i| {
                let size = pdf.GetPage(i)?.Size()?;
                Ok([size.Width * POINTS, size.Height * POINTS])
            })
            .collect::<windows::core::Result<Vec<_>>>()
    };
    match read() {
        Ok(pages) if pages.is_empty() => Err("The PDF has no pages.".into()),
        Ok(pages) => Ok(pages),
        Err(e) if e.code().0 == WRONG_PASSWORD => Err("The PDF is protected with a password.".into()),
        Err(e) => Err(format!("The PDF couldn't be read: {}", e.message())),
    }
}

/// One page as a picture `width` pixels wide, for exports. Call off the UI thread.
pub fn render_page(path: &Path, page: u32, width: u32) -> Result<ColorImage, String> {
    if is_picture(path) {
        let img=load_picture(path).map_err(|e| e.to_string())?;
        let h=(width as f64*img.height() as f64/img.width() as f64).round().clamp(1.,8192.) as u32;
        let rgba=img.resize_exact(width.clamp(1,8192),h,image::imageops::FilterType::Triangle).to_rgba8();
        return Ok(ColorImage::from_rgba_unmultiplied([rgba.width() as usize,h as usize],rgba.as_raw()));
    }
    let wrong = |e: &dyn std::fmt::Display| format!("PDF page {} couldn't be drawn: {e}", page + 1);
    let pdf = open(path).map_err(|e| wrong(&e))?;
    render(&pdf, page, width, None).map_err(|e| wrong(&e))
}

/// `part`: x, y, width, height in points; None for the whole page.
fn render(pdf: &PdfDocument, page: u32, width: u32, part: Option<[f32; 4]>) -> Result<ColorImage, Box<dyn std::error::Error>> {
    let page = pdf.GetPage(page)?;
    let options = PdfPageRenderOptions::new()?;
    if let Some([x, y, w, h]) = part {
        options.SetSourceRect(windows::Foundation::Rect { X: x / POINTS, Y: y / POINTS, Width: w / POINTS, Height: h / POINTS })?;
        options.SetDestinationHeight((width as f32 * h / w).round().max(1.0) as u32)?;
    }
    options.SetDestinationWidth(width)?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?.join()?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    decode_png(&bytes)
}

/// Render just the selected region for local OCR and shape analysis.
pub fn region(file:&Path,page:u32,size:[f32;2],rect:[f32;4])->Option<ColorImage>{
    let [x,y,w,h]=rect;
    if w<=0. || h<=0. {return None}
    if is_picture(file){
        let img=load_picture(file).ok()?;
        let k=img.width() as f32/size[0];
        let l=(x*k).max(0.) as u32;
        let t=(y*k).max(0.) as u32;
        if l>=img.width()||t>=img.height(){return None}
        let crop=img.crop_imm(l,t,((w*k).ceil() as u32).clamp(1,img.width()-l),((h*k).ceil() as u32).clamp(1,img.height()-t));
        let img=crop.thumbnail(2048,2048).to_rgba8();
        return Some(ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()))
    }
    let width=(w*(2048./w.max(h)).min(4.)).round().max(1.) as u32;
    render(&open(file).ok()?,page,width,Some(rect)).ok()
}

fn decode_png(bytes: &[u8]) -> Result<ColorImage, Box<dyn std::error::Error>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut data)?;
    let size = [info.width as usize, info.height as usize];
    match info.color_type {
        png::ColorType::Rgba => Ok(ColorImage::from_rgba_unmultiplied(size, &data[..info.buffer_size()])),
        other => Err(format!("unexpected picture type {other:?}").into()),
    }
}

#[derive(Clone, PartialEq)]
struct Job {
    file: PathBuf,
    page: u32,
    width: u32,
    part: Option<[f32; 4]>,
}

struct Picture {
    /// None: being made, or it failed.
    texture: Option<TextureHandle>,
    used: Instant,
}

struct Detail {
    job: Job,
    texture: Option<TextureHandle>,
}

type Key = (PathBuf, u32, u32);

pub struct Pdfs {
    /// None once stopped.
    jobs: Option<mpsc::Sender<Job>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    done: mpsc::Receiver<(Job, Option<TextureHandle>)>,
    pictures: HashMap<Key, Picture>,
    /// The sharp part of each page that is zoomed in.
    details: HashMap<(PathBuf, u32), Detail>,
}

impl Pdfs {
    pub fn new(ctx: egui::Context) -> Pdfs {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (report, done) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut open_files: Vec<(PathBuf, PdfDocument)> = vec![];
            let mut waiting: Vec<Job> = vec![];
            while !stopped.load(Ordering::Relaxed) {
                if waiting.is_empty() {
                    let Ok(job) = inbox.recv() else { return };
                    waiting.push(job);
                }
                waiting.extend(inbox.try_iter());
                // The newest first: that's what is on screen now.
                let job = waiting.pop().unwrap();
                if is_picture(&job.file){
                    let tex=load_picture(&job.file).ok().map(|img|{
                        let img=img.thumbnail(job.width,4096).to_rgba8();
                        let pixels=ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw());
                        ctx.load_texture("image",pixels,TextureOptions::LINEAR)
                    });
                    if report.send((job,tex)).is_err(){return}
                    ctx.request_repaint();
                    continue;
                }
                let at = open_files.iter().position(|(f, _)| *f == job.file);
                let entry = match at {
                    Some(i) => Some(open_files.remove(i)),
                    None => open(&job.file).ok().map(|d| (job.file.clone(), d)),
                };
                let mut texture = None;
                if let Some((file, pdf)) = entry {
                    match render(&pdf, job.page, job.width, job.part) {
                        Ok(image) => texture = Some(ctx.load_texture("pdf", image, TextureOptions::LINEAR)),
                        Err(e) => eprintln!("PDF page {}: {e}", job.page + 1),
                    }
                    open_files.insert(0, (file, pdf));
                    open_files.truncate(4);
                }
                if report.send((job, texture)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Pdfs { jobs: Some(jobs), stop, thread: Some(thread), done, pictures: HashMap::new(), details: HashMap::new() }
    }

    /// Lets the picture being made finish and closes the files.
    pub fn finish(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    fn ask(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
    }

    /// Takes in finished pictures and drops ones not seen for a while. Once per frame.
    pub fn tick(&mut self) {
        for (job, texture) in self.done.try_iter() {
            if job.part.is_some() {
                if let Some(d) = self.details.get_mut(&(job.file.clone(), job.page)).filter(|d| d.job == job) {
                    d.texture = texture;
                }
            } else if let Some(p) = self.pictures.get_mut(&(job.file, job.page, job.width)) {
                p.texture = texture;
            }
        }
        // Small ones stay longer, so scrolling back never shows an empty page.
        self.pictures.retain(|k, p| p.used.elapsed() < Duration::from_secs(if k.2 <= WIDTHS[0] { 300 } else { 10 }));
    }

    /// Draws a page into `rect`. `size`: the page in points. `resting`: the view isn't moving.
    pub fn paint(&mut self, painter: &egui::Painter, rect: Rect, size: [f32; 2], file: &Path, page: u32, resting: bool) {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let needed = rect.width() * painter.ctx().pixels_per_point();
        let width = WIDTHS.into_iter().find(|w| *w as f32 >= needed).unwrap_or(LARGEST);
        for w in [WIDTHS[0], width] {
            let key = (file.to_owned(), page, w);
            if !self.pictures.contains_key(&key) {
                self.ask(Job { file: file.to_owned(), page, width: w, part: None });
            }
            self.pictures.entry(key).or_insert(Picture { texture: None, used: Instant::now() }).used = Instant::now();
        }
        // Until the right one is ready, the widest there is.
        let best = WIDTHS.iter().rev().filter(|w| **w <= width).find_map(|w| self.pictures.get(&(file.to_owned(), page, *w))?.texture.as_ref());
        if let Some(t) = best {
            painter.image(t.id(), rect, whole, Color32::WHITE);
        }

        let key = (file.to_owned(), page);
        if is_picture(file) || needed <= LARGEST as f32 * 1.05 {
            self.details.remove(&key);
            return;
        }
        let seen = rect.intersect(painter.clip_rect());
        if !seen.is_positive() {
            return;
        }
        let k = size[0] / rect.width();
        let at = (seen.min - rect.min) * k;
        let part = [at.x, at.y, seen.width() * k, seen.height() * k];
        let job = Job { file: file.to_owned(), page, width: (seen.width() * painter.ctx().pixels_per_point()).round() as u32, part: Some(part) };
        if resting && self.details.get(&key).is_none_or(|d| d.job != job) {
            self.ask(job.clone());
            self.details.insert(key.clone(), Detail { job, texture: None });
        }
        if let Some(Detail { job: Job { part: Some([x, y, w, h]), .. }, texture: Some(t) }) = self.details.get(&key) {
            let r = Rect::from_min_size(rect.min + Vec2::new(*x, *y) / k, Vec2::new(*w, *h) / k);
            painter.image(t.id(), r, whole, Color32::WHITE);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A small PDF: one page per size, each with a black square of 100 points at its lower left.
    pub fn sample(sizes: &[[u32; 2]]) -> Vec<u8> {
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut places = vec![];
        let mut add = |out: &mut Vec<u8>, body: String| {
            places.push(out.len());
            out.extend(format!("{} 0 obj\n{body}\nendobj\n", places.len()).bytes());
        };
        let kids: String = (0..sizes.len()).map(|i| format!("{} 0 R ", 4 + i)).collect();
        add(&mut out, "<</Type/Catalog/Pages 2 0 R>>".into());
        add(&mut out, format!("<</Type/Pages/Kids[{kids}]/Count {}>>", sizes.len()));
        let drawing = "0 0 0 rg 0 0 100 100 re f";
        add(&mut out, format!("<</Length {}>>\nstream\n{drawing}\nendstream", drawing.len()));
        for [w, h] in sizes {
            add(&mut out, format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {w} {h}]/Contents 3 0 R/Resources<<>>>>"));
        }
        let start = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1).bytes());
        for p in &places {
            out.extend(format!("{p:010} 00000 n \n").bytes());
        }
        out.extend(format!("trailer<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF", places.len() + 1).bytes());
        out
    }

    #[test]
    fn windows_reads_and_draws_a_pdf() {
        let path = std::env::temp_dir().join(format!("openink-{}.pdf", crate::model::new_id()));
        std::fs::write(&path, sample(&[[595, 842], [400, 200]])).unwrap();
        let slashes = PathBuf::from(path.to_string_lossy().replace('\\', "/"));
        let sizes = page_sizes(&slashes).unwrap();
        assert_eq!(sizes.len(), 2);
        assert!((sizes[0][0] - 595.0).abs() < 1.0 && (sizes[1][1] - 200.0).abs() < 1.0);

        let pdf = open(&path).unwrap();
        let image = render(&pdf, 1, 800, None).unwrap();
        assert_eq!(image.resolution(), [800, 400]);
        let at = |i: &ColorImage, x: usize, y: usize| i.pixels()[y * i.resolution()[0] + x];
        assert_eq!(at(&image, 50, 350), Color32::BLACK);
        assert_eq!(at(&image, 600, 50), Color32::WHITE);
        // Only the lower left quarter: now the square fills its left half.
        let part = render(&pdf, 1, 800, Some([0.0, 100.0, 200.0, 100.0])).unwrap();
        assert_eq!(part.resolution(), [800, 400]);
        assert_eq!(at(&part, 380, 20), Color32::BLACK);
        assert_eq!(at(&part, 420, 20), Color32::WHITE);
        drop(pdf);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn something_else_is_not_a_pdf() {
        let path = std::env::temp_dir().join(format!("openink-{}.pdf", crate::model::new_id()));
        std::fs::write(&path, b"hello").unwrap();
        assert!(page_sizes(&path).is_err());
        let _ = std::fs::remove_file(path);
    }
}
