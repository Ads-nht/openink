//! Ink: what a pen is, how a stroke gets its shape, and what the eraser does to it.
//! Page coordinates are points (1/72 inch), y down. Nothing here knows about the UI.

use serde::{Deserialize, Serialize};

pub type Rgba = [u8; 4];

/// Openink's highlighter opacity (0x60).
pub const HIGHLIGHTER_ALPHA: u8 = 0x60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PenType {
    #[default]
    Ballpoint,
    Fountain,
    Calligraphy,
    Brush,
}

impl PenType {
    pub const ALL: [PenType; 4] = [PenType::Ballpoint, PenType::Fountain, PenType::Calligraphy, PenType::Brush];

    pub fn label(self) -> &'static str {
        match self {
            PenType::Ballpoint => crate::lang::t("Ballpoint"),
            PenType::Fountain => crate::lang::t("Fountain"),
            PenType::Calligraphy => crate::lang::t("Calligraphy"),
            PenType::Brush => crate::lang::t("Brush"),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            PenType::Ballpoint => crate::lang::t("Even lines for every day"),
            PenType::Fountain => crate::lang::t("Livelier lines, fine ends"),
            PenType::Calligraphy => crate::lang::t("Flat nib, thick and thin"),
            PenType::Brush => crate::lang::t("Hair-thin to very thick"),
        }
    }

    /// Smallest and largest width, and the three starting presets, in points.
    pub fn widths(self) -> (f32, f32, [f32; 3]) {
        match self {
            PenType::Ballpoint => (0.1, 20.0, [0.8, 1.35, 2.2]),
            PenType::Fountain => (0.2, 20.0, [1.0, 1.6, 2.6]),
            PenType::Calligraphy => (0.5, 40.0, [2.5, 4.0, 7.0]),
            PenType::Brush => (0.5, 40.0, [2.5, 4.5, 8.0]),
        }
    }

    /// The pressure level a pen starts with (0..=10). A flat nib hardly reacts to pressure.
    pub fn start_pressure(self) -> u8 {
        if self == PenType::Calligraphy { 0 } else { 5 }
    }
}

pub const HIGHLIGHTER_WIDTHS: (f32, f32, [f32; 3]) = (2.0, 60.0, [7.0, 11.0, 16.0]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
    LongDash,
    Dotted,
}

impl LineStyle {
    pub const ALL: [LineStyle; 4] = [LineStyle::Solid, LineStyle::Dashed, LineStyle::LongDash, LineStyle::Dotted];

    pub fn label(self) -> &'static str {
        match self {
            LineStyle::Solid => crate::lang::t("Solid"),
            LineStyle::Dashed => crate::lang::t("Dashed"),
            LineStyle::LongDash => crate::lang::t("Long dash"),
            LineStyle::Dotted => crate::lang::t("Dotted"),
        }
    }

    /// Dash length and period, as multiples of the width.
    fn pattern(self) -> Option<(f32, f32)> {
        match self {
            LineStyle::Solid => None,
            LineStyle::Dashed => Some((3.0, 5.0)),
            LineStyle::LongDash => Some((7.0, 10.0)),
            LineStyle::Dotted => Some((1.0, 2.6)),
        }
    }
}

/// Everything that makes a stroke look as it does, apart from colour and width.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tip {
    /// `pressure` 0..=10: how much the width follows the pen's pressure. `nib` in degrees.
    Pen { kind: PenType, line: LineStyle, pressure: u8, nib: i32 },
    Highlighter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    /// Milliseconds since the stroke began.
    pub t: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bounds {
    pub const EMPTY: Bounds = Bounds { x0: f32::MAX, y0: f32::MAX, x1: f32::MIN, y1: f32::MIN };

    pub fn add(&mut self, x: f32, y: f32, r: f32) {
        self.x0 = self.x0.min(x - r);
        self.y0 = self.y0.min(y - r);
        self.x1 = self.x1.max(x + r);
        self.y1 = self.y1.max(y + r);
    }

    pub fn union(&mut self, o: &Bounds) {
        self.x0 = self.x0.min(o.x0);
        self.y0 = self.y0.min(o.y0);
        self.x1 = self.x1.max(o.x1);
        self.y1 = self.y1.max(o.y1);
    }

    pub fn overlaps(&self, o: &Bounds) -> bool {
        self.x0 <= o.x1 && self.x1 >= o.x0 && self.y0 <= o.y1 && self.y1 >= o.y0
    }

    pub fn is_empty(&self) -> bool {
        self.x0 > self.x1
    }
}

