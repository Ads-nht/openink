//! Where everything on a template page goes, as plain marks in page points (canvas/Templates.kt and
//! PagePainter.kt). The screen and anything that writes a file draw the same list.

use crate::ink::Rgba;
use crate::model::{PageStyle, Template};
use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Line([f32; 2], [f32; 2]),
    /// Angles in radians, clockwise from 3 o'clock (y is down). A sweep of TAU is a circle.
    Arc { centre: [f32; 2], radius: f32, start: f32, sweep: f32 },
    Box { min: [f32; 2], max: [f32; 2], radius: f32 },
    /// A filled dot as wide as the mark's width.
    Dot([f32; 2]),
    /// `at` is on the baseline; `align`: -1 starts there, 0 is centred on it, 1 ends there.
    Text { at: [f32; 2], text: String, size: f32, align: i8, bold: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub color: Rgba,
    pub width: f32,
}

const RULED: f32 = 24.0;
const RULED_TOP: f32 = 72.0;
const RULED_BOTTOM: f32 = 24.0;
const GRID: f32 = 18.0;
const ISOMETRIC: f32 = 20.0;
const LINE_WIDTH: f32 = 0.6;
const GRID_WIDTH: f32 = 0.5;
const DOT_RADIUS: f32 = 0.9;
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn pick(chosen: Rgba, style: &PageStyle, on_dark: Rgba, on_light: Rgba) -> Rgba {
    if chosen[3] != 0 { chosen } else if style.is_dark() { on_dark } else { on_light }
}

fn line_color(s: &PageStyle) -> Rgba {
    pick(s.line_color, s, [0xB9, 0xC7, 0xE6, 0x66], [0xC9, 0xD6, 0xEA, 255])
}

fn grid_color(s: &PageStyle) -> Rgba {
    pick(s.line_color, s, [255, 255, 255, 0x40], [0xDD, 0xE3, 0xEA, 255])
}

fn dot_color(s: &PageStyle) -> Rgba {
    pick(s.line_color, s, [255, 255, 255, 0x80], [0xAE, 0xB8, 0xC6, 255])
}

fn text_color(s: &PageStyle) -> Rgba {
    pick(s.line_color, s, [0xD5, 0xDD, 0xEB, 0xB3], [0x87, 0x92, 0xA6, 255])
}

pub fn accent_color(s: &PageStyle) -> Rgba {
    pick(s.accent_color, s, [0xFF, 0x8A, 0x92, 0xB3], [0xEE, 0x9A, 0xA0, 255])
}

/// The colour of the normal lines, as the template settings show it.
pub fn main_color(s: &PageStyle) -> Rgba {
    match s.template {
        Template::Dotted => dot_color(s),
        Template::Grid | Template::Isometric => grid_color(s),
        _ => line_color(s),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Line,
    Grid,
    Accent,
}

struct Sheet<'a> {
    style: &'a PageStyle,
    out: Vec<Mark>,
    w: f32,
    h: f32,
    /// Headings and margins grow and shrink with the paper (1 on A4); line spacing doesn't.
    u: f32,
    m: f32,
    gap: f32,
}

impl<'a> Sheet<'a> {
    fn new(style: &'a PageStyle) -> Sheet<'a> {
        let (w, h) = (style.width, style.height);
        let u = (w.min(h) / 595.0).min(w.max(h) / 842.0);
        Sheet { style, out: vec![], w, h, u, m: 36.0 * u, gap: style.spacing(RULED) }
    }

    fn push(&mut self, shape: Shape, color: Rgba, width: f32) {
        self.out.push(Mark { shape, color, width });
    }

    fn pen(&self, tone: Tone) -> (Rgba, f32) {
        match tone {
            Tone::Line => (line_color(self.style), self.style.stroke(LINE_WIDTH)),
            Tone::Grid => (grid_color(self.style), self.style.stroke(GRID_WIDTH)),
            Tone::Accent => (accent_color(self.style), self.style.stroke(LINE_WIDTH)),
        }
    }

    fn shape(&mut self, shape: Shape, tone: Tone) {
        let (color, width) = self.pen(tone);
        self.push(shape, color, width);
    }

    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, tone: Tone) {
        self.shape(Shape::Line([x1, y1], [x2, y2]), tone);
    }

    fn across(&mut self, x1: f32, x2: f32, y: f32, tone: Tone) {
        self.line(x1, y, x2, y, tone);
    }

