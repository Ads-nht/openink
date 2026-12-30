//! A stroke's shape as closed paths for a nonzero fill.
//!
//! All paths turn the same way, so where they overlap the winding only grows: no gaps.

use crate::ink::{Shape, Vertex};

pub type Point = [f32; 2];

#[derive(Clone, Copy, Debug)]
pub enum Seg {
    Line(Point),
    Curve(Point, Point, Point),
}

#[derive(Clone, Debug)]
pub struct Sub {
    pub start: Point,
    pub segs: Vec<Seg>,
}

/// One point of the centre line: left and right edge, and where it came from.
#[derive(Clone, Copy)]
struct Knot {
    pos: Point,
    /// Towards the right edge (the shader's side +1).
    normal: Point,
    radius: f32,
}

impl Knot {
    fn of(v: &Vertex) -> Knot {
        Knot { pos: v.pos, normal: v.normal, radius: v.radius }
    }

    fn edge(&self, side: f32) -> Point {
        [self.pos[0] + self.normal[0] * self.radius * side, self.pos[1] + self.normal[1] * self.radius * side]
    }
}

/// Reads the ribbons back out of the shape: pairs of vertices along the line, then two caps of
/// four vertices each (see `ink::ribbon`). A dot is two caps without a line.
pub fn outlines(shape: &Shape) -> Vec<Sub> {
    let v = &shape.vertices;
    let is_cap = |i: usize| v.get(i + 2).is_some_and(|w| w.along != 0.0);
    let mut out = vec![];
    let mut line: Vec<Knot> = vec![];
    let mut i = 0;
    while i + 1 < v.len() {
        if !is_cap(i) {
            line.push(Knot::of(&v[i]));
            i += 2;
            continue;
        }
        let (start, end) = (Knot::of(&v[i]), v.get(i + 4).map_or(Knot::of(&v[i]), Knot::of));
        if line.is_empty() {
            out.push(circle(start.pos, start.radius));
        } else {
            ribbon(&mut out, &line, start, end);
            line.clear();
        }
        i += 8;
    }
    out
}

fn area(points: &[Point]) -> f32 {
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f32>() / 2.0
}

fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let turn = |o: Point, p: Point, q: Point| (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0]);
    turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0
}

/// Runs of well formed pieces become one outline each. A piece folded over itself (a radius wider
/// than the bend) is filled as two triangles instead.
fn ribbon(out: &mut Vec<Sub>, line: &[Knot], start: Knot, end: Knot) {
    let last = line.len() - 1;
    let mut from = 0;
    for i in 0..last {
        let quad = [line[i].edge(-1.0), line[i + 1].edge(-1.0), line[i + 1].edge(1.0), line[i].edge(1.0)];
        let simple = area(&quad) > 0.0 && !crosses(quad[0], quad[1], quad[2], quad[3]) && !crosses(quad[1], quad[2], quad[3], quad[0]);
        if simple {
            continue;
        }
        if i > from {
            out.push(strip(&line[from..=i], (from == 0).then_some(start), None));
        }
        for mut t in [[quad[0], quad[1], quad[3]], [quad[3], quad[1], quad[2]]] {
            if area(&t) < 0.0 {
                t.swap(1, 2);
            }
            out.push(Sub { start: t[0], segs: vec![Seg::Line(t[1]), Seg::Line(t[2])] });
        }
        if i == 0 {
            out.push(cap_alone(start, -1.0));
        }
        from = i + 1;
    }
    if from < last {
        out.push(strip(&line[from..], (from == 0).then_some(start), Some(end)));
    } else {
        out.push(cap_alone(end, 1.0));
        if last == 0 {
            out.push(cap_alone(start, -1.0));
        }
    }
}

/// Left edge forward, the end's half circle, right edge back, the start's half circle.
fn strip(line: &[Knot], start: Option<Knot>, end: Option<Knot>) -> Sub {
    let first = line[0].edge(-1.0);
    let mut segs: Vec<Seg> = line[1..].iter().map(|k| Seg::Line(k.edge(-1.0))).collect();
    if let Some(k) = end {
        half_circle(&mut segs, k, 1.0);
    }
    segs.extend(line.iter().rev().map(|k| Seg::Line(k.edge(1.0))));
    if let Some(k) = start {
        half_circle(&mut segs, k, -1.0);
    }
    Sub { start: first, segs }
}

fn cap_alone(k: Knot, along: f32) -> Sub {
    let start = k.edge(-along);
    let mut segs = vec![];
    half_circle(&mut segs, k, along);
    Sub { start, segs }
}

/// Bézier control distance for a quarter circle.
const KAPPA: f32 = 0.552_284_8;

