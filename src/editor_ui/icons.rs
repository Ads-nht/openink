//! The tool icons Openink draws itself (ui/ToolIcons.kt), on a 24×24 grid, and ink samples.

use crate::theme;
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use crate::ink::PenType;

/// Maps the 24-unit grid into a square of `size` around `centre`, optionally turned by -45°.
struct Grid<'a> {
    p: &'a Painter,
    centre: Pos2,
    k: f32,
    line: Color32,
}

/// Where the turned group is rotated about, or None for no turn.
type Turn = Option<(f32, f32)>;

impl Grid<'_> {
    fn at(&self, turn: Turn, (x, y): (f32, f32)) -> Pos2 {
        let (x, y) = match turn {
            Some((cx, cy)) => {
                let (dx, dy) = (x - cx, y - cy);
                let k = std::f32::consts::FRAC_1_SQRT_2;
                (cx + (dx + dy) * k, cy + (dy - dx) * k)
            }
            None => (x, y),
        };
        self.centre + vec2(x - 12.0, y - 12.0) * self.k
    }

    fn line(&self, turn: Turn, points: &[(f32, f32)], width: f32, color: Color32) {
        let at: Vec<Pos2> = points.iter().map(|&q| self.at(turn, q)).collect();
        let (first, last) = (at[0], at[at.len() - 1]);
        self.p.add(Shape::line(at, Stroke::new(width * self.k, color)));
        if first != last {
            self.p.circle_filled(first, width * self.k / 2.0, color);
            self.p.circle_filled(last, width * self.k / 2.0, color);
        }
    }

    fn outline(&self, turn: Turn, points: &[(f32, f32)]) {
        let at = points.iter().map(|&q| self.at(turn, q)).collect();
        self.p.add(Shape::closed_line(at, Stroke::new(1.5 * self.k, self.line)));
    }

    /// A filled shape that every point of which can be seen from its middle.
    fn fill(&self, turn: Turn, points: &[(f32, f32)], color: Color32) {
        let n = points.len() as f32;
        let middle = points.iter().fold((0.0, 0.0), |m, q| (m.0 + q.0 / n, m.1 + q.1 / n));
        let mut mesh = Mesh::default();
        mesh.colored_vertex(self.at(turn, middle), color);
        for &q in points {
            mesh.colored_vertex(self.at(turn, q), color);
        }
        for i in 0..points.len() as u32 {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % points.len() as u32);
        }
        self.p.add(Shape::mesh(mesh));
    }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    let mut out = vec![];
    let corners = [(x + w - r, y + r, -90.0), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)];
    for (cx, cy, from) in corners {
        for i in 0..=4 {
            let a = (from + 22.5 * i as f32).to_radians();
            out.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    out
}

fn cubic(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> impl Iterator<Item = (f32, f32)> {
    (0..=10).map(move |i| {
        let t = i as f32 / 10.0;
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
    })
}

fn grid(p: &Painter, centre: Pos2, size: f32, line: Color32) -> Grid<'_> {
    Grid { p, centre, k: size / 24.0, line }
}

const TURNED: Turn = Some((12.0, 12.0));

pub fn pen(p: &Painter, centre: Pos2, size: f32, kind: PenType, line: Color32, ink: Color32) {
    let g = grid(p, centre, size, line);
    if kind == PenType::Ballpoint {
        let nib = [(2.5, 12.0), (7.0, 10.2), (7.0, 13.8)];
        g.fill(TURNED, &nib, ink);
        g.outline(TURNED, &nib);
        g.outline(TURNED, &rounded(7.0, 10.2, 3.0, 3.6, 0.3));
        g.outline(TURNED, &rounded(10.0, 9.8, 11.0, 4.4, 1.6));
        g.line(TURNED, &[(14.0, 9.8), (19.5, 9.8)], 1.5, line);
        return;
    }
    let tip: Vec<(f32, f32)> = match kind {
        PenType::Fountain => cubic((1.8, 12.0), (4.5, 11.2), (6.0, 9.6), (9.0, 9.0))
            .chain(cubic((9.0, 15.0), (6.0, 14.4), (4.5, 12.8), (1.8, 12.0)))
            .collect(),
        PenType::Calligraphy => vec![(2.8, 8.0), (9.0, 10.0), (9.0, 14.0), (2.8, 16.0)],
        _ => cubic((1.5, 13.0), (3.0, 9.5), (5.5, 8.0), (9.0, 9.6))
            .chain(cubic((9.0, 14.4), (6.0, 16.0), (4.0, 14.6), (1.5, 13.0)))
            .collect(),
    };
    g.fill(TURNED, &tip, ink);
    g.outline(TURNED, &tip);
    if kind == PenType::Fountain {
        g.line(TURNED, &[(3.5, 12.0), (6.4, 12.0)], 1.1, line);
    }
    g.outline(TURNED, &rounded(9.0, 9.8, 12.0, 4.4, 1.6));
    g.line(TURNED, &[(12.5, 9.8), (12.5, 14.2)], 1.5, line);
}

pub fn highlighter(p: &Painter, centre: Pos2, size: f32, line: Color32, ink: Color32) {
    let g = grid(p, centre, size, line);
    let tip = [(2.0, 9.5), (6.5, 8.0), (6.5, 16.0), (2.0, 14.0)];
    g.fill(TURNED, &tip, ink);
    g.outline(TURNED, &tip);
    g.fill(TURNED, &rounded(13.0, 7.75, 4.0, 8.5, 0.2), ink.gamma_multiply(0.45));
    g.outline(TURNED, &rounded(6.5, 7.0, 14.5, 10.0, 2.0));
}

pub fn eraser(p: &Painter, centre: Pos2, size: f32, line: Color32) {
    let g = grid(p, centre, size, line);
    let turn = Some((12.0, 10.5));
    g.fill(turn, &rounded(3.5, 7.0, 6.5, 7.0, 1.5), theme::RUBBER);
    g.outline(turn, &rounded(3.5, 7.0, 17.0, 7.0, 1.5));
    g.line(turn, &[(10.0, 7.0), (10.0, 14.0)], 1.5, line);
    g.line(None, &[(4.0, 21.0), (9.0, 21.0)], 1.5, line);
    g.line(None, &[(11.5, 21.0), (14.0, 21.0)], 1.5, line.gamma_multiply(0.35));
}

pub fn lasso(p: &Painter, centre: Pos2, size: f32, line: Color32) {
    let g = grid(p, centre, size, line);
    let oval: Vec<Pos2> = (0..=48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            g.at(None, (12.0 + 9.0 * a.cos(), 9.25 + 6.25 * a.sin()))
        })
        .collect();
    p.extend(Shape::dashed_line(&oval, Stroke::new(1.5 * g.k, line), 2.6 * g.k, 2.2 * g.k));
    let tail: Vec<_> = cubic((8.5, 14.8), (7.0, 17.0), (9.5, 18.5), (7.5, 21.5)).collect();
    g.line(None, &tail, 1.5, line);
    p.circle_filled(g.at(None, (8.5, 14.8)), 1.3 * g.k, line);
}

/// Where the sample line of `n` steps runs through `rect`: a gentle S.
pub fn sample_path(rect: Rect, n: usize) -> impl Iterator<Item = (Pos2, f32)> {
    (0..=n).map(move |i| {
        let k = i as f32 / n as f32;
        let y = rect.center().y - (k * std::f32::consts::TAU).sin() * rect.height() * 0.25;
        (pos2(rect.left() + rect.width() * k, y), (k * std::f32::consts::PI).sin())
    })
}
