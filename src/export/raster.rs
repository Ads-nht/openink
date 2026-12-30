//! Pages as pictures, drawn off screen: an anti-aliased nonzero fill of the outlines.

use super::outline::{self, Sub};
use super::{Mark, Sheet, paper_marks};
use crate::ink::{HIGHLIGHTER_ALPHA, Rgba};
use std::path::Path;

const SCALE: f32 = 2.0;
/// Limits for huge canvases, as Openink's pictures of this size have them.
const MAX_SIDE: f32 = 4096.0;
const MAX_PIXELS: f32 = 12_000_000.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
}

/// Premultiplied RGBA.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

/// Points to pixels: (p - origin) * scale.
#[derive(Clone, Copy)]
struct View {
    origin: [f32; 2],
    scale: f32,
}

impl Picture {
    fn over(&mut self, i: usize, color: Rgba, cover: f32, blend: Blend) {
        let alpha = color[3] as f32 / 255.0 * cover;
        let old = self.pixels[i];
        let backdrop = old[3] as f32 / 255.0;
        for k in 0..3 {
            let source = color[k] as f32 / 255.0;
            let below = if backdrop > 0.0 { old[k] as f32 / 255.0 / backdrop } else { 0.0 };
            let mixed = match blend {
                Blend::Normal => source,
                Blend::Multiply => source * below,
                Blend::Screen => source + below - source * below,
            };
            // Where there is nothing underneath, the colour stays as it is.
            let seen = (1.0 - backdrop) * source + backdrop * mixed;
            self.pixels[i][k] = (alpha * seen * 255.0 + old[k] as f32 * (1.0 - alpha)).round() as u8;
        }
        self.pixels[i][3] = (alpha * 255.0 + old[3] as f32 * (1.0 - alpha)).round() as u8;
    }

    /// Fills closed polygons (in pixels) with the nonzero rule.
    fn fill(&mut self, polygons: &[Vec<[f32; 2]>], color: Rgba, blend: Blend) {
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for p in polygons.iter().flatten() {
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        let x0 = low[0].floor().max(0.0) as usize;
        let y0 = low[1].floor().max(0.0) as usize;
        let x1 = (high[0].ceil().max(0.0) as usize).min(self.width);
        let y1 = (high[1].ceil().max(0.0) as usize).min(self.height);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        // How much each edge changes the winding, pixel by pixel along the rows.
        let mut change = vec![0.0f32; (w + 2) * h];
        for polygon in polygons {
            for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
                let shift = |p: &[f32; 2]| [p[0] - x0 as f32, p[1] - y0 as f32];
                edge(&mut change, w, h, shift(a), shift(b));
            }
        }
        for y in 0..h {
            let mut winding = 0.0;
            for x in 0..w {
                winding += change[y * (w + 2) + x];
                let cover = winding.abs().min(1.0);
                if cover > 0.002 {
                    self.over((y + y0) * self.width + x + x0, color, cover, blend);
                }
            }
        }
    }

    fn fill_paths(&mut self, view: View, paths: &[Sub], color: Rgba, blend: Blend) {
        let polygons: Vec<Vec<[f32; 2]>> = paths
            .iter()
            .map(|s| {
                let points = outline::flatten(s, 0.1 / view.scale);
                points.iter().map(|p| [(p[0] - view.origin[0]) * view.scale, (p[1] - view.origin[1]) * view.scale]).collect()
            })
            .collect();
        self.fill(&polygons, color, blend);
    }

    /// PNG wants straight alpha.
    fn encode(&self) -> Result<Vec<u8>, String> {
        let mut data = Vec::with_capacity(self.pixels.len() * 4);
        for [r, g, b, a] in &self.pixels {
            let straight = |v: &u8| if *a == 0 { 0 } else { ((*v as u32 * 255 + *a as u32 / 2) / *a as u32).min(255) as u8 };
            data.extend([straight(r), straight(g), straight(b), *a]);
        }
        let mut out = vec![];
        let mut encoder = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().and_then(|mut w| w.write_image_data(&data)).map_err(|e| e.to_string())?;
        Ok(out)
    }
}

