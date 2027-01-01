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
        // Stabilize slow strokes, but keep fast strokes within two screen points of the tip.
        let delta = xy(p) - xy(prev);
        let distance = delta.length() * scale;
        let strength = level as f32;
        let lag = (-dt / (5. * strength) - distance / (2. * strength)).exp();
        let q = xy(p) - delta * lag.min(2. / distance.max(0.01));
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

// A paused pen can resume drawing a loop. Never collapse that path onto its chord.
pub fn line_like(pts: &[Pt]) -> bool {
    if pts.len() < 2 { return false; }
    let chord = (xy(pts[0]) - xy(pts[pts.len()-1])).length();
    let length: f32 = pts.windows(2).map(|w| (xy(w[0])-xy(w[1])).length()).sum();
    chord > 0. && chord >= 0.78 * length
}

// Keep large loops out of handwriting even when no geometric template fits.
pub fn drawing_loop(pts: &[Pt], scale: f32) -> bool {
    if pts.len() < 4 { return false; }
    let start = xy(pts[0]);
    let end = xy(pts[pts.len()-1]);
    let (lo,hi) = pts.iter().fold((start,start), |(lo,hi), p| (lo.min(xy(*p)),hi.max(xy(*p))));
    let size = hi-lo;
    size.min_elem()*scale >= 14. && size.max_elem()*scale >= 35.
        && (start-end).length() <= size.max_elem()*0.35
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
            if kind == 4 {
                error += (p.length() - 1.).powi(2);
                continue;
            }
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
    fn adaptive_lag_and_closed_paths() {
        for level in 1..=10 {
            for x in 1..100 {
                let p = Pt { x:x as f32, y:0., t:1., pressure:0.5 };
                let q = smooth(Pt{x:0.,t:0.,..p},p,level,2.);
                assert!((p.x-q.x).abs()*2. <= 2.001);
            }
        }
        for points in [
            vec![vec2(50.,0.),vec2(100.,95.),vec2(0.,95.),vec2(51.,2.)],
            vec![vec2(50.,0.),vec2(100.,50.),vec2(50.,100.),vec2(0.,50.),vec2(49.,2.)],
            vec![Vec2::ZERO,vec2(150.,0.),vec2(150.,80.),vec2(0.,80.),Vec2::ZERO],
            (0..=60).map(|i| Vec2::angled(i as f32 * TAU / 60.) * vec2(80.,48.)).collect(),
        ] {
            let p = path(&points, 0.5);
            assert!(drawing_loop(&p,1.) && !line_like(&p));
            let fixed = guess(&p,1.).unwrap();
            assert!(drawing_loop(&fixed,1.) && fixed.len()>40);
        }
    }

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
