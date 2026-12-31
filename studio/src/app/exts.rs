//! Extensions of the base from the configurator: a base that an extension does not let start is mended here.
use super::App;
use crate::extends::Extends;
use crate::look::Look;
use eframe::egui::Context;
use registr::interp::Interp;
use registr::meta::Config;
use registr::users::Login;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

#[derive(Default)]
pub struct Exts { read: Option<Receiver<Result<Config, String>>>, seen: Option<Box<(Interp, Extends)>> }
impl Exts { pub fn open(&self) -> bool { self.seen.is_some() } }

impl App {
    /// The configuration is read in a thread of its own; the base opens when it is there.
    pub(super) fn ask_extensions(&mut self) {
        let Some(p) = self.project.as_ref().filter(|_| self.extends.read.is_none()) else { return };
        let base = self.base.trim();
        if !base.contains("://") && !Path::new(base).is_file() { self.status = t!("Базы ещё нет: F5 создаст её").into(); return }
        let (tx, rx) = channel();
        let (xml, wake) = (p.source.xml.clone(), self.wake());
        std::thread::spawn(move || { let _ = tx.send(registr::meta::load(&xml)); wake() });
        self.extends.read = Some(rx);
        self.status = t!("Читаю расширения…").into();
    }
    /// True: the window is on the screen.
    pub fn extends_window(&mut self, l: &Look, ctx: &Context) -> bool {
        if let Some(rx) = &self.extends.read {
            let got = match rx.try_recv() { Ok(r) => Some(r), Err(TryRecvError::Empty) => None, Err(TryRecvError::Disconnected) => Some(Err(String::new())) };
            if let (Some(r), Some(p)) = (got, &self.project) {
                self.extends.read = None;
                let opened = r.and_then(|cfg| Interp::open_beside(&p.source.xml, self.base.trim(), Login::Env, Some(Arc::new(cfg)))).and_then(|i| Extends::open(&i).map(|x| (i, x)));
                match opened { Ok(x) => { self.extends.seen = Some(Box::new(x)); self.status.clear() } Err(x) => self.status = t!("Расширения не открыты: {x}. В самой программе они в меню настроек", x) }
            }
        }
        let Some(x) = &mut self.extends.seen else { return false };
        if x.1.draw(l, ctx, &x.0) { self.extends.seen = None; ctx.request_repaint() }
        true
    }
}
