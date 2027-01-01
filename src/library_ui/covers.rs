//! Pictures of notebooks: the first page, drawn like in the editor, only small.

use crate::canvas::draw_paper;
use crate::gpu::{self, Batch};
use crate::ink::Bounds;
use crate::model::{Id, Kind, NotebookMeta, Page, Store};
use eframe::egui::{self, Color32, Rect, Stroke, StrokeKind, Vec2, vec2};
use std::collections::HashMap;

struct Loaded {
    modified: u64,
    at: u64,
    page: Option<Page>,
}

#[derive(Default)]
pub struct Covers {
    loaded: HashMap<Id, Loaded>,
}

/// The editor writes in the background; a picture read this soon after a change is read once more.
const SETTLE_MS: u64 = 1500;

impl Covers {
    fn page(&mut self, ctx: &egui::Context, store: &Store, meta: &NotebookMeta, now: u64) -> Option<&Page> {
        let settled = meta.modified + SETTLE_MS;
        let stale = self.loaded.get(&meta.id).is_none_or(|l| l.modified != meta.modified || (l.at < settled && now >= settled));
        if stale {
            let loaded = Loaded { modified: meta.modified, at: now, page: store.first_page(&meta.id).ok() };
            self.loaded.insert(meta.id.clone(), loaded);
        }
        if now < settled {
            ctx.request_repaint_after(std::time::Duration::from_millis(SETTLE_MS));
        }
        self.loaded.get(&meta.id).and_then(|l| l.page.as_ref())
    }
}

/// Where the thumbnail sits in its box.
#[derive(Clone, Copy)]
pub enum Fit {
    /// The whole page, centred, with room around it.
    Centre(Vec2),
    /// Full width from this offset, cut off at the bottom.
    Top(Vec2),
}

/// Draws the notebook's picture inside `frame`. `around` is the colour outside the rounded corners.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    covers: &mut Covers,
    ui: &egui::Ui,
    store: &Store,
    gpu: &gpu::Renderer,
    pdfs: &mut crate::pdf::Pdfs,
    meta: &NotebookMeta,
    frame: Rect,
    radius: f32,
    fit: Fit,
    around: Color32,
    now: u64,
) {
    if !ui.is_rect_visible(frame) {
        return;
    }
    let Some(page) = covers.page(ui.ctx(), store, meta, now) else { return };
    let painter = ui.painter().with_clip_rect(frame);
    let style = page.style;
    let endless = meta.kind == Kind::Canvas;
    let (paper, origin, scale) = if endless {
        let mut bounds = Bounds::EMPTY;
        page.strokes.iter().for_each(|s| bounds.union(&s.bounds));
        for item in &page.objects{
            let [x,y,w,h]=item.rect;
            bounds.add(x,y,0.);
            bounds.add(x+w,y+h,0.);
        }
        let (origin, scale) = if bounds.is_empty() {
            (frame.min, frame.width() / style.width)
        } else {
            let size = vec2(bounds.x1 - bounds.x0, bounds.y1 - bounds.y0).max(Vec2::splat(1.0));
            let room = (frame.size() - Vec2::splat(16.0)).max(Vec2::splat(8.0));
            let scale = (room.x / size.x).min(room.y / size.y).min(1.0);
            let middle = vec2(bounds.x0 + bounds.x1, bounds.y0 + bounds.y1) / 2.0;
            (frame.center() - middle * scale, scale)
        };
        (frame, origin, scale)
    } else {
        let paper = match fit {
            Fit::Centre(pad) => {
                let room = frame.shrink2(pad);
                let scale = (room.width() / style.width).min(room.height() / style.height);
                Rect::from_center_size(room.center(), vec2(style.width, style.height) * scale)
            }
            Fit::Top(at) => {
                let width = frame.width() - at.x;
                Rect::from_min_size(frame.min + at, vec2(width, width * style.height / style.width))
            }
        };
        if matches!(fit, Fit::Centre(_)) {
            super::widgets::shadow(&painter, paper, 3.0, 8, Color32::from_black_alpha(80));
        }
        (paper, paper.min, paper.width() / style.width)
    };
    let inside = painter.with_clip_rect(paper);
    draw_paper(&inside, paper, origin, scale, &style, endless);
    if let Some(pdf) = &page.pdf {
        pdfs.paint(&inside, paper, [style.width, style.height], &store.assets(&meta.id).join(&pdf.asset), pdf.index, false);
    }
    if page.imported_pdf().is_some(){crate::canvas::draw_lines(&inside,paper,origin,scale,&style,false);}
    crate::canvas::paint_objects(&inside,page,&store.assets(&meta.id),origin,scale,pdfs);
    if !page.strokes.is_empty() {
        let shown = inside.clip_rect();
        let ppp = ui.ctx().pixels_per_point();
        let batch = Batch {
            key: format!("cover:{}:{}", meta.id, meta.modified),
            strokes: page.strokes.clone(),
            offset: [origin.x * ppp, origin.y * ppp],
            scale: scale * ppp,
            clip: [shown.left() * ppp, shown.top() * ppp, shown.right() * ppp, shown.bottom() * ppp],
            dark_paper: style.is_dark(),
        };
        gpu.paint(&inside, shown, vec![batch]);
    }
    // Paint and ink are square; this rounds the box's corners again.
    painter.rect_stroke(frame, radius, Stroke::new(radius, around), StrokeKind::Outside);
}
