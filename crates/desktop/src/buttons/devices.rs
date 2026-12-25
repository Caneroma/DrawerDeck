//! The microphones and outputs a mic or sound button can name, read in a thread.
//! Their names stay in this window and in the button's entry in the file.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use deck_host::media::mute::{Device, Side, devices_now};
use eframe::egui::Context;

/// The devices of each side, as far as they have been asked for.
#[derive(Default)]
pub struct Devices {
    read: HashMap<Side, Vec<Device>>,
    coming: HashMap<Side, Receiver<Vec<Device>>>,
}

impl Devices {
    /// The devices of `side`, read once for this window; empty until they have
    /// come, and where the PC cannot list them.
    pub fn of(&mut self, ctx: &Context, side: Side) -> &[Device] {
        if let Some(coming) = self.coming.get(&side)
            && let Ok(devices) = coming.try_recv()
        {
            self.read.insert(side, devices);
            self.coming.remove(&side);
        }
        if !self.read.contains_key(&side) && !self.coming.contains_key(&side) {
            let (send, coming) = channel();
            let ctx = ctx.clone();
            let started = thread::Builder::new()
                .name("deck-devices".to_string())
                .spawn(move || {
                    let _ = send.send(devices_now(side));
                    ctx.request_repaint();
                });
            if started.is_ok() {
                self.coming.insert(side, coming);
            }
        }
        self.read.get(&side).map_or(&[], Vec::as_slice)
    }
}