#[derive(Clone, Debug)]
pub struct Stroke {
    pub tip: Tip,
    pub color: Rgba,
    pub width: f32,
    pub pts: Vec<Pt>,
    pub bounds: Bounds,
    /// Ready for the graphics card; rebuilt with [`Stroke::reshape`].
    pub shape: Shape,
}

impl Stroke {
    pub fn new(tip: Tip, color: Rgba, width: f32, pts: Vec<Pt>) -> Stroke {
        let mut s = Stroke { tip, color, width, pts, bounds: Bounds::EMPTY, shape: Shape::default() };
        s.reshape();
        s
    }

    /// Call after changing points, colour, width or tip.
    pub fn reshape(&mut self) {
        self.shape = shape(self);
        self.bounds = Bounds::EMPTY;
        for p in &self.pts {
            self.bounds.add(p.x, p.y, self.width);
        }
    }

    pub fn is_highlighter(&self) -> bool {
        self.tip == Tip::Highlighter
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        for p in &mut self.pts {
            p.x += dx;
            p.y += dy;
        }
        self.reshape();
    }
}

/// One corner of a stroke's ribbon. The shader pushes `pos` outwards by `side`/`along` times the
/// radius plus a pixel, and fades the edge there, so ink is smooth at every zoom.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub pos: [f32; 2],
    /// Unit normal of the line here; the tangent is it turned by 90°.
    pub normal: [f32; 2],
    pub radius: f32,
    /// -1 or 1: which side of the line.
    pub side: f32,
    /// -1 / 0 / 1: past the start, on the line, past the end (round caps).
    pub along: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Knot {
    x: f32,
    y: f32,
    r: f32,
}

/// Width factor for a pressure, as in Openink's PenPressure and Brushes.
pub fn pressure_factor(kind: PenType, level: u8, pressure: f32) -> f32 {
    if level == 0 {
        return 1.0;
    }
    // (from, to, thin, thick) at the normal level 5 and at the strongest level 10.
    let (n, s) = match kind {
        PenType::Ballpoint => ([0.0, 1.0, 0.3, 1.5], [0.15, 0.8, 0.05, 2.0]),
        PenType::Fountain => ([0.0, 0.9, 0.3, 1.9], [0.15, 0.6, 0.05, 2.0]),
        PenType::Calligraphy => ([0.0, 0.9, 0.55, 1.55], [0.1, 0.7, 0.1, 1.9]),
        PenType::Brush => ([0.03, 0.85, 0.08, 2.1], [0.15, 0.65, 0.03, 2.1]),
    };
    let level = level.min(10) as f32;
    let r: [f32; 4] = if level <= 5.0 {
        let k = level / 5.0;
        [n[0], n[1], 1.0 + (n[2] - 1.0) * k, 1.0 + (n[3] - 1.0) * k]
    } else {
        let k = (level - 5.0) / 5.0;
        std::array::from_fn(|i| n[i] + (s[i] - n[i]) * k)
    };
    let mut x = ((pressure - r[0]) / (r[1] - r[0])).clamp(0.0, 1.0);
    if kind == PenType::Ballpoint {
        x = ease_out(x);
    }
    r[2] + (r[3] - r[2]) * x
}

fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x) * (1.0 - x)
}

fn shape(s: &Stroke) -> Shape {
    let mut out = Shape::default();
    let knots = knots(s);
    if knots.is_empty() {
        return out;
    }
    let pattern = match s.tip {
        Tip::Pen { kind: PenType::Ballpoint, line, .. } => line.pattern(),
        _ => None,
    };
    match pattern {
        Some((dash, period)) => {
            // The round ends are part of a dash's length.
            for piece in dashes(&knots, ((dash - 1.0) * s.width).max(0.0), period * s.width) {
                ribbon(&mut out, &piece, s.color);
            }
        }
        None => ribbon(&mut out, &knots, s.color),
    }
    out
}

