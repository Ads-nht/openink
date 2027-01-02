//! Exports are read back with Windows' PDF reader and compared pixel by pixel.

use super::*;
use crate::ink::{HIGHLIGHTER_ALPHA, LineStyle, PenType, Pt, Tip};
use crate::model::{Page, Template, new_id};
use lopdf::{Document, Object, Stream, dictionary};

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
/// Yellow at 0x60 over white.
const MARKED: [u8; 3] = [255, 236, 159];

fn dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("openink-export-{}", new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn line(tip: Tip, color: Rgba, width: f32, points: &[(f32, f32)]) -> Arc<Stroke> {
    // Samples close together, as from a pen, so the smoothing doesn't cut the corners short.
    let mut dense = vec![points[0]];
    for w in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        dense.extend((1..=40).map(|k| (x0 + (x1 - x0) * k as f32 / 40.0, y0 + (y1 - y0) * k as f32 / 40.0)));
    }
    let pts = dense.iter().enumerate().map(|(i, &(x, y))| Pt { x, y, pressure: 0.5, t: i as f32 * 8.0 }).collect();
    Arc::new(Stroke::new(tip, color, width, pts))
}

fn pen(color: Rgba, width: f32, points: &[(f32, f32)]) -> Arc<Stroke> {
    line(Tip::Pen { kind: PenType::Ballpoint, line: LineStyle::Solid, pressure: 0, nib: 0 }, color, width, points)
}

fn marker(points: &[(f32, f32)]) -> Arc<Stroke> {
    line(Tip::Highlighter, [255, 204, 0, HIGHLIGHTER_ALPHA], 20.0, points)
}

fn page(style: PageStyle, strokes: Vec<Arc<Stroke>>) -> Page {
    Page { strokes, ..Page::new(style) }
}

fn all(book: &Notebook) -> Vec<usize> {
    (0..book.pages.len()).collect()
}

/// A picture that can be asked for the colour at a place given in points.
struct Shown {
    size: [usize; 2],
    pixels: Vec<[u8; 4]>,
    scale: f32,
}

impl Shown {
    /// A page of a PDF, two pixels per point.
    fn pdf(path: &Path, index: u32, width: f32) -> Shown {
        let image = crate::pdf::render_page(path, index, (width * 2.0).round() as u32).unwrap();
        Shown { size: image.resolution(), pixels: image.pixels().iter().map(|p| p.to_array()).collect(), scale: 2.0 }
    }

    fn png(bytes: &[u8]) -> Shown {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        let pixels = data.chunks_exact(4).map(|p| p.try_into().unwrap()).collect();
        Shown { size: [info.width as usize, info.height as usize], pixels, scale: 2.0 }
    }

    fn rgba(&self, x: f32, y: f32) -> [u8; 4] {
        self.pixels[(y * self.scale) as usize * self.size[0] + (x * self.scale) as usize]
    }

    #[track_caller]
    fn is(&self, x: f32, y: f32, want: [u8; 3]) {
        let got = self.rgba(x, y);
        let near = got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 3);
        assert!(near && got[3] == 255, "at {x} {y}: {got:?}, wanted {want:?}");
    }
}

#[test]
fn page_numbers_as_typed() {
    assert_eq!(parse_pages("1-3, 5", 6), Some(vec![1, 2, 3, 5]));
    assert_eq!(parse_pages(" 5 – 3 ; 4,1", 6), Some(vec![1, 3, 4, 5]));
    for wrong in ["", " , ", "0", "7", "1-9", "a", "1-2-3", "-2", "+2", "2.5", "1234567"] {
        assert_eq!(parse_pages(wrong, 6), None, "{wrong:?}");
    }
}

#[test]
fn titles_become_file_names() {
    assert_eq!(file_stem("Maths: 1/2?"), "Maths_ 1_2_");
    assert_eq!(file_stem("  ... "), "Notebook");
    assert_eq!(file_stem("con"), "con_");
    assert_eq!(file_stem(&"ş".repeat(100)).chars().count(), 80);
}

