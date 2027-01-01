//! The card where an Android tablet is paired and used as a pen tablet (`android_pen.rs`). Openink has
//! nothing like it; it is made of the parts of its settings cards.

use crate::android_pen::{AndroidPen, Status, is_address};
use crate::editor_ui::widgets::{self, ButtonKind, Place};
use crate::theme::{self, Colors, Weight};
use crate::{Settings, sym};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::time::Duration;

#[derive(Default)]
pub struct TabletUi {
    open: bool,
    pairing: bool,
    pair_address: String,
    code: String,
}

impl TabletUi {
    pub fn open(&mut self, tablet: &AndroidPen) {
        *self = TabletUi { open: true, ..Default::default() };
        tablet.look();
    }

    pub fn show(&mut self, ctx: &egui::Context, tablet: &mut AndroidPen, settings: &mut Settings, c: &Colors) {
        if !self.open {
            return;
        }
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let status = tablet.status();
        let outside = widgets::popup(ctx, "android tablet", Place::Centre, Some(c.scrim), |ui| {
            close |= widgets::card(ui, c, sym::Draw, "Android tablet as pen", |ui| {
                match &status {
                    Status::On { name, takes_pen, slowly } => self.connected(ui, name, (*takes_pen, *slowly), tablet, settings, c),
                    Status::Working(what) => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0).color(c.primary));
                            ui.label(egui::RichText::new(what).font(theme::body()).color(c.text));
                        });
                    }
                    _ => self.disconnected(ui, &status, tablet, settings, c),
                }
            });
        });
        if close || outside {
            self.open = false;
        }
        // The pressure bar and ADB's answers move without the mouse.
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn connected(&mut self, ui: &mut Ui, name: &str, (takes_pen, slowly): (bool, bool), tablet: &mut AndroidPen, settings: &mut Settings, c: &Colors) {
        let width = ui.available_width();
        let (row, _) = ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
        let p = ui.painter();
        p.circle_filled(pos2(row.left() + 6.0, row.center().y), 5.0, Color32::from_rgb(0x3D, 0xD6, 0x8C));
        theme::text(p, pos2(row.left() + 22.0, row.top()), Align2::LEFT_TOP, name, Weight::SemiBold.at(14.0), c.text, width - 24.0);
        theme::text(p, pos2(row.left() + 22.0, row.top() + 21.0), Align2::LEFT_TOP, "Its pen writes in this window", Weight::Normal.at(12.0), c.text_muted, width - 24.0);

        widgets::label_row(ui, c, "Pressure", None);
        let (bar, _) = ui.allocate_exact_size(vec2(width, 10.0), Sense::hover());
        ui.painter().rect_filled(bar, 5.0, c.field);
        if let Some(k) = tablet.pressing().filter(|k| *k > 0.0) {
            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * k).max(10.0), 10.0)), 5.0, c.primary);
        }
        let hint = if tablet.pressing().is_some() { "The pen is there." } else { "Touch the tablet with its pen to try it." };
        widgets::hint(ui, c, hint);
        if slowly {
            widgets::hint(ui, c, "This Wi-Fi doesn't let the two talk directly, so the pen lags. A USB cable or a phone's hotspot is quicker.");
        }
        if !takes_pen {
            widgets::hint(ui, c, "The tablet also reacts to the pen itself: open something empty on it.");
        }
        widgets::card_divider(ui, c);

        let mut block = !settings.tablet_keep_touch;
        widgets::switch_row(ui, c, "Ignore touch on the tablet", "So a resting hand does nothing there. Close Openink or disconnect to use the tablet again.", &mut block);
        if block == settings.tablet_keep_touch {
            settings.tablet_keep_touch = !block;
            let (serial, by_address) = (settings.tablet_address.clone(), is_address(&settings.tablet_address));
            tablet.start(serial, by_address, !block);
        }
        let turned = ["upright", "on its left side", "upside down", "on its right side"][tablet.turn() as usize % 4];
        widgets::label_row(ui, c, "The tablet lies", Some(turned));
        ui.horizontal(|ui| {
            let each = (ui.available_width() - 8.0) / 2.0;
            if widgets::button(ui, c, each, ButtonKind::Secondary, Some(sym::Redo), "Turn", true).clicked() {
                tablet.turn_by_one();
            }
            if widgets::button(ui, c, each, ButtonKind::Danger, Some(sym::LinkOff), "Disconnect", true).clicked() {
                tablet.stop();
                tablet.look();
            }
        });
    }

    fn disconnected(&mut self, ui: &mut Ui, status: &Status, tablet: &mut AndroidPen, settings: &mut Settings, c: &Colors) {
        let width = ui.available_width();
        match status {
            Status::Failed(why) => {
                ui.add(egui::Label::new(egui::RichText::new(why).font(Weight::Medium.at(13.0)).color(c.danger)).wrap());
            }
            Status::Paired => {
                self.pairing = false;
                widgets::hint(ui, c, "Paired. Now connect with the address at the top of the tablet's Wireless debugging page. Its port is another one than for pairing.");
            }
            _ => widgets::hint(ui, c, "Write here with the pen of an Android tablet, over Wi-Fi or a cable. Nothing is installed on the tablet."),
        }
        let known = tablet.devices();
        for d in &known {
            let sub = if d.ready { "Connected to this computer" } else { "Allow this computer on the tablet" };
            let row = widgets::menu_row(ui, c, 52.0, false, &d.model, sub, 20.0, |p, r, color| theme::icon(p, r.center(), sym::Draw, 20.0, color, false));
            if d.ready && row.clicked() {
                settings.tablet_address = d.serial.clone();
                tablet.start(d.serial.clone(), false, settings.tablet_keep_touch);
            }
        }
        widgets::card_divider(ui, c);
        if self.pairing {
            widgets::label_row(ui, c, "Pair for the first time", None);
            widgets::hint(ui, c, "On the tablet: Settings > Developer options > Wireless debugging > Pair device with pairing code. Type what it shows. Both must be on the same Wi-Fi.");
            field(ui, c, &mut self.pair_address, "192.168.1.5:37123");
            field(ui, c, &mut self.code, "Pairing code, 6 digits");
            let code = self.code.trim();
            let ok = is_address(self.pair_address.trim()) && code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
            if widgets::button(ui, c, width, ButtonKind::Primary, None, "Pair", ok).clicked() {
                tablet.pair(self.pair_address.trim().into(), code.into());
                self.code.clear();
            }
            if widgets::button(ui, c, width, ButtonKind::Secondary, None, "Back", true).clicked() {
                self.pairing = false;
            }
            return;
        }
        widgets::label_row(ui, c, "Connect over Wi-Fi", None);
        field(ui, c, &mut settings.tablet_address, "192.168.1.5:41234");
        let address = settings.tablet_address.trim().to_owned();
        if widgets::button(ui, c, width, ButtonKind::Primary, Some(sym::Link), "Connect", is_address(&address)).clicked() {
            tablet.start(address, true, settings.tablet_keep_touch);
        }
        if widgets::button(ui, c, width, ButtonKind::Secondary, None, "Pair a new tablet", true).clicked() {
            self.pairing = true;
        }
    }
}

fn field(ui: &mut Ui, c: &Colors, value: &mut String, hint: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let inner = Rect::from_min_max(r.min + vec2(14.0, 10.0), r.max - vec2(14.0, 8.0));
    ui.painter().rect_filled(r, 12.0, c.field);
    let edit = egui::TextEdit::singleline(value).frame(egui::Frame::NONE).font(theme::body()).hint_text(hint).desired_width(inner.width());
    if ui.place(inner, edit).has_focus() {
        ui.painter().rect_stroke(r, 12.0, Stroke::new(1.5, c.primary), StrokeKind::Inside);
    }
}
