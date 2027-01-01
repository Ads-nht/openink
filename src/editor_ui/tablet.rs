//! Pen controls share the editor's surfaces and use no device-specific driver.
use super::*;
use crate::canvas::tablet::{Button, Profile, State};
use crate::theme::Weight;
use widgets::{ButtonKind, button, label_row, switch_row};

fn tr(a: &'static str, b: &'static str) -> &'static str {
    if crate::lang::TR.get() { a } else { b }
}

fn adjust(ui: &mut egui::Ui, c: &Colors, name: &str, value: &mut f32, lo: f32, hi: f32) {
    label_row(ui, c, name, Some(&format!("{:.2}", *value)));
    let mut pos = ((*value - lo) / (hi - lo)).clamp(0., 1.);
    let before = pos;
    widgets::slider(ui, c, ui.available_width(), &mut pos);
    if pos != before {
        *value = lo + pos * (hi - lo);
    }
}

fn binding(ui: &mut egui::Ui, c: &Colors, label: &str, value: &mut Button) {
    label_row(ui, c, label, None);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        for (b, icon, tip) in [
            (Button::Erase, sym::InkEraser, tr("Silgi", "Eraser")),
            (Button::Undo, sym::Undo, tr("Geri al", "Undo")),
            (Button::Redo, sym::Redo, tr("Yinele", "Redo")),
            (Button::Wheel, sym::MoreHoriz, tr("Dairesel menü", "Radial menu")),
            (
                Button::Marker,
                sym::InkHighlighter,
                tr("Fosforlu / kalem", "Marker / pen"),
            ),
            (Button::Pen, sym::InkPen, tr("Kalem", "Pen")),
        ] {
            if round_button(ui, c, 38., icon, 19., *value == b, true, tip).clicked() {
                *value = b;
            }
        }
    });
}

fn calibration(ui: &mut egui::Ui, c: &Colors, p: &mut Profile, state: &mut State) {
    let w = ui.available_width();
    label_row(
        ui,
        c,
        tr("Hafifçe çiz, basıncı artır", "Draw from light to firm"),
        Some(&format!("{} / 24", state.samples.len())),
    );
    let (r, _) = ui.allocate_exact_size(vec2(w, 96.), Sense::drag());
    state.calibration = Some(r.intersect(ui.clip_rect()));
    ui.painter().rect_filled(r, 14., c.field);
    let n = state.samples.len();
    if n == 0 {
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            tr("Kalemle burada dene", "Try your pen here"),
            theme::body(),
            c.text_muted,
        );
    } else {
        let step = (n / 160).max(1);
        let points = state
            .samples
            .iter()
            .enumerate()
            .step_by(step)
            .map(|(i, v)| {
                pos2(
                    r.left() + 8. + (w - 16.) * i as f32 / n as f32,
                    r.bottom() - 6. - 84. * v.clamp(0., 1.),
                )
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, egui::Stroke::new(2., c.primary)));
    }
    let mut candidate = p.clone();
    let ready = candidate.calibrate(&state.samples);
    if n >= 24 && !ready {
        ui.colored_label(
            c.text_muted,
            tr("Basıncı biraz daha değiştir.", "Vary the pressure a little more."),
        );
    }
    ui.horizontal(|ui| {
        if button(
            ui,
            c,
            (w - 10.) * 0.58,
            ButtonKind::Primary,
            None,
            tr("Kalibre et", "Calibrate"),
            ready,
        )
        .clicked()
            && ready
        {
            *p = candidate;
            state.samples.clear();
        }
        if button(
            ui,
            c,
            (w - 10.) * 0.42,
            ButtonKind::Secondary,
            None,
            tr("Sıfırla", "Reset"),
            true,
        )
        .clicked()
        {
            p.low = 0.;
            p.high = 1.;
            p.gamma = 1.;
            state.samples.clear();
        }
    });
    label_row(
        ui,
        c,
        tr("Basınç aralığı", "Pressure range"),
        Some(&format!("{:.0}–{:.0}%", p.low * 100., p.high * 100.)),
    );
    adjust(ui, c, tr("Basınç eğrisi", "Pressure curve"), &mut p.gamma, 0.4, 2.2);
    switch_row(
        ui,
        c,
        tr("Kalem eğimi", "Pen tilt"),
        tr(
            "Fırça, dolma kalem ve kaligrafi ucunu etkiler.",
            "Affects brush, fountain pen and calligraphy.",
        ),
        &mut p.tilt,
    );
}

