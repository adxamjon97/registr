//! Files dropped onto the window: onto an element of a form that takes them, else an external report or processor is opened, or a document to look at.
use super::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The system says where files fell only by the next move of the pointer: so long it is waited for.
const LATE: Duration = Duration::from_millis(600);
/// Where an element of a form or a cell of a table begins and how wide it is; it goes on to where the next one begins.
#[derive(Clone, Copy)]
pub struct Spot { pub at: egui::Pos2, pub wide: f32, /** Rows have an end, elements go on. */ pub high: f32, pub item: usize, pub row: Option<usize> }
pub(super) struct Fallen { files: Vec<PathBuf>, since: Instant }

fn outer(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("epf") || e.eq_ignore_ascii_case("erf")) }

impl Work {
    /// At the beginning of a frame: `free` when no question is open.
    pub(super) fn fell(&mut self, ctx: &Context, free: bool) {
        let new: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !new.is_empty() { self.fallen = Some(Fallen { files: new, since: Instant::now() }) }
        if !free { self.fallen = None }
        let Some(x) = &self.fallen else { return };
        let own = self.page.own();
        let top = self.over.last().or(own);
        let takes: Vec<(Spot, usize)> = top.map(|w| w.spots.iter().filter_map(|s| Some((*s, self.i.takes_files(&w.f, s.item)?))).collect()).unwrap_or_default();
        let mut to = None;
        if let Some((s, t)) = takes.first() {
            let at = ctx.input(|i| i.events.iter().rev().find_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }));
            if at.is_none() && x.since.elapsed() < LATE { return ctx.request_repaint_after(LATE - x.since.elapsed().min(LATE)) }
            to = match (at, top) {
                (Some(p), Some(w)) => w.spots.iter().filter(|s| s.at.y <= p.y && s.at.x <= p.x && p.x < s.at.x + s.wide && p.y < s.at.y + s.high).next_back().and_then(|s| takes.iter().find(|t| t.0.item == s.item && t.0.row == s.row)).copied(),
                // nobody has said where: it is clear when only one element takes files, or a person is in it
                _ if takes.iter().all(|x| x.1 == *t) => Some((Spot { item: *t, row: None, ..*s }, *t)),
                (_, Some(w)) => inside(&w.f).current.get().and_then(|c| self.i.takes_files(&w.f, c)).map(|t| (Spot { item: t, row: None, ..*s }, t)),
                _ => None,
            };
        }
        let files = self.fallen.take().map(|x| x.files).unwrap_or_default();
        let own = self.page.own_mut();
        if let (Some((s, t)), Some(w)) = (to, self.over.last_mut().or(own)) {
            let r = self.i.drop_files(&w.f, t, s.row, Some(s.item).filter(|x| *x != t), &files);
            w.say(&self.i, r.map(|_| ()));
            return self.asks()
        }
        if let Some(path) = files.iter().find(|path| takes.is_empty() && PaperView::reads(path)) { self.pdf = Some(PaperView::open(ctx, path)); return }
        // a dump is taken only where no element waits for files
        if let Some(p) = files.iter().find(|p| outer(p) || takes.is_empty() && (p.is_dir() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")))) { let r = self.i.open_outer(p); self.heard(r); return self.asks() }
        self.note = if takes.is_empty() { t!("Здесь некуда положить файлы") } else { t!("Файлы упали мимо: перетащите их на таблицу или поле, которое их принимает") }.into();
    }
}
