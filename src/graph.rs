//! The dots and lines of the Graph page (graph/GraphBuilder.kt) and where they go
//! (graph/GraphLayout.kt). Notebooks are joined by what the library has: tags and folders. Links
//! between notes and shared key terms would add their own kinds of line in [`build`].

use crate::ink::Rgba;
use crate::model::{Id, Library};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotKind {
    Notebook,
    Tag,
    Folder,
}

#[derive(Clone, Debug)]
pub struct Dot {
    /// "n:", "t:" or "f:" and the item's id.
    pub id: String,
    pub label: String,
    pub kind: DotKind,
    pub color: Option<Rgba>,
    /// 0..2, from how many lines it has.
    pub size: f32,
    pub lines: usize,
    /// Its name shows even from far away.
    pub hub: bool,
}

impl Dot {
    /// The id of the notebook, tag or folder.
    pub fn item(&self) -> &str {
        &self.id[2..]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Tag,
    Folder,
}

#[derive(Clone, Debug)]
pub struct Line {
    /// Places in [`Content::dots`].
    pub from: usize,
    pub to: usize,
    pub kind: LineKind,
    pub strength: f32,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Filters {
    pub tags: bool,
    pub folders: bool,
    /// Only the notebooks in this folder and the folders inside it.
    pub scope: Option<Id>,
}

impl Default for Filters {
    fn default() -> Self {
        Filters { tags: true, folders: false, scope: None }
    }
}

#[derive(Default)]
pub struct Content {
    pub dots: Vec<Dot>,
    pub lines: Vec<Line>,
    /// Notebooks in scope that nothing but their folder connects, whatever the filters say.
    pub unconnected: Vec<Id>,
}

pub fn notebook_dot(id: &str) -> String {
    format!("n:{id}")
}

struct Edge {
    from: String,
    to: String,
    kind: LineKind,
    strength: f32,
    reason: String,
}

/// `focus`: only that notebook and what is up to `steps` notebooks away from it.
pub fn build(lib: &Library, filters: &Filters, focus: Option<&str>, steps: usize) -> Content {
    let scope: Option<HashSet<&str>> = filters.scope.as_deref().map(|root| {
        lib.folders.iter().filter(|f| lib.is_inside(&f.id, root)).map(|f| f.id.as_str()).collect()
    });
    let notebooks: Vec<_> = lib
        .notebooks
        .iter()
        .filter(|n| scope.as_ref().is_none_or(|s| n.folder.as_deref().is_some_and(|f| s.contains(f))))
        .collect();
    let tag_by_id: HashMap<&str, _> = lib.tags.iter().map(|t| (t.id.as_str(), t)).collect();
    let folder_by_id: HashMap<&str, _> = lib.folders.iter().map(|f| (f.id.as_str(), f)).collect();

    let mut edges: Vec<Edge> = vec![];
    let mut unconnected = vec![];
    for n in &notebooks {
        let tags: Vec<_> = n.tags.iter().filter_map(|t| tag_by_id.get(t.as_str())).collect();
        if tags.is_empty() {
            unconnected.push(n.id.clone());
        }
        if filters.tags {
            for t in tags {
                edges.push(Edge {
                    from: notebook_dot(&n.id),
                    to: format!("t:{}", t.id),
                    kind: LineKind::Tag,
                    strength: 1.0,
                    reason: format!("Tagged “{}”", t.name),
                });
            }
        }
    }
    if filters.folders {
        let mut used: HashSet<&str> = HashSet::new();
        for n in &notebooks {
            let Some(f) = n.folder.as_deref().and_then(|f| folder_by_id.get(f)) else { continue };
            used.insert(&f.id);
            edges.push(Edge {
                from: notebook_dot(&n.id),
                to: format!("f:{}", f.id),
                kind: LineKind::Folder,
                strength: 0.4,
                reason: format!("In the folder “{}”", f.name),
            });
        }
        // Folders inside folders, as long as both are shown.
        for f in lib.folders.iter().filter(|f| used.contains(f.id.as_str())) {
            let Some(parent) = f.parent.as_deref().and_then(|p| folder_by_id.get(p)) else { continue };
            if used.contains(parent.id.as_str()) {
                edges.push(Edge {
                    from: format!("f:{}", f.id),
                    to: format!("f:{}", parent.id),
                    kind: LineKind::Folder,
                    strength: 0.4,
                    reason: format!("“{}” is in “{}”", f.name, parent.name),
                });
            }
        }
    }

    let mut shown: HashSet<String> = edges.iter().flat_map(|e| [e.from.clone(), e.to.clone()]).collect();
    if let Some(focus) = focus {
        shown = around(notebook_dot(focus), &edges, steps);
        edges.retain(|e| shown.contains(&e.from) && shown.contains(&e.to));
    }

    let mut count: HashMap<&str, usize> = HashMap::new();
    for e in &edges {
        *count.entry(&e.from).or_default() += 1;
        *count.entry(&e.to).or_default() += 1;
    }
    let mut dots = vec![];
    let mut add = |id: String, label: &str, kind: DotKind, color: Option<Rgba>, hub: bool| {
        if !shown.contains(&id) {
            return;
        }
        let lines = count.get(id.as_str()).copied().unwrap_or(0);
        let hub = hub || kind != DotKind::Notebook || lines >= 5;
        dots.push(Dot { id, label: label.into(), kind, color, size: lines.min(8) as f32 / 4.0, lines, hub });
    };
    for n in &notebooks {
        let color = lib.tag_color(&n.tags).map(|t| t.1);
        add(notebook_dot(&n.id), &n.title, DotKind::Notebook, color, focus == Some(n.id.as_str()));
    }
    for t in &lib.tags {
        add(format!("t:{}", t.id), &t.name, DotKind::Tag, t.color, true);
    }
    for f in &lib.folders {
        let color = lib.tag_color(&f.tags).map(|t| t.1).or(f.color);
        add(format!("f:{}", f.id), &f.name, DotKind::Folder, color, true);
    }
    let index: HashMap<&str, usize> = dots.iter().enumerate().map(|(i, d)| (d.id.as_str(), i)).collect();
    let lines = edges
        .into_iter()
        .filter_map(|e| {
            let (from, to) = (*index.get(e.from.as_str())?, *index.get(e.to.as_str())?);
            Some(Line { from, to, kind: e.kind, strength: e.strength, reason: e.reason })
        })
        .collect();
    Content { dots, lines, unconnected }
}

/// `start` and everything up to `steps` notebooks away; a tag or folder between two notebooks
/// counts as one step.
fn around(start: String, edges: &[Edge], steps: usize) -> HashSet<String> {
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in edges {
        next.entry(&e.from).or_default().push(&e.to);
        next.entry(&e.to).or_default().push(&e.from);
    }
    let near = |ids: &[&str]| -> Vec<String> { ids.iter().filter_map(|id| next.get(id)).flatten().map(|s| s.to_string()).collect() };
    let mut seen: HashSet<String> = HashSet::from([start.clone()]);
    let mut edge = vec![start];
    for _ in 0..steps {
        let first = near(&edge.iter().map(String::as_str).collect::<Vec<_>>());
        let topics: Vec<&str> = first.iter().map(String::as_str).filter(|id| !id.starts_with("n:")).collect();
        let beyond = near(&topics);
        edge = first.iter().chain(&beyond).filter(|id| id.starts_with("n:") && !seen.contains(*id)).cloned().collect();
        edge.sort();
        edge.dedup();
        seen.extend(first);
        seen.extend(beyond);
    }
    seen
}

/// Distance a line would like to have, in points.
const IDEAL: f32 = 150.0;
const GOLDEN: f32 = 2.399_963;

/// Places the dots: every dot pushes the others away, lines pull their ends together, and a light
/// pull to the middle keeps separate groups close. The same graph always gives the same picture;
/// dots with a place in `start` stay, or move a little to make room for new ones.
pub fn layout(ids: &[String], lines: &[(usize, usize)], start: &HashMap<String, (f32, f32)>) -> Vec<(f32, f32)> {
    let n = ids.len();
    let mut at: Vec<(f32, f32)> = vec![(0.0, 0.0); n];
    let mut known = vec![false; n];
    for (i, id) in ids.iter().enumerate() {
        if let Some(p) = start.get(id) {
            (at[i], known[i]) = (*p, true);
        }
    }
    let fresh = known.iter().filter(|k| !**k).count();
    // Nothing new: every dot stays where it is, also where it was dragged.
    if fresh == 0 {
        return at;
    }
    let mut degree = vec![0usize; n];
    for &(a, b) in lines {
        degree[a] += 1;
        degree[b] += 1;
    }
    // New dots start beside a neighbour that has a place, else on a spiral (busiest dots inside).
    for &(a, b) in lines {
        let (from, new) = match (known[a], known[b]) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => continue,
        };
        let turn = new as f32 * GOLDEN;
        at[new] = (at[from].0 + turn.cos() * IDEAL * 0.6, at[from].1 + turn.sin() * IDEAL * 0.6);
        known[new] = true;
    }
    let mut rest: Vec<usize> = (0..n).filter(|i| !known[*i]).collect();
    rest.sort_by(|&a, &b| degree[b].cmp(&degree[a]).then_with(|| ids[a].cmp(&ids[b])));
    for (rank, i) in rest.into_iter().enumerate() {
        let r = IDEAL * 0.6 * (rank as f32 + 0.5).sqrt();
        let turn = rank as f32 * GOLDEN;
        at[i] = (turn.cos() * r, turn.sin() * r);
    }
    let rounds = if n > 400 { 180 } else { 320 };
    let hot = IDEAL * if fresh * 2 < n { 0.2 } else { 0.8 };
    // Squeezed towards a landscape shape.
    let (pull_x, pull_y) = (0.45, 1.1);
    let mut force = vec![(0.0f32, 0.0f32); n];
    for round in 0..rounds {
        force.fill((0.0, 0.0));
        for i in 0..n {
            let (xi, yi) = at[i];
            let (mut fx, mut fy) = (0.0, 0.0);
            for j in i + 1..n {
                let (mut dx, mut dy) = (xi - at[j].0, yi - at[j].1);
                let mut d2 = dx * dx + dy * dy;
                if d2 < 1.0 {
                    (dx, dy, d2) = ((i as f32 * GOLDEN).cos(), (i as f32 * GOLDEN).sin(), 1.0);
                }
                let push = IDEAL * IDEAL / d2;
                fx += dx * push;
                fy += dy * push;
                force[j].0 -= dx * push;
                force[j].1 -= dy * push;
            }
            force[i].0 += fx;
            force[i].1 += fy;
        }
        for &(a, b) in lines {
            let (dx, dy) = (at[a].0 - at[b].0, at[a].1 - at[b].1);
            let pull = dx.hypot(dy) / IDEAL;
            force[a].0 -= dx * pull;
            force[a].1 -= dy * pull;
            force[b].0 += dx * pull;
            force[b].1 += dy * pull;
        }
        let heat = (hot * (1.0 - round as f32 / rounds as f32)).max(1.0);
        for (p, f) in at.iter_mut().zip(&force) {
            let (fx, fy) = (f.0 - p.0 * pull_x, f.1 - p.1 * pull_y);
            let len = fx.hypot(fy);
            if len > 0.0 {
                let step = len.min(heat) / len;
                p.0 += fx * step;
                p.1 += fy * step;
            }
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NotebookMeta;

    fn book(id: &str, folder: Option<&str>, tags: &[&Id]) -> NotebookMeta {
        NotebookMeta {
            id: id.into(),
            title: id.into(),
            folder: folder.map(Into::into),
            tags: tags.iter().map(|t| (*t).clone()).collect(),
            ..Default::default()
        }
    }

    /// Two folders (one inside the other), two tags and four notebooks.
    fn library() -> (Library, Id, Id, Id) {
        let mut lib = Library::default();
        let outer = lib.add_folder("Science", None, None);
        let inner = lib.add_folder("Physics", Some(outer.clone()), None);
        let exam = lib.add_tag("Exam", Some([1, 2, 3, 255]));
        let other = lib.add_tag("Unused", None);
        lib.notebooks = vec![
            book("a", Some(&outer), &[&exam]),
            book("b", Some(&inner), &[&exam]),
            book("c", Some(&inner), &[]),
            book("d", None, &[]),
        ];
        (lib, outer, inner, other)
    }

    fn joined(c: &Content) -> Vec<(String, String)> {
        let mut out: Vec<_> = c.lines.iter().map(|l| (c.dots[l.from].label.clone(), c.dots[l.to].label.clone())).collect();
        out.sort();
        out
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn tags_join_notebooks_and_empty_things_stay_off() {
        let (lib, ..) = library();
        let c = build(&lib, &Filters::default(), None, 1);
        assert_eq!(joined(&c), pairs(&[("a", "Exam"), ("b", "Exam")]));
        assert_eq!(c.dots.len(), 3);
        assert_eq!(c.unconnected, ["c", "d"]);
        let tag = c.dots.iter().find(|d| d.kind == DotKind::Tag).unwrap();
        assert_eq!((tag.lines, tag.hub), (2, true));
    }

    #[test]
    fn folders_and_scope() {
        let (lib, _, inner, _) = library();
        let all = Filters { folders: true, ..Default::default() };
        let c = build(&lib, &all, None, 1);
        assert_eq!(
            joined(&c),
            pairs(&[("Physics", "Science"), ("a", "Exam"), ("a", "Science"), ("b", "Exam"), ("b", "Physics"), ("c", "Physics")])
        );
        let scoped = build(&lib, &Filters { scope: Some(inner), ..all }, None, 1);
        assert_eq!(joined(&scoped), pairs(&[("b", "Exam"), ("b", "Physics"), ("c", "Physics")]));
        let off = build(&lib, &Filters { tags: false, folders: false, scope: None }, None, 1);
        assert!(off.dots.is_empty() && off.lines.is_empty());
    }

    #[test]
    fn focus_walks_notebook_by_notebook() {
        let (lib, ..) = library();
        let all = Filters { folders: true, ..Default::default() };
        let labels = |steps| {
            let mut v: Vec<String> = build(&lib, &all, Some("c"), steps).dots.into_iter().map(|d| d.label).collect();
            v.sort();
            v
        };
        assert_eq!(labels(1), ["Physics", "Science", "b", "c"]);
        assert!(labels(2).contains(&"a".to_string()));
    }

    #[test]
    fn layout_is_repeatable_and_keeps_known_places() {
        let ids: Vec<String> = (0..12).map(|i| format!("n:{i}")).collect();
        let lines: Vec<(usize, usize)> = (1..12).map(|i| (0, i)).collect();
        let a = layout(&ids, &lines, &HashMap::new());
        assert_eq!(a, layout(&ids, &lines, &HashMap::new()));
        for i in 0..12 {
            for j in i + 1..12 {
                assert!((a[i].0 - a[j].0).hypot(a[i].1 - a[j].1) > 30.0, "dots {i} and {j} overlap");
            }
        }
        let known: HashMap<_, _> = ids.iter().cloned().zip(a.iter().copied()).collect();
        assert_eq!(layout(&ids, &lines, &known), a);
    }

    /// Prints how long 500 notebooks take (run with --nocapture).
    #[test]
    fn five_hundred_notebooks() {
        let mut lib = Library::default();
        let tags: Vec<Id> = (0..20).map(|i| lib.add_tag(&format!("t{i}"), None)).collect();
        let folders: Vec<Id> = (0..10).map(|i| lib.add_folder(&format!("f{i}"), None, None)).collect();
        lib.notebooks = (0..500).map(|i| book(&format!("{i:03}"), Some(&folders[i % 10]), &[&tags[i % 20]])).collect();
        let start = std::time::Instant::now();
        let c = build(&lib, &Filters { folders: true, ..Default::default() }, None, 1);
        let built = start.elapsed();
        let ids: Vec<String> = c.dots.iter().map(|d| d.id.clone()).collect();
        let lines: Vec<_> = c.lines.iter().map(|l| (l.from, l.to)).collect();
        let start = std::time::Instant::now();
        let at = layout(&ids, &lines, &HashMap::new());
        println!("500 notebooks: {} dots, {} lines; build {built:?}, layout {:?}", ids.len(), lines.len(), start.elapsed());
        assert!(at.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
    }
}