/// Adds one edge to the winding changes of a `w` × `h` area. Parts left or right of the area are
/// kept at its border, so the winding inside stays right.
fn edge(change: &mut [f32], w: usize, h: usize, a: [f32; 2], b: [f32; 2]) {
    if a[1] == b[1] {
        return;
    }
    let (sign, a, b) = if a[1] < b[1] { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b[0] - a[0]) / (b[1] - a[1]);
    let right = w as f32;
    let first = a[1].max(0.0).floor() as usize;
    let last = (b[1].min(h as f32).ceil().max(0.0)) as usize;
    for row in first..last {
        let top = a[1].max(row as f32);
        let bottom = b[1].min(row as f32 + 1.0);
        if bottom <= top {
            continue;
        }
        let at = |y: f32| a[0] + (y - a[1]) * slope;
        let (mut xa, mut xb) = (at(top), at(bottom));
        if xa > xb {
            (xa, xb) = (xb, xa);
        }
        let line = &mut change[row * (w + 2)..(row + 1) * (w + 2)];
        let height = (bottom - top) * sign;
        // Split where the edge leaves the area, then per pixel column.
        let span = xb - xa;
        let mut put = |x: f32, part: f32| {
            let x = x.clamp(0.0, right);
            let column = (x.floor() as usize).min(w);
            let inside = x - column as f32;
            line[column] += part * (1.0 - inside);
            line[column + 1] += part * inside;
        };
        if span < 1e-6 {
            put(xa, height);
            continue;
        }
        let outside_left = (0.0f32.min(xb) - xa).max(0.0);
        let outside_right = (xb - xa.max(right)).max(0.0);
        if outside_left > 0.0 {
            put(0.0, height * outside_left / span);
        }
        if outside_right > 0.0 {
            put(right, height * outside_right / span);
        }
        let (mut x, end) = (xa.max(0.0), xb.min(right));
        while x < end {
            let next = (x.floor() + 1.0).min(end);
            put((x + next) / 2.0, height * (next - x) / span);
            x = next;
        }
    }
}

fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> Sub {
    use outline::Seg::Line;
    Sub { start: [x0, y0], segs: vec![Line([x1, y0]), Line([x1, y1]), Line([x0, y1])] }
}

fn draw(sheet: &Sheet, assets: &Path, background: bool) -> Result<Picture, String> {
    let [width, height] = sheet.size;
    let scale = SCALE.min(MAX_SIDE / width.max(height)).min((MAX_PIXELS / (width * height)).sqrt());
    let w = (width * scale).round().max(1.0) as usize;
    let h = (height * scale).round().max(1.0) as usize;
    let mut picture = Picture { width: w, height: h, pixels: vec![[0; 4]; w * h] };
    let view = View { origin: [sheet.area.x0, sheet.area.y0], scale };
    let [r, g, b, _] = sheet.style.paper;
    if let Some(pdf) = sheet.pdf {
        let under = crate::pdf::render_page(&assets.join(&pdf.asset), pdf.index, w as u32)?;
        let [pw, ph] = under.resolution();
        picture.pixels.fill([255; 4]);
        for y in 0..h {
            for x in 0..w {
                let p = under.pixels()[(y * ph / h) * pw + x * pw / w].to_srgba_unmultiplied();
                picture.over(y * w + x, p, 1.0, Blend::Normal);
            }
        }
    } else if background {
        picture.pixels.fill([r, g, b, 255]);
        let paper = paper_marks(&sheet.style, sheet.area, sheet.endless);
        let mut shapes = vec![];
        for mark in paper.marks {
            shapes.push(match mark {
                // Lines are at least a pixel wide, as on screen.
                Mark::Line { from, to, width } => {
                    let half = width.max(1.0 / scale) / 2.0;
                    if from[1] == to[1] {
                        rectangle(from[0], from[1] - half, to[0], from[1] + half)
                    } else {
                        rectangle(from[0] - half, from[1], from[0] + half, to[1])
                    }
                }
                Mark::Dot { at, radius } => outline::circle(at, radius),
            });
        }
        picture.fill_paths(view, &shapes, paper.color, Blend::Normal);
    }
    use super::regions::{layers,Layer};
    for layer in layers(sheet,assets)?{
        match layer{
            Layer::Fill(c,paths)=>picture.fill_paths(view,&paths,c,Blend::Normal),
            Layer::Region([x,y,rw,rh],img)=>{
                let [pw,ph]=img.resolution();
                let left=(x-view.origin[0])*scale;
                let top=(y-view.origin[1])*scale;
                for iy in top.max(0.) as usize..((top+rh*scale).ceil() as usize).min(h){
                    for ix in left.max(0.) as usize..((left+rw*scale).ceil() as usize).min(w){
                        let u=(((ix as f32-left)*pw as f32/(rw*scale)) as usize).min(pw-1);
                        let v=(((iy as f32-top)*ph as f32/(rh*scale)) as usize).min(ph-1);
                        picture.over(iy*w+ix,img.pixels()[v*pw+u].to_srgba_unmultiplied(),1.,Blend::Normal);
                    }
                }
            }
        }
    }
    let (marker, ink) = sheet.fills();
    let blend = match (background, sheet.pdf.is_none() && sheet.style.is_dark()) {
        (true, true) => Blend::Screen,
        _ => Blend::Multiply,
    };
    for ([r, g, b, _], paths) in &marker {
        picture.fill_paths(view, paths, [*r, *g, *b, HIGHLIGHTER_ALPHA], blend);
    }
    for (color, paths) in &ink {
        picture.fill_paths(view, paths, *color, Blend::Normal);
    }
    Ok(picture)
}

pub(super) fn png(sheet: &Sheet, assets: &Path, background: bool) -> Result<Vec<u8>, String> {
    draw(sheet, assets, background)?.encode()
}
