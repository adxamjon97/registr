//! The window of Registr: a list of bases, then the studio or the work of a user. The mockups are `docs/launcher.html`, `docs/kirish.html` and `docs/minimal.html`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[macro_use]
extern crate registr;
mod access;
mod app;
mod bases;
mod blame;
mod bsl;
mod builder;
mod call;
mod card;
mod chart;
mod chrome;
mod contact;
mod crash;
mod customer;
mod devices;
mod draw;
mod edit;
mod compare;
mod compare_view;
mod extends;
mod fields;
mod first;
mod flow;
mod folds;
mod forms;
mod git;
mod held;
mod helper;
mod icons;
mod input;
mod journal;
mod keyboard;
mod kiosk;
mod launch;
mod list;
mod login;
mod look;
mod manner;
mod map;
mod menu;
mod modules;
mod object;
mod opening;
mod order;
mod page;
mod picker;
mod places;
mod plan;
mod plot;
mod paper_view;
mod preview;
mod project;
mod publication;
mod endpoints;
mod reference;
mod renewal;
mod report;
mod rich;
mod role;
mod roll;
mod running;
mod saving;
mod scan;
mod scheme;
mod form_edit;
mod form_edit_side;
mod form_edit_tree;
mod shape;
mod sheets;
mod sight;
mod signs;
mod stops;
mod tempo;
mod text;
mod tongue_ask;
mod tongues;
mod typeface;
mod typefaces;
mod view;
mod vars;
mod work;

use eframe::egui::{Context, Ui, ViewportCommand};
use launch::{Launch, Mode};
use registr::source::Source;
use std::path::{Path, PathBuf};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const HELP: &str = "registr-studio                                        список баз
registr-studio [--configurator] <конфигурация> [<база>] [--run <программа>]
registr-studio --enterprise     <конфигурация> [<база>] [--mode <режим>]
  <конфигурация>  папка XML, проект EDT или файл .cf
  <база>          файл SQLite или postgres://…; по умолчанию файл .db рядом с конфигурацией.
                  Адрес с паролем лучше дать в переменной REGISTR_BASE
  --mode          окно: normal, workplace, fullscreenworkplace или kiosk
  --run           что запускать по F5; по умолчанию это же окно с --enterprise";

enum Screen { First(first::First), Launch(Launch), Door(Box<login::Door>), Studio(Box<app::App>), Work(Box<work::Work>) }
struct Main { renewal: renewal::Renewal, screen: Screen, /** The keyboard on the screen. */ keyboard: keyboard::Keyboard, /** How the open base stands on this computer. */ manner: manner::Manner, run: Option<PathBuf>, /** The window has the size for work already, or the one the person gave it. */ big: bool, /** The base at work: configuration, data, name. */ again: Option<(PathBuf, String, String)>, /** About the fall before this start: the first window says it. */ fell: Option<String> }

