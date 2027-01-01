//! Local tablet preferences and transient input state. No changes to raw Windows packets.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Button {
    #[default]
    Erase,
    Undo,
    Redo,
    Wheel,
    Marker,
    Pen,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub predict: bool,
    pub tilt: bool,
    pub scratch: bool,
    pub scroll: bool,
    pub barrel: Button,
    pub inverted: Button,
    pub low: f32,
    pub high: f32,
    pub gamma: f32,
    pub personalize: bool,
    pub keep_ink: bool,
    pub height: f32,
    pub gap: f32,
    pub width: f32,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            predict: true,
            tilt: true,
            scratch: false,
            scroll: false,
            barrel: Button::Erase,
            inverted: Button::Erase,
            low: 0.,
            high: 1.,
            gamma: 1.,
            personalize: false,
            keep_ink: false,
            height: 0.,
            gap: 0.28,
            width: 1.,
        }
    }
}
impl Profile {
    pub fn button(&self, s: &Sample) -> Option<Button> {
        if s.eraser {
            Some(self.inverted)
        } else if s.barrel {
            Some(self.barrel)
        } else {
            None
        }
    }
    fn pressure(&self, s: &Sample, kind: PenType) -> f32 {
        let p = ((s.pressure - self.low) / (self.high - self.low).max(0.05)).clamp(0., 1.);
        let p = p.powf(self.gamma.clamp(0.35, 2.5));
        let lean = if self.tilt && matches!(kind, PenType::Brush | PenType::Fountain) {
            (s.tilt_x.hypot(s.tilt_y) / 60.).min(1.)
        } else {
            0.
        };
        (p + lean * p * 0.45).min(1.)
    }
    pub fn calibrate(&mut self, values: &[f32]) -> bool {
        if values.len() < 24 {
            return false;
        }
        let mut v = values.to_vec();
        v.sort_unstable_by(f32::total_cmp);
        let (lo, hi) = (v[v.len() / 20], v[v.len() * 19 / 20]);
        if hi - lo < 0.15 {
            return false;
        }
        self.low = (lo - 0.03).max(0.);
        self.high = (hi + 0.03).min(1.);
        self.gamma = 1.;
        true
    }
}

#[derive(Default)]
pub struct State {
    pub wheel: Option<Pos2>,
    pub settings: bool,
    pub meter: bool,
    pub calibration: Option<Rect>,
    pub samples: Vec<f32>,
    pub last_pressure: f32,
    pub tilt: [f32; 2],
    pub fps: f32,
    pub rate: f32,
    pub age: Option<u32>,
    pub measured: Vec<(f32, f32)>,
    last_frame: Option<std::time::Instant>,
    packet_times: std::collections::VecDeque<u32>,
    pub(super) scrolling: f32,
    pub(super) prediction_deadline: Option<std::time::Instant>,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTickCount() -> u32;
}

impl State {
    pub fn learn(&self, profile: &mut Profile) -> bool {
        if self.measured.len() < 3 {
            return false;
        }
        let mut heights: Vec<_> = self.measured.iter().map(|v| v.0).collect();
        let mut ratios: Vec<_> = self.measured.iter().map(|v| v.1).collect();
        heights.sort_unstable_by(f32::total_cmp);
        ratios.sort_unstable_by(f32::total_cmp);
        profile.height = heights[heights.len() / 2].clamp(6., 96.);
        profile.width = ratios[ratios.len() / 2].clamp(0.8, 1.2);
        profile.personalize = true;
        true
    }
    pub(super) fn observe(&mut self, packets: &[Sample], ppp: f32) {
        let now = std::time::Instant::now();
        if let Some(prev) = self.last_frame.replace(now) {
            let dt = now.duration_since(prev).as_secs_f32();
            if dt > 0.001 {
                self.fps = if dt > 0.3 || self.fps == 0. {
                    1. / dt
                } else {
                    self.fps * 0.85 + 0.15 / dt
                };
            }
        }
        for s in packets {
            self.last_pressure = s.pressure;
            self.tilt = [s.tilt_x, s.tilt_y];
            if self
                .calibration
                .is_some_and(|r| r.contains(pos2(s.x / ppp, s.y / ppp)))
                && matches!(s.phase, Phase::Move | Phase::Down)
                && s.pressure > 0.
                && self.samples.len() < 4096
            {
                self.samples.push(s.pressure);
            }
            let times = &mut self.packet_times;
            if times
                .back()
                .is_some_and(|&t| s.time_ms.wrapping_sub(t) > 180)
            {
                times.clear();
                self.rate = 0.;
            }
            times.push_back(s.time_ms);
            while times.len() > 512 || s.time_ms.wrapping_sub(times[0]) > 500 {
                times.pop_front();
            }
            let dt = s.time_ms.wrapping_sub(times[0]);
            if dt >= 40 {
                self.rate = (times.len() - 1) as f32 * 1000. / dt as f32;
            }
        }
        if let Some(s) = packets.last() {
            // WM_POINTER dwTime and GetTickCount use the same Windows uptime clock.
            // This is age at processing, not the display's scan-out latency.
            let delta = unsafe { GetTickCount() }.wrapping_sub(s.time_ms);
            self.age = (delta < 5000).then_some(delta);
        }
    }
}