/// The centre line, smoothed, with a radius at every point.
fn knots(s: &Stroke) -> Vec<Knot> {
    let half = s.width / 2.0;
    let n = s.pts.len();
    if n == 0 {
        return vec![];
    }
    let mut dist = vec![0.0f32; n];
    for i in 1..n {
        dist[i] = dist[i - 1] + (s.pts[i].x - s.pts[i - 1].x).hypot(s.pts[i].y - s.pts[i - 1].y);
    }
    let total = dist[n - 1];
    let mut smooth_pressure = s.pts[0].pressure;
    let mut smooth_speed = 0.0f32;
    let raw: Vec<Knot> = (0..n)
        .map(|i| {
            let p = s.pts[i];
            let factor = match s.tip {
                Tip::Highlighter => 1.0,
                Tip::Pen { kind, pressure, nib, .. } => {
                    let dt = if i > 0 { (p.t - s.pts[i - 1].t).max(0.0) } else { 0.0 };
                    // Short response times take the noise out of the pressure.
                    let tau = match kind {
                        PenType::Ballpoint => 16.0,
                        PenType::Brush => 30.0,
                        _ => 24.0,
                    };
                    smooth_pressure += (p.pressure - smooth_pressure) * (1.0 - (-dt / tau).exp());
                    let mut f = pressure_factor(kind, pressure, smooth_pressure);
                    if kind == PenType::Fountain {
                        // Slow strokes leave more ink, fast ones less.
                        if dt > 0.0 {
                            let speed = (dist[i] - dist[i - 1]) / s.width / (dt / 1000.0);
                            smooth_speed += (speed - smooth_speed) * (1.0 - (-dt / 70.0f32).exp());
                        }
                        let k = ease_out(((smooth_speed - 10.0) / 210.0).clamp(0.0, 1.0));
                        f *= 1.12 + (0.72 - 1.12) * k;
                        f *= fine_ends(dist[i], total, s.width, 0.45, 1.5, 1.5);
                    }
                    if kind == PenType::Brush {
                        f *= fine_ends(dist[i], total, s.width, 0.2, 2.0, 2.5);
                    }
                    if kind == PenType::Calligraphy {
                        f *= nib_factor(&s.pts, i, nib);
                    }
                    f
                }
            };
            Knot { x: p.x, y: p.y, r: half * factor }
        })
        .collect();
    curve(&raw)
}

/// Lines start and stop thin. A dot is all ends, so it keeps its width or it would vanish.
fn fine_ends(at: f32, total: f32, width: f32, thin: f32, start: f32, end: f32) -> f32 {
    if total < 3.0 * width {
        return 1.0;
    }
    let a = ease_out((at / (start * width)).clamp(0.0, 1.0));
    let b = ease_out(((total - at) / (end * width)).clamp(0.0, 1.0));
    thin + (1.0 - thin) * a * b
}

/// How wide a flat nib (0.16 as thick as it is broad) writes in the direction of travel.
fn nib_factor(pts: &[Pt], i: usize, nib: i32) -> f32 {
    let a = pts[i.saturating_sub(2)];
    let b = pts[(i + 2).min(pts.len() - 1)];
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx.hypot(dy) < 1e-4 {
        return 0.7;
    }
    let between = dy.atan2(dx) + (nib as f32).to_radians();
    (between.sin().powi(2) + (0.16 * between.cos()).powi(2)).sqrt()
}

