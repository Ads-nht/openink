//! The settings cards of the four tools (ui/ToolCards.kt).

use super::settings_bar::{line_sample, marker, sample_tip, width_limits, widths_of};
use super::widgets::{self, ButtonKind, Place};
use super::{Confirm, EditorUi, Popup, colours, icons};
use crate::canvas::{Canvas, EraserFilter, Tool};
use crate::ink::{LineStyle, PenType, Tip};
use crate::theme::{self, Colors, Weight};
use crate::{Cx, sym};
use eframe::egui::{self, Align2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

impl EditorUi {
    pub(super) fn tool_card(&mut self, ctx: &egui::Context, tool: Tool, anchor: Rect, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        // Under its button, or above one in the lower half of the window.
        let place = if anchor.center().y > ctx.content_rect().center().y { Place::AboveLeft(anchor) } else { Place::Below(anchor) };
        let (symbol, title) = match tool {
            Tool::Pen => (sym::InkPen, cx.settings.tools.pen.label()),
            Tool::Highlighter => (sym::Draw, crate::lang::t("Highlighter")),
            Tool::Eraser => (sym::InkEraser, crate::lang::t("Eraser")),
            Tool::Lasso => (sym::LassoSelect, crate::lang::t("Lasso select")),
        };
        // The card edits the tool it belongs to.
        cx.settings.tools.tool = tool;
        self.show_popup(ctx, place, |this, ui| {
            let close = widgets::card(ui, &c, symbol, title, |ui| match tool {
                Tool::Pen => this.pen_card(ui, canvas, cx),
                Tool::Highlighter => this.highlighter_card(ui, canvas, cx),
                Tool::Eraser => this.eraser_card(ui, canvas, cx),
                Tool::Lasso => lasso_card(ui, canvas, cx),
            });
            if close {
                this.popup = Popup::None;
                this.editing_palette = false;
            }
        });
    }

    /// A sample of the tool's ink on a sheet like the paper.
    fn test_sheet(&mut self, ui: &mut egui::Ui, canvas: &Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let dark = canvas.paper_is_dark();
        let (sheet, _) = ui.allocate_exact_size(vec2(ui.available_width(), 108.0), Sense::hover());
        let fill = if dark { theme::DARK.sidebar } else { egui::Color32::WHITE };
        ui.painter().rect(sheet, 16.0, fill, Stroke::new(1.0, c.outline), StrokeKind::Inside);
        let t = &cx.settings.tools;
        let zoom = canvas.zoom().clamp(0.5, 3.0) * 1.8;
        let (tip, color, width) = if t.tool == Tool::Highlighter {
            let under = if dark { theme::DARK.text_muted } else { theme::LIGHT.text_muted };
            ui.painter().text(sheet.center() - vec2(0.0, 11.0), Align2::CENTER_CENTER, "Key theorem & proof", Weight::Medium.at(16.0), under);
            ui.painter().text(sheet.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, "and a worked example", Weight::Medium.at(16.0), under);
            (Tip::Highlighter, marker(t.highlighter_color), t.highlighter_widths.current())
        } else {
            let tip = match sample_tip(t.pen, t) {
                Tip::Pen { kind, pressure, nib, .. } => Tip::Pen { kind, line: t.line, pressure, nib },
                other => other,
            };
            let p = t.pens[t.pen as usize];
            (tip, p.color, p.widths.current())
        };
        let area = sheet.shrink2(vec2(28.0, 18.0));
        self.ink_sample(ui.painter(), cx.gpu, area, sheet, tip, color, (width * zoom).min(40.0));
    }

    fn thickness(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        let limits = width_limits(t);
        let widths = widths_of(t);
        let mut width = widths.current();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            widgets::label_row(ui, &c, crate::lang::t("Thickness"), Some(&widgets::points(width)));
            ui.horizontal(|ui| {
                widgets::width_slider(ui, &c, ui.available_width() - 80.0, &mut width, limits);
            });
            widths.set_current(width);
            ui.horizontal(|ui| {
                let each = (ui.available_width() - 16.0) / 3.0;
                for i in 0..3 {
                    let on = widths.selected == i && widths.custom.is_none();
                    let label = widgets::points(widths.values[i]);
                    let font = if on { Weight::SemiBold } else { Weight::Medium }.at(12.0);
                    let muted = c.text_muted;
                    let tile = widgets::tile(ui, &c, vec2(each, 32.0), 12.0, on, |p, r, color| {
                        p.text(r.center(), Align2::CENTER_CENTER, label, font, if on { color } else { muted });
                    });
                    if tile.clicked() {
                        widths.pick(i);
                    }
                }
            });
        });
    }

    fn colour_row(&mut self, ui: &mut egui::Ui, canvas: &Canvas, cx: &mut Cx) {
        let c = cx.colors;
        widgets::label_row(ui, &c, crate::lang::t("Colour"), None);
        let dark = canvas.paper_is_dark();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 6.0);
            self.colour_swatches(ui, dark, cx, 28.0);
        });
    }

    fn pen_card(&mut self, ui: &mut egui::Ui, canvas: &Canvas, cx: &mut Cx) {
        let c = cx.colors;
        self.test_sheet(ui, canvas, cx);
        self.thickness(ui, cx);
        widgets::card_divider(ui, &c);
        let t = &mut cx.settings.tools;
        let kind = t.pen;
        if kind == PenType::Calligraphy {
            widgets::label_row(ui, &c, crate::lang::t("Nib angle"), Some(&format!("{}°", t.nib)));
            widgets::step_slider(ui, &c, &mut t.nib, 0, 175, 5, crate::lang::t("Flatter"), crate::lang::t("Steeper"));
            widgets::hint(ui, &c, crate::lang::t("Lines along the nib are thin, lines across it thick. Right-handed writers often use about 45°, left-handed ones about 135°."));
            widgets::card_divider(ui, &c);
        }
        let mut pressure = t.pen_settings().pressure as i32;
        let value = if pressure == 0 { crate::lang::t("Off").into() } else { pressure.to_string() };
        widgets::label_row(ui, &c, crate::lang::t("Pressure"), Some(&value));
        widgets::step_slider(ui, &c, &mut pressure, 0, 10, 1, crate::lang::t("Less pressure effect"), crate::lang::t("More pressure effect"));
        t.pen_settings().pressure = pressure as u8;
        widgets::hint(ui, &c, if kind == PenType::Calligraphy { crate::lang::t("A real flat nib hardly reacts.") } else { crate::lang::t("How much pressing harder thickens the line.") });
        widgets::card_divider(ui, &c);
        if kind == PenType::Ballpoint {
            widgets::label_row(ui, &c, crate::lang::t("Line style"), None);
            ui.horizontal(|ui| {
                let each = (ui.available_width() - 24.0) / 4.0;
                for line in LineStyle::ALL {
                    let tile = widgets::tile(ui, &c, vec2(each, 34.0), 10.0, t.line == line, |p, r, color| {
                        line_sample(p, r.center(), 34.0, line, color)
                    });
                    if tile.on_hover_text(line.label()).clicked() {
                        t.line = line;
                    }
                }
            });
        }
        self.colour_row(ui, canvas, cx);
    }

    fn highlighter_card(&mut self, ui: &mut egui::Ui, canvas: &Canvas, cx: &mut Cx) {
        let c = cx.colors;
        self.test_sheet(ui, canvas, cx);
        self.thickness(ui, cx);
        widgets::card_divider(ui, &c);
        let t=&mut cx.settings.tools;
        ui.checkbox(&mut t.straight_marker,if t.turkish{"Düz fosforlu kalem"}else{"Straight highlighter"});
        widgets::hint(ui, &c, crate::lang::t("Highlighter always goes under pen ink and printed text."));
        self.colour_row(ui, canvas, cx);
    }

    fn eraser_card(&mut self, ui: &mut egui::Ui, canvas: &Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let t = &mut cx.settings.tools;
        let well = well(ui, &c);
        let radius = [11.0, 19.0, 29.0][t.eraser_size.min(2)];
        ui.painter().circle(well.center(), radius, theme::PREVIEW.gamma_multiply(0.19), Stroke::new(2.0, theme::PREVIEW));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let each = (ui.available_width() - 10.0) / 2.0;
            if widgets::title_tile(ui, &c, each, !t.eraser_whole, crate::lang::t("Partial"), crate::lang::t("Rub out parts")).clicked() {
                t.eraser_whole = false;
            }
            if widgets::title_tile(ui, &c, each, t.eraser_whole, crate::lang::t("Whole stroke"), crate::lang::t("Remove whole line")).clicked() {
                t.eraser_whole = true;
            }
        });
        widgets::label_row(ui, &c, crate::lang::t("Size"), None);
        ui.horizontal(|ui| {
            let each = (ui.available_width() - 16.0) / 3.0;
            for (i, (ring, name)) in [(9.0, crate::lang::t("Small")), (15.0, crate::lang::t("Medium")), (21.0, crate::lang::t("Large"))].into_iter().enumerate() {
                let tile = widgets::tile(ui, &c, vec2(each, 54.0), 12.0, t.eraser_size == i, |p, r, color| {
                    p.circle_stroke(r.center() - vec2(0.0, 8.0), ring / 2.0, Stroke::new(1.5, color));
                    p.text(r.center() + vec2(0.0, 15.0), Align2::CENTER_CENTER, name, Weight::Medium.at(12.0), color);
                });
                if tile.clicked() {
                    t.eraser_size = i;
                }
            }
        });
        widgets::card_divider(ui, &c);
        widgets::label_row(ui, &c, crate::lang::t("What it erases"), None);
        ui.horizontal(|ui| {
            let each = (ui.available_width() - 8.0) / 2.0;
            for (filter, name) in [(EraserFilter::InkOnly, crate::lang::t("Ink only")), (EraserFilter::HighlighterOnly, crate::lang::t("Highlighter only"))] {
                let on = t.eraser_filter == filter;
                let tile = widgets::tile(ui, &c, vec2(each, 34.0), 12.0, on, |p, r, color| {
                    p.text(r.center(), Align2::CENTER_CENTER, name, Weight::Medium.at(12.0), color);
                });
                if tile.clicked() {
                    t.eraser_filter = if on { EraserFilter::All } else { filter };
                }
            }
        });
        widgets::card_divider(ui, &c);
        widgets::switch_row(ui, &c, crate::lang::t("Back to pen after erasing"), crate::lang::t("Switch back when stylus lifts"), &mut t.back_to_pen_after_erasing);
        widgets::card_divider(ui, &c);
        let width = ui.available_width();
        let label = if canvas.book.kind == crate::model::Kind::Canvas { crate::lang::t("Clear canvas") } else { crate::lang::t("Clear current page") };
        if widgets::button(ui, &c, width, ButtonKind::Danger, Some(sym::Delete), label, true).clicked() {
            self.confirm = Some(Confirm::Clear(canvas.current_page()));
            self.popup = Popup::None;
        }
    }
}