impl Main {
    fn open(&mut self, ctx: &Context, mode: Mode, s: Source, base: String, called: Option<String>) {
        let name = s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let kept = bases::Bases::load();
        let dark = kept.dark(ctx);
        bases::speak(kept.taste.lang, "");
        ctx.set_zoom_factor(kept.taste.zoom);
        let base = if base.trim().is_empty() { app::default_base(&s) } else { base };
        match mode {
            Mode::Studio => {
                launch::to_work(ctx, &t!("{name}: конфигуратор", name));
                let mut a = app::App::new(ctx.clone(), self.run.clone());
                (a.dark, a.lang, a.unstyled, a.sight) = (dark, kept.taste.lang, kept.taste.unstyled, kept.taste.sight);
                a.open(&s.path.to_string_lossy(), &base);
                if let Some(t) = self.fell.take() { a.tell(t) }
                self.screen = Screen::Studio(Box::new(a));
            }
            Mode::Work => { self.manner = bases::manner(&base); self.door(ctx, login::Door::new(ctx, s.xml, &base, &called.unwrap_or(name), dark, true)) }
        }
    }
    /// A base without users opens at once, there is no window to see.
    fn door(&mut self, ctx: &Context, mut d: login::Door) {
        ctx.send_viewport_cmd(ViewportCommand::Title(d.name.clone()));
        d.wait(Duration::from_millis(300));
        self.screen = Screen::Door(Box::new(d));
        self.pass(ctx);
    }
    fn pass(&mut self, ctx: &Context) {
        let Screen::Door(d) = &mut self.screen else { return };
        match d.out.take() {
            Some(login::Out::Enter(who)) => match { let Some(who) = d.hold(ctx, who) else { return }; work::Work::begin(&d.xml, &d.base, &d.name, d.dark, who) } {
                Ok(mut w) => {
                    if let Some(t) = self.fell.take() { w.tell(t) }
                    d.entered(w.user());
                    if !self.big { launch::to_work(ctx, &d.name) }
                    launch::spread(ctx, w.mode().is_whole_screen());
                    (self.big, self.again) = (true, Some((d.xml.clone(), d.base.clone(), d.name.clone())));
                    self.screen = Screen::Work(Box::new(w));
                }
                Err(x) => d.fail(x),
            },
            Some(login::Out::Back) => {
                if self.big { launch::to_list(ctx) } else { ctx.send_viewport_cmd(ViewportCommand::Title("Registr".into())) }
                self.big = false;
                let kept = bases::Bases::load();
                bases::speak(kept.taste.lang, "");
                self.screen = Screen::Launch(Launch::new(kept));
            }
            None => return,
        }
        ctx.request_repaint();
    }
}
impl eframe::App for Main {
    /// Seen in the round corners of the work place.
    fn clear_color(&self, v: &eframe::egui::Visuals) -> [f32; 4] { v.panel_fill.to_normalized_gamma_f32() }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let closing = ctx.input(|i| i.viewport().close_requested());
        let again = &self.again;
        let screen = &self.screen;
        self.renewal.watch(&ctx, || match screen { Screen::Launch(_) | Screen::Door(_) => true, Screen::Work(work) => work.may_start_anew(), Screen::First(_) | Screen::Studio(_) => false });
        if self.renewal.farewell.after.get() == renewal::After::Renew { if let Some((xml, base, _)) = again {
            *self.renewal.farewell.arguments.borrow_mut() = vec!["--enterprise".into(), xml.into()];
            self.renewal.farewell.base.borrow_mut().clone_from(base);
        } }
        let dark = match &self.screen { Screen::First(f) => f.dark, Screen::Launch(l) => l.bases.dark(&ctx), Screen::Door(d) => d.dark, Screen::Studio(a) => a.dark, Screen::Work(w) => w.dark };
        let is_ready = look::ready(&ctx, dark);
        if is_ready { self.renewal.confirm() }
        let has_keyboard = is_ready && matches!(self.screen, Screen::Door(_) | Screen::Work(_));
        self.keyboard.allowed = has_keyboard && self.manner.keyboard && self.manner.is_for_finger(self.keyboard.touched);
        if let Screen::Work(work) = &mut self.screen { work.watch_screens(frame) }
        let rest = self.keyboard.reserve(&ctx, ui.max_rect());
        ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(rest), |ui| self.screen(ui, &ctx, closing));
        self.keyboard.draw(ui, look::of(dark));
        // fonts come with the second frame
        let has_frame = !matches!(&self.screen, Screen::Work(work) if work.mode().is_whole_screen());
        if is_ready && has_frame { chrome::draw(&ctx, look::of(dark)) }
    }
    /// The keyboard on the screen types here; keys that lead out of a kiosk are taken away.
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut eframe::egui::RawInput) {
        if matches!(&self.screen, Screen::Work(work) if work.mode() == registr::window_mode::WindowMode::Kiosk) { input.events.retain(|event| !kiosk::is_forbidden(event)) }
        self.keyboard.catch(ctx, input);
    }
}
impl Main {
    fn screen(&mut self, ui: &mut Ui, ctx: &Context, closing: bool) {
        match &mut self.screen {
            Screen::First(f) => { f.draw(ui); if f.done { let mut l = Launch::new(bases::Bases::load()); if let Some(t) = self.fell.take() { l.tell(t) } self.screen = Screen::Launch(l); ctx.request_repaint() } }
            Screen::Launch(l) => { l.draw(ui, &mut self.renewal); if let Some((m, s, base)) = l.chosen.take() { let n = l.bases.list.first().map(|b| b.name.clone()); self.open(ctx, m, s, base, n); ctx.request_repaint() } }
            Screen::Door(d) => { d.draw(ui); self.pass(ctx) }
            Screen::Studio(a) => view::draw(a, ui),
            Screen::Work(w) => {
                if closing && !w.may_close() { ctx.send_viewport_cmd(ViewportCommand::CancelClose) }
                w.set_touched(self.keyboard.touched);
                w.draw(ui);
                if w.goes_to_list() {
                    (self.big, self.again) = (false, None);
                    launch::to_list(ctx);
                    self.screen = Screen::Launch(Launch::new(bases::Bases::load()));
                    ctx.data_mut(|data| data.clear());
                    ctx.request_repaint();
                    return
                }
                if let Some((xml, base, name)) = self.again.take_if(|_| w.out) {
                    let (dark, lang) = (w.dark, w.chosen());
                    bases::speak(lang, "");
                    // the next user finds nothing of this one: neither the open base nor what was typed into fields
                    self.screen = Screen::Launch(Launch::new(Default::default()));
                    ctx.data_mut(|d| d.clear());
                    self.door(ctx, login::Door::new(ctx, xml, &base, &name, dark, false));
                    return
                }
                if w.quit && !closing { ctx.send_viewport_cmd(ViewportCommand::Close) }
            }
        }
    }
}