/// From `edge(-along)` over the tip to `edge(along)`: forward at the end, backward at the start.
fn half_circle(segs: &mut Vec<Seg>, k: Knot, along: f32) {
    let r = k.radius;
    let n = [-k.normal[0] * along, -k.normal[1] * along];
    let t = [k.normal[1] * along, -k.normal[0] * along];
    let at = |a: f32, b: f32| [k.pos[0] + (n[0] * a + t[0] * b) * r, k.pos[1] + (n[1] * a + t[1] * b) * r];
    segs.push(Seg::Curve(at(1.0, KAPPA), at(KAPPA, 1.0), at(0.0, 1.0)));
    segs.push(Seg::Curve(at(-KAPPA, 1.0), at(-1.0, KAPPA), at(-1.0, 0.0)));
}

/// A full circle turning like the ribbons.
pub fn circle(at: Point, r: f32) -> Sub {
    let k = Knot { pos: at, normal: [0.0, 1.0], radius: r };
    let mut segs = vec![];
    half_circle(&mut segs, k, 1.0);
    half_circle(&mut segs, k, -1.0);
    Sub { start: k.edge(-1.0), segs }
}

/// The path as straight pieces no further than `tolerance` from the curves.
pub fn flatten(sub: &Sub, tolerance: f32) -> Vec<Point> {
    let mut out = vec![sub.start];
    let mut from = sub.start;
    for seg in &sub.segs {
        match *seg {
            Seg::Line(to) => {
                out.push(to);
                from = to;
            }
            Seg::Curve(a, b, to) => {
                let bend = |p: Point, q: Point, r: Point| (p[0] - 2.0 * q[0] + r[0]).hypot(p[1] - 2.0 * q[1] + r[1]);
                let steps = ((0.75 * bend(from, a, b).max(bend(a, b, to)) / tolerance).sqrt().ceil() as usize).clamp(1, 32);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    out.push(std::array::from_fn(|k| w[0] * from[k] + w[1] * a[k] + w[2] * b[k] + w[3] * to[k]));
                }
                from = to;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ink::{LineStyle, PenType, Pt, Stroke, Tip};

    fn winding(subs: &[Sub], p: Point) -> i32 {
        let mut n = 0;
        for s in subs {
            let pts = flatten(s, 0.01);
            for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                if (a[1] <= p[1]) != (b[1] <= p[1]) && a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p[0] {
                    n += if b[1] > a[1] { 1 } else { -1 };
                }
            }
        }
        n
    }

    fn stroke(width: f32, points: &[(f32, f32)]) -> Stroke {
        let tip = Tip::Pen { kind: PenType::Ballpoint, line: LineStyle::Solid, pressure: 0, nib: 0 };
        // A few samples per side, so corners stay nearly sharp and tight.
        let mut dense = vec![points[0]];
        for w in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            dense.extend((1..=12).map(|k| (x0 + (x1 - x0) * k as f32 / 12.0, y0 + (y1 - y0) * k as f32 / 12.0)));
        }
        let pts = dense.iter().enumerate().map(|(i, &(x, y))| Pt { x, y, pressure: 0.5, t: i as f32 * 8.0 }).collect();
        Stroke::new(tip, [0, 0, 0, 255], width, pts)
    }

    #[test]
    fn overlaps_and_tight_bends_have_no_holes() {
        // A thick line that bends tighter than it is wide, turns back and crosses itself.
        let s = stroke(20.0, &[(0.0, 0.0), (30.0, 0.0), (34.0, 3.0), (33.0, 8.0), (28.0, 9.0), (0.0, 9.0), (15.0, -30.0), (15.0, 30.0)]);
        let subs = outlines(&s.shape);
        // Every sample, and places well inside the ink around it, are filled.
        for p in &s.pts {
            for (dx, dy) in [(0.013, 0.017), (5.0, 0.3), (-5.0, 0.3), (0.3, 5.0), (0.3, -5.0)] {
                assert!(winding(&subs, [p.x + dx, p.y + dy]) != 0, "hole at {dx} {dy} from {} {}", p.x, p.y);
            }
        }
        assert_eq!(winding(&subs, [70.0, 0.0]), 0);
    }

    #[test]
    fn a_line_is_round_ended_and_a_dot_is_a_circle() {
        let line = outlines(&stroke(10.0, &[(0.0, 0.0), (20.0, 0.0)]).shape);
        assert_eq!(line.len(), 1);
        for inside in [[-4.8, 0.0], [24.8, 0.0], [10.0, 4.9], [10.0, -4.9]] {
            assert_eq!(winding(&line, inside), 1, "{inside:?}");
        }
        for outside in [[-5.2, 0.0], [25.2, 0.0], [10.0, 5.2], [-4.0, 4.0]] {
            assert_eq!(winding(&line, outside), 0, "{outside:?}");
        }
        let dot = outlines(&stroke(10.0, &[(3.0, 3.0)]).shape);
        assert_eq!(winding(&dot, [3.0, 7.9]).abs(), 1);
        assert_eq!(winding(&dot, [7.9, 3.0]).abs(), 1);
        assert_eq!(winding(&dot, [7.0, 7.0]), 0);
    }
}
