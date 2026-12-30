//! For pictures without a person: OPENINK_VIEW=<words> opens menus and cards (debug builds only).
//! Words: dark light pen-menu pen-card highlighter highlighter-card eraser eraser-card lasso
//! lasso-card colours editing favs more switch template pages selection zoom goto width delete view-only
//! tasks.

use super::{Confirm, EditorUi, Popup};
use crate::Cx;
use crate::canvas::{Canvas, Favourite, INK_LIGHT, Tool};
use crate::ink::PenType;
use crate::theme::ThemeMode;
use eframe::egui::{self, Rect};
use std::collections::HashMap;

#[derive(Default)]
pub struct Debug {
    frame: u32,
    anchors: HashMap<String, Rect>,
}

impl EditorUi {
    pub(super) fn debug_anchor(&mut self, name: &str, rect: Rect) {
        self.debug.anchors.insert(name.into(), rect);
    }

    pub(super) fn debug_step(&mut self, ui: &egui::Ui, canvas: &mut Canvas, cx: &mut Cx) {
        let Ok(words) = std::env::var("OPENINK_VIEW") else { return };
        self.debug.frame += 1;
        let frame = self.debug.frame;
        for word in words.split(',') {
            let tools = &mut cx.settings.tools;
            // Tools and toggles go first; popups once the bars have been laid out.
            if frame == 1 {
                match word {
                    "dark" => cx.settings.theme = ThemeMode::Dark,
                    "light" => cx.settings.theme = ThemeMode::Light,
                    "highlighter" | "highlighter-card" => tools.tool = Tool::Highlighter,
                    "eraser" | "eraser-card" => tools.tool = Tool::Eraser,
                    "lasso" | "lasso-card" | "selection" => tools.tool = Tool::Lasso,
                    "pages" => self.pages_open = true,
                    "editing" => self.editing_palette = true,
                    "view-only" => canvas.view_only = true,
                    "tasks" => self.tasks = Some(Default::default()),
                    "favs" => {
                        tools.favourites = [(PenType::Fountain, 1.6, 1), (PenType::Brush, 4.5, 2)]
                            .map(|(kind, width, i)| Favourite { kind, width, color: INK_LIGHT[i] })
                            .to_vec();
                    }
                    "dark-page" => canvas.go_to_page(1),
                    _ => {}
                }
            }
            if frame == 4 {
                let at = |name: &str| self.debug.anchors.get(name).copied().unwrap_or(Rect::ZERO);
                let popup = match word {
                    "pen-menu" => Popup::PenMenu(at("pen-pill")),
                    "line-menu" => Popup::LineMenu(at("line-pill")),
                    "pen-card" => Popup::Card(Tool::Pen, at("tune")),
                    "highlighter-card" => Popup::Card(Tool::Highlighter, at("tune")),
                    "eraser-card" => Popup::Card(Tool::Eraser, at("tune")),
                    "lasso-card" => Popup::Card(Tool::Lasso, at("tune")),
                    "more" => Popup::More(at("more")),
                    "switch" => Popup::SwitchNotebook(at("switch")),
                    "zoom" => Popup::Zoom(at("zoom")),
                    "goto" => Popup::GoToPage(at("goto")),
                    "width" => Popup::Width(at("width")),
                    _ => Popup::None,
                };
                if popup != Popup::None {
                    self.popup = popup;
                }
                match word {
                    "colours" => self.open_wheel(cx, canvas.paper_is_dark()),
                    "template" => self.template = Some(canvas.book.pages[canvas.current_page()].style),
                    "delete" => self.confirm = Some(Confirm::Delete(0)),
                    "selection" => canvas.select_all(0),
                    _ => {}
                }
            }
        }
        if frame < 8 {
            ui.ctx().request_repaint();
        }
    }
}