// Temporary endpoint only. Reject reversals, large time gaps and sharp turns.
pub(super) fn predict(pts: &[Pt], scale: f32) -> Option<Pt> {
    let [.., a, b, c] = pts else { return None };
    let dt = c.t - b.t;
    if !(1.0..=18.).contains(&dt) || !(1.0..=18.).contains(&(b.t - a.t)) {
        return None;
    }
    let v = vec2(c.x - b.x, c.y - b.y);
    let u = vec2(b.x - a.x, b.y - a.y);
    if v.length() * scale < 0.8 || u.dot(v) < 0.93 * u.length() * v.length() || u.length_sq() < 1e-6
    {
        return None;
    }
    let travel = v * (5. / dt).min(3.5 / (v.length() * scale));
    Some(Pt {
        x: c.x + travel.x,
        y: c.y + travel.y,
        t: c.t + 5.,
        ..*c
    })
}

// Find the direction with the most repeated travel. Test projections rather
// than counting packets, so slow and fast strokes have the same thresholds.
// Return the turn indices so a single accidental overrun cannot erase a word.
fn scratch(pts: &[Pt], scale: f32) -> Option<Vec<usize>> {
    if pts.len() < 4 {
        return None;
    }
    let mut best = None;
    let mut longest = 0.;
    let mut diameter = 0_f32;
    let mut turns = Vec::new();
    for step in 0..12 {
        let axis = Vec2::angled(step as f32 * std::f32::consts::PI / 12.);
        let project = |p: &Pt| vec2(p.x - pts[0].x, p.y - pts[0].y).dot(axis);
        let (min, max) = pts
            .iter()
            .map(project)
            .fold((0_f32, 0_f32), |(lo, hi), v| (lo.min(v), hi.max(v)));
        let span = max - min;
        diameter = diameter.max(span);
        if span * scale < 14. {
            continue;
        }

        // Switch sides only after reaching the opposite outer band. Retain
        // the furthest point on each side, ignoring jitter near a reversal.
        turns.clear();
        let mut side = 0;
        let mut extreme = 0.;
        for (i, p) in pts.iter().enumerate() {
            let v = project(p);
            let next = if v <= min + 0.28 * span {
                -1
            } else if v >= max - 0.28 * span {
                1
            } else {
                continue;
            };
            if next != side {
                turns.push(i);
                side = next;
                extreme = v;
            } else if (v - extreme) * side as f32 > 0. {
                *turns.last_mut().unwrap() = i;
                extreme = v;
            }
        }
        if turns.len() < 4 {
            continue;
        }
        let travel: f32 = turns
            .windows(2)
            .map(|pair| (project(&pts[pair[1]]) - project(&pts[pair[0]])).abs())
            .sum();
        if travel > longest {
            longest = travel;
            best = Some(turns.clone());
        }
    }
    // A line, a return stroke or one closed circle travels at most twice
    // its diameter along every axis. Reject small wiggles on long lines.
    if longest < 2.3 * diameter {
        return None;
    }
    best
}

