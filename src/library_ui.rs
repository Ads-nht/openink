//! The library screen. TEMPORARY: a plain list, until the real one from docs/spec-library.md is written.

use crate::model::{Kind, PageStyle, Template};
use crate::{Action, Cx};
use eframe::egui::{self, Rect};

#[derive(Default)]
pub struct LibraryUi {}

impl LibraryUi {
    pub fn show(&mut self, ui: &mut egui::Ui, _rect: Rect, cx: &mut Cx) -> Option<Action> {
        let mut action = None;
        ui.heading("Openink");
        for (name, kind) in [("New notebook", Kind::Pages), ("New canvas", Kind::Canvas)] {
            if ui.button(name).clicked() {
                let style = PageStyle { template: Template::Ruled, ..Default::default() };
                if let Ok(id) = cx.store.create(cx.library, "Untitled", None, kind, style) {
                    action = Some(Action::Open(id));
                }
            }
        }
        if ui.button("Import PDF").clicked() {
            action = Some(Action::ImportPdf(None));
        }
        for n in &cx.library.notebooks {
            if ui.button(&n.title).clicked() {
                action = Some(Action::Open(n.id.clone()));
            }
        }
        action
    }
}
