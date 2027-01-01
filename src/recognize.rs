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
    read(strokes, tr, None)
}

/// Re-run on the original ink only when the user asks to correct a word.
/// Never substitute a dictionary guess for the engine's first choice.
pub fn alternatives(strokes: &[Arc<Stroke>], tr: bool) -> Result<Vec<String>> {
    let mut choices = Vec::new();
    let words = read(strokes, tr, Some(&mut choices))?;
    // A candidate for just one fragment would discard the other fragments.
    if words.len() != 1 { choices.clear(); }
    Ok(choices)
}

fn read(strokes: &[Arc<Stroke>], tr: bool, mut choices: Option<&mut Vec<String>>) -> Result<Words> {
    // Use page-independent coordinates. Dot strokes must not set the scale
    // for the letters, and crossing back to dot an i must not yield negatives.
    let mut heights = Vec::new();
    let (mut x, mut y) = (f32::INFINITY, f32::INFINITY);
    for stroke in strokes {
        let mut top = f32::INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        for p in &stroke.pts {
            x = x.min(p.x);
            y = y.min(p.y);
            top = top.min(p.y);
            bottom = bottom.max(p.y);
        }
        if bottom > top + 0.1 { heights.push(bottom - top); }
    }
    if heights.is_empty() { return Ok(Vec::new()); }
    heights.sort_unstable_by(f32::total_cmp);
    let scale = (100. / heights[heights.len() * 3 / 4]).clamp(0.25, 16.);
    let engine = engine(tr)?;
    let container = InkStrokeContainer::new()?;
    let builder = InkStrokeBuilder::new()?;
    let mut by_id = std::collections::HashMap::new();
    for stroke in strokes.iter().filter(|s| !s.pts.is_empty()) {
        let mut v: Vec<_> = stroke
            .pts
            .iter()
            .map(|p| Point {
                X: 200. + (p.x - x) * scale,
                Y: 200. + (p.y - y) * scale,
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
            let text = candidates.GetAt(0)?.to_string_lossy().trim().to_owned();
            let mut ink = vec![];
            for part in item.GetStrokes()? {
                if let Some(stroke) = by_id.remove(&part.Id()?) {
                    ink.push(stroke);
                }
            }
            if !ink.is_empty() && !text.trim().is_empty() {
                if let Some(list) = choices.as_deref_mut() {
                    for i in 0..candidates.Size()?.min(6) {
                        let value = candidates.GetAt(i)?.to_string_lossy().trim().to_owned();
                        if value.chars().any(char::is_alphanumeric) && !list.contains(&value) {
                            list.push(value);
                        }
                    }
                }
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
fn rounded_and_dotted_words() {
    use crate::ink::{Pt, Tip, PenType, LineStyle};
    let tip = Tip::Pen {kind:PenType::Ballpoint, line:LineStyle::Solid, pressure:0, nib:45};
    for (tr, expected) in [(true,"GÖL"),(false,"HELLO")] {
        if engine(tr).is_err() { continue; }
        let mut ink = Vec::new();
        let mut add = |x: f32, pts: &[(f32,f32)]| {
            let mut samples = vec![];
            for p in pts.windows(2) {
                for i in 0..=8 {
                    let t = i as f32 / 8.;
                    samples.push(Pt { x: x+p[0].0+(p[1].0-p[0].0)*t, y: p[0].1+(p[1].1-p[0].1)*t,
                        pressure:0.5, t:samples.len() as f32*4. });
                }
            }
            ink.push(Arc::new(Stroke::new(tip,[0,0,0,255],2.,samples)));
        };
        let oval: Vec<_> = (0..=32).map(|i| {
            let a = i as f32*std::f32::consts::TAU/32.;
            (17.-17.*a.sin(),25.-25.*a.cos())
        }).collect();
        let l = [(0.,0.),(0.,50.),(29.,50.)];
        if tr {
            add(0., &[(33.,6.),(24.,0.),(12.,1.),(3.,10.),(0.,25.),(3.,41.),(12.,49.),(26.,50.),(34.,44.),(34.,26.),(19.,26.)]);
            add(46., &oval);
            add(54., &[(0.,-11.),(0.,-8.)]);
            add(71., &[(0.,-11.),(0.,-8.)]);
            add(92., &l);
        } else {
            add(0., &[(0.,0.),(0.,50.)]);
            add(0., &[(0.,24.),(30.,24.)]);
            add(30., &[(0.,0.),(0.,50.)]);
            add(42., &l);
            add(42., &[(0.,0.),(30.,0.)]);
            add(42., &[(0.,24.),(26.,24.)]);
            add(84., &l);
            add(124., &l);
            add(164., &oval);
        }
        let result = std::thread::spawn(move || handwriting(&ink,tr)).join().unwrap().unwrap();
        let text = result.iter().map(|w|w.0.as_str()).collect::<String>();
        println!("TR={tr} {expected} => {text}");
        assert_eq!(text.to_uppercase(), expected);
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
            assert_eq!(value.iter().map(|w| w.0.as_str()).collect::<String>().to_uppercase(), "REHBER");
            let tiny: Vec<_> = strokes.iter().map(|s| Arc::new(Stroke::new(s.tip, s.color, s.width,
                s.pts.iter().map(|p| Pt { x: p.x*0.2-900., y: p.y*0.2+300., ..*p }).collect()))).collect();
            let choices = std::thread::spawn(move || alternatives(&tiny, tr)).join().unwrap().unwrap();
            assert_eq!(choices.first().map(String::as_str), Some("REHBER"));
            crate::canvas::Canvas::check_recognized_eraser(strokes,value);
        }
    }
    if let Ok(c) = InkRecognizerContainer::new() {
        for r in c.GetRecognizers().unwrap() {
            println!("{:?}", r.Name());
        }
    }
}