impl Canvas {
    pub(super) fn scratch_out(&mut self, page: usize, pts: &[Pt], scale: f32) -> bool {
        let Some(turns) = scratch(pts, scale) else {
            return false;
        };
        let p = &mut self.book.pages[page];
        let passes = || {
            turns.windows(2).map(|pair| {
                pts[pair[0]..=pair[1]]
                    .windows(2)
                    .map(|w| ([w[0].x, w[0].y], [w[1].x, w[1].y]))
            })
        };
        let mut area = Rect::NOTHING;
        for q in pts {
            area.extend_with(pos2(q.x, q.y));
        }
        // Test the interior of the word on separate passes. A vertical
        // scribble over one letter can be much narrower than the word.
        let mut old = None;
        for i in (0..p.objects.len()).rev() {
            let obj = &p.objects[i];
            if !objects::handwriting(obj) {
                continue;
            }
            let [x, y, w, h] = obj.rect;
            let r = w.min(h) * 0.5;
            let (a, b) = ([x + r, y + r], [x + w - r, y + h - r]);
            if !area.intersects(Rect::from_min_size(pos2(x, y), vec2(w, h))) {
                continue;
            }
            let hit = passes()
                .filter(|pass| {
                    pass.clone()
                        .any(|(u, v)| ink::segment_to_segment(u, v, a, b) <= r * 0.88)
                })
                .take(2)
                .count();
            if hit >= 2 {
                old.get_or_insert_with(|| p.objects.clone());
                p.objects.remove(i);
            }
        }
        let span = area.size().length();
        let mut kept = Vec::with_capacity(p.strokes.len());
        for s in &p.strokes {
            let b = s.bounds;
            let size = (b.x1 - b.x0).hypot(b.y1 - b.y0);
            if s.is_highlighter()
                || !area
                    .expand(3. / scale)
                    .intersects(Rect::from_min_max(pos2(b.x0, b.y0), pos2(b.x1, b.y1)))
                || size > 4. * span
            {
                kept.push(s.clone());
                continue;
            }
            // Keep distant lines safe, but allow a narrow stroke to rub
            // across a longer connected cursive word in any direction.
            let needed = if size > span * 1.5 { 2 } else { 1 };
            if passes()
                .filter(|pass| pass.clone().any(|(a, b)| ink::touches(s, a, b, 2. / scale)))
                .take(needed)
                .count()
                < needed
            {
                kept.push(s.clone());
            }
        }
        if old.is_none() && kept.len() == p.strokes.len() {
            return false;
        }
        let before = std::mem::replace(&mut p.strokes, kept);
        p.dirty = true;
        let page = p.id.clone();
        self.push_undo(Undo::Strokes {
            page,
            strokes: before,
            objects: old,
        });
        self.touch();
        true
    }

