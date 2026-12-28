//! The sheet of GitHub's sign-in: the code to type on github.com, large, with Copy, Open
//! github.com and Cancel. It opens with the sign-in and closes by itself when the sign-in
//! is done or stops. Esc and a press beside it cancel the sign-in, so that no tool keeps
//! running that nobody can see.

use std::process::{Command, Stdio};

use deck_host::connections::github::state::Status;
use deck_host::connections::handle::Handle;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Id, Modal, Rect, RichText, Sense, Ui, vec2,
};

use super::ConnectionsView;
use crate::look::colors::{BLUE, RUNNING, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

/// The address the code is typed on.
pub const ADDRESS: &str = "https://github.com/login/device";
const DIM: Color32 = Color32::from_rgba_unmultiplied_const(6, 10, 19, 168);
const CORNER: u8 = 26;

/// Draws the sheet while it is open. Closes it when the sign-in is no longer under way.
pub fn show(ctx: &egui::Context, handle: &Handle, view: &mut ConnectionsView, body: Rect) {
    let status = handle.github_status();
    let code = match &status {
        Status::SigningIn(code) => code.clone(),
        _ => {
            // Done, stopped or failed: the sheet has nothing left to show.
            view.sign_in_open = false;
            return;
        }
    };
    if !view.sign_in_open {
        return;
    }
    // The sheet stands over the page, 14 from the window's bottom and from the page's edges.
    let area = Modal::default_area(Id::NULL.with("connections-sign-in-sheet"))
        .anchor(Align2::LEFT_BOTTOM, vec2(body.left() - 14.0, -14.0))
        .fade_in(false);
    let response = Modal::new(Id::NULL.with("connections-sign-in-sheet"))
        .area(area)
        .backdrop_color(DIM)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            ui.set_width(body.width() + 28.0);
            Frame::NONE
                .fill(crate::look::colors::SHEET)
                .corner_radius(CornerRadius {
                    nw: CORNER,
                    ne: CORNER,
                    sw: CORNER,
                    se: CORNER,
                })
                .inner_margin(egui::Margin::symmetric(24, 18))
                .show(ui, |ui| {
                    ui.set_width(body.width() + 28.0 - 48.0);
                    contents(ui, handle, view, &code);
                });
        });
    if response.should_close() {
        handle.github_cancel();
        view.sign_in_open = false;
    }
}

fn contents(ui: &mut Ui, handle: &Handle, view: &mut ConnectionsView, code: &str) {
    ui.label(
        RichText::new("Sign in to GitHub")
            .font(fonts::medium(22.0))
            .color(TEXT),
    );
    ui.add_space(8.0);
    if code.is_empty() {
        ui.label(
            RichText::new("Signing in. The code comes in a moment.")
                .font(fonts::text(15.0))
                .color(SOFT),
        );
    } else {
        ui.label(
            RichText::new("Type this code on github.com")
                .font(fonts::text(18.0))
                .color(TEXT),
        );
        ui.add_space(10.0);
        Frame::NONE
            .fill(TRAY)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::symmetric(18, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(
                        RichText::new(code).font(fonts::medium(40.0)).color(TEXT),
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let copy = Button {
                            picture: Some("copy"),
                            width: Width::Fit,
                            ..Button::new(Id::NULL.with("connections-copy-code"), "Copy")
                        };
                        if key::button(ui, &copy).acted {
                            ui.ctx().copy_text(code.to_string());
                        }
                    });
                });
            });
    }
    ui.add_space(14.0);
    let open = Button {
        picture: Some("globe"),
        lit: true,
        tint: BLUE,
        width: Width::Exact(ui.available_width(), 46.0),
        ..Button::new(Id::NULL.with("connections-open-github"), "Open github.com")
    };
    if key::button(ui, &open).acted {
        open_address(ADDRESS);
    }
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
        let colour = if code.is_empty() { SOFT } else { RUNNING };
        ui.painter().circle_filled(dot.center(), 4.5, colour);
        ui.label(
            RichText::new(if code.is_empty() {
                "Waiting ..."
            } else {
                "Waiting for you ..."
            })
            .font(fonts::text(15.0))
            .color(SOFT),
        );
    });
    ui.add_space(14.0);
    let cancel = Button {
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(Id::NULL.with("connections-cancel-sign-in"), "Cancel")
    };
    if key::button(ui, &cancel).acted {
        handle.github_cancel();
        view.sign_in_open = false;
    }
}

/// Opens the address in the browser. The address is passed as one argument.
pub(super) fn open_address(address: &str) -> bool {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", ""]);
        command
    } else {
        Command::new("xdg-open")
    };
    // No console window for the `cmd` that starts the browser on Windows.
    deck_host::process_tree::quiet(&mut command);
    command
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}