/// The framed space at the top of a card that shows what the tool does.
fn well(ui: &mut egui::Ui, c: &Colors) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 108.0), Sense::hover());
    ui.painter().rect(rect, 16.0, c.bg, Stroke::new(1.0, c.outline), StrokeKind::Inside);
    rect
}

fn lasso_card(ui: &mut egui::Ui, canvas: &mut Canvas, cx: &mut Cx) {
    let c = cx.colors;
    let t = &mut cx.settings.tools;
    let well = well(ui, &c);
    let shape = Rect::from_center_size(well.center(), vec2(160.0, 44.0));
    let mut line: Vec<egui::Pos2> = if t.lasso_rectangle {
        vec![shape.left_top(), shape.right_top(), shape.right_bottom(), shape.left_bottom()]
    } else {
        (0..48).map(|i| shape.center() + Vec2::angled(i as f32 / 48.0 * std::f32::consts::TAU) * shape.size() / 2.0).collect()
    };
    ui.painter().add(Shape::convex_polygon(line.clone(), theme::PREVIEW.gamma_multiply(0.18), Stroke::NONE));
    line.push(line[0]);
    ui.painter().extend(Shape::dashed_line(&line, Stroke::new(1.5, theme::PREVIEW), 6.0, 4.0));
    let wave = Rect::from_center_size(well.center(), vec2(96.0, 36.0));
    let points = icons::sample_path(wave, 32).map(|(p, _)| pos2(p.x, p.y)).collect();
    ui.painter().add(Shape::line(points, Stroke::new(2.5, c.text)));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let each = (ui.available_width() - 10.0) / 2.0;
        if widgets::title_tile(ui, &c, each, !t.lasso_rectangle, crate::lang::t("Freehand"), crate::lang::t("Draw any loop")).clicked() {
            t.lasso_rectangle = false;
        }
        if widgets::title_tile(ui, &c, each, t.lasso_rectangle, crate::lang::t("Rectangle"), crate::lang::t("Drag a box")).clicked() {
            t.lasso_rectangle = true;
        }
    });
    widgets::switch_row(ui, &c, crate::lang::t("Select on touch"), crate::lang::t("Picks up everything the loop touches, even a little"), &mut t.lasso_touch);
    let width = ui.available_width();
    let enabled = canvas.can_paste();
    if widgets::button(ui, &c, width, ButtonKind::Secondary, Some(sym::ContentPaste), crate::lang::t("Paste at centre"), enabled).clicked() {
        canvas.paste();
    }
}

impl EditorUi {
    /// The colours offered for a selection, in the small popup of the selection bar.
    pub(super) fn selection_colours(&mut self, ctx: &egui::Context, anchor: Rect, canvas: &mut Canvas, cx: &mut Cx) {
        let c = cx.colors;
        let dark = canvas.paper_is_dark();
        self.show_popup(ctx, Place::Above(anchor), |this, ui| {
            widgets::surface(&c, 22.0, 10.0, egui::Margin::symmetric(8, 5)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for colour in colours::palette(&mut cx.settings.tools, dark).clone() {
                        if colours::swatch(ui, &c, 30.0, super::opaque(colour), false).clicked() {
                            canvas.recolor_selection(colour);
                            this.popup = Popup::None;
                        }
                    }
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                    let outer = if response.hovered() { 11.0 } else { 10.0 };
                    widgets::rainbow(ui.painter(), rect.center(), outer, 4.0);
                    if response.on_hover_text(crate::lang::t("Pick a colour")).clicked() {
                        this.pick_for_selection(dark, colours::tool_colour(&cx.settings.tools));
                        this.popup = Popup::None;
                    }
                });
            });
        });
    }
}