    pub(super) fn tablet_input(
        &mut self,
        mut i: Input,
        s: Option<&Sample>,
        tools: &mut Tools,
        rect: Rect,
    ) {
        if self.tablet.wheel.is_some() {
            return;
        }
        if i.phase == Phase::Down {
            self.tablet.scrolling = 0.;
        }
        if let Some(sample) = s {
            let action = tools.tablet.button(sample);
            if i.phase == Phase::Down
                && !self.view_only
                && self.objects.draft.is_none()
                && let Some(button) = action
                && button != Button::Erase
            {
                match button {
                    Button::Wheel => self.tablet.wheel = Some(rect.min + i.pos.to_vec2()),
                    Button::Undo => self.undo(),
                    Button::Redo => self.redo(),
                    Button::Marker => {
                        tools.tool = if tools.tool == Tool::Highlighter {
                            Tool::Pen
                        } else {
                            Tool::Highlighter
                        }
                    }
                    Button::Pen => tools.tool = Tool::Pen,
                    Button::Erase => {}
                }
                return;
            }
            if tools.tool == Tool::Pen {
                i.pressure = tools.tablet.pressure(sample, tools.pen);
            }
        }
        let start = i.phase == Phase::Down;
        let scroll = tools.tablet.scroll
            && i.phase == Phase::Up
            && i.pos.y > self.size.y - 44.
            && matches!(&self.gesture,Some(Gesture::Draw{stroke,..}) if !stroke.is_highlighter());
        let pen = !i.mouse;
        self.handle(i, tools);
        if scroll {
            self.tablet.scrolling = (self.size.y * 0.32).min(240.);
        }
        if let Some(Gesture::Draw { stroke, .. }) = &mut self.gesture {
            if start
                && tools.tablet.tilt
                && let Some(s) = s
                && s.tilt_x.hypot(s.tilt_y) > 6.
                && let Tip::Pen {
                    kind: PenType::Calligraphy,
                    ref mut nib,
                    ..
                } = stroke.tip
            {
                *nib = (s.tilt_y.atan2(s.tilt_x).to_degrees().round() as i32).rem_euclid(180);
            }
            if tools.tablet.predict && pen && !stroke.is_highlighter() {
                self.tablet.prediction_deadline =
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(12));
            } else {
                self.tablet.prediction_deadline = None;
            }
        } else {
            self.tablet.prediction_deadline = None;
        }
    }

    pub(super) fn tablet_frame(&mut self, ctx: &egui::Context, tools: &Tools) {
        if !tools.tablet.scroll || self.view_only {
            self.tablet.scrolling = 0.;
        }
        if self.tablet.scrolling > 0. && self.gesture.is_none() {
            let step = (ctx.input(|i| i.stable_dt) * 1150.)
                .clamp(1., 42.)
                .min(self.tablet.scrolling);
            self.pan(vec2(0., -step));
            self.tablet.scrolling -= step;
            ctx.request_repaint();
        }
        if let Some(deadline) = self.tablet.prediction_deadline {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                self.tablet.prediction_deadline = None;
                if let Some(Gesture::Draw { preview, .. }) = &mut self.gesture {
                    *preview = None;
                }
            } else {
                ctx.request_repaint_after(left);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(phase: Phase, x: f32) -> Sample {
        Sample {
            phase,
            x,
            y: 100.,
            pressure: 0.5,
            tilt_x: 30.,
            tilt_y: 0.,
            barrel: false,
            eraser: false,
            time_ms: x as u32,
        }
    }
    fn simulate(c: &mut Canvas, t: &mut Tools, s: Sample) {
        let i = Input {
            phase: s.phase,
            pos: pos2(s.x, s.y),
            mouse: false,
            erase: s.barrel || s.eraser,
            pressure: s.pressure,
            time_ms: s.time_ms as f64,
        };
        c.tablet_input(i, Some(&s), t, Rect::from_min_size(Pos2::ZERO, c.size));
    }
    fn canvas() -> Canvas {
        let mut c = Canvas::new(Notebook {
            pages: vec![Page::new(PageStyle::default())],
            ..Default::default()
        });
        c.size = vec2(500., 400.);
        c.view = Some(View {
            scale: 1.,
            origin: c.page_origin(0),
        });
        c
    }

    #[test]
    fn scratch_ignores_single_strokes_circles_and_jitter() {
        let pt = |x, y| Pt {
            x,
            y,
            pressure: 0.5,
            t: 0.,
        };
        let line: Vec<_> = (0..80).map(|i| pt(i as f32, (i % 3) as f32)).collect();
        assert!(scratch(&line, 1.).is_none());
        let tiny: Vec<_> = (0..20).map(|i| pt((i % 2) as f32 * 4., 1.)).collect();
        assert!(scratch(&tiny, 2.).is_none());
        let ring: Vec<_> = (0..=100)
            .map(|i| {
                let p = Vec2::angled(i as f32 * std::f32::consts::TAU / 100.) * 22.;
                pt(p.x, p.y)
            })
            .collect();
        assert!(scratch(&ring, 1.).is_none());
        let mut loops = ring.clone();
        loops.extend(ring);
        assert!(scratch(&loops, 1.).is_some());
        let free: Vec<_> = [
            (5., 3.),
            (42., 34.),
            (8., 16.),
            (48., 8.),
            (12., 35.),
            (35., 5.),
        ]
        .into_iter()
        .map(|(x, y)| pt(x, y))
        .collect();
        assert!(scratch(&free, 1.).is_some());
    }

    #[test]
    fn scratch_raw_ink_protects_marker_and_unrelated_long_strokes() {
        let mut c = canvas();
        let (pen, color, width) = Tools::default().brush(true);
        let pt = |x, y| Pt {
            x,
            y,
            pressure: 0.5,
            t: 0.,
        };
        let make = |tip, x| {
            Arc::new(Stroke::new(
                tip,
                color,
                width,
                vec![pt(20., 50.), pt(x, 50.)],
            ))
        };
        let original = vec![
            make(pen, 110.),
            make(Tip::Highlighter, 110.),
            make(pen, 420.),
        ];
        c.book.pages[0].strokes = original.clone();
        let pts = [pt(60., 35.), pt(60., 65.), pt(60., 35.), pt(60., 65.)];
        assert!(c.scratch_out(0, &pts, 1.));
        let left = &c.book.pages[0].strokes;
        assert_eq!(left.len(), 2);
        assert!(Arc::ptr_eq(&left[0], &original[1]) && Arc::ptr_eq(&left[1], &original[2]));
        c.undo();
        assert_eq!(c.book.pages[0].strokes.len(), 3);
        let mut t = Tools::default();
        for (i, p) in pts.iter().enumerate() {
            let mut s = sample([Phase::Down, Phase::Move, Phase::Move, Phase::Up][i], p.x);
            s.y = p.y;
            simulate(&mut c, &mut t, s);
        }
        assert_eq!(c.book.pages[0].strokes.len(), 4);
    }

    #[test]
    fn preview_is_bounded_and_does_not_change_recorded_samples() {
        let mut c = canvas();
        let mut t = Tools::default();
        for (k, x) in [50., 55., 60.].into_iter().enumerate() {
            simulate(
                &mut c,
                &mut t,
                sample(if k == 0 { Phase::Down } else { Phase::Move }, x),
            );
        }
        let Some(Gesture::Draw { stroke, .. }) = &c.gesture else {
            panic!()
        };
        let extra = predict(&stroke.pts, 2.).unwrap();
        assert!(extra.x > 60. && extra.x <= 61.75);
        let mut points = stroke.pts.clone();
        points[2].x = 50.;
        assert!(predict(&points, 1.).is_none());
        simulate(&mut c, &mut t, sample(Phase::Up, 60.));
        let saved = &c.book.pages[0].strokes[0].pts;
        assert_eq!(saved.len(), 3);
        assert_eq!(saved.last().unwrap().x, 60.);
    }

    #[test]
    fn pressure_and_tilt_require_usable_signals() {
        let mut p = Profile::default();
        assert!(!p.calibrate(&[0.5; 50]));
        let data: Vec<_> = (0..80).map(|i| 0.1 + i as f32 / 120.).collect();
        assert!(p.calibrate(&data));
        let mut s = sample(Phase::Move, 70.);
        let normal = p.pressure(&s, PenType::Ballpoint);
        assert!(normal > 0.5);
        assert!(p.pressure(&s, PenType::Brush) > normal);
        s.tilt_x = 0.;
        assert_eq!(normal, p.pressure(&s, PenType::Brush));
        let mut c = canvas();
        let mut t = Tools {
            pen: PenType::Calligraphy,
            ..Default::default()
        };
        s.phase = Phase::Down;
        s.tilt_y = 35.;
        simulate(&mut c, &mut t, s);
        c.finish(&mut t);
        assert!(matches!(
            c.book.pages[0].strokes[0].tip,
            Tip::Pen { nib: 90, .. }
        ));
    }

    #[test]
    fn buttons_are_separate_and_do_not_draw() {
        let mut c = canvas();
        let mut t = Tools::default();
        simulate(&mut c, &mut t, sample(Phase::Down, 50.));
        simulate(&mut c, &mut t, sample(Phase::Up, 200.));
        let mut s = sample(Phase::Down, 80.);
        s.barrel = true;
        t.tablet.barrel = Button::Undo;
        simulate(&mut c, &mut t, s);
        assert!(c.book.pages[0].strokes.is_empty());
        s.barrel = false;
        s.eraser = true;
        t.tablet.inverted = Button::Redo;
        simulate(&mut c, &mut t, s);
        assert_eq!(c.book.pages[0].strokes.len(), 1);
        t.tablet.inverted = Button::Wheel;
        simulate(&mut c, &mut t, s);
        assert!(c.tablet.wheel.is_some() && !c.is_busy());
        c.tablet.wheel = None;
        t.tablet.inverted = Button::Marker;
        simulate(&mut c, &mut t, s);
        assert_eq!(t.tool, Tool::Highlighter);
    }

    #[test]
    fn scrolling_follows_lift_and_respects_view_only() {
        let mut c = canvas();
        let mut t = Tools::default();
        t.tablet.scroll = true;
        let s = Sample {
            y: 390.,
            ..sample(Phase::Down, 50.)
        };
        simulate(&mut c, &mut t, s);
        assert_eq!(c.tablet.scrolling, 0.);
        simulate(
            &mut c,
            &mut t,
            Sample {
                phase: Phase::Up,
                ..s
            },
        );
        assert!(c.tablet.scrolling > 0.);
        let ctx = egui::Context::default();
        c.tablet_frame(&ctx, &t);
        assert!(c.view.unwrap().origin.y > 0.);
        c.view_only = true;
        c.tablet_frame(&ctx, &t);
        assert_eq!(c.tablet.scrolling, 0.);
    }

    #[test]
    fn telemetry_samples_and_personal_settings_roundtrip() {
        let mut state = State {
            calibration: Some(Rect::EVERYTHING),
            ..Default::default()
        };
        let packets: Vec<_> = (0..50)
            .map(|i| sample(Phase::Move, i as f32 * 4.))
            .collect();
        state.observe(&packets, 1.);
        assert_eq!(state.samples.len(), 50);
        assert_eq!(state.rate, 250.);
        let mut tools: Tools = serde_json::from_str("{}").unwrap();
        assert!(!state.learn(&mut tools.tablet));
        state.measured = vec![(18., 1.1), (21., 0.9), (99., 1.9)];
        assert!(state.learn(&mut tools.tablet));
        assert_eq!(tools.tablet.height, 21.);
        assert_eq!(tools.tablet.width, 1.1);
        assert_eq!(
            tools,
            serde_json::from_str(&serde_json::to_string(&tools).unwrap()).unwrap()
        );
    }
}