/// A smooth curve through the midpoints of the samples, split finely enough to look round.
fn curve(raw: &[Knot]) -> Vec<Knot> {
    if raw.len() < 3 {
        return raw.to_vec();
    }
    let mid = |a: Knot, b: Knot| Knot { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0, r: (a.r + b.r) / 2.0 };
    let mut out = vec![raw[0]];
    let mut from = raw[0];
    for i in 1..raw.len() - 1 {
        let (c, to) = (raw[i], if i + 2 == raw.len() { raw[i + 1] } else { mid(raw[i], raw[i + 1]) });
        let (ax, ay, bx, by) = (c.x - from.x, c.y - from.y, to.x - c.x, to.y - c.y);
        // How far the curve bows out from a straight line decides the number of pieces.
        let bow = (bx - ax).hypot(by - ay) / 4.0;
        let steps = ((bow / 0.02).sqrt().ceil() as usize).clamp(1, 16);
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
            out.push(Knot {
                x: u * from.x + v * c.x + w * to.x,
                y: u * from.y + v * c.y + w * to.y,
                r: u * from.r + v * c.r + w * to.r,
            });
        }
        from = to;
    }
    out
}

fn dashes(knots: &[Knot], dash: f32, period: f32) -> Vec<Vec<Knot>> {
    let mut out = vec![];
    let mut piece = vec![knots[0]];
    let mut at = 0.0f32; // inside the current period
    for pair in knots.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len = (b.x - a.x).hypot(b.y - a.y);
        let mut done = 0.0;
        while len - done > 1e-5 {
            let target = if at < dash { dash } else { period };
            let step = (target - at).min(len - done);
            done += step;
            at += step;
            let t = done / len;
            let k = Knot { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, r: a.r + (b.r - a.r) * t };
            if !piece.is_empty() {
                piece.push(k);
            }
            if at >= period - 1e-4 {
                at = 0.0;
                piece = vec![k];
            } else if at >= dash - 1e-4 && !piece.is_empty() {
                out.push(std::mem::take(&mut piece));
            }
        }
    }
    // A dash that would only just begin at the very end is left out.
    if piece.len() > 1 || out.is_empty() {
        out.push(piece);
    }
    out
}

fn ribbon(out: &mut Shape, knots: &[Knot], color: Rgba) {
    // Points on top of each other have no direction.
    let mut line: Vec<Knot> = Vec::with_capacity(knots.len());
    for k in knots {
        match line.last_mut() {
            Some(l) if (k.x - l.x).hypot(k.y - l.y) < 0.01 => l.r = l.r.max(k.r),
            _ => line.push(*k),
        }
    }
    if line.len() == 1 {
        // A dot: two caps back to back.
        cap(out, line[0], [0.0, 1.0], color, -1.0);
        cap(out, line[0], [0.0, 1.0], color, 1.0);
        return;
    }
    let dir = |i: usize| {
        let (a, b) = (line[i], line[i + 1]);
        let l = (b.x - a.x).hypot(b.y - a.y);
        [(b.x - a.x) / l, (b.y - a.y) / l]
    };
    let mut start = 0;
    while start + 1 < line.len() {
        // A ribbon runs until the line turns sharply; round caps join it to the next one.
        let mut end = start + 1;
        while end + 1 < line.len() {
            let (a, b) = (dir(end - 1), dir(end));
            if a[0] * b[0] + a[1] * b[1] < 0.6 {
                break;
            }
            end += 1;
        }
        let base = out.vertices.len() as u32;
        for i in start..=end {
            let a = if i > start { dir(i - 1) } else { dir(i) };
            let b = if i < end { dir(i) } else { dir(i - 1) };
            let (tx, ty) = (a[0] + b[0], a[1] + b[1]);
            let l = tx.hypot(ty).max(1e-6);
            let normal = [-ty / l, tx / l];
            for side in [-1.0, 1.0] {
                out.vertices.push(Vertex { pos: [line[i].x, line[i].y], normal, radius: line[i].r, side, along: 0.0, color });
            }
            if i > start {
                let v = base + 2 * (i - start) as u32;
                out.indices.extend([v - 2, v - 1, v, v, v - 1, v + 1]);
            }
        }
        let (a, b) = (dir(start), dir(end - 1));
        cap(out, line[start], [-a[1], a[0]], color, -1.0);
        cap(out, line[end], [-b[1], b[0]], color, 1.0);
        start = end;
    }
}