    fn down(&mut self, x: f32, y1: f32, y2: f32, tone: Tone) {
        self.line(x, y1, x, y2, tone);
    }

    fn dot(&mut self, x: f32, y: f32) {
        let (color, width) = (dot_color(self.style), self.style.stroke(DOT_RADIUS) * 2.0);
        self.push(Shape::Dot([x, y]), color, width);
    }

    /// `size` is for A4; it grows and shrinks with the paper.
    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, align: i8, bold: bool) {
        let shape = Shape::Text { at: [x, y], text: text.into(), size: size * self.u, align, bold };
        self.push(shape, text_color(self.style), 0.0);
    }

    fn label(&mut self, text: &str, x: f32, y: f32) {
        self.text(text, x, y, 9.0, -1, false);
    }

    fn bold(&mut self, text: &str, x: f32, y: f32, size: f32) {
        self.text(text, x, y, size, -1, true);
    }

    /// Writing lines from `step` below `top` down to `bottom`; returns their y positions.
    fn rows(&mut self, x1: f32, x2: f32, top: f32, bottom: f32, step: f32) -> Vec<f32> {
        let mut ys = vec![];
        let mut y = top;
        while y + step <= bottom + 0.5 {
            y += step;
            self.across(x1, x2, y, Tone::Line);
            ys.push(y);
        }
        ys
    }

    /// A name with a line to write on, up to `x2`.
    fn field(&mut self, name: &str, x1: f32, x2: f32, y: f32) {
        self.label(name, x1, y);
        // The text's width is estimated: there is no font here. Inter is about half as wide as high.
        let from = x1 + (name.len() as f32 * 0.56 * 9.0 + 6.0) * self.u;
        if from < x2 {
            self.across(from, x2, y + 2.0 * self.u, Tone::Line);
        }
    }

    /// A heading with a coloured line under it; returns the line's y. Left out where there is no room.
    fn heading(&mut self, text: &str, x1: f32, x2: f32, y: f32) -> f32 {
        let under = y + 16.0 * self.u;
        if under > self.h - self.m {
            return self.h;
        }
        self.bold(text, x1, y + 10.0 * self.u, 10.0);
        self.across(x1, x2, under, Tone::Accent);
        under
    }

    /// Big title at the top left; returns where the content below it starts.
    fn title(&mut self, text: &str) -> f32 {
        self.bold(text, self.m, self.m + 18.0 * self.u, 20.0);
        self.m + 34.0 * self.u
    }

    fn tick_size(&self) -> f32 {
        (self.gap * 0.5).min(12.0 * self.u)
    }

    /// A tick box sitting on the writing line `y`.
    fn tick(&mut self, x: f32, y: f32) {
        let s = self.tick_size();
        let top = y - self.gap / 2.0 - s / 2.0;
        self.shape(Shape::Box { min: [x, top], max: [x + s, top + s], radius: s * 0.22 }, Tone::Line);
    }

    fn tick_room(&self) -> f32 {
        self.tick_size() + 8.0 * self.u
    }

    /// Rows with tick boxes.
    fn ticked(&mut self, x: f32, x2: f32, top: f32, bottom: f32) {
        for y in self.rows(x + self.tick_room(), x2, top, bottom, self.gap) {
            self.tick(x, y);
        }
    }

    fn fill_step(&self) -> f32 {
        if matches!(self.style.fill, Template::Grid | Template::Dotted) { self.style.spacing(GRID) } else { self.gap }
    }

    fn fill(&mut self, top: f32, bottom: f32) {
        let (w, s) = (self.w, self.fill_step());
        match self.style.fill {
            Template::Blank => {}
            Template::Grid => {
                let mut y = top + s;
                while y <= bottom + 0.5 {
                    self.across(0.0, w, y, Tone::Grid);
                    y += s;
                }
                let mut x = s;
                while x < w {
                    self.down(x, top, bottom, Tone::Grid);
                    x += s;
                }
            }
            Template::Dotted => {
                let mut y = top + s;
                while y <= bottom + 0.5 {
                    let mut x = s;
                    while x < w {
                        self.dot(x, y);
                        x += s;
                    }
                    y += s;
                }
            }
            _ => {
                self.rows(0.0, w, top, bottom, s);
            }
        }
    }

    fn days(&self) -> Vec<&'static str> {
        let mut days = DAYS.to_vec();
        if !self.style.monday_first {
            days.rotate_right(1);
        }
        days
    }

    fn basic(&mut self, step: f32) {
        let (w, h) = (self.w, self.h);
        let ruled = self.style.template == Template::Ruled;
        let (top, bottom) = if ruled { (RULED_TOP, h - RULED_BOTTOM) } else { (step, h) };
        let steps = |from: f32, end: f32| (0..).map(move |k| from + k as f32 * step).take_while(move |v| *v < end);
        for y in steps(top, bottom) {
            match self.style.template {
                Template::Ruled => self.across(0.0, w, y, Tone::Line),
                Template::Grid => self.across(0.0, w, y, Tone::Grid),
                _ => steps(step, w).for_each(|x| self.dot(x, y)),
            }
        }
        if self.style.template == Template::Grid {
            steps(step, w).for_each(|x| self.down(x, 0.0, h, Tone::Grid));
        }
    }

    // ---- Columns ----

    fn legal(&mut self) {
        let (w, h, u, gap) = (self.w, self.h, self.u, self.gap);
        self.rows(0.0, w, 72.0 * u - gap, h - 24.0 * u, gap);
        let x = 90.0 * u;
        self.down(x, 0.0, h, Tone::Accent);
        self.down(x + 3.0 * u, 0.0, h, Tone::Accent);
    }

    fn two_columns(&mut self) {
        let (w, h, u, step) = (self.w, self.h, self.u, self.fill_step());
        let top = 60.0 * u;
        let bottom = top + ((h - 24.0 * u - top) / step).floor() * step;
        self.fill(top, bottom);
        self.across(0.0, w, top, Tone::Accent);
        self.down(w / 2.0, top, bottom, Tone::Accent);
        self.across(0.0, w, bottom, Tone::Accent);
    }

    fn cornell(&mut self) {
        let (w, h, u, step) = (self.w, self.h, self.u, self.fill_step());
        let top = 72.0 * u;
        let bottom = top + ((h - 24.0 * u - top) / step).floor() * step;
        // The dividers sit on the pattern, so no line runs right next to another.
        let summary = top + ((bottom - top) * 0.8 / step).floor().max(1.0) * step;
        let square = matches!(self.style.fill, Template::Grid | Template::Dotted);
        let mut cue = w * 0.3;
        if square {
            cue = (cue / step).floor().max(1.0) * step;
        }
        if self.style.mirrored {
            cue = w - cue;
            if square {
                cue = (cue / step).floor() * step;
            }
        }
        self.fill(top, bottom);
        self.across(0.0, w, top, Tone::Accent);
        self.down(cue, top, summary, Tone::Accent);
        self.across(0.0, w, summary, Tone::Accent);
    }

    // ---- Study and work ----

    fn vocabulary(&mut self) {
        let (w, h, u, m) = (self.w, self.h, self.u, self.m);
        let top = self.title("Vocabulary");
        self.field("Topic", w * 0.42, w * 0.72, m + 16.0 * u);
        self.field("Date", w * 0.75, w - m, m + 16.0 * u);
        let inner = w - 2.0 * m;
        let (x1, x2) = (m + inner * 0.26, m + inner * 0.6);
        self.bold("Word", m, top + 12.0 * u, 10.0);
        self.bold("Meaning", x1 + 8.0 * u, top + 12.0 * u, 10.0);
        self.bold("Example", x2 + 8.0 * u, top + 12.0 * u, 10.0);
        let head = top + 20.0 * u;
        self.across(m, w - m, head, Tone::Accent);
        let last = self.rows(m, w - m, head, h - m, self.gap * 1.25).last().copied().unwrap_or(head);
        self.down(x1, head, last, Tone::Accent);
        self.down(x2, head, last, Tone::Accent);
    }

    fn reading(&mut self) {
        let (w, h, u, m, gap) = (self.w, self.h, self.u, self.m, self.gap);
        let mut y = self.title("Reading notes") + 14.0 * u;
        let mid = w * 0.62;
        self.field("Title", m, mid - 12.0 * u, y);
        self.field("Date", mid, w - m, y);
        y += 24.0 * u;
        self.field("Author", m, mid - 12.0 * u, y);
        self.label("Rating", mid, y);
        let r = 6.0 * u;
        for i in 0..5 {
            self.star(mid + 52.0 * u + i as f32 * r * 2.6, y - 3.0 * u, r);
        }
        y += 24.0 * u;
        let room = h - m - y;
        let a = self.heading("Summary", m, w - m, y);
        self.rows(m, w - m, a, y + room * 0.3, gap);
        let y2 = y + room * 0.3 + 12.0 * u;
        let b = self.heading("Key ideas", m, w - m, y2);
        self.rows(m, w - m, b, y + room * 0.66, gap);
        let y3 = y + room * 0.66 + 12.0 * u;
        let half = w / 2.0;
        let quotes = self.heading("Quotes", m, half - 10.0 * u, y3);
        self.rows(m, half - 10.0 * u, quotes, h - m, gap);
        let questions = self.heading("Questions", half + 10.0 * u, w - m, y3);
        self.rows(half + 10.0 * u, w - m, questions, h - m, gap);
    }

    fn star(&mut self, cx: f32, cy: f32, r: f32) {
        let point = |i: usize| {
            let a = -PI / 2.0 + i as f32 * PI / 5.0;
            let d = if i % 2 == 0 { r } else { r * 0.45 };
            [cx + d * a.cos(), cy + d * a.sin()]
        };
        for i in 0..10 {
            self.shape(Shape::Line(point(i), point(i + 1)), Tone::Line);
        }
    }

    /// Four-line rows: tops of tall letters, dashed middle, the line to write on, tails.
    fn handwriting(&mut self) {
        let (w, h, m) = (self.w, self.h, self.m);
        let part = self.gap * 0.48;
        let mut top = m;
        while top + 3.0 * part <= h - m + 0.5 {
            self.across(m, w - m, top, Tone::Line);
            let mut x = m;
            while x < w - m {
                self.across(x, (x + 5.0).min(w - m), top + part, Tone::Line);
                x += 9.0;
            }
            self.across(m, w - m, top + 2.0 * part, Tone::Accent);
            self.across(m, w - m, top + 3.0 * part, Tone::Line);
            top += part * 4.7;
        }
    }

    fn meeting(&mut self) {
        let (w, h, u, m, gap) = (self.w, self.h, self.u, self.m, self.gap);
        let mut y = self.title("Meeting") + 14.0 * u;
        let mid = w * 0.62;
        self.field("Topic", m, mid - 12.0 * u, y);
        self.field("Date", mid, w - m, y);
        y += 24.0 * u;
        self.field("People", m, mid - 12.0 * u, y);
        self.field("Place", mid, w - m, y);
        y += 24.0 * u;
        let room = h - m - y;
        let agenda = self.heading("Agenda", m, w - m, y);
        self.rows(m, w - m, agenda, y + room * 0.2, gap);
        let y2 = y + room * 0.2 + 12.0 * u;
        let notes = self.heading("Notes", m, w - m, y2);
        self.rows(m, w - m, notes, y + room * 0.68, gap);
        let y3 = y + room * 0.68 + 12.0 * u;
        let who = w - m - (w - 2.0 * m) * 0.4;
        let due = w - m - (w - 2.0 * m) * 0.18;
        let a = self.heading("Action items", m, w - m, y3);
        self.label("Who", who + 6.0 * u, y3 + 10.0 * u);
        self.label("Due", due + 6.0 * u, y3 + 10.0 * u);
        let rows = self.rows(m, w - m, a, h - m, gap);
        rows.iter().for_each(|y| self.tick(m, *y));
        let last = rows.last().copied().unwrap_or(a);
        self.down(who, a, last, Tone::Line);
        self.down(due, a, last, Tone::Line);
    }

    fn todo(&mut self) {
        let (w, h, u, m) = (self.w, self.h, self.u, self.m);
        let top = self.title("To do");
        self.field("Date", w * 0.7, w - m, m + 16.0 * u);
        self.across(m, w - m, top, Tone::Accent);
        self.ticked(m, w - m, top, h - m);
    }

    // ---- Planners ----

    fn daily(&mut self) {
        let (w, h, u, m, gap) = (self.w, self.h, self.u, self.m, self.gap);
        let top = self.title("Daily plan") + 6.0 * u;
        self.field("Date", w * 0.36, w * 0.6, m + 16.0 * u);
        // The week's days as small circles to mark.
        let r = 8.0 * u;
        for (i, day) in self.days().into_iter().enumerate() {
            let x = w - m - r - (6 - i) as f32 * r * 2.5;
            self.shape(Shape::Arc { centre: [x, m + 13.0 * u], radius: r, start: 0.0, sweep: TAU }, Tone::Line);
            self.text(&day[..1], x, m + 16.0 * u, 8.0, 0, false);
        }
        let split = m + (w - 2.0 * m) * 0.42;
        let a = self.heading("Schedule", m, split - 10.0 * u, top);
        let step = (h - m - a) / 17.0;
        for (i, hour) in (6..=22).enumerate() {
            let y = a + step * (i as f32 + 1.0);
            self.text(&format!("{hour}:00"), m + 24.0 * u, y - step + 11.0 * u, 8.0, 1, false);
            self.across(m + 30.0 * u, split - 10.0 * u, y, Tone::Line);
        }
        let x = split + 10.0 * u;
        let room = h - m - top;
        let most = self.heading("Most important", x, w - m, top);
        self.ticked(x, w - m, most, (h - m).min(top + 16.0 * u + 3.0 * gap));
        let y2 = top + 16.0 * u + 3.0 * gap + 14.0 * u;
        let y3 = (y2 + 16.0 * u + 2.0 * gap).max(top + room * 0.66);
        let todo = self.heading("To do", x, w - m, y2);
        self.ticked(x, w - m, todo, (h - m).min(y3 - 10.0 * u));
        let notes = self.heading("Notes", x, w - m, y3);
        self.rows(x, w - m, notes, h - m, gap);
    }

    fn weekly(&mut self) {
        let (w, h, u, m, gap) = (self.w, self.h, self.u, self.m, self.gap);
        let top = self.title("Weekly plan") + 6.0 * u;
        self.field("Week of", w * 0.62, w - m, m + 16.0 * u);
        let columns = if w > h { 4 } else { 2 };
        let lines = 8 / columns;
        let between = 14.0 * u;
        let cw = (w - 2.0 * m - between * (columns - 1) as f32) / columns as f32;
        let ch = (h - m - top - between * (lines - 1) as f32) / lines as f32;
        let mut names = self.days();
        names.push("Notes");
        for (i, name) in names.into_iter().enumerate() {
            let x = m + (i % columns) as f32 * (cw + between);
            let y = top + (i / columns) as f32 * (ch + between);
            let under = self.heading(name, x, x + cw, y);
            self.rows(x, x + cw, under, y + ch, gap);
        }
    }

    fn monthly(&mut self) {
        let (w, h, u, m, gap) = (self.w, self.h, self.u, self.m, self.gap);
        let wide = w > h;
        let top = self.title("Monthly plan") + 6.0 * u;
        self.field("Month", w * 0.62, w - m, m + 16.0 * u);
        // Upright: notes under the calendar. Sideways: next to it.
        let right = if wide { m + (w - 2.0 * m) * 0.74 } else { w - m };
        let bottom = if wide { h - m } else { top + (h - m - top) * 0.7 };
        let cw = (right - m) / 7.0;
        for (i, day) in self.days().into_iter().enumerate() {
            self.text(&day[..3], m + cw * (i as f32 + 0.5), top + 10.0 * u, 9.0, 0, true);
        }
        let a = top + 16.0 * u;
        let ch = (bottom - a) / 6.0;
        self.across(m, right, a, Tone::Accent);
        for i in 1..=6 {
            self.across(m, right, a + ch * i as f32, Tone::Line);
        }
        for i in 0..=7 {
            self.down(m + cw * i as f32, a, bottom, Tone::Line);
        }
        let (x, y) = if wide { (right + 16.0 * u, top) } else { (m, bottom + 14.0 * u) };
        let notes = self.heading("Notes", x, w - m, y);
        self.rows(x, w - m, notes, h - m, gap);
    }

    // ---- Special paper ----

    fn music(&mut self) {
        let (w, h, m) = (self.w, self.h, self.m);
        let s = self.style.spacing(7.0);
        let staff = 4.0 * s;
        let pitch = staff * 2.3;
        let top = m * 1.4;
        let n = (((h - top - m - staff) / pitch).floor() as i32 + 1).max(1);
        for i in 0..n {
            let y = top + i as f32 * pitch;
            for k in 0..5 {
                self.across(m, w - m, y + k as f32 * s, Tone::Line);
            }
            self.down(m, y, y + staff, Tone::Line);
            self.down(w - m, y, y + staff, Tone::Line);
        }
    }

    /// Isometric lines (upright, and 30 degrees up and down) over an area. All cross at the same
    /// points, wherever the area starts.
    fn isometric(&mut self, [left, top, right, bottom]: [f32; 4], s: f32) {
        let column = s * 3f32.sqrt() / 2.0;
        let mut k = (left / column).ceil();
        while k * column < right {
            self.down(k * column, top, bottom, Tone::Grid);
            k += 1.0;
        }
        let slope = 1.0 / 3f32.sqrt();
        for m in [slope, -slope] {
            // y = m·x + n·s: every n whose line can touch the area.
            let low = top - (m * left).max(m * right);
            let high = bottom - (m * left).min(m * right);
            let mut n = (low / s).ceil();
            while n * s < high {
                let c = n * s;
                let (a, b) = ((top - c) / m, (bottom - c) / m);
                let x1 = left.max(a.min(b));
                let x2 = right.min(a.max(b));
                if x1 < x2 {
                    self.line(x1, m * x1 + c, x2, m * x2 + c, Tone::Grid);
                }
                n += 1.0;
            }
        }
    }

    /// Circles of constant resistance and arcs of constant reactance, divided by the line's impedance.
    fn smith(&mut self) {
        let (w, h, u, m) = (self.w, self.h, self.u, self.m);
        let r = w.min(h) / 2.0 - m - 10.0 * u;
        let cx = w / 2.0;
        // Upright pages have room for a name and a date above the chart.
        let fields = h - w > 90.0 * u;
        let cy = if fields { m + 60.0 * u + r } else { h / 2.0 };
        if fields {
            self.field("Name", m, w * 0.62 - 12.0 * u, m + 10.0 * u);
            self.field("Date", w * 0.62, w - m, m + 10.0 * u);
        }
        let chart = Chart { centre: [cx, cy], radius: r as f64 };
        use Tone::{Accent, Grid, Line};
        // Fine lines stop early, before they crowd together on the right.
        for v in [0.1, 0.3, 0.4, 0.6, 0.7, 0.8, 0.9, 1.2, 1.4, 1.6, 1.8] {
            chart.resistance(self, v, 2.0, Grid);
        }
        for v in [3.0, 4.0] {
            chart.resistance(self, v, 5.0, Grid);
        }
        for v in [0.1, 0.3, 0.4, 0.6, 0.7, 0.8, 0.9, 1.2, 1.4, 1.6, 1.8] {
            chart.reactance(self, v, 2.0, Grid);
        }
        for v in [3.0, 4.0] {
            chart.reactance(self, v, 5.0, Grid);
        }
        for v in [0.2, 0.5, 2.0, 5.0] {
            chart.resistance(self, v, 20.0, Line);
            chart.reactance(self, v, 20.0, Line);
        }
        chart.resistance(self, 10.0, 50.0, Line);
        chart.reactance(self, 10.0, 50.0, Line);
        chart.resistance(self, 1.0, 50.0, Accent);
        chart.reactance(self, 1.0, 50.0, Line);
        self.shape(Shape::Arc { centre: [cx, cy], radius: r, start: 0.0, sweep: TAU }, Accent);
        self.across(cx - r, cx + r, cy, Accent);
        // Angle marks of the reflection coefficient around the rim.
        for deg in (0..360).step_by(10) {
            let a = (deg as f32).to_radians();
            let (c, s) = (a.cos(), -a.sin());
            let long = if deg % 30 == 0 { 7.0 * u } else { 4.0 * u };
            self.line(cx + c * r, cy + s * r, cx + c * (r + long), cy + s * (r + long), Line);
            if deg % 30 == 0 {
                let name = format!("{}°", if deg > 180 { deg - 360 } else { deg });
                self.text(&name, cx + c * (r + 17.0 * u), cy + s * (r + 17.0 * u) + 2.5 * u, 7.0, 0, false);
            }
        }
        for v in [0.2, 0.5, 1.0, 2.0, 5.0] {
            let name = format!("{v}");
            let (x, _) = Chart::point(v, 0.0);
            self.text(&name, cx + x as f32 * r + 2.0 * u, cy - 3.0 * u, 7.0, -1, false);
            let (px, py) = Chart::point(0.0, v);
            let (px, py) = (px as f32 * 0.94 * r, py as f32 * 0.94 * r);
            self.text(&name, cx + px, cy - py + 2.5 * u, 7.0, 0, false);
            self.text(&format!("-{name}"), cx + px, cy + py + 2.5 * u, 7.0, 0, false);
        }
    }
}

