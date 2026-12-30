//! The notebook editor's bars and cards. TEMPORARY: one plain bar, until docs/spec-editor.md is built.

use crate::canvas::{Canvas, Tool};
use crate::theme::round_button;
use crate::{Action, Cx, sym};
use eframe::egui::{self, Rect, pos2};

/// How much of the paper area the bars cover at the top.
pub const BAR_SPAN: f32 = 52.0;

#[derive(Default)]
pub struct EditorUi {}

impl EditorUi {
    /// The part of the window the paper gets (all of it below the tab strip, when there is one).
    pub fn paper_rect(&self, window: Rect) -> Rect {
        window
    }

    pub fn show(&mut self, ui: &mut egui::Ui, _rect: Rect, canvas: &mut Canvas, cx: &mut Cx) -> Option<Action> {
        let mut action = None;
        let c = cx.colors;
        egui::Area::new(egui::Id::unique("bar")).fixed_pos(pos2(6.0, 6.0)).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(c.card).corner_radius(26).inner_margin(6).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if round_button(ui, &c, 40.0, sym::ArrowBack, 20.0, false, true, "Back to library").clicked() {
                        action = Some(Action::BackToLibrary);
                    }
                    if round_button(ui, &c, 40.0, sym::Undo, 20.0, false, canvas.can_undo(), "Undo").clicked() {
                        canvas.undo();
                    }
                    if round_button(ui, &c, 40.0, sym::Redo, 20.0, false, canvas.can_redo(), "Redo").clicked() {
                        canvas.redo();
                    }
                    if round_button(ui, &c, 40.0, sym::PictureAsPdf, 20.0, false, true, "Add PDF pages").clicked() {
                        action = Some(Action::InsertPdf);
                    }
                    let tools = &mut cx.settings.tools;
                    for (tool, icon, name) in [
                        (Tool::Pen, sym::Edit, "Pen"),
                        (Tool::Highlighter, sym::InkHighlighter, "Highlighter"),
                        (Tool::Eraser, sym::InkEraser, "Eraser"),
                        (Tool::Lasso, sym::Draw, "Lasso select"),
                    ] {
                        if round_button(ui, &c, 40.0, icon, 20.0, tools.tool == tool, true, name).clicked() {
                            tools.tool = tool;
                        }
                    }
                });
            });
        });
        action
    }
}
