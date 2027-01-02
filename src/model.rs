//! The library and its notebooks, and how they are kept on disk.
//!
//! ```text
//! <data>/library.json                    folders, tags and the list of notebooks
//! <data>/settings.json                   tools and appearance (written by the app)
//! <data>/notebooks/<id>/notebook.json    kind, page order, look of each page
//! <data>/notebooks/<id>/assets/<id>.pdf  PDFs whose pages are written on
//! <data>/notebooks/<id>/<page>.ink       the strokes of one page (or of the whole canvas)
//! ```
//!
//! Every file is written under a temporary name and then moved into place, so a crash can't leave
//! half a file behind.

use crate::ink::{LineStyle, PenType, Pt, Rgba, Stroke, Tip};
use std::sync::Arc;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Id = String;

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn new_id() -> Id {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    format!("{nanos:016x}{:04x}", COUNT.fetch_add(1, Ordering::Relaxed) & 0xffff)
}

/// Sections of the template editor, in their order there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateGroup {
    Basic,
    Columns,
    Study,
    Plan,
    Special,
}

impl TemplateGroup {
    pub const ALL: [TemplateGroup; 5] =
        [TemplateGroup::Basic, TemplateGroup::Columns, TemplateGroup::Study, TemplateGroup::Plan, TemplateGroup::Special];

    pub fn label(self) -> &'static str {
        match self {
            TemplateGroup::Basic => crate::lang::t("Basic"),
            TemplateGroup::Columns => crate::lang::t("Columns"),
            TemplateGroup::Study => crate::lang::t("Study and work"),
            TemplateGroup::Plan => crate::lang::t("Planners"),
            TemplateGroup::Special => crate::lang::t("Special paper"),
        }
    }
}

/// The lines under the ink, saved by name: never rename one. `templates.rs` lays them out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Template {
    #[default]
    Blank,
    Ruled,
    Grid,
    Dotted,
    Legal,
    TwoColumns,
    Cornell,
    Vocabulary,
    Reading,
    Handwriting,
    Meeting,
    Todo,
    Daily,
    Weekly,
    Monthly,
    Music,
    Isometric,
    Smith,
}

impl Template {
    pub const ALL: [Template; 18] = {
        use Template::*;
        [Blank, Ruled, Grid, Dotted, Legal, TwoColumns, Cornell, Vocabulary, Reading, Handwriting, Meeting, Todo, Daily, Weekly, Monthly, Music, Isometric, Smith]
    };

