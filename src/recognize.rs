//! Local Windows recognizers. No handwriting or page data leaves the machine.
use crate::ink::Stroke;
use std::sync::Arc;
use windows::{Foundation::Point, UI::Input::Inking::*, core::Result};
use windows_collections::IIterable;

fn engine(tr: bool) -> Result<InkRecognizerContainer> {
    let engine = InkRecognizerContainer::new()?;
    let names = if tr {
        ["turkish", "türk", "tr-tr"]
    } else {
        ["english", "ingilizce", "en-us"]
    };
    for rec in engine.GetRecognizers()? {
        let name = rec.Name()?.to_string_lossy().to_lowercase().replace('\u{307}', "");
        if names.iter().any(|s| name.contains(s)) {
            engine.SetDefaultRecognizer(&rec)?;
            return Ok(engine);
        }
    }
    Err(windows::core::Error::from(windows::core::HRESULT(0x80070490u32 as i32)))
}

pub type Words = Vec<(String, Vec<Arc<Stroke>>)>;

pub fn handwriting(strokes: &[Arc<Stroke>], tr: bool) -> Result<Words> {
    let engine = engine(tr)?;
    let container = InkStrokeContainer::new()?;
    let builder = InkStrokeBuilder::new()?;
    let x = strokes[0].pts[0].x;
    let y = strokes[0].pts[0].y;
    let mut by_id = std::collections::HashMap::new();
    for stroke in strokes {
        let mut v: Vec<_> = stroke
            .pts
            .iter()
            .map(|p| Point {
                X: 200. + (p.x - x) * 2.,
                Y: 200. + (p.y - y) * 2.,
            })
            .collect();
        if v.len() == 1 {
            v.push(v[0]);
            v[1].X += 0.1;
        }
        let points: IIterable<Point> = v.into();
        let input = builder.CreateStroke(&points)?;
        container.AddStroke(&input)?;
        by_id.insert(input.Id()?, stroke.clone());
    }
    let mut words = vec![];
    for item in engine.RecognizeAsync(&container, InkRecognitionTarget::All)?.join()? {
        let candidates = item.GetTextCandidates()?;
        if candidates.Size()? > 0 {
            let text = candidates.GetAt(0)?.to_string_lossy();
            let mut ink = vec![];
            for part in item.GetStrokes()? {
                if let Some(stroke) = by_id.remove(&part.Id()?) {
                    ink.push(stroke);
                }
            }
            if !ink.is_empty() && !text.trim().is_empty() {
                words.push((text,ink));
            }
        }
    }
    Ok(words)
}

pub fn ocr(image: eframe::egui::ColorImage, tr: bool) -> Result<String> {
    use windows::{
        Globalization::Language,
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Storage::Streams::DataWriter,
    };
    let lang = Language::CreateLanguage(&if tr { "tr-TR" } else { "en-US" }.into())?;
    let engine = OcrEngine::TryCreateFromLanguage(&lang)?;
    let writer = DataWriter::new()?;
    let mut bytes = Vec::with_capacity(image.pixels().len() * 4);
    for pixel in image.pixels() {
        bytes.extend([pixel.b(), pixel.g(), pixel.r(), 255]);
    }
    writer.WriteBytes(&bytes)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        image.resolution()[0] as i32,
        image.resolution()[1] as i32,
    )?;
    Ok(engine.RecognizeAsync(&bitmap)?.join()?.Text()?.to_string_lossy())
}

#[test]
#[ignore]
fn screenshot_ocr() {
    let path = std::path::PathBuf::from(std::env::var_os("OPENINK_OCR_TEST").unwrap());
    for tr in [true, false] {
        let img = crate::pdf::region(&path, 0, [1600., 1000.], [541., 110., 220., 63.]).unwrap();
        let value = ocr(img, tr);
        println!("OCR {tr}: {value:?}");
    }
}

#[test]
fn installed_languages() {
    for tr in [false, true] {
        println!("TR={tr} handwriting engine {:?}", engine(tr).is_ok());
        if engine(tr).is_ok() {
            use crate::ink::*;
            let tip = Tip::Pen {
                kind: PenType::Ballpoint,
                line: LineStyle::Solid,
                pressure: 0,
                nib: 45,
            };
            let letters: &[&[(i32, i32)]] = &[
                &[(0, 0), (0, 50)],
                &[(0, 0), (21, 0), (28, 5), (28, 17), (22, 24), (1, 24), (30, 50)],
                &[(40, 0), (40, 50), (70, 50)],
                &[(40, 0), (70, 0)],
                &[(40, 24), (65, 24)],
                &[(80, 0), (80, 50)],
                &[(80, 25), (110, 25)],
                &[(110, 0), (110, 50)],
                &[(120, 0), (120, 50)],
                &[
                    (120, 0),
                    (141, 0),
                    (148, 6),
                    (148, 17),
                    (140, 24),
                    (120, 24),
                    (140, 24),
                    (150, 31),
                    (150, 43),
                    (143, 50),
                    (120, 50),
                ],
                &[(160, 0), (160, 50), (190, 50)],
                &[(160, 0), (190, 0)],
                &[(160, 24), (185, 24)],
                &[(200, 0), (200, 50)],
                &[(200, 0), (221, 0), (228, 5), (228, 17), (222, 24), (201, 24), (230, 50)],
            ];
            let strokes: Vec<_> = letters
                .iter()
                .map(|line| {
                    let mut pts = vec![];
                    for w in line.windows(2) {
                        for j in 0..=10 {
                            let coord = |u: i32, v: i32| u as f32 + (v - u) as f32 * j as f32 / 10.;
                            pts.push(Pt {
                                x: coord(w[0].0, w[1].0),
                                y: coord(w[0].1, w[1].1),
                                t: pts.len() as f32 * 5.,
                                pressure: 0.5,
                            });
                        }
                    }
                    Arc::new(Stroke::new(tip, [0; 4], 2., pts))
                })
                .collect();
            let samples=strokes.clone();
            let value = std::thread::spawn(move || handwriting(&samples, tr)).join().unwrap().unwrap();
            println!("TR={tr} test REHBER: {:?}", value.iter().map(|w| &w.0).collect::<Vec<_>>());
            assert!(!value.is_empty());
            crate::canvas::Canvas::check_recognized_eraser(strokes,value);
        }
    }
    if let Ok(c) = InkRecognizerContainer::new() {
        for r in c.GetRecognizers().unwrap() {
            println!("{:?}", r.Name());
        }
    }
}