fn main() {
    let arguments: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let is_checked_only = arguments.first().is_some_and(|word| word == "--health");
    if !is_checked_only && registr::upgrade::hand_over(&registr::release::versions(), env!("CARGO_PKG_VERSION"), &arguments) { return }
    let (mut free, mut run, mut mode, mut asked, mut is_checked) = (vec![], None, Mode::Studio, false, false);
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--run" => run = a.next().map(PathBuf::from),
            "--mode" => match a.next().as_deref().and_then(registr::window_mode::WindowMode::named) { Some(mode) => { let _ = bases::ASKED_MODE.set(mode); } None => { eprintln!("{HELP}"); std::process::exit(1) } },
            "--enterprise" => (mode, asked) = (Mode::Work, true),
            "--configurator" => (mode, asked) = (Mode::Studio, true),
            "--health" => is_checked = true,
            "-h" | "--help" => { println!("{HELP}"); return }
            _ => free.push(x),
        }
    }
    bases::speak(bases::Bases::load().taste.lang, "");
    crash::watch(bases::crash());
    let mut fell = crash::last(&bases::crash());
    let mut free = free.into_iter();
    let given = free.next().map(|cfg| (cfg, free.next().or_else(|| std::env::var(app::BASE).ok()).unwrap_or_default()));
    // a program started by F5 says what is wrong at once, before there is a window
    if is_checked { return check_window() }
    let presence = Rc::new(RefCell::new(Some(registr::upgrade::Presence::enter(&registr::release::versions()))));
    // while this program waited for its place, the last window may have switched the version
    if registr::upgrade::hand_over(&registr::release::versions(), env!("CARGO_PKG_VERSION"), &arguments) { return }
    let farewell = Rc::new(renewal::Farewell::default());
    let (window_presence, window_farewell) = (presence.clone(), farewell.clone());
    let ready = given.and_then(|(cfg, base)| {
        let s = match Source::find(Path::new(&cfg)) {
            Ok(s) => s,
            // from a file manager nobody sees the text of an error: the first window says it
            Err(x) if !asked && !std::io::IsTerminal::is_terminal(&std::io::stderr()) => { eprintln!("{x}"); fell = Some(x); return None }
            Err(x) => { eprintln!("{x}"); std::process::exit(1) }
        };
        if s.estimate().is_ok_and(|e| e.is_none()) { if let Err(x) = s.prepare(&Default::default()) { eprintln!("{x}"); std::process::exit(1) } Some((s, base, true)) } else { Some((s, base, false)) }
    });
    let work = ready.as_ref().is_some_and(|r| r.2);
    let size = if work { launch::PLACE } else { launch::LIST };
    let mut o = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("Registr").with_app_id("registr-studio").with_inner_size(size).with_min_inner_size(launch::LIST_LEAST).with_maximized(work).with_decorations(!chrome::own()).with_icon(std::sync::Arc::new(view::logo(64))),
        centered: true,
        ..Default::default()
    };
    draw::prepare(&mut o);
    // the anonymous count of those who have agreed: once a day while a window is open, and no window waits for it
    let _ = std::thread::Builder::new().name("count".into()).spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let _ = registr::agent::tell_makers(&registr::agent::home());
        std::thread::sleep(std::time::Duration::from_secs(3600));
    });
    let r = eframe::run_native("registr-studio", o, Box::new(move |c| {
        let ctx = c.egui_ctx.clone();
        draw::opened(&ctx);
        let bases = bases::Bases::load();
        let mut renewal = renewal::Renewal::open(window_presence, window_farewell, !bases.list.is_empty());
        // a base is opened before the first frame: the version has to pass before that
        if ready.is_some() { renewal.confirm() }
        let mut m = Main { renewal, keyboard: Default::default(), manner: Default::default(), screen: Screen::Launch(Launch::new(bases)), run, big: ready.as_ref().is_some_and(|r| r.2), again: None, fell };
        if !ready.as_ref().is_some_and(|r| r.2) { if let (Screen::Launch(l), Some(t)) = (&mut m.screen, m.fell.take()) { l.tell(t) } }
        match ready {
            Some((s, base, true)) => {
                m.open(&ctx, mode, s, base, None);
                if matches!(&m.screen, Screen::Door(d) if d.broken()) { std::process::exit(1) }
            }
            // a long reading is shown in the first window
            Some((s, base, false)) => if let Screen::Launch(l) = &mut m.screen { l.open_other(&ctx, s, base, mode) },
            // with a configuration in the command line the person has come to work, not to answer
            None => if let Some(f) = first::First::ask(bases::Bases::load().dark(&ctx)) { m.screen = Screen::First(f) },
        }
        Ok(Box::new(m))
    }));
    if let Err(e) = r { draw::failed(&e) }
    renewal::finish(presence.take(), &farewell);
}

/// A new version is asked whether it can open a window here; nobody sees that window.
fn check_window() {
    let mut options = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_visible(false).with_decorations(!chrome::own()), ..Default::default() };
    draw::prepare(&mut options);
    let end = eframe::run_native("registr-studio", options, Box::new(|_| std::process::exit(0)));
    if let Err(error) = end { draw::failed(&error) }
}