struct Chart {
    centre: [f32; 2],
    radius: f64,
}

impl Chart {
    /// The point for impedance `res` + j·`rea`, in the chart's own coordinates (radius 1, y up).
    fn point(res: f64, rea: f64) -> (f64, f64) {
        let d = (res + 1.0) * (res + 1.0) + rea * rea;
        ((res * res - 1.0 + rea * rea) / d, 2.0 * rea / d)
    }

    /// Arc around (ax, ay) between two points on it, on the side away from (1, 0), where all meet.
    #[allow(clippy::too_many_arguments)]
    fn arc(&self, sheet: &mut Sheet, ax: f64, ay: f64, radius: f64, from: (f64, f64), to: (f64, f64), tone: Tone) {
        use std::f64::consts::TAU;
        let meet = (-ay).atan2(1.0 - ax);
        let turn = |p: (f64, f64)| ((p.1 - ay).atan2(p.0 - ax) - meet).rem_euclid(TAU);
        let (a, b) = (turn(from), turn(to));
        let shape = Shape::Arc {
            centre: [self.centre[0] + (ax * self.radius) as f32, self.centre[1] - (ay * self.radius) as f32],
            radius: (radius * self.radius) as f32,
            // Screen angles run clockwise (y down).
            start: -(meet + a.max(b)) as f32,
            sweep: (a - b).abs() as f32,
        };
        sheet.shape(shape, tone);
    }

