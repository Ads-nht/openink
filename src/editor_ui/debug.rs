//! For pictures without a person: OPENINK_VIEW=<words> opens menus and cards (debug builds only).
//! Words: dark light pen-menu pen-card highlighter highlighter-card eraser eraser-card lasso
//! lasso-card colours editing favs more switch template pages selection zoom goto width delete view-only
//! tasks.
//! lasso-card colours editing favs more switch template template-mine organizer
//! organizer-select save-template page-menu sheet sheet-dark pages selection zoom goto width delete view-only.

use super::{Confirm, EditorUi, Popup};
use crate::Cx;
use crate::canvas::{Canvas, Favourite, INK_LIGHT, Tool, draw_paper};
use crate::model::{PageStyle, Template};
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
                    "black" => {cx.settings.theme=ThemeMode::Dark; cx.settings.pure_black=true;},
                    "tablet" | "calibrate" | "profile" => {
                        canvas.tablet.settings = true;
                        self.tablet_tab=match word { "calibrate"=>1, "profile"=>2,_=>0 };
                    },
                    "radial" => canvas.tablet.wheel=Some(ui.ctx().content_rect().center()),
                    "meter" => canvas.tablet.meter=true,
                    "light" => cx.settings.theme = ThemeMode::Light,
                    "highlighter" | "highlighter-card" => tools.tool = Tool::Highlighter,
                    "eraser" | "eraser-card" => tools.tool = Tool::Eraser,
                    "lasso" | "lasso-card" | "selection" => tools.tool = Tool::Lasso,
                    "pages" | "page-menu" => self.pages_open = true,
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
                    "template" | "template-mine" => {
                        self.open_template(canvas, cx, canvas.current_page());
                        if word == "template-mine"
                            && let Some((_, editor)) = &mut self.template
                        {
                            editor.show_mine();
                        }
                    }
                    "organizer" => self.organizer = Some(Default::default()),
                    "organizer-select" => {
                        let picked = canvas.book.pages.iter().step_by(2).map(|p| p.id.clone()).collect();
                        let mut o = super::organizer::Organizer::default();
                        (o.selecting, o.picked) = (true, picked);
                        self.organizer = Some(o);
                    }
                    "save-template" => self.save_page = Some((canvas.book.pages[0].id.clone(), "My page".into(), true)),
                    "page-menu" => self.popup = Popup::PageMenu(0, Rect::from_min_size(egui::pos2(120.0, 260.0), egui::Vec2::splat(28.0))),
                    "delete" => self.confirm = Some(Confirm::Delete(0)),
                    "selection" => canvas.select_all(0),
                    _ => {}
                }
            }
        }
        if words.split(',').any(|w| w.starts_with("sheet")) {
            sheet(ui.ctx(), words.contains("sheet-dark"));
        }
        if frame < 8 {
            ui.ctx().request_repaint();
        }
    }
}

/// All templates side by side, for looking at them.
fn sheet(ctx: &egui::Context, dark: bool) {
    let window = ctx.content_rect();
    egui::Area::new(egui::Id::unique("sheet")).order(egui::Order::Foreground).fixed_pos(window.min).show(ctx, |ui| {
        let (all, _) = ui.allocate_exact_size(window.size(), egui::Sense::hover());
        ui.painter().rect_filled(all, 0.0, egui::Color32::from_gray(90));
        let cell = egui::vec2(all.width() / 6.0, all.height() / 3.0);
        for (i, template) in Template::ALL.into_iter().enumerate() {
            let at = all.min + egui::vec2((i % 6) as f32 * cell.x, (i / 6) as f32 * cell.y);
            let scale = (cell.y - 8.0) / 842.0;
            let paper = Rect::from_min_size(at + egui::vec2((cell.x - 595.0 * scale) / 2.0, 4.0), egui::vec2(595.0, 842.0) * scale);
            let paper_color = if dark { [0x16, 0x17, 0x1B, 255] } else { [255; 4] };
            let style = PageStyle { template, paper: paper_color, ..Default::default() };
            draw_paper(&ui.painter().with_clip_rect(paper), paper, paper.min, scale, &style, false);
        }
    });
}
