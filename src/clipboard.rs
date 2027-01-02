//! Pictures copied in other programs: a screenshot, a picture from the web, a picture file in Explorer.

use image::{DynamicImage, ImageDecoder, ImageReader, Limits, codecs::bmp::BmpDecoder, imageops::FilterType};
use std::io::{self, BufRead, Cursor, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::w;

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
/// Longest side of a stored picture, as in Openink.
const LARGEST: u32 = 2400;
/// Above this, a picture without see-through parts is stored as JPEG.
const PNG_LIMIT: usize = 1_500_000;

/// Changes whenever any program copies something.
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

fn png_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("PNG")) }
}

/// Runs `read` while the clipboard is open. Another program may hold it for a moment.
fn opened<T>(read: impl FnOnce() -> Option<T>) -> Option<T> {
    for _ in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            let out = read();
            let _ = unsafe { CloseClipboard() };
            return out;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    None
}

/// A format's bytes. The clipboard must be open.
fn bytes(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let from = GlobalLock(memory) as *const u8;
        if from.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(from, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Some(out)
    }
}

/// The first picture among copied files. The clipboard must be open.
fn file() -> Option<PathBuf> {
    unsafe {
        let drop = HDROP(GetClipboardData(CF_HDROP).ok()?.0);
        (0..DragQueryFileW(drop, u32::MAX, None)).find_map(|i| {
            let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
            let n = DragQueryFileW(drop, i, Some(&mut name)) as usize;
            let path = PathBuf::from(String::from_utf16_lossy(&name[..n]));
            let known = path.extension().is_some_and(|e| ["png", "jpg", "jpeg", "bmp"].iter().any(|k| e.eq_ignore_ascii_case(k)));
            known.then_some(path)
        })
    }
}

/// Whether there is a picture to paste. Cheap enough to ask in every frame.
pub fn has_picture() -> bool {
    static LAST: Mutex<Option<(u32, bool)>> = Mutex::new(None);
    let now = sequence();
    let mut last = LAST.lock().unwrap();
    if let Some((n, known)) = *last
        && n == now
    {
        return known;
    }
    let there = |f: u32| unsafe { IsClipboardFormatAvailable(f) }.is_ok();
    let found = there(png_format()) || there(CF_DIB) || there(CF_HDROP) && opened(file).is_some();
    *last = Some((now, found));
    found
}

pub fn picture() -> Option<DynamicImage> {
    enum Found {
        Png(Vec<u8>),
        File(PathBuf),
        Dib(Vec<u8>),
    }
    // Decoded after closing, so that other programs needn't wait.
    let found = opened(|| {
        let png = bytes(png_format()).filter(|b| b.starts_with(b"\x89PNG")).map(Found::Png);
        png.or_else(|| file().map(Found::File)).or_else(|| bytes(CF_DIB).map(Found::Dib))
    })?;
    match found {
        Found::Png(b) => decode(ImageReader::new(Cursor::new(b))),
        Found::File(f) => decode(ImageReader::open(f).ok()?),
        Found::Dib(b) => dib(b),
    }
}

fn limits() -> Limits {
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(20_000), Some(20_000), Some(512 << 20));
    l
}

/// Upright, whichever way the phone was held.
fn decode<R: BufRead + Seek>(reader: ImageReader<R>) -> Option<DynamicImage> {
    let mut reader = reader.with_guessed_format().ok()?;
    reader.limits(limits());
    let mut decoder = reader.into_decoder().ok()?;
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(o) = turned {
        picture.apply_orientation(o);
    }
    Some(picture)
}

/// Windows' own bitmap: a BMP file without its first header.
fn dib(b: Vec<u8>) -> Option<DynamicImage> {
    let mut decoder = BmpDecoder::new_without_file_header(Cursor::new(b)).ok()?;
    decoder.set_limits(limits()).ok()?;
    let picture = DynamicImage::from_decoder(decoder).ok()?;
    // Many programs leave the fourth byte empty, which would make the whole picture see-through.
    let empty = picture.color().has_alpha() && picture.to_rgba8().pixels().all(|p| p[3] == 0);
    Some(if empty { DynamicImage::ImageRgb8(picture.to_rgb8()) } else { picture })
}

/// Stores a picture among a notebook's files. Gives its name there and its size in pixels.
pub fn save(picture: DynamicImage, assets: &Path) -> io::Result<(String, [u32; 2])> {
    let size = [picture.width(), picture.height()];
    let picture = if size[0].max(size[1]) > LARGEST { picture.resize(LARGEST, LARGEST, FilterType::Triangle) } else { picture };
    let clear = picture.color().has_alpha() && picture.to_rgba8().pixels().any(|p| p[3] < 255);
    let picture = if clear { DynamicImage::ImageRgba8(picture.to_rgba8()) } else { DynamicImage::ImageRgb8(picture.to_rgb8()) };
    let mut out = vec![];
    picture.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(io::Error::other)?;
    let mut ext = "png";
    if out.len() > PNG_LIMIT && !clear {
        out.clear();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&picture).map_err(io::Error::other)?;
        ext = "jpg";
    }
    let name = format!("{}.{ext}", crate::model::new_id());
    std::fs::create_dir_all(assets)?;
    crate::export::write_file(&assets.join(&name), &out)?;
    Ok((name, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Windows puts on the clipboard for a screenshot: 32 bits, rows from the bottom up.
    #[test]
    fn a_windows_bitmap_is_read_and_isnt_see_through() {
        let mut b: Vec<u8> = [40u32, 2, 2, 1 | 32 << 16, 0, 16, 0, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        for bgr in [[0, 0, 255], [0, 255, 0], [255, 0, 0], [9, 9, 9]] {
            b.extend([bgr[0], bgr[1], bgr[2], 0]);
        }
        let p = dib(b).unwrap().to_rgba8();
        assert_eq!((p.get_pixel(0, 0).0, p.get_pixel(0, 1).0), ([0, 0, 255, 255], [255, 0, 0, 255]));
        assert!(dib(vec![40, 0, 0]).is_none());
    }

    #[test]
    fn stored_pictures_are_not_huge() {
        let dir = std::env::temp_dir().join(format!("openink-test-clip-{}", crate::model::new_id()));
        let noise = image::RgbImage::from_fn(3000, 1000, |x, y| image::Rgb([(x * 7919 + y * 104_729) as u8, (x * y) as u8, (x ^ y) as u8]));
        let (name, size) = save(DynamicImage::ImageRgb8(noise), &dir).unwrap();
        assert!(name.ends_with(".jpg") && size == [3000, 1000]);
        assert_eq!(image::image_dimensions(dir.join(name)).unwrap(), (2400, 800));
        let clear = image::RgbaImage::from_pixel(5, 5, image::Rgba([1, 2, 3, 0]));
        assert!(save(DynamicImage::ImageRgba8(clear), &dir).unwrap().0.ends_with(".png"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