fn cap(out: &mut Shape, k: Knot, normal: [f32; 2], color: Rgba, along: f32) {
    let v = out.vertices.len() as u32;
    for (side, along) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, along), (1.0, along)] {
        out.vertices.push(Vertex { pos: [k.x, k.y], normal, radius: k.r, side, along, color });
    }
    out.indices.extend([v, v + 1, v + 2, v + 2, v + 1, v + 3]);
}

// ---- Eraser ------------------------------------------------------------------------------------

fn point_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 < 1e-9 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

pub(crate) fn segment_to_segment(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> f32 {
    let cross = |o: [f32; 2], p: [f32; 2], q: [f32; 2]| (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0]);
    if cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0 {
        return 0.0;
    }
    point_to_segment(a, c, d)
        .min(point_to_segment(b, c, d))
        .min(point_to_segment(c, a, b))
        .min(point_to_segment(d, a, b))
}

fn path_bounds(from: [f32; 2], to: [f32; 2], r: f32) -> Bounds {
    let mut b = Bounds::EMPTY;
    b.add(from[0], from[1], r);
    b.add(to[0], to[1], r);
    b
}

/// Does the eraser, moving `from`..`to` with radius `r`, touch this stroke?
pub fn touches(s: &Stroke, from: [f32; 2], to: [f32; 2], r: f32) -> bool {
    if !s.bounds.overlaps(&path_bounds(from, to, r)) {
        return false;
    }
    let reach = r + s.width / 2.0;
    if s.pts.len() == 1 {
        return point_to_segment([s.pts[0].x, s.pts[0].y], from, to) <= reach;
    }
    s.pts.windows(2).any(|w| segment_to_segment([w[0].x, w[0].y], [w[1].x, w[1].y], from, to) <= reach)
}

/// Rubs out only the part the eraser passes over. None: not touched. Otherwise what is left.
pub fn cut(s: &Stroke, from: [f32; 2], to: [f32; 2], r: f32) -> Option<Vec<Stroke>> {
    if !touches(s, from, to, r) {
        return None;
    }
    let reach = r + s.width / 2.0;
    // A swept eraser is convex. A segment can therefore cross its boundary
    // at most twice. Find both cuts from the outside, even for a grazing
    // pass with both endpoints outside or a glyph shorter than the radius.
    let outside = |p: Pt| point_to_segment([p.x, p.y], from, to) > reach;
    let crossing = |a: Pt, b: Pt| {
        let mut lo = 0.;
        let mut hi = 1.;
        let at = |t: f32| Pt {
            x: a.x + (b.x - a.x) * t,
            y: a.y + (b.y - a.y) * t,
            pressure: a.pressure + (b.pressure - a.pressure) * t,
            t: a.t + (b.t - a.t) * t,
        };
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            let p = at(mid);
            if segment_to_segment([a.x,a.y], [p.x,p.y], from, to) > reach {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        at(lo)
    };
    let mut pieces = Vec::new();
    let mut current = Vec::new();
    if outside(s.pts[0]) { current.push(s.pts[0]); }
    for pair in s.pts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if segment_to_segment([a.x,a.y], [b.x,b.y], from, to) > reach {
            current.push(b);
            continue;
        }
        if outside(a) {
            current.push(crossing(a, b));
            pieces.push(std::mem::take(&mut current));
        }
        if outside(b) {
            current.extend([crossing(b, a), b]);
        }
    }
    if !current.is_empty() { pieces.push(current); }
    Some(pieces.into_iter().filter(|p| p.len() >= 2).map(|p| Stroke::new(s.tip, s.color, s.width, p)).collect())
}