    pub fn label(self) -> &'static str {
        match self {
            Template::Blank => crate::lang::t("Blank"),
            Template::Ruled => crate::lang::t("Ruled"),
            Template::Grid => crate::lang::t("Grid"),
            Template::Dotted => crate::lang::t("Dotted"),
            Template::Legal => "Legal",
            Template::TwoColumns => crate::lang::t("Two columns"),
            Template::Cornell => "Cornell",
            Template::Vocabulary => crate::lang::t("Vocabulary"),
            Template::Reading => crate::lang::t("Reading notes"),
            Template::Handwriting => crate::lang::t("Handwriting"),
            Template::Meeting => crate::lang::t("Meeting"),
            Template::Todo => crate::lang::t("To-do list"),
            Template::Daily => crate::lang::t("Daily"),
            Template::Weekly => crate::lang::t("Weekly"),
            Template::Monthly => crate::lang::t("Monthly"),
            Template::Music => crate::lang::t("Music"),
            Template::Isometric => crate::lang::t("Isometric"),
            Template::Smith => crate::lang::t("Smith chart"),
        }
    }

    pub fn group(self) -> TemplateGroup {
        use Template::*;
        match self {
            Blank | Ruled | Grid | Dotted => TemplateGroup::Basic,
            Legal | TwoColumns | Cornell => TemplateGroup::Columns,
            Vocabulary | Reading | Handwriting | Meeting | Todo => TemplateGroup::Study,
            Daily | Weekly | Monthly => TemplateGroup::Plan,
            Music | Isometric | Smith => TemplateGroup::Special,
        }
    }

    /// Repeats endlessly, so the infinite canvas can use it too.
    pub fn endless(self) -> bool {
        self.group() == TemplateGroup::Basic || self == Template::Isometric
    }

    /// Lets the user choose what fills its columns.
    pub fn has_fill(self) -> bool {
        matches!(self, Template::TwoColumns | Template::Cornell)
    }

    pub fn has_week(self) -> bool {
        matches!(self, Template::Daily | Template::Weekly | Template::Monthly)
    }

    /// Has coloured lines besides the normal ones.
    pub fn has_accent(self) -> bool {
        self.group() != TemplateGroup::Basic && !matches!(self, Template::Music | Template::Isometric)
    }

    /// Line spacing changes something (a Smith chart's shape is fixed).
    pub fn has_spacing(self) -> bool {
        !matches!(self, Template::Blank | Template::Smith)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Kind {
    /// A stack of fixed-size pages.
    #[default]
    Pages,
    /// One endless canvas. It is stored as a notebook with a single page.
    Canvas,
}

/// Paper sizes in points, portrait.
pub const PAPER_SIZES: [(&str, f32, f32); 7] = [
    ("A3", 842.0, 1191.0),
    ("A4", 595.0, 842.0),
    ("A5", 420.0, 595.0),
    ("A6", 298.0, 420.0),
    ("A7", 210.0, 298.0),
    ("B5", 499.0, 709.0),
    ("Letter", 612.0, 792.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageStyle {
    pub template: Template,
    pub width: f32,
    pub height: f32,
    pub paper: Rgba,
    /// 1 = lines far apart .. 10 = close together; 5 is the normal look.
    pub density: u8,
    /// 1 = hairline .. 10 = bold; 3 is the normal look.
    pub line_width: u8,
    /// Colour of the normal and of the special lines; alpha 0 = one that suits the paper.
    pub line_color: Rgba,
    pub accent_color: Rgba,
    /// What fills the columns of [`Template::has_fill`] templates: one of the four basic patterns.
    pub fill: Template,
    /// Cornell: the narrow column on the right.
    pub mirrored: bool,
    /// Planners: the week starts on Monday (else Sunday).
    pub monday_first: bool,
    /// The own template whose background (a PDF) is under the ink; 0 = none.
    pub own: u64,
}

impl Default for PageStyle {
    fn default() -> Self {
        PageStyle {
            template: Template::Blank,
            width: 595.0,
            height: 842.0,
            paper: [255; 4],
            density: 5,
            line_width: 3,
            line_color: [0; 4],
            accent_color: [0; 4],
            fill: Template::Ruled,
            mirrored: false,
            monday_first: true,
            own: 0,
        }
    }
}

impl PageStyle {
    pub fn is_dark(&self) -> bool {
        let [r, g, b, _] = self.paper;
        0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 <= 127.9
    }

    /// Distance between the lines of a pattern whose normal spacing is `base` points.
    pub fn spacing(&self, base: f32) -> f32 {
        const FACTORS: [f32; 10] = [1.7, 1.45, 1.25, 1.1, 1.0, 0.88, 0.76, 0.64, 0.52, 0.42];
        base * FACTORS[self.density.clamp(1, 10) as usize - 1]
    }

    pub fn stroke(&self, base: f32) -> f32 {
        base * self.line_width.clamp(1, 10) as f32 / 3.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tag {
    pub id: Id,
    pub name: String,
    pub color: Option<Rgba>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: Id,
    pub name: String,
    pub parent: Option<Id>,
    pub created: u64,
    /// None = the default blue.
    pub color: Option<Rgba>,
    pub tags: Vec<Id>,
}

/// A notebook as the library lists it. Its pages are loaded with [`Store::open`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotebookMeta {
    pub id: Id,
    pub title: String,
    pub folder: Option<Id>,
    pub created: u64,
    pub modified: u64,
    pub kind: Kind,
    pub favorite: bool,
    pub night: bool,
    pub tags: Vec<Id>,
    pub pages: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub folders: Vec<Folder>,
    pub notebooks: Vec<NotebookMeta>,
    pub tags: Vec<Tag>,
}

impl Library {
    pub fn notebook_mut(&mut self, id: &str) -> Option<&mut NotebookMeta> {
        self.notebooks.iter_mut().find(|n| n.id == id)
    }

    /// Deletes a folder. What was in it moves up to the folder around it; no notebook is lost.
    pub fn remove_folder(&mut self, id: &str) {
        let parent = self.folders.iter().find(|f| f.id == id).and_then(|f| f.parent.clone());
        for f in self.folders.iter_mut().filter(|f| f.parent.as_deref() == Some(id)) {
            f.parent = parent.clone();
        }
        for n in self.notebooks.iter_mut().filter(|n| n.folder.as_deref() == Some(id)) {
            n.folder = parent.clone();
        }
        self.folders.retain(|f| f.id != id);
    }

    pub fn folder(&self, id: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn folder_mut(&mut self, id: &str) -> Option<&mut Folder> {
        self.folders.iter_mut().find(|f| f.id == id)
    }

    pub fn notebook(&self, id: &str) -> Option<&NotebookMeta> {
        self.notebooks.iter().find(|n| n.id == id)
    }

    pub fn tag(&self, id: &str) -> Option<&Tag> {
        self.tags.iter().find(|t| t.id == id)
    }

    /// The folder and the folders around it, outermost first.
    pub fn folder_path(&self, id: Option<&str>) -> Vec<&Folder> {
        let mut path: Vec<&Folder> = vec![];
        let mut at = id.and_then(|id| self.folder(id));
        // The length check stops a damaged file with a loop in it.
        while let Some(f) = at.filter(|_| path.len() <= self.folders.len()) {
            path.push(f);
            at = f.parent.as_deref().and_then(|p| self.folder(p));
        }
        path.reverse();
        path
    }

    /// Whether `id` is `folder` or lies somewhere inside it.
    pub fn is_inside(&self, id: &str, folder: &str) -> bool {
        self.folder_path(Some(id)).iter().any(|f| f.id == folder)
    }

    /// How many folders and notebooks lie directly in a folder.
    pub fn item_count(&self, id: &str) -> usize {
        self.folders.iter().filter(|f| f.parent.as_deref() == Some(id)).count()
            + self.notebooks.iter().filter(|n| n.folder.as_deref() == Some(id)).count()
    }

    pub fn add_folder(&mut self, name: &str, parent: Option<Id>, color: Option<Rgba>) -> Id {
        let id = new_id();
        self.folders.push(Folder { id: id.clone(), name: name.into(), parent, created: now_ms(), color, tags: vec![] });
        id
    }

    pub fn add_tag(&mut self, name: &str, color: Option<Rgba>) -> Id {
        let id = new_id();
        self.tags.push(Tag { id: id.clone(), name: name.into(), color });
        id
    }

    /// Deletes a tag and takes it off everything; the items themselves stay.
    pub fn remove_tag(&mut self, id: &str) {
        self.tags.retain(|t| t.id != id);
        self.folders.iter_mut().for_each(|f| f.tags.retain(|t| t != id));
        self.notebooks.iter_mut().for_each(|n| n.tags.retain(|t| t != id));
    }

    pub fn tag_use_count(&self, id: &str) -> usize {
        let has = |tags: &[Id]| tags.iter().any(|t| t == id);
        self.folders.iter().filter(|f| has(&f.tags)).count() + self.notebooks.iter().filter(|n| has(&n.tags)).count()
    }

    /// The colour of the first of these tags that has one.
    pub fn tag_color(&self, tags: &[Id]) -> Option<(&Tag, Rgba)> {
        tags.iter().filter_map(|id| self.tag(id)).find_map(|t| t.color.map(|c| (t, c)))
    }
}

/// A page of a PDF in the notebook's assets, shown under the ink.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PdfPage {
    pub asset: String,
    pub index: u32,
}

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Copy)]
pub enum Content { Picture, Text, Ellipse, Rectangle }

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Object {
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub original:Vec<u8>,
    /// Original region and destination in page points (x,y,width,height).
    pub source:Option<[f32;4]>,
    /// A picture's own file in the notebook's assets; without one it shows `source` of the page's PDF.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub asset:Option<String>,
    pub rect:[f32;4],
    pub kind:Content,
    pub text:String,
    pub color:Rgba,
    pub fill:Rgba,
    pub background:Rgba,
    pub width:f32,
}

/// The name of an own template's background inside a notebook's assets.
pub fn template_asset(own: u64) -> String {
    format!("template-{own}.pdf")
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub objects:Vec<Object>,
    pub id: Id,
    pub style: PageStyle,
    pub bookmarked: bool,
    pub pdf: Option<PdfPage>,
    pub strokes: Vec<Arc<Stroke>>,
    /// Changed since it was last saved.
    pub dirty: bool,
}

impl Page {
    pub fn new(style: PageStyle) -> Page {
        Page { id: new_id(), style, dirty: true, ..Default::default() }
    }

    /// An empty page that looks like this one.
    pub fn like(&self) -> Page {
        let background = self.pdf.clone().filter(|_| self.imported_pdf().is_none());
        Page { pdf: background, ..Page::new(self.style) }
    }

    /// The page of an imported PDF this shows; a template's background doesn't count.
    pub fn imported_pdf(&self) -> Option<&PdfPage> {
        self.pdf.as_ref().filter(|p| !p.asset.starts_with("template-"))
    }

    /// Gives the page another look. An imported PDF page keeps its size; so does every page when
    /// `keep_size` is set (the look came from a PDF page). `assets`: where the notebook's files are.
    pub fn restyle(&mut self, look: PageStyle, keep_size: bool, assets: &Path) {
        let (width, height) = (self.style.width, self.style.height);
        if self.imported_pdf().is_some() {
            self.style = PageStyle { width, height, own: 0, ..look };
            return;
        }
        let asset = template_asset(look.own);
        self.pdf = (look.own != 0 && assets.join(&asset).exists()).then_some(PdfPage { asset, index: 0 });
        let own = if self.pdf.is_some() { look.own } else { 0 };
        self.style = PageStyle { own, ..look };
        if keep_size && own == 0 {
            (self.style.width, self.style.height) = (width, height);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Notebook {
    pub id: Id,
    pub kind: Kind,
    pub pages: Vec<Page>,
    /// Where its PDFs are.
    pub assets: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct PageEntry {
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    objects:Vec<Object>,
    id: Id,
    #[serde(default)]
    style: PageStyle,
    #[serde(default)]
    bookmarked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pdf: Option<PdfPage>,
}

#[derive(Serialize, Deserialize)]
struct NotebookFile {
    version: u32,
    kind: Kind,
    pages: Vec<PageEntry>,
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    /// The folder in `OPENINK_DATA`, or `%LOCALAPPDATA%\Openink`.
    pub fn default_root() -> PathBuf {
        if let Some(dir) = std::env::var_os("OPENINK_DATA") {
            return dir.into();
        }
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into()).join("Openink")
    }

    pub fn new(root: PathBuf) -> io::Result<Store> {
        fs::create_dir_all(root.join("notebooks"))?;
        Ok(Store { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn dir(&self, id: &str) -> PathBuf {
        self.root.join("notebooks").join(id)
    }

    /// Where a notebook keeps its PDFs and pictures.
    pub fn assets(&self, id: &str) -> PathBuf {
        self.dir(id).join("assets")
    }

    /// Copies a PDF into a notebook and returns a page for each of its pages, not yet added.
    pub fn add_pdf(&self, id: &str, source: &Path) -> Result<Vec<Page>, String> {
        let ext=source.extension().and_then(|s|s.to_str()).unwrap_or("pdf").to_ascii_lowercase();
        let ext=match ext.as_str(){"png"=>"png","jpg"|"jpeg"=>"jpg",_=>"pdf"};
        let asset = format!("{}.{ext}", new_id());
        let target = self.assets(id).join(&asset);
        fs::create_dir_all(self.assets(id)).and_then(|_| fs::copy(source, &target)).map_err(|e| e.to_string())?;
        let sizes = crate::pdf::page_sizes(&target).inspect_err(|_| {
            let _ = fs::remove_file(&target);
        })?;
        let page = |(i, [width, height]): (usize, [f32; 2])| Page {
            pdf: Some(PdfPage { asset: asset.clone(), index: i as u32 }),
            ..Page::new(PageStyle { width, height, ..Default::default() })
        };
        Ok(sizes.into_iter().enumerate().map(page).collect())
    }

    /// Makes a notebook out of a PDF, named after the file.
    pub fn import_pdf(&self, library: &mut Library, folder: Option<Id>, source: &Path) -> Result<Id, String> {
        let id = new_id();
        let pages = self.add_pdf(&id, source).inspect_err(|_| {
            // Only the empty folder just made; remove_dir leaves anything with files in it alone.
            let _ = fs::remove_dir(self.assets(&id));
            let _ = fs::remove_dir(self.dir(&id));
        })?;
        let now = now_ms();
        let meta = NotebookMeta {
            id: id.clone(),
            title: source.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            folder,
            created: now,
            modified: now,
            pages: pages.len(),
            ..Default::default()
        };
        let mut book = Notebook { id: id.clone(), kind: Kind::Pages, pages, assets: self.assets(&id) };
        self.save_notebook(&mut book).map_err(|e| e.to_string())?;
        library.notebooks.push(meta);
        self.save("library.json", library).map_err(|e| e.to_string())?;
        Ok(id)
    }

    /// Reads a JSON file. A damaged file is kept beside it as `.damaged`, never overwritten.
    pub fn load<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let path = self.root.join(name);
        let Ok(text) = fs::read(&path) else { return T::default() };
        serde_json::from_slice(&text).unwrap_or_else(|_| {
            let _ = fs::copy(&path, self.root.join(format!("{name}.{}.damaged", now_ms())));
            T::default()
        })
    }

    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> io::Result<()> {
        write_atomically(&self.root.join(name), &serde_json::to_vec_pretty(value)?)
    }

    /// Makes a notebook with one empty page and adds it to the library.
    pub fn create(&self, library: &mut Library, title: &str, folder: Option<Id>, kind: Kind, style: PageStyle) -> io::Result<Id> {
        let id = new_id();
        let assets = self.assets(&id);
        let mut page = Page::new(style);
        if style.own != 0 {
            crate::own_templates::place(&self.root, style.own, &assets)?;
            page.restyle(style, false, &assets);
        }
        let mut book = Notebook { id: id.clone(), kind, pages: vec![page], assets };
        self.save_notebook(&mut book)?;
        let now = now_ms();
        library.notebooks.push(NotebookMeta {
            id: id.clone(),
            title: title.into(),
            folder,
            created: now,
            modified: now,
            kind,
            pages: 1,
            ..Default::default()
        });
        self.save("library.json", library)?;
        Ok(id)
    }

    pub fn open(&self, id: &str) -> io::Result<Notebook> {
        let dir = self.dir(id);
        let file: NotebookFile = serde_json::from_slice(&fs::read(dir.join("notebook.json"))?)?;
        let mut pages = vec![];
        for p in file.pages {
            let strokes = match fs::read(dir.join(format!("{}.ink", p.id))) {
                Ok(bytes) => decode(&bytes)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
                Err(e) => return Err(e),
            };
            pages.push(Page { objects:p.objects,id: p.id, style: p.style, bookmarked: p.bookmarked, pdf: p.pdf, strokes, dirty: false });
        }
        Ok(Notebook { id: id.into(), kind: file.kind, pages, assets: self.assets(id) })
    }

    /// The first page alone, for a notebook's cover.
    pub fn first_page(&self, id: &str) -> io::Result<Page> {
        let dir = self.dir(id);
        let file: NotebookFile = serde_json::from_slice(&fs::read(dir.join("notebook.json"))?)?;
        let p = file.pages.into_iter().next().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "The notebook has no pages"))?;
        let strokes = match fs::read(dir.join(format!("{}.ink", p.id))) {
            Ok(bytes) => decode(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        Ok(Page { objects:p.objects,id: p.id, style: p.style, bookmarked: p.bookmarked, pdf: p.pdf, strokes, dirty: false })
    }

    /// Copies a notebook under a new name, next to the original.
    pub fn duplicate(&self, library: &mut Library, id: &str) -> io::Result<Id> {
        let mut meta = library.notebook(id).cloned().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let mut book = self.open(id)?;
        book.id = new_id();
        for p in &mut book.pages {
            p.id = new_id();
            p.dirty = true;
        }
        if book.assets.exists() {
            let target = self.assets(&book.id);
            fs::create_dir_all(&target)?;
            for file in fs::read_dir(&book.assets)? {
                let file = file?;
                fs::copy(file.path(), target.join(file.file_name()))?;
            }
        }
        self.save_notebook(&mut book)?;
        meta.id = book.id.clone();
        meta.title = format!("{} (copy)", meta.title);
        meta.created = now_ms();
        meta.modified = meta.created;
        meta.favorite = false;
        library.notebooks.push(meta);
        self.save("library.json", library)?;
        Ok(book.id)
    }

    /// Removes a folder with everything inside; the notebooks' files go to `<data>/trash`.
    pub fn trash_folder(&self, library: &mut Library, id: &str) -> io::Result<()> {
        let doomed: Vec<Id> = library.folders.iter().filter(|f| library.is_inside(&f.id, id)).map(|f| f.id.clone()).collect();
        let books: Vec<Id> =
            library.notebooks.iter().filter(|n| n.folder.as_ref().is_some_and(|f| doomed.contains(f))).map(|n| n.id.clone()).collect();
        for book in books {
            self.trash(library, &book)?;
        }
        library.folders.retain(|f| !doomed.contains(&f.id));
        self.save("library.json", library)
    }

    /// Writes changed pages first and the page list last, so the list never names missing ink.
    pub fn save_notebook(&self, book: &mut Notebook) -> io::Result<()> {
        let dir = self.dir(&book.id);
        fs::create_dir_all(&dir)?;
        for p in book.pages.iter_mut().filter(|p| p.dirty) {
            write_atomically(&dir.join(format!("{}.ink", p.id)), &encode(&p.strokes))?;
            p.dirty = false;
        }
        let pages = book.pages.iter().map(|p| PageEntry { objects:p.objects.clone(),id: p.id.clone(), style: p.style, bookmarked: p.bookmarked, pdf: p.pdf.clone() }).collect();
        write_atomically(&dir.join("notebook.json"), &serde_json::to_vec_pretty(&NotebookFile { version: 1, kind: book.kind, pages })?)
    }

    /// Moves a notebook's files to `<data>/trash`; they are not destroyed.
    pub fn trash(&self, library: &mut Library, id: &str) -> io::Result<()> {
        let trash = self.root.join("trash");
        fs::create_dir_all(&trash)?;
        if self.dir(id).exists() {
            fs::rename(self.dir(id), trash.join(id))?;
        }
        library.notebooks.retain(|n| n.id != id);
        self.save("library.json", library)
    }
}

pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path)
}

// ---- Ink files: "OIW1", stroke count, strokes. Little endian. -----------------------------------

const MAGIC: &[u8; 4] = b"OIW1";

pub fn encode(strokes: &[Arc<Stroke>]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend((strokes.len() as u32).to_le_bytes());
    for s in strokes {
        // kind (255 = highlighter), line style, pressure level, one spare byte, nib angle
        let (head, nib) = match s.tip {
            Tip::Highlighter => ([255, 0, 0, 0], 0),
            Tip::Pen { kind, line, pressure, nib } => ([kind as u8, line as u8, pressure, 0], nib),
        };
        out.extend(head);
        out.extend(nib.to_le_bytes());
        out.extend(s.color);
        out.extend(s.width.to_le_bytes());
        out.extend((s.pts.len() as u32).to_le_bytes());
        for p in &s.pts {
            for v in [p.x, p.y, p.pressure, p.t] {
                out.extend(v.to_le_bytes());
            }
        }
    }
    out
}

pub fn decode(bytes: &[u8]) -> io::Result<Vec<Arc<Stroke>>> {
    fn damaged() -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, "The ink file is damaged")
    }
    struct Reader<'a>(&'a [u8]);
    impl Reader<'_> {
        fn four(&mut self) -> io::Result<[u8; 4]> {
            let (a, rest) = self.0.split_first_chunk::<4>().ok_or_else(damaged)?;
            self.0 = rest;
            Ok(*a)
        }
        fn float(&mut self) -> io::Result<f32> {
            let v = f32::from_le_bytes(self.four()?);
            if v.is_finite() { Ok(v) } else { Err(damaged()) }
        }
    }
    let mut r = Reader(bytes);
    if &r.four()? != MAGIC {
        return Err(damaged());
    }
    let count = u32::from_le_bytes(r.four()?);
    let mut strokes = vec![];
    for _ in 0..count {
        let [kind, line, pressure, _] = r.four()?;
        let nib = i32::from_le_bytes(r.four()?);
        let color = r.four()?;
        let width = r.float()?;
        let n = u32::from_le_bytes(r.four()?) as usize;
        if n > r.0.len() / 16 {
            return Err(damaged());
        }
        let mut pts = Vec::with_capacity(n);
        for _ in 0..n {
            pts.push(Pt { x: r.float()?, y: r.float()?, pressure: r.float()?, t: r.float()? });
        }
        // Unknown pens (from a newer version) open as the ballpoint.
        let tip = if kind == 255 {
            Tip::Highlighter
        } else {
            Tip::Pen {
                kind: *PenType::ALL.get(kind as usize).unwrap_or(&PenType::Ballpoint),
                line: *LineStyle::ALL.get(line as usize).unwrap_or(&LineStyle::Solid),
                pressure,
                nib,
            }
        };
        strokes.push(Arc::new(Stroke::new(tip, color, width, pts)));
    }
    Ok(strokes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("openink-test-{name}-{}", new_id()));
        Store::new(dir).unwrap()
    }

    fn stroke(tip: Tip) -> Arc<Stroke> {
        let pts = (0..5).map(|i| Pt { x: i as f32, y: 2.5, pressure: 0.25, t: 4.0 * i as f32 }).collect();
        Arc::new(Stroke::new(tip, [1, 2, 3, 255], 1.35, pts))
    }

    #[test]
    fn a_notebook_comes_back_as_it_was() {
        let s = store("round");
        let mut lib = Library::default();
        let id = s.create(&mut lib, "Maths", None, Kind::Pages, PageStyle { template: Template::Grid, ..Default::default() }).unwrap();
        let mut book = s.open(&id).unwrap();
        let pen = Tip::Pen { kind: PenType::Brush, line: LineStyle::Dotted, pressure: 7, nib: 30 };
        book.pages[0].strokes = vec![stroke(pen), stroke(Tip::Highlighter)];
        book.pages[0].dirty = true;
        book.pages.push(Page::new(PageStyle::default()));
        s.save_notebook(&mut book).unwrap();

        let again = s.open(&id).unwrap();
        assert_eq!(again.pages.len(), 2);
        assert_eq!(again.pages[0].style.template, Template::Grid);
        assert_eq!(again.pages[0].strokes[0].tip, pen);
        assert_eq!(again.pages[0].strokes[0].pts, book.pages[0].strokes[0].pts);
        assert!(again.pages[0].strokes[1].is_highlighter());
        assert_eq!(s.load::<Library>("library.json"), lib);
        fs::remove_dir_all(s.root()).unwrap();
    }

    #[test]
    fn an_old_notebook_opens_without_the_new_fields() {
        let s = store("old");
        let dir = s.dir("a");
        fs::create_dir_all(&dir).unwrap();
        let old = r#"{"version":1,"kind":"Pages","pages":[{"id":"p","style":{"template":"Grid","width":420.0,"height":595.0,"paper":[255,255,255,255],"density":7,"line_width":2}}]}"#;
        fs::write(dir.join("notebook.json"), old).unwrap();
        let style = s.open("a").unwrap().pages[0].style;
        let expected = PageStyle { template: Template::Grid, width: 420.0, height: 595.0, density: 7, line_width: 2, ..Default::default() };
        assert_eq!(style, expected);
        assert!(style.monday_first && style.fill == Template::Ruled && style.line_color[3] == 0 && style.own == 0);
        fs::remove_dir_all(s.root()).unwrap();
    }

    #[test]
    fn a_pdf_page_keeps_its_size_under_a_new_look() {
        let pdf = PdfPage { asset: "x.pdf".into(), index: 0 };
        let mut page = Page { pdf: Some(pdf.clone()), ..Page::new(PageStyle { width: 842.0, height: 595.0, ..Default::default() }) };
        page.restyle(PageStyle { template: Template::Ruled, width: 210.0, height: 298.0, ..Default::default() }, false, Path::new("."));
        assert_eq!((page.style.template, page.style.width, page.pdf), (Template::Ruled, 842.0, Some(pdf)));
        assert!(Page { pdf: Some(PdfPage { asset: template_asset(1), index: 0 }), ..Default::default() }.imported_pdf().is_none());
    }

    #[test]
    fn damaged_ink_is_an_error_not_a_crash() {
        let good = encode(&[stroke(Tip::Highlighter)]);
        for n in 0..good.len() {
            assert!(decode(&good[..n]).is_err());
        }
        let mut huge = good.clone();
        huge[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge).is_err());
    }

    #[test]
    fn a_damaged_library_is_kept() {
        let s = store("damaged");
        fs::write(s.root().join("library.json"), b"{oops").unwrap();
        assert_eq!(s.load::<Library>("library.json"), Library::default());
        assert!(fs::read_dir(s.root()).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().ends_with(".damaged")));
        fs::remove_dir_all(s.root()).unwrap();
    }

    #[test]
    fn a_trashed_folder_takes_its_contents_and_a_copy_is_its_own() {
        let s = store("trash");
        let mut lib = Library::default();
        let a = lib.add_folder("a", None, None);
        let b = lib.add_folder("b", Some(a.clone()), None);
        let id = s.create(&mut lib, "Deep", Some(b), Kind::Pages, PageStyle::default()).unwrap();
        let copy = s.duplicate(&mut lib, &id).unwrap();
        lib.notebook_mut(&copy).unwrap().folder = None;
        s.trash_folder(&mut lib, &a).unwrap();
        assert!(lib.folders.is_empty());
        assert_eq!(lib.notebooks.len(), 1);
        assert!(s.root().join("trash").join(&id).join("notebook.json").exists());
        assert_eq!(s.first_page(&copy).unwrap().strokes.len(), 0);
        fs::remove_dir_all(s.root()).unwrap();
    }

    #[test]
    fn deleting_a_folder_keeps_its_notebooks() {
        let mut lib = Library::default();
        lib.folders = vec![
            Folder { id: "a".into(), ..Default::default() },
            Folder { id: "b".into(), parent: Some("a".into()), ..Default::default() },
        ];
        lib.notebooks = vec![NotebookMeta { id: "n".into(), folder: Some("b".into()), ..Default::default() }];
        lib.remove_folder("b");
        assert_eq!(lib.notebooks[0].folder.as_deref(), Some("a"));
    }

    #[test]
    fn picture_objects_roundtrip(){
        let s=store("pictures");
        let mut lib=Library::default();
        for ext in ["jpg","png"]{
            let file=s.root().join(format!("Öğüt.{ext}"));
            image::RgbImage::from_pixel(160,80,image::Rgb([155,0,0])).save(&file).unwrap();
            let id=s.import_pdf(&mut lib,None,&file).unwrap();
            let mut b=s.open(&id).unwrap();
            let p=&mut b.pages[0];
            let pdf=p.pdf.as_ref().unwrap();
            let crop=crate::pdf::region(&b.assets.join(&pdf.asset),0,[800.,400.],[10.,10.,80.,40.]).unwrap();
            assert!(crop.pixels()[0].r()>130);
            p.objects.push(Object{original:vec![],asset:None,source:Some([10.,10.,80.,40.]),rect:[20.,20.,180.,40.],text:"Rehber ığüşöç İĞÜŞÖÇ".into(),kind:Content::Text,color:[20;4],background:[255;4],fill:[0;4],width:2.});
            s.save_notebook(&mut b).unwrap();
            assert_eq!(s.open(&id).unwrap().pages[0].objects,b.pages[0].objects);
        }
        fs::remove_dir_all(s.root()).unwrap();
    }

    #[test]
    fn a_pdf_becomes_a_notebook() {
        let s = store("pdf");
        let source = s.root().join("Ders 1.pdf");
        fs::write(&source, crate::pdf::tests::sample(&[[595, 842], [400, 200]])).unwrap();
        let mut lib = Library::default();
        let id = s.import_pdf(&mut lib, None, &source).unwrap();
        assert_eq!((lib.notebooks[0].title.as_str(), lib.notebooks[0].pages), ("Ders 1", 2));
        let book = s.open(&id).unwrap();
        let pdf = book.pages[1].pdf.as_ref().unwrap();
        assert_eq!(pdf.index, 1);
        assert!(book.assets.join(&pdf.asset).exists());
        assert!((book.pages[1].style.width - 400.0).abs() < 1.0);

        let copy = s.duplicate(&mut lib, &id).unwrap();
        let copied = s.open(&copy).unwrap();
        assert!(copied.assets != book.assets && copied.assets.join(&pdf.asset).exists());

        fs::write(&source, b"no pdf").unwrap();
        assert!(s.import_pdf(&mut lib, None, &source).is_err());
        assert_eq!(lib.notebooks.len(), 2);
        assert_eq!(fs::read_dir(s.root().join("notebooks")).unwrap().count(), 2);
        fs::remove_dir_all(s.root()).unwrap();
    }

    /// Not a check: writes a "Demo" notebook with every pen into OPENINK_DATA.
    /// `cargo test make_demo -- --ignored`
    #[test]
    #[ignore]
    fn make_demo() {
        let root = std::env::var_os("OPENINK_DATA").expect("set OPENINK_DATA to a folder for trying things out");
        let s = Store::new(root.into()).unwrap();
        let mut lib = s.load::<Library>("library.json");
        let id = s.create(&mut lib, "Demo", None, Kind::Pages, PageStyle { template: Template::Ruled, ..Default::default() }).unwrap();
        let mut book = s.open(&id).unwrap();
        let wave = |tip: Tip, color: Rgba, width: f32, y: f32| {
            let pts = (0..=300)
                .map(|i| {
                    let k = i as f32 / 300.0;
                    Pt { x: 60.0 + 470.0 * k, y: y + 12.0 * (k * 40.0).sin(), pressure: (k * std::f32::consts::PI).sin(), t: i as f32 * 5.0 }
                })
                .collect();
            Arc::new(Stroke::new(tip, color, width, pts))
        };
        let strokes = &mut book.pages[0].strokes;
        let mut y = 100.0;
        for kind in PenType::ALL {
            let color = [[0x1B, 0x1B, 0x1F, 255], [0x3B, 0x5B, 0xDB, 255], [0xE0, 0x31, 0x31, 255], [0x2F, 0x9E, 0x44, 255]][kind as usize];
            strokes.push(wave(Tip::Pen { kind, line: LineStyle::Solid, pressure: kind.start_pressure(), nib: 45 }, color, kind.widths().2[1], y));
            y += 60.0;
        }
        for line in &LineStyle::ALL[1..] {
            strokes.push(wave(Tip::Pen { kind: PenType::Ballpoint, line: *line, pressure: 5, nib: 45 }, [0x1B, 0x1B, 0x1F, 255], 2.2, y));
            y += 60.0;
        }
        // Over the first line, and crossing itself: the line under it must stay black.
        strokes.push(wave(Tip::Highlighter, [0xF5, 0x9F, 0x00, 0x60], 16.0, 104.0));
        book.pages[0].dirty = true;
        book.pages.push(Page::new(PageStyle { template: Template::Grid, paper: [0x16, 0x17, 0x1B, 255], ..Default::default() }));
        let light = [0xF1, 0xF3, 0xF5, 255];
        book.pages[1].strokes.push(wave(Tip::Pen { kind: PenType::Fountain, line: LineStyle::Solid, pressure: 5, nib: 45 }, light, 2.6, 100.0));
        book.pages[1].strokes.push(wave(Tip::Highlighter, [0xFF, 0xD4, 0x3B, 0x60], 16.0, 104.0));
        s.save_notebook(&mut book).unwrap();
        let source = s.root().join("Demo PDF.pdf");
        fs::write(&source, crate::pdf::tests::sample(&[[595, 842], [842, 595]])).unwrap();
        s.import_pdf(&mut lib, None, &source).unwrap();
    }
}
