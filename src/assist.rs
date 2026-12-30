//! Pen assistance in page coordinates. Never substitute a shape for a short letter.
use crate::ink::Pt;
use eframe::egui::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

fn xy(p: Pt) -> Vec2 {
    vec2(p.x, p.y)
}

pub fn smooth(prev: Pt, mut p: Pt, level: u8, scale: f32) -> Pt {
    if level > 0 {
        let dt = (p.t - prev.t).clamp(1., 100.);
        let lag = 8. * level as f32;
        let k = 1. - (-dt / lag - (xy(p) - xy(prev)).length() * scale / (level as f32 * 3.)).exp();
        let q = xy(prev) + (xy(p) - xy(prev)) * k;
        p.x = q.x;
        p.y = q.y;
    }
    p
}

fn path(nodes: &[Vec2], pressure: f32) -> Vec<Pt> {
    let mut pts = vec![];
    for pair in nodes.windows(2) {
        let d = pair[1] - pair[0];
        let n = (d.length() / 4.).ceil().clamp(1., 600.) as usize;
        for j in (if pts.is_empty() { 0 } else { 1 })..=n {
            let v = pair[0] + d * (j as f32 / n as f32);
            pts.push(Pt {
                x: v.x,
                y: v.y,
                pressure,
                t: pts.len() as f32 * 5.,
            });
        }
    }
    pts
}

pub fn line(pts: &[Pt], snap: bool, marker: bool) -> Vec<Pt> {
    let a = xy(pts[0]);
    let mut d = xy(*pts.last().unwrap()) - a;
    if snap || marker {
        let step = if marker { FRAC_PI_2 } else { FRAC_PI_4 };
        let theta = d.angle();
        let target = (theta / step).round() * step;
        if (target - theta).abs() <= 6f32.to_radians() {
            let unit = Vec2::angled(target);
            d = unit * d.dot(unit);
        }
    }
    path(&[a, a + d], pts[pts.len() / 2].pressure)
}

pub fn guess(pts: &[Pt], scale: f32) -> Option<Vec<Pt>> {
    if pts.len() < 4 {
        return None;
    }
    let (mut lo, mut hi) = (xy(pts[0]), xy(pts[0]));
    let mut length = 0.;
    for w in pts.windows(2) {
        let v = xy(w[1]);
        lo = lo.min(v);
        hi = hi.max(v);
        length += (v - xy(w[0])).length();
    }
    let size = hi - lo;
    if size.min_elem() * scale < 14.
        || size.max_elem() * scale < 35.
        || (xy(pts[0]) - xy(*pts.last()?)).length() > size.max_elem() * 0.29
        || length > size.x.mul_add(2.8, size.y * 2.8)
    {
        return None;
    }
    let center = (hi + lo) * 0.5;
    let mut r = size * 0.5;
    let samples: Vec<_> = pts.iter().map(|p| (xy(*p) - center) / r).collect();
    let mut best = 0.145;
    let mut result = None;
    for kind in 0..5 {
        let mut nodes = match kind {
            0 => vec![vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)],
            1 => vec![vec2(0., -1.), vec2(1., 0.), vec2(0., 1.), vec2(-1., 0.)],
            2 => vec![vec2(0., -1.), vec2(1., 1.), vec2(-1., 1.)],
            3 => vec![vec2(-1., -1.), vec2(1., -1.), vec2(0., 1.)],
            _ => (0..80).map(|j| Vec2::angled(TAU * j as f32 / 80.)).collect(),
        };
        nodes.push(nodes[0]);
        let mut error = 0.;
        for p in &samples {
            let dist = nodes
                .windows(2)
                .map(|w| {
                    let d = w[1] - w[0];
                    let v = *p - w[0];
                    (v - d * (v.dot(d) / d.length_sq()).clamp(0., 1.)).length()
                })
                .fold(f32::INFINITY, f32::min);
            error += dist * dist;
        }
        let score = (error / samples.len() as f32).sqrt();
        if score < best && nodes.iter().all(|v| samples.iter().any(|p| (*p - *v).length() < 0.45)) {
            best = score;
            result = Some(nodes);
        }
    }
    let mut nodes = result?;
    if r.min_elem() > 0.83 * r.max_elem() {
        r = Vec2::splat((r.x + r.y) / 2.);
    }
    for v in &mut nodes {
        *v = center + *v * r;
    }
    Some(path(&nodes, pts[pts.len() / 2].pressure))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snap_and_shapes() {
        let p = path(&[Vec2::ZERO, vec2(90., 94.)], 0.5);
        let l = line(&p, true, false);
        let b = l.last().unwrap();
        assert!((b.x - b.y).abs() < 0.001);
        let h = line(&path(&[Vec2::ZERO, vec2(90., 4.)], 0.5), false, true);
        assert_eq!(h.last().unwrap().y, 0.);
        let sq = path(&[Vec2::ZERO, vec2(100., 1.), vec2(99., 94.), vec2(0., 95.), Vec2::ZERO], 0.5);
        assert!(guess(&sq, 1.).is_some());
        let circle: Vec<_> = (0..=60).map(|i| Vec2::angled(i as f32 * TAU / 60.) * 50.).collect();
        assert!(guess(&path(&circle, 0.5), 1.).is_some());
        assert!(guess(&p, 1.).is_none());
        assert!(smooth(p[0], p[1], 7, 1.).x < p[1].x);
    }
}