fn profile(ui: &mut egui::Ui, c: &Colors, p: &mut Profile, state: &mut State) {
    switch_row(
        ui,
        c,
        tr("Kişisel yazı profilim", "My writing profile"),
        tr(
            "Yazı düzeltirken boyut ve aralığı kullanır.",
            "Apply your size and spacing to corrected words.",
        ),
        &mut p.personalize,
    );
    if p.personalize {
        switch_row(
            ui,
            c,
            tr("Kendi harflerimi koru", "Keep my letter shapes"),
            tr(
                "Metne çevirmeden kalem izlerini hizala.",
                "Align my strokes instead of replacing them with text.",
            ),
            &mut p.keep_ink,
        );
    }
    label_row(
        ui,
        c,
        tr("Ölçülen kelime", "Sampled words"),
        Some(&state.measured.len().to_string()),
    );
    let w = ui.available_width();
    if button(
        ui,
        c,
        w,
        ButtonKind::Primary,
        None,
        tr("Son kelimelerden öğren", "Learn from recent words"),
        state.measured.len() >= 3,
    )
    .clicked()
    {
        state.learn(p);
    }
    ui.colored_label(
        c.text_muted,
        tr(
            "Yazı düzeltme açıkken bu defterde en az 3 kelime yaz. Yalnızca ölçüler kullanılır.",
            "Write at least 3 words with correction on in this notebook. Only measurements are used.",
        ),
    );
    adjust(
        ui,
        c,
        tr("Hedef boy (0 = otomatik)", "Target height (0 = auto)"),
        &mut p.height,
        0.,
        96.,
    );
    adjust(ui, c, tr("Kelime aralığı", "Word spacing"), &mut p.gap, 0.1, 0.7);
    adjust(ui, c, tr("Yazı genişliği", "Word width"), &mut p.width, 0.8, 1.2);
    if button(
        ui,
        c,
        w,
        ButtonKind::Secondary,
        None,
        tr("Profili sıfırla", "Reset profile"),
        true,
    )
    .clicked()
    {
        p.personalize = false;
        p.keep_ink = false;
        p.height = 0.;
        p.gap = 0.28;
        p.width = 1.;
        state.measured.clear();
    }
}