#[test]
fn paper_patterns_keep_their_margins() {
    let a4 = Bounds { x0: 0.0, y0: 0.0, x1: 595.0, y1: 842.0 };
    let ruled = paper_marks(&PageStyle { template: Template::Ruled, ..Default::default() }, a4, false);
    assert!(matches!(ruled[0].shape, crate::templates::Shape::Line([0.0, 72.0], [595.0, 72.0])));
    assert!(ruled.iter().all(|m| matches!(m.shape, crate::templates::Shape::Line(from, _) if from[1] < 818.0)));
    let around = Bounds { x0: -40.0, y0: -40.0, x1: 40.0, y1: 40.0 };
    let dots = paper_marks(&PageStyle { template: Template::Dotted, ..Default::default() }, around, true);
    assert_eq!(dots.len(), 25);
    assert!(paper_marks(&PageStyle::default(), a4, false).is_empty());
}

/// Page 0: ruled, a black line with the highlighter across it and over itself. Page 1: dark paper.
fn notebook() -> Notebook {
    let ruled = PageStyle { template: Template::Ruled, width: 300.0, height: 400.0, ..Default::default() };
    let charcoal = PageStyle { paper: [0x2B, 0x2D, 0x31, 255], width: 400.0, height: 300.0, ..Default::default() };
    let white = [240, 240, 240, 255];
    Notebook {
        pages: vec![
            page(
                ruled,
                vec![
                    pen([0, 0, 0, 255], 6.0, &[(40.0, 200.0), (260.0, 200.0)]),
                    pen([220, 30, 30, 255], 12.0, &[(60.0, 320.0)]),
                    // Drawn after the pen, shown under it; goes there and back on itself.
                    marker(&[(30.0, 200.0), (200.0, 200.0), (100.0, 200.0)]),
                ],
            ),
            page(charcoal, vec![pen(white, 6.0, &[(40.0, 100.0), (260.0, 100.0)]), marker(&[(30.0, 108.0), (200.0, 108.0)])]),
        ],
        ..Default::default()
    }
}

fn exported(book: &Notebook, pages: &[usize], background: bool, dir: &Path) -> PathBuf {
    let bytes = pdf(book, pages, background, &mut |_| true).unwrap();
    let path = dir.join(format!("{}.pdf", new_id()));
    write_file(&path, &bytes).unwrap();
    path
}