/// Is most of the stroke inside the lasso loop?
pub fn inside(s: &Stroke, polygon: &[[f32; 2]]) -> bool {
    if polygon.len() < 3 || s.pts.is_empty() {
        return false;
    }
    let within = |p: &Pt| {
        let mut odd = false;
        let mut j = polygon.len() - 1;
        for i in 0..polygon.len() {
            let (a, b) = (polygon[i], polygon[j]);
            if (a[1] > p.y) != (b[1] > p.y) && p.x < (b[0] - a[0]) * (p.y - a[1]) / (b[1] - a[1]) + a[0] {
                odd = !odd;
            }
            j = i;
        }
        odd
    };
    s.pts.iter().filter(|p| within(p)).count() * 2 > s.pts.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEN: Tip = Tip::Pen { kind: PenType::Ballpoint, line: LineStyle::Solid, pressure: 5, nib: 45 };

    fn line(tip: Tip) -> Stroke {
        let pts = (0..=100).map(|i| Pt { x: i as f32, y: 0.0, pressure: 0.5, t: i as f32 * 4.0 }).collect();
        Stroke::new(tip, [0, 0, 0, 255], 2.0, pts)
    }

    #[test]
    fn harder_press_is_wider() {
        for kind in PenType::ALL {
            assert!(pressure_factor(kind, 5, 0.9) > pressure_factor(kind, 5, 0.1), "{kind:?}");
            assert_eq!(pressure_factor(kind, 0, 0.9), 1.0);
        }
        assert!((pressure_factor(PenType::Ballpoint, 5, 0.0) - 0.3).abs() < 1e-5);
        assert!((pressure_factor(PenType::Ballpoint, 5, 1.0) - 1.5).abs() < 1e-5);
    }

    #[test]
    fn partial_eraser_leaves_two_pieces() {
        let left = cut(&line(PEN), [50.0, -10.0], [50.0, 10.0], 5.0).unwrap();
        assert_eq!(left.len(), 2);
        assert!(left[0].pts.last().unwrap().x < 44.5 && left[1].pts[0].x > 55.5);
        assert!(cut(&line(PEN), [50.0, 30.0], [60.0, 30.0], 5.0).is_none());
    }

    #[test]
    fn short_glyph_run_keeps_the_untouched_end() {
        let pts = [0., 2.].map(|x| Pt { x, y: 0., pressure: 0.5, t: x });
        let s = Stroke::new(PEN, [0; 4], 0.3, pts.to_vec());
        let left = cut(&s, [11., 0.], [11., 0.], 10.).unwrap();
        assert_eq!(left.len(), 1);
        assert!((left[0].pts.last().unwrap().x - 0.85).abs() < 0.01);
    }

    #[test]
    fn shapes_are_sound() {
        let mut tips = vec![Tip::Highlighter];
        for kind in PenType::ALL {
            for l in LineStyle::ALL {
                tips.push(Tip::Pen { kind, line: l, pressure: 5, nib: 45 });
            }
        }
        for tip in tips {
            let s = line(tip);
            assert!(!s.shape.indices.is_empty(), "{tip:?}");
            assert!(s.shape.indices.iter().all(|&i| (i as usize) < s.shape.vertices.len()));
            assert!(s.shape.vertices.iter().all(|v| v.pos[0].is_finite() && v.normal[0].is_finite() && v.radius > 0.0));
        }
    }

    #[test]
    fn a_dot_and_a_hairpin_have_a_shape() {
        let p = |x: f32, y: f32| Pt { x, y, pressure: 0.5, t: 0.0 };
        assert!(!Stroke::new(PEN, [0; 4], 2.0, vec![p(1.0, 1.0)]).shape.indices.is_empty());
        let back = Stroke::new(PEN, [0; 4], 2.0, vec![p(0.0, 0.0), p(10.0, 0.0), p(0.0, 0.0)]);
        assert!(back.shape.vertices.iter().all(|v| v.normal[0].is_finite()));
    }

    #[test]
    fn dashes_have_gaps() {
        let k = [Knot { x: 0.0, y: 0.0, r: 1.0 }, Knot { x: 100.0, y: 0.0, r: 1.0 }];
        let d = dashes(&k, 4.0, 10.0);
        assert_eq!(d.len(), 10);
        assert!((d[1][0].x - 10.0).abs() < 0.01 && (d[1].last().unwrap().x - 14.0).abs() < 0.01);
    }

    #[test]
    fn lasso_picks_what_it_circles() {
        let loop_ = [[-5.0, -5.0], [105.0, -5.0], [105.0, 5.0], [-5.0, 5.0]];
        assert!(inside(&line(PEN), &loop_));
        assert!(!inside(&line(PEN), &loop_.map(|p| [p[0], p[1] + 50.0])));
    }
}