impl EditorUi {
    pub(super) fn tablet_controls(&mut self, ctx: &egui::Context, rect: Rect, canvas: &mut Canvas, cx: &mut Cx) {
        let c = &cx.colors;
        let t = &mut cx.settings.tools;
        let state = &mut canvas.tablet;
        state.calibration = None;
        if canvas.view_only {
            state.settings = false;
            state.wheel = None;
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && state.wheel.take().is_none() {
            state.settings = false;
        }
        if state.settings {
            let p = &mut t.tablet;
            Area::new(UiId::unique("tablet setup"))
                .default_height((rect.height() - 85.).max(270.))
                .order(egui::Order::Foreground)
                .movable(false)
                .pivot(Align2::RIGHT_TOP)
                .fixed_pos(pos2(rect.right() - 12., rect.top() + 64.))
                .show(ctx, |ui| {
                    surface(c, 22., 14., Margin::same(16)).show(ui, |ui| {
                        let width = 330f32.min(rect.width() - 56.).max(270.);
                        ui.set_width(width);
                        ui.set_max_height((rect.height() - 110.).max(240.));
                        ui.spacing_mut().item_spacing.y = 9.;
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(
                                egui::RichText::new(tr("Kalem ve tablet", "Pen and tablet"))
                                    .font(Weight::SemiBold.at(17.))
                                    .color(c.text),
                            ));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if round_button(ui, c, 30., sym::Close, 18., false, true, tr("Kapat", "Close"))
                                    .clicked()
                                {
                                    state.settings = false;
                                }
                            });
                        });
                        if let Some(tab) = widgets::segmented(
                            ui,
                            c,
                            &[tr("Araçlar", "Tools"), tr("Basınç", "Pressure"), tr("Yazı", "Writing")],
                            self.tablet_tab,
                        ) {
                            self.tablet_tab = tab;
                        }
                        egui::ScrollArea::vertical()
                            .max_height((rect.height() - 210.).max(100.))
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_width(width - 12.);
                                match self.tablet_tab {
                                    1 => calibration(ui, c, p, state),
                                    2 => profile(ui, c, p, state),
                                    _ => {
                                        switch_row(
                                            ui,
                                            c,
                                            tr("Kalem tahmini", "Pen prediction"),
                                            tr(
                                                "Yalnızca çizim önizlemesini etkiler.",
                                                "Preview only. Saved strokes use real samples.",
                                            ),
                                            &mut p.predict,
                                        );
                                        switch_row(
                                            ui,
                                            c,
                                            tr("Karalayarak sil", "Scribble to erase"),
                                            tr(
                                                "Yazının üzerinde istediğin yönde ileri geri karala.",
                                                "Scribble back and forth over writing in any direction.",
                                            ),
                                            &mut p.scratch,
                                        );
                                        switch_row(
                                            ui,
                                            c,
                                            tr("Otomatik kaydır", "Auto-scroll"),
                                            tr(
                                                "Alt kenarda kalem kalkınca sayfayı kaydır.",
                                                "Scroll when the pen lifts near the bottom.",
                                            ),
                                            &mut p.scroll,
                                        );
                                        switch_row(
                                            ui,
                                            c,
                                            tr("Gecikme paneli", "Latency panel"),
                                            tr("Kalem paketi yaşı ve çizim hızı.", "Pen packet age and frame rate."),
                                            &mut state.meter,
                                        );
                                        binding(ui, c, tr("Yan tuş + dokunma", "Side button + tap"), &mut p.barrel);
                                        binding(
                                            ui,
                                            c,
                                            tr("Silgi tuşu veya ters uç", "Eraser button or inverted tip"),
                                            &mut p.inverted,
                                        );
                                        if button(
                                            ui,
                                            c,
                                            ui.available_width(),
                                            ButtonKind::Secondary,
                                            Some(sym::MoreHoriz),
                                            tr("Dairesel menü  ·  R", "Radial menu  ·  R"),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            state.settings = false;
                                            state.wheel = Some(rect.center());
                                        }
                                    }
                                }
                            });
                    });
                });
        }
        if state.meter {
            Area::new(UiId::unique("tablet timing"))
                .movable(false)
                .pivot(Align2::LEFT_BOTTOM)
                .fixed_pos(rect.left_bottom() + vec2(12., -12.))
                .show(ctx, |ui| {
                    surface(c, 16., 8., Margin::symmetric(14, 8)).show(ui, |ui| {
                        let age = state.age.map_or("—".into(), |v| format!("{v} ms"));
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.0} FPS   ·   {:.0} PPS   ·   {}  {}",
                                state.fps,
                                state.rate,
                                tr("Son paket", "Last packet"),
                                age
                            ))
                            .font(Weight::SemiBold.at(12.))
                            .color(c.text),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {:.0}%    {} {:.0}° / {:.0}°",
                                tr("Basınç", "Pressure"),
                                state.last_pressure * 100.,
                                tr("Eğim", "Tilt"),
                                state.tilt[0],
                                state.tilt[1]
                            ))
                            .font(Weight::Normal.at(11.))
                            .color(c.text_muted),
                        );
                    });
                });
        }
        if let Some(at) = state.wheel {
            let center = rect.shrink(112.).clamp(at);
            let mut picked = None;
            Area::new(UiId::unique("tablet wheel"))
                .order(egui::Order::Foreground)
                .movable(false)
                .fixed_pos(center - Vec2::splat(108.))
                .show(ctx, |ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(216.), Sense::hover());
                    let center = r.center();
                    ui.painter()
                        .circle(center, 105., c.card, egui::Stroke::new(1., c.outline));
                    let mut label = tr("Kapat", "Close");
                    let actions = [
                        (sym::InkPen, tr("Kalem", "Pen"), t.tool == Tool::Pen),
                        (
                            sym::InkHighlighter,
                            tr("Fosforlu", "Marker"),
                            t.tool == Tool::Highlighter,
                        ),
                        (sym::InkEraser, tr("Silgi", "Eraser"), t.tool == Tool::Eraser),
                        (sym::LassoSelect, tr("Kement", "Lasso"), t.tool == Tool::Lasso),
                        (sym::AutoFixHigh, tr("Yazı", "Writing"), t.handwriting),
                        (sym::Undo, tr("Geri al", "Undo"), false),
                        (sym::Redo, tr("Yinele", "Redo"), false),
                        (sym::Tune, tr("Ayarlar", "Settings"), state.settings),
                    ];
                    for (i, (icon, name, on)) in actions.into_iter().enumerate() {
                        let at = center + Vec2::angled((i as f32 - 2.) * std::f32::consts::FRAC_PI_4) * 76.;
                        let resp = ui.interact(
                            Rect::from_center_size(at, Vec2::splat(44.)),
                            ui.scope_id().with(i),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            label = name;
                        }
                        if resp.clicked() {
                            picked = Some(i);
                        }
                        ui.painter().circle_filled(
                            at,
                            21.,
                            if on {
                                c.primary_soft
                            } else if resp.hovered() {
                                c.field
                            } else {
                                c.card
                            },
                        );
                        theme::icon(
                            ui.painter(),
                            at,
                            icon,
                            22.,
                            if on { c.on_primary_soft } else { c.text },
                            on,
                        );
                    }
                    ui.painter()
                        .text(center, Align2::CENTER_CENTER, label, Weight::Medium.at(13.), c.text);
                    if ui
                        .interact(
                            Rect::from_center_size(center, Vec2::splat(64.)),
                            ui.scope_id().with("cancel"),
                            Sense::click(),
                        )
                        .clicked()
                    {
                        picked = Some(8);
                    }
                });
            if ctx.input(|i| {
                i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| p.distance(center) > 110.)
            }) {
                state.wheel = None;
            }
            if let Some(i) = picked {
                state.wheel = None;
                match i {
                    0..=3 => t.tool = [Tool::Pen, Tool::Highlighter, Tool::Eraser, Tool::Lasso][i],
                    4 => {
                        t.handwriting = !t.handwriting;
                        canvas.reset_recognition();
                    }
                    5 => canvas.undo(),
                    6 => canvas.redo(),
                    7 => state.settings = !state.settings,
                    _ => {}
                }
            }
        }
    }
}