#[test]
fn ink_and_paper_come_out_of_the_pdf() {
    let dir = dir();
    let book = notebook();
    let path = exported(&book, &all(&book), true, &dir);
    let sizes = crate::pdf::page_sizes(&path).unwrap();
    assert!((sizes[0][0] - 300.0).abs() < 1.0 && (sizes[1][1] - 300.0).abs() < 1.0, "{sizes:?}");

    let first = Shown::pdf(&path, 0, 300.0);
    first.is(230.0, 200.0, BLACK);
    first.is(150.0, 200.0, BLACK);
    first.is(150.0, 207.0, MARKED);
    // Passed over twice, no darker; the round end reaches past the line's.
    first.is(50.0, 193.0, MARKED);
    first.is(23.0, 200.0, MARKED);
    first.is(60.0, 320.0, [220, 30, 30]);
    first.is(150.0, 60.0, WHITE);
    let ruled = first.rgba(150.0, 96.0);
    assert!(ruled[2] > ruled[0] && ruled[0] < 250, "the paper's line is missing: {ruled:?}");

    let dark = Shown::pdf(&path, 1, 400.0);
    dark.is(10.0, 10.0, [0x2B, 0x2D, 0x31]);
    dark.is(250.0, 100.0, [240, 240, 240]);
    let lit = dark.rgba(150.0, 115.0);
    assert!(lit[0] > 110 && lit[2] < 70, "the highlighter lightens dark paper: {lit:?}");

    // Without the paper: plain white, the ink stays.
    let bare = exported(&book, &[1, 0], false, &dir);
    let second = Shown::pdf(&bare, 0, 400.0);
    second.is(10.0, 10.0, WHITE);
    let plain = Shown::pdf(&bare, 1, 300.0);
    plain.is(150.0, 96.0, WHITE);
    plain.is(230.0, 200.0, BLACK);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ink_and_paper_come_out_of_the_png() {
    let book = notebook();
    let first = Shown::png(&png(&book, 0, true).unwrap());
    assert_eq!(first.size, [600, 800]);
    first.is(150.0, 200.0, BLACK);
    first.is(150.0, 207.0, MARKED);
    first.is(50.0, 193.0, MARKED);
    first.is(60.0, 320.0, [220, 30, 30]);
    first.is(150.0, 60.0, WHITE);
    assert_ne!(first.rgba(150.0, 96.0), [255; 4]);
    let dark = Shown::png(&png(&book, 1, true).unwrap());
    dark.is(10.0, 10.0, [0x2B, 0x2D, 0x31]);
    assert!(dark.rgba(150.0, 115.0)[0] > 110);

    let clear = Shown::png(&png(&book, 0, false).unwrap());
    assert_eq!(clear.rgba(150.0, 96.0)[3], 0);
    let marked = clear.rgba(150.0, 207.0);
    assert!(marked[3] == HIGHLIGHTER_ALPHA && marked[1].abs_diff(204) <= 2 && marked[2] == 0, "see-through: {marked:?}");
    clear.is(150.0, 200.0, BLACK);
}

#[test]
fn a_canvas_is_one_page_around_its_ink() {
    let dir = dir();
    let style = PageStyle { template: Template::Dotted, ..Default::default() };
    let strokes = vec![pen([0, 0, 0, 255], 8.0, &[(-500.0, -200.0), (-100.0, -200.0)]), pen([0, 0, 0, 255], 8.0, &[(-300.0, 0.0)])];
    let book = Notebook { kind: Kind::Canvas, pages: vec![page(style, strokes)], ..Default::default() };
    // 400 + 200 points of ink, their radius and the margin around.
    let (width, height) = (400.0 + 8.0 + 2.0 * MARGIN, 200.0 + 8.0 + 2.0 * MARGIN);
    let path = exported(&book, &[0], true, &dir);
    let size = crate::pdf::page_sizes(&path).unwrap();
    assert!(size.len() == 1 && (size[0][0] - width).abs() < 1.0 && (size[0][1] - height).abs() < 1.0, "{size:?}");
    let shown = Shown::pdf(&path, 0, width);
    shown.is(228.0, 28.0, BLACK);
    shown.is(228.0, 228.0, BLACK);
    let picture = Shown::png(&png(&book, 0, true).unwrap());
    assert_eq!(picture.size, [width as usize * 2, height as usize * 2]);
    picture.is(228.0, 228.0, BLACK);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A PDF with everything on the page tree: two pages of 400 × 600 cropped to 300 × 500, turned by
/// `rotate`, with a black square and text, packed into object streams.
fn source(path: &Path, rotate: i64) {
    let mut doc = Document::with_version("1.7");
    let tree = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let drawing = "0 0 0 rg 60 500 80 40 re f BT /F 40 Tf 60 300 Td (Openink) Tj ET";
    let kids: Vec<Object> = (0..2)
        .map(|_| {
            let mut content = Stream::new(dictionary! {}, drawing.into());
            content.compress().unwrap();
            let content = doc.add_object(content);
            doc.add_object(dictionary! { "Type" => "Page", "Parent" => tree, "Contents" => content }).into()
        })
        .collect();
    doc.objects.insert(
        tree,
        dictionary! {
            "Type" => "Pages", "Count" => 2, "Kids" => kids, "Rotate" => rotate,
            "MediaBox" => vec![0.into(), 0.into(), 400.into(), 600.into()],
            "CropBox" => vec![50.into(), 50.into(), 350.into(), 550.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F" => font } },
        }
        .into(),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", catalog);
    let mut bytes = vec![];
    doc.save_modern(&mut bytes).unwrap();
    assert!(bytes.windows(6).any(|w| w == b"ObjStm"));
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn imported_pages_stay_as_they_were_under_the_ink() {
    let dir = dir();
    let turns = [0, 90, 180, 270];
    let mut pages = vec![];
    for (i, rotate) in turns.into_iter().enumerate() {
        let asset = format!("{rotate}.pdf");
        source(&dir.join(&asset), rotate);
        let [width, height] = crate::pdf::page_sizes(&dir.join(&asset)).unwrap()[1];
        let style = PageStyle { width, height, ..Default::default() };
        let strokes = vec![pen([0, 40, 200, 255], 10.0, &[(20.0, 30.0), (90.0, 30.0)])];
        pages.push(Page { pdf: Some(crate::model::PdfPage { asset, index: (i % 2) as u32 }), ..page(style, strokes) });
    }
    let mut book = Notebook { pages, assets: dir.clone(), ..Default::default() };
    let path = exported(&book, &all(&book), true, &dir);

    for (i, rotate) in turns.into_iter().enumerate() {
        let style = book.pages[i].style;
        let before = Shown::pdf(&dir.join(format!("{rotate}.pdf")), (i % 2) as u32, style.width);
        let after = Shown::pdf(&path, i as u32, style.width);
        assert_eq!(before.size, after.size, "turned {rotate}");
        after.is(55.0, 30.0, [0, 40, 200]);
        // Away from the ink the page is the source's page.
        let inked = |x: usize, y: usize| (20..=200).contains(&x) && (40..=80).contains(&y);
        let [w, h] = before.size;
        let differing = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| !inked(x, y) && before.pixels[y * w + x].iter().zip(after.pixels[y * w + x]).any(|(a, b)| a.abs_diff(b) > 40))
            .count();
        assert!(before.pixels.iter().filter(|p| p[0] < 80).count() > 3000, "the source shows nothing");
        assert!(differing < 20, "turned {rotate}: {differing} pixels differ");
    }

    // The text is still text, and the two pages of one file share its font.
    let out = Document::load(&path).unwrap();
    let forms: Vec<Vec<u8>> = out
        .objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Form"))
        .map(|s| s.decompressed_content().unwrap())
        .collect();
    assert_eq!(forms.len(), 4);
    assert!(forms.iter().all(|f| f.windows(12).any(|w| w == b"(Openink) Tj")));

    // The highlighter over the black square leaves it black, in both formats.
    book.pages.truncate(1);
    // The square is at 10..90 × 10..50 of the cropped page.
    book.pages[0].strokes = vec![marker(&[(5.0, 30.0), (120.0, 30.0)])];
    let path = exported(&book, &[0], true, &dir);
    for shown in [Shown::pdf(&path, 0, 300.0), Shown::png(&png(&book, 0, true).unwrap())] {
        shown.is(50.0, 30.0, BLACK);
        shown.is(105.0, 30.0, MARKED);
        shown.is(105.0, 80.0, WHITE);
    }
    Shown::png(&png(&book, 0, false).unwrap()).is(105.0, 80.0, WHITE);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn several_content_streams_and_a_locked_file() {
    let dir = dir();
    // The simple sample of the reader's tests, then one with two content streams.
    std::fs::write(dir.join("a.pdf"), crate::pdf::tests::sample(&[[200, 200]])).unwrap();
    let mut doc = Document::load(dir.join("a.pdf")).unwrap();
    let first = doc.page_iter().next().unwrap();
    doc.add_page_contents(first, b"0 0 0 rg 100 100 50 50 re f".to_vec()).unwrap();
    doc.save(dir.join("b.pdf")).unwrap();
    let pdf_page = |asset: &str| Page {
        pdf: Some(crate::model::PdfPage { asset: asset.into(), index: 0 }),
        ..page(PageStyle { width: 200.0, height: 200.0, ..Default::default() }, vec![])
    };
    let book = Notebook { pages: vec![pdf_page("b.pdf"), pdf_page("a.pdf")], assets: dir.clone(), ..Default::default() };
    let path = exported(&book, &all(&book), true, &dir);
    let shown = Shown::pdf(&path, 0, 200.0);
    shown.is(50.0, 150.0, BLACK);
    shown.is(125.0, 75.0, BLACK);
    shown.is(125.0, 25.0, WHITE);
    Shown::pdf(&path, 1, 200.0).is(50.0, 150.0, BLACK);

    let missing = Notebook { pages: vec![pdf_page("gone.pdf")], assets: dir.clone(), ..Default::default() };
    assert!(pdf(&missing, &[0], true, &mut |_| true).is_err());
    assert!(png(&missing, 0, true).is_err());
    assert_eq!(pdf(&book, &[0], true, &mut |_| false), Err("Cancelled".into()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn imported_and_edited_regions_survive_both_exporters() {
    use crate::model::{Content,Object as Region,PdfPage};
    let root=dir();
    let mut page=Page::new(PageStyle{width:200.,height:150.,..Default::default()});
    image::RgbImage::from_pixel(200,150,image::Rgb([230,210,180])).save(root.join("sheet.png")).unwrap();
    page.pdf=Some(PdfPage{asset:"sheet.png".into(),index:0});
    let photo=Region{asset:None,source:Some([5.,5.,30.,30.]),rect:[45.,5.,30.,30.],kind:Content::Picture,text:String::new(),
        original:vec![],color:[0,0,0,255],fill:[20,140,80,255],width:2.,background:[255;4]};
    page.objects.push(photo.clone());
    page.objects.push(Region{source:None,asset:Some("own.png".into()),rect:[150.,5.,40.,20.],..photo.clone()});
    image::RgbImage::from_pixel(40,20,image::Rgb([90,60,200])).save(root.join("own.png")).unwrap();
    page.objects.push(Region{source:None,rect:[95.,5.,50.,50.],kind:Content::Ellipse,..photo.clone()});
    page.objects.push(Region{source:None,rect:[10.,70.,175.,45.],kind:Content::Text,text:"Rehber Çığ".into(),..photo});
    let book=Notebook{pages:vec![page],assets:root.clone(),..Default::default()};
    let file=exported(&book,&[0],true,&root);
    for img in [Shown::pdf(&file,0,200.),Shown::png(&png(&book,0,true).unwrap())]{
        img.is(15.,15.,WHITE);
        img.is(60.,15.,[230,210,180]);
        img.is(120.,30.,[20,140,80]);
        img.is(170.,15.,[90,60,200]);
        assert!((70..115).any(|y|(10..185).any(|x|img.rgba(x as f32,y as f32)[0]<100)));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn each_template_exports_to_both_formats() {
    let root=dir();
    let pages=Template::ALL.into_iter().map(|template|Page::new(PageStyle{template,..Default::default()})).collect();
    let book=Notebook{pages,..Default::default()};
    let file=exported(&book,&all(&book),true,&root);
    assert_eq!(crate::pdf::page_sizes(&file).unwrap().len(),18);
    for (i,p) in book.pages.iter().enumerate(){
        let png=Shown::png(&png(&book,i,true).unwrap());
        let pdf=Shown::pdf(&file,i as u32,p.style.width);
        for img in [png,pdf]{
            let has_marks=img.pixels.iter().any(|pixel|pixel[0]<248);
            assert_eq!(has_marks,p.style.template!=Template::Blank,"{:?}",p.style.template);
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}