    fn resistance(&self, sheet: &mut Sheet, v: f64, reach: f64, tone: Tone) {
        self.arc(sheet, v / (v + 1.0), 0.0, 1.0 / (v + 1.0), Chart::point(v, reach), Chart::point(v, -reach), tone);
    }

    fn reactance(&self, sheet: &mut Sheet, x: f64, reach: f64, tone: Tone) {
        self.arc(sheet, 1.0, 1.0 / x, 1.0 / x, Chart::point(0.0, x), Chart::point(reach, x), tone);
        self.arc(sheet, 1.0, -1.0 / x, 1.0 / x, Chart::point(0.0, -x), Chart::point(reach, -x), tone);
    }
}

/// Everything on a page, back to front. `min_step`: the simple patterns are thinned until their
/// lines are at least this far apart (0 = never).
pub fn page(style: &PageStyle, min_step: f32) -> Vec<Mark> {
    let mut s = Sheet::new(style);
    match style.template {
        Template::Blank => {}
        Template::Ruled => s.basic(thinned(style.spacing(RULED), min_step)),
        Template::Grid | Template::Dotted => s.basic(thinned(style.spacing(GRID), min_step)),
        Template::Legal => s.legal(),
        Template::TwoColumns => s.two_columns(),
        Template::Cornell => s.cornell(),
        Template::Vocabulary => s.vocabulary(),
        Template::Reading => s.reading(),
        Template::Handwriting => s.handwriting(),
        Template::Meeting => s.meeting(),
        Template::Todo => s.todo(),
        Template::Daily => s.daily(),
        Template::Weekly => s.weekly(),
        Template::Monthly => s.monthly(),
        Template::Music => s.music(),
        Template::Isometric => s.isometric([0.0, 0.0, style.width, style.height], style.spacing(ISOMETRIC)),
        Template::Smith => s.smith(),
    }
    // Dots, fine lines, normal lines, the coloured ones over them, then the words.
    let accent = accent_color(style);
    let rank = |m: &Mark| match m.shape {
        Shape::Dot(_) => 0,
        Shape::Text { .. } => 4,
        _ if m.color == accent => 3,
        _ if m.width == style.stroke(GRID_WIDTH) => 1,
        _ => 2,
    };
    s.out.sort_by_key(rank);
    s.out
}

