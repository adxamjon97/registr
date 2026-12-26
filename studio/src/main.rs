//! The window of Registr: a list of bases, then the studio or the work of a user. The mockups are `docs/launcher.html`, `docs/kirish.html` and `docs/minimal.html`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[macro_use]
extern crate registr;
mod access;
mod app;
mod bases;
mod bsl;
mod chart;
mod chrome;
mod crash;
mod edit;
mod fields;
mod forms;
mod git;
mod icons;
mod input;
mod journal;
mod launch;
mod list;
mod login;
mod look;
mod menu;
mod object;
mod order;
mod picker;
mod plot;
mod preview;
mod project;
mod report;
mod rich;
mod roll;
mod scan;
mod sheets;
mod signs;
mod text;
mod view;
mod work;

use eframe::egui::{Context, Ui, ViewportCommand};
use launch::{Launch, Mode, window};
use registr::source::Source;
use std::path::{Path, PathBuf};
use std::time::Duration;

const HELP: &str = "registr-studio                                        список баз
registr-studio [--configurator] <конфигурация> [<база>] [--run <программа>]
registr-studio --enterprise     <конфигурация> [<база>]
  <конфигурация>  папка XML, проект EDT или файл .cf
  <база>          файл SQLite или postgres://…; по умолчанию файл .db рядом с конфигурацией.
                  Адрес с паролем лучше дать в переменной REGISTR_BASE
  --run           что запускать по F5; по умолчанию это же окно с --enterprise";

enum Screen { Launch(Launch), Door(Box<login::Door>), Studio(Box<app::App>), Work(Box<work::Work>) }
struct Main { screen: Screen, run: Option<PathBuf>, /** The window has the size for work already, or the one the person gave it. */ big: bool, /** The base at work: configuration, data, name. */ again: Option<(PathBuf, String, String)>, /** About the fall before this start: the first window says it. */ fell: Option<String> }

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
                window(ctx, &t!("{name}: конфигуратор", name), [1280.0, 760.0], [720.0, 420.0]);
                let mut a = app::App::new(ctx.clone(), self.run.clone());
                (a.dark, a.lang) = (dark, kept.taste.lang);
                a.open(&s.path.to_string_lossy(), &base);
                if let Some(t) = self.fell.take() { a.tell(t) }
                self.screen = Screen::Studio(Box::new(a));
            }
            Mode::Work => self.door(ctx, login::Door::new(ctx, s.xml, &base, &called.unwrap_or(name), dark, true)),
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
                    if self.big { ctx.send_viewport_cmd(ViewportCommand::MinInnerSize([720.0, 420.0].into())) } else { window(ctx, &d.name, [1280.0, 760.0], [720.0, 420.0]) }
                    (self.big, self.again) = (true, Some((d.xml.clone(), d.base.clone(), d.name.clone())));
                    self.screen = Screen::Work(Box::new(w));
                }
                Err(x) => d.fail(x),
            },
            Some(login::Out::Back) => {
                if self.big { window(ctx, "Registr", [760.0, 540.0], [560.0, 420.0]) } else { ctx.send_viewport_cmd(ViewportCommand::Title("Registr".into())) }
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
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let closing = ctx.input(|i| i.viewport().close_requested());
        let dark = match &self.screen { Screen::Launch(l) => l.bases.dark(&ctx), Screen::Door(d) => d.dark, Screen::Studio(a) => a.dark, Screen::Work(w) => w.dark };
        self.screen(ui, &ctx, closing);
        // fonts come with the second frame
        if look::ready(&ctx, dark) { chrome::draw(&ctx, look::of(dark)) }
    }
}
impl Main {
    fn screen(&mut self, ui: &mut Ui, ctx: &Context, closing: bool) {
        match &mut self.screen {
            Screen::Launch(l) => { l.draw(ui); if let Some((m, s, base)) = l.chosen.take() { let n = l.bases.list.first().map(|b| b.name.clone()); self.open(ctx, m, s, base, n); ctx.request_repaint() } }
            Screen::Door(d) => { d.draw(ui); self.pass(ctx) }
            Screen::Studio(a) => view::draw(a, ui),
            Screen::Work(w) => {
                if closing && !w.may_close() { ctx.send_viewport_cmd(ViewportCommand::CancelClose) }
                w.draw(ui);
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
    let (mut free, mut run, mut mode, mut asked) = (vec![], None, Mode::Studio, false);
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--run" => run = a.next().map(PathBuf::from),
            "--enterprise" => (mode, asked) = (Mode::Work, true),
            "--configurator" => (mode, asked) = (Mode::Studio, true),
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
    let ready = given.and_then(|(cfg, base)| {
        let s = match Source::find(Path::new(&cfg)) {
            Ok(s) => s,
            // from a file manager nobody sees the text of an error: the first window says it
            Err(x) if !asked && !std::io::IsTerminal::is_terminal(&std::io::stderr()) => { eprintln!("{x}"); fell = Some(x); return None }
            Err(x) => { eprintln!("{x}"); std::process::exit(1) }
        };
        if s.estimate().is_ok_and(|e| e.is_none()) { if let Err(x) = s.prepare(&Default::default()) { eprintln!("{x}"); std::process::exit(1) } Some((s, base, true)) } else { Some((s, base, false)) }
    });
    let size = if ready.as_ref().is_some_and(|r| r.2) { [1280.0, 760.0] } else { [760.0, 540.0] };
    let o = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("Registr").with_app_id("registr-studio").with_inner_size(size).with_min_inner_size([560.0, 420.0]).with_decorations(!chrome::own()).with_icon(std::sync::Arc::new(view::logo(64))),
        ..Default::default()
    };
    let r = eframe::run_native("registr-studio", o, Box::new(move |c| {
        let ctx = c.egui_ctx.clone();
        let mut m = Main { screen: Screen::Launch(Launch::new(bases::Bases::load())), run, big: ready.as_ref().is_some_and(|r| r.2), again: None, fell };
        if !ready.as_ref().is_some_and(|r| r.2) { if let (Screen::Launch(l), Some(t)) = (&mut m.screen, m.fell.take()) { l.tell(t) } }
        match ready {
            Some((s, base, true)) => {
                m.open(&ctx, mode, s, base, None);
                if matches!(&m.screen, Screen::Door(d) if d.broken()) { std::process::exit(1) }
            }
            // a long reading is shown in the first window
            Some((s, base, false)) => if let Screen::Launch(l) = &mut m.screen { l.open_other(&ctx, s, base, mode) },
            None => {}
        }
        Ok(Box::new(m))
    }));
    if let Err(e) = r { eprintln!("registr-studio: окно не открылось: {e}"); std::process::exit(1) }
}
