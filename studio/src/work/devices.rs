//! Devices of this computer in the work of the window: the scanner on a port, the screen of the customer, the page «Устройства».
use super::{Page, Work};
use crate::look::Look;
use eframe::egui::Context;
use registr::customer::Bill;
use registr::devices::{Devices, Link, Listener};
use std::time::{Duration, Instant};

/// How often screens are counted: a cable may be put in at any time.
const WATCH: Duration = Duration::from_secs(2);

/// `listener`: a scanner that is no keyboard is read all the time.
#[derive(Default)]
pub(super) struct Own { set: Devices, listener: Option<Listener>, /** The screen of the customer and when it was looked for. */ screen: Option<usize>, looked: Option<Instant> }

impl Work {
    /// The settings of the computer, when the window begins its work. Tests have no devices.
    pub(super) fn find_devices(&mut self) { if !cfg!(test) { self.use_devices(Devices::here()) } }

    fn use_devices(&mut self, set: Devices) {
        let place = |set: &Devices| set.scanner.as_ref().filter(|one| one.place.link != Link::Usb && !one.place.address.trim().is_empty()).map(|one| one.place.clone());
        if place(&set) != place(&self.own.set) { self.own.listener = place(&set).map(|place| Listener::new(&place, self.i.scanned())) }
        self.scan.end = set.scanner.as_ref().map(|one| one.end).unwrap_or_default();
        self.own.set = set;
    }

    /// Looks for the second screen now and then, while somebody needs it.
    pub fn watch_screens(&mut self, frame: &eframe::Frame) {
        let is_needed = self.own.set.is_screen || matches!(self.page, Page::Devices(_));
        if !is_needed || self.own.looked.is_some_and(|before| before.elapsed() < WATCH) { return }
        (self.own.looked, self.own.screen) = (Some(Instant::now()), crate::customer::other_screen(frame));
    }

    /// Once in a frame: a change on the page is in force at once, the customer sees the bill.
    pub(super) fn devices(&mut self, ctx: &Context, look: &Look) {
        let mut is_sample = false;
        let mut changed = None;
        if let Page::Devices(panel) = &mut self.page {
            panel.is_second = self.own.screen.is_some();
            is_sample = panel.is_shown;
            changed = panel.changed();
            if let Some(listener) = &self.own.listener { panel.listens(listener.state()) }
        }
        if let Some(set) = changed { self.use_devices(set) }
        let Some(screen) = self.own.screen.filter(|_| self.own.set.is_screen) else { return };
        let bill = if is_sample { Some(Bill::sample()) } else { self.i.bill() };
        crate::customer::show(ctx, look, screen, bill.as_ref());
    }
}