fn thinned(mut step: f32, min_step: f32) -> f32 {
    while step < min_step {
        step *= 2.0;
    }
    step
}

/// The endless canvas's pattern over `area` (left, top, right, bottom). Templates that don't repeat
/// draw nothing.
pub fn endless(style: &PageStyle, area: [f32; 4], min_step: f32) -> Vec<Mark> {
    let mut s = Sheet::new(style);
    let [left, top, right, bottom] = area;
    let base = match style.template {
        Template::Ruled => RULED,
        Template::Grid | Template::Dotted => GRID,
        Template::Isometric => ISOMETRIC,
        _ => return vec![],
    };
    let step = thinned(style.spacing(base), min_step);
    let steps = |from: f32, to: f32| ((from / step).ceil() as i64..).map(move |k| k as f32 * step).take_while(move |v| *v <= to);
    match style.template {
        Template::Ruled => steps(top, bottom).for_each(|y| s.across(left, right, y, Tone::Line)),
        Template::Grid => {
            steps(top, bottom).for_each(|y| s.across(left, right, y, Tone::Grid));
            steps(left, right).for_each(|x| s.down(x, top, bottom, Tone::Grid));
        }
        Template::Dotted => {
            for y in steps(top, bottom) {
                steps(left, right).for_each(|x| s.dot(x, y));
            }
        }
        _ => s.isometric(area, step),
    }
    s.out
}

/// How many laid-out pages are kept: pages are drawn many times a second while scrolling.
const KEPT: usize = 48;

/// [`page`], remembered between frames.
pub fn cached(style: &PageStyle, min_step: f32) -> Arc<Vec<Mark>> {
    type Cache = Vec<(PageStyle, f32, Arc<Vec<Mark>>)>;
    thread_local!(static CACHE: RefCell<Cache> = const { RefCell::new(Vec::new()) });
    CACHE.with_borrow_mut(|cache| {
        if let Some(i) = cache.iter().position(|(s, m, _)| s == style && *m == min_step) {
            let hit = cache.remove(i);
            cache.push(hit);
        } else {
            if cache.len() >= KEPT {
                cache.remove(0);
            }
            cache.push((*style, min_step, Arc::new(page(style, min_step))));
        }
        cache.last().unwrap().2.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(template: Template) -> PageStyle {
        PageStyle { template, ..Default::default() }
    }

    fn points(m: &Mark) -> Vec<[f32; 2]> {
        match &m.shape {
            Shape::Line(a, b) => vec![*a, *b],
            Shape::Box { min, max, .. } => vec![*min, *max],
            Shape::Dot(at) | Shape::Text { at, .. } => vec![*at],
            Shape::Arc { centre, radius, start, sweep } => (0..=32)
                .map(|i| {
                    let a = start + sweep * i as f32 / 32.0;
                    [centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]
                })
                .collect(),
        }
    }

    #[test]
    fn every_template_stays_inside_the_page_on_every_size() {
        for (_, w, h) in crate::model::PAPER_SIZES {
            for (width, height) in [(w, h), (h, w)] {
                for template in Template::ALL {
                    let s = PageStyle { width, height, ..style(template) };
                    let marks = page(&s, 0.0);
                    assert_eq!(marks.is_empty(), template == Template::Blank, "{template:?}");
                    for m in &marks {
                        for [x, y] in points(m) {
                            let inside = (-0.6..=width + 0.6).contains(&x) && (-0.6..=height + 0.6).contains(&y);
                            assert!(inside, "{template:?} {width}x{height}: {x},{y} {:?}", m.shape);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn options_change_the_marks() {
        let differs = |a: PageStyle, b: PageStyle| assert_ne!(page(&a, 0.0), page(&b, 0.0), "{a:?}");
        for template in Template::ALL {
            let s = style(template);
            if template != Template::Blank {
                differs(s, PageStyle { line_width: 9, ..s });
                differs(s, PageStyle { line_color: [1, 2, 3, 255], ..s });
            }
            if template.has_spacing() {
                differs(s, PageStyle { density: 9, ..s });
            }
            if template.has_accent() {
                differs(s, PageStyle { accent_color: [1, 2, 3, 255], ..s });
            }
            if template.has_fill() {
                differs(s, PageStyle { fill: Template::Dotted, ..s });
                differs(s, PageStyle { fill: Template::Blank, ..s });
            }
            if template.has_week() {
                differs(s, PageStyle { monday_first: false, ..s });
            }
        }
        let c = style(Template::Cornell);
        differs(c, PageStyle { mirrored: true, ..c });
    }

    #[test]
    fn a_week_can_start_on_sunday() {
        let first = |monday_first| {
            let s = PageStyle { monday_first, ..style(Template::Monthly) };
            page(&s, 0.0).into_iter().find_map(|m| match m.shape {
                Shape::Text { text, .. } if text.len() == 3 => Some(text),
                _ => None,
            })
        };
        assert_eq!((first(true).as_deref(), first(false).as_deref()), (Some("Mon"), Some("Sun")));
    }

    #[test]
    fn the_endless_canvas_takes_only_repeating_patterns() {
        for template in Template::ALL {
            let marks = endless(&style(template), [-200.0, -100.0, 300.0, 250.0], 12.0);
            assert_eq!(!marks.is_empty(), template.endless() && template != Template::Blank, "{template:?}");
        }
    }

    #[test]
    fn a_smith_chart_has_its_rim() {
        let marks = page(&style(Template::Smith), 0.0);
        assert!(marks.iter().any(|m| matches!(m.shape, Shape::Arc { sweep, .. } if sweep == TAU)));
        assert!(marks.len() > 100);
    }
}
