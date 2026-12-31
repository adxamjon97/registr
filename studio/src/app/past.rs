//! Who changed the lines of the module on the screen, the history of one line and the comparison with an old version. The mockup is `docs/muallif.html`; `blame.rs` asks git.
use super::*;
use crate::blame::{self, Blame, Commit, Origin, Row, Sign, Version};
use crate::edit::{self, Said};
use crate::look::{self, Look, SMALL, TEXT, bold, icon_button, mono, sans};
use eframe::egui::{self, Align, Color32, CornerRadius, Frame, Layout, Margin, Panel, Popup, Rect, RichText, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, text::LayoutJob, vec2};
use std::ops::Range;
use std::sync::mpsc::TryRecvError;

/// Tells one state of a text from another: its edit, whether it is saved, where the text of the disk lies.
type Stamp = (u64, bool, usize);
type Spans = Vec<(usize, usize, u8)>;
/// What git has said of a module; None: the module is not in git. `doubt`: the commit may be another one now.
struct Known { stamp: Stamp, doubt: bool, blame: Option<Arc<Blame>> }
enum Answer { /** The commit is the same, so are the authors. */ Same, Read(Option<Blame>) }
struct Reading { path: PathBuf, stamp: Stamp, way: Receiver<Answer> }

/// What a history is of. That of a commit never changes, that of a new line lives until the next edit.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Key { Commit { hash: String, line: usize }, New { path: PathBuf, line: usize, stamp: Stamp }, Nothing }
struct Seen { key: Key, line: usize, versions: Arc<Vec<Version>> }
struct Asking { key: Key, line: usize, way: Receiver<Vec<Version>> }
/// The module beside its old version. `edits`: the text it was made of.
struct Compare { path: PathBuf, edits: u64, hash: String, title: String, rows: Vec<(Row, Spans)> }

#[derive(Default)]
pub struct Past {
    known: HashMap<PathBuf, Known>, reading: Option<Reading>, /** Doubts that came while git was asked. */ again: bool, away: bool,
    /** The history of the line is seen. */ pub open: bool, seen: Option<Seen>, asking: Option<Asking>, cache: HashMap<Key, Arc<Vec<Version>>>, /** The version that was pressed. */ chosen: Option<usize>,
    compare: Option<Compare>, comparing: Option<Receiver<Option<Compare>>>,
}
impl Past {
    /// How long the keyboard is quiet before git is asked again.
    const QUIET: Duration = Duration::from_millis(400);
    /// So many histories are kept.
    const KEPT: usize = 300;

    /// Something was done in git, by us or by another program.
    pub fn doubt(&mut self) { self.again = true; self.known.values_mut().for_each(|k| k.doubt = true) }
    pub fn blame(&self, path: &Path) -> Option<&Arc<Blame>> { self.known.get(path)?.blame.as_ref() }
}

/// What the editor says of a line.
pub fn said(b: &Blame, line: usize, now: i64, l: &Look) -> Option<Said> {
    const MONTH: i64 = 2_629_800;
    let fresh = |who: &str| Said { who: who.into(), when: String::new(), title: String::new(), ink: l.warn };
    Some(match b.lines.get(line)? {
        Origin::Commit { n, .. } => {
            let c = &b.commits[*n];
            let ink = match (now - c.at) / MONTH { ..=0 => l.acc, 1..=11 => l.ctl, _ => l.line };
            Said { who: c.author.clone(), when: blame::ago(c.at, now), title: c.title.clone(), ink }
        }
        Origin::Disk => fresh(t!("ещё не зафиксировано")),
        Origin::Typed => fresh(t!("ещё не сохранено")),
    })
}
/// A line in a thread that wakes the window.
fn ask<T: Send + 'static>(wake: impl Fn() + Send + 'static, work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || { let _ = tx.send(work()); drop(tx); wake() });
    rx
}
/// Lines of a change without their indent, tabs as blanks. The old and the new lines have it apart, unless the indent is all that has changed.
fn close_up(diff: &[(Sign, String)]) -> Vec<(Sign, String)> {
    let lines: Vec<_> = diff.iter().map(|(s, t)| (*s, t.replace('\t', "    "))).collect();
    let blank = |t: &str| t.len() - t.trim_start_matches(' ').len();
    let words = |gone: bool| lines.iter().filter(|x| (x.0 == Sign::Gone) == gone).map(|x| x.1.trim()).collect::<Vec<_>>();
    let apart = words(true) != words(false);
    let common = |of: Sign| lines.iter().filter(|x| !x.1.trim().is_empty() && (!apart || (x.0 == Sign::Gone) == (of == Sign::Gone))).map(|x| blank(&x.1)).min().unwrap_or(0);
    lines.iter().map(|(s, t)| (*s, t.get(common(*s)..).unwrap_or("").to_string())).collect()
}

impl App {
    fn text_now(&self) -> Option<(PathBuf, Stamp)> {
        let (f, d) = self.doc()?;
        Some((self.project.as_ref()?.files[f].path.clone(), (d.text.edits, d.dirty, d.disk.text.as_ptr() as usize)))
    }
    fn blame_here(&self) -> Option<&Arc<Blame>> { let (f, _) = self.doc()?; self.past.blame(&self.project.as_ref()?.files[f].path) }
    /// Whether the module on the screen has a history.
    pub fn has_past(&self) -> bool { self.blame_here().is_some() }

    /// Called before the editor is drawn: takes what git has said and asks it again when the text has changed and the keyboard is quiet.
    pub fn watch_authors(&mut self) {
        let here = self.text_now();
        self.take_authors(here.as_ref());
        let away = self.ctx.input(|i| i.viewport().focused) == Some(false);
        if std::mem::replace(&mut self.past.away, away) && !away { self.past.doubt() }

        let wanted = self.git.is_some() && (self.sight.author || self.sight.authors || self.past.open);
        let (Some((path, stamp)), true, None) = (here, wanted, &self.past.reading) else { return };
        let known = self.past.known.get(&path);
        let same = known.is_some_and(|k| k.stamp == stamp || k.blame.is_none());
        if same && known.is_some_and(|k| !k.doubt) { return }
        let Some((_, d)) = self.doc() else { return };
        if !same && d.text.edits > 0 {
            let left = Past::QUIET.saturating_sub(d.touched.elapsed());
            if !left.is_zero() { self.ctx.request_repaint_after(left); return }
        }

        let head = known.filter(|k| k.stamp == stamp).and_then(|k| Some(k.blame.as_ref()?.head.clone()));
        let (text, disk) = (Disk { text: d.text.text(), bom: d.disk.bom, crlf: d.disk.crlf }, d.disk.text.clone());
        let (file, wake) = (path.clone(), self.wake());
        let way = ask(wake, move || {
            if head.is_some() && file.parent().and_then(blame::head) == head { return Answer::Same }
            Answer::Read(blame::blame(&file, &text, &disk))
        });
        self.past.again = false;
        self.past.reading = Some(Reading { path, stamp, way });
    }
    fn take_authors(&mut self, here: Option<&(PathBuf, Stamp)>) {
        let Some(r) = &self.past.reading else { return };
        let answer = match r.way.try_recv() { Ok(a) => a, Err(TryRecvError::Empty) => return, Err(TryRecvError::Disconnected) => Answer::Read(None) };
        let Some(Reading { path, stamp, .. }) = self.past.reading.take() else { return };
        let doubt = self.past.again;
        match answer {
            Answer::Same => if let Some(k) = self.past.known.get_mut(&path) { k.doubt = doubt },
            // the text has gone on: these numbers of lines are old
            Answer::Read(Some(_)) if here.is_some_and(|h| h.0 == path && h.1 != stamp) => {}
            Answer::Read(b) => { self.past.known.insert(path, Known { stamp, doubt, blame: b.map(Arc::new) }); }
        }
    }
    /// Authors go with their lines until git says it exactly. `caret`: from 1, after the edit.
    pub(super) fn move_authors(&mut self, caret: usize, old: usize, new: usize) {
        let (Some((path, _)), Some((_, d))) = (self.text_now(), self.doc()) else { return };
        let (head, tail) = d.text.lines()[d.text.caret.0].split_at(d.text.caret.1);
        let pushed = head.trim().is_empty() && !tail.trim().is_empty();
        let Some(b) = self.past.known.get_mut(&path).and_then(|k| k.blame.as_mut()) else { return };
        let lines = &mut Arc::make_mut(b).lines;
        let len = lines.len();
        if new > old {
            // a line that was pushed down whole is still the same line
            let at = caret.saturating_sub(new - old + pushed as usize).min(len);
            lines.splice(at..at, std::iter::repeat_n(Origin::Typed, new - old));
            return
        }
        lines.drain(caret.min(len)..(caret + old - new).min(len));
        if let Some(o) = lines.get_mut(caret - 1) { *o = Origin::Typed }
    }
    /// The author of the line of the caret, for the line below the window.
    pub fn author_here(&self) -> Option<String> {
        if !(self.sight.author || self.sight.authors || self.past.open) { return None }
        let line = self.doc()?.1.text.caret.0;
        let x = said(self.blame_here()?, line, blame::now(), look::of(self.dark))?;
        let who = if x.when.is_empty() { x.who } else { format!("{}, {}", x.who, x.when) };
        Some(t!("Строка {n}: {who}", n = line + 1, who))
    }

    // ---- the history of a line
    pub(super) fn ask_past(&mut self) {
        self.focus = Some("code");
        if self.past.open { return self.close_past() }
        let unknown = self.text_now().is_some_and(|(p, _)| self.past.known.get(&p).is_some_and(|k| k.blame.is_none()));
        if unknown { self.status = t!("Этого модуля ещё нет в истории git").into(); return }
        self.past.open = true;
    }
    fn close_past(&mut self) { (self.past.open, self.past.compare, self.past.chosen) = (false, None, None) }

    /// The history follows the caret; one question goes to git at a time.
    fn follow_line(&mut self) {
        if let Some(a) = &self.past.asking {
            match a.way.try_recv() {
                Err(TryRecvError::Empty) => return,
                answer => if let Some(Asking { key, line, .. }) = self.past.asking.take() {
                    let versions = Arc::new(answer.unwrap_or_default());
                    if self.past.cache.len() >= Past::KEPT { self.past.cache.clear() }
                    self.past.cache.insert(key.clone(), versions.clone());
                    (self.past.seen, self.past.chosen) = (Some(Seen { key, line, versions }), None);
                }
            }
        }
        let (Some((path, stamp)), Some((_, d))) = (self.text_now(), self.doc()) else { return };
        // numbers of lines are exact only when git knows this text
        let Some(b) = self.past.known.get(&path).filter(|k| k.stamp == stamp).and_then(|k| k.blame.clone()) else { return };
        let line = d.text.caret.0;
        let key = match b.lines.get(line) {
            Some(Origin::Commit { n, line }) => Key::Commit { hash: b.commits[*n].hash.clone(), line: *line },
            Some(_) => Key::New { path, line, stamp },
            None => Key::Nothing,
        };
        if let Some(s) = self.past.seen.as_mut().filter(|s| s.key == key) { s.line = line; return }
        let ready = if key == Key::Nothing { Some(Arc::default()) } else { self.past.cache.get(&key).cloned() };
        if let Some(versions) = ready { (self.past.seen, self.past.chosen) = (Some(Seen { key, line, versions }), None); return }

        let text = self.doc().filter(|_| matches!(key, Key::New { .. })).map_or(String::new(), |(_, d)| d.text.text());
        let way = ask(self.wake(), move || blame::history(&b, line, &text));
        self.past.asking = Some(Asking { key, line, way });
    }

    /// The panel at the right side of the module.
    pub fn draw_past(&mut self, ui: &mut Ui, l: &Look) {
        if !self.past.open || !self.has_past() { return }
        self.follow_line();
        let most = (ui.available_width() * 0.6).max(200.0);
        let frame = Frame::NONE.fill(l.bg).inner_margin(Margin { left: 32, right: 24, top: 12, bottom: 0 });
        let panel = Panel::right("line-history").resizable(true).default_size(392.0f32.min(most)).size_range(200.0..=most).show_separator_line(false).frame(frame);

        let (mut close, mut compare) = (false, None);
        let r = panel.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let line = self.past.seen.as_ref().map_or_else(|| self.line_here(), |s| s.line) + 1;
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
            look::text(ui, pos2(r.left(), r.center().y), &t!("История строки {n}", n = line), bold(15.0), l.text, r.width() - 40.0);
            let mut side = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)));
            close = icon_button(&mut side, l, icons::X, t!("Закрыть Esc"), false).clicked();

            ScrollArea::vertical().id_salt("line-history").auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 8.0);
                let Some(s) = &self.past.seen else { ui.add_space(14.0); look::caption(ui, l, t!("Читаю историю…")); return };
                if s.versions.is_empty() { ui.add_space(14.0); look::caption(ui, l, t!("У этой строки нет истории")); return }
                // the button stands under the version it is about: the first one of the line, or the one that is pressed
                let chosen = self.past.chosen.unwrap_or(s.versions.len() - 1);
                let saved = self.blame_here().is_none_or(|b| b.lines.get(s.line) != Some(&Origin::Typed));
                let mut pressed = None;
                for (n, v) in s.versions.iter().enumerate() {
                    if version(ui, l, v, n, saved) { pressed = Some(n) }
                    if n == chosen && button(ui, l, icons::GIT_COMPARE, t!("Сравнить с этой версией")) { compare = Some(v.commit.clone()) }
                }
                if pressed.is_some() { self.past.chosen = pressed }
                ui.add_space(16.0);
            });
        }).response.rect;
        ui.painter().vline(r.left(), r.y_range(), Stroke::new(1.0, l.line));

        if close { self.close_past(); self.focus = Some("code") }
        if let Some(c) = compare { self.ask_compare(c) }
    }
    fn line_here(&self) -> usize { self.doc().map_or(0, |d| d.1.text.caret.0) }

    // ---- an old version beside the text
    /// None: with the last commit, for a line that is in none.
    fn ask_compare(&mut self, with: Option<Commit>) {
        let (Some(b), Some((path, stamp)), Some((_, d))) = (self.blame_here().cloned(), self.text_now(), self.doc()) else { return };
        let text = d.text.text();
        self.past.comparing = Some(ask(self.wake(), move || {
            let (hash, file, title) = with.map_or_else(|| (b.head.clone(), b.file.clone(), String::new()), |c| (c.hash, c.file, c.title));
            let rows = blame::compare(&b, &hash, &file, &text)?;
            Some(Compare { path, edits: stamp.0, hash, title, rows: coloured(rows) })
        }));
    }
    /// Draws the comparison in place of the editor; false: there is none.
    pub fn draw_compare(&mut self, ui: &mut Ui, l: &Look, jump: bool) -> bool {
        if let Some(way) = &self.past.comparing {
            match way.try_recv() {
                Err(TryRecvError::Empty) => {}
                answer => {
                    self.past.comparing = None;
                    match answer { Ok(Some(c)) => self.past.compare = Some(c).filter(|_| self.past.open), _ => self.status = t!("Git не отдал эту версию модуля").into() }
                }
            }
        }
        let Some((path, stamp)) = self.text_now() else { return false };
        // somebody goes to a line, or the text is another one
        if self.past.compare.as_ref().is_some_and(|c| c.path == path && (jump || c.edits != stamp.0)) { self.past.compare = None }
        let Some(c) = self.past.compare.as_ref().filter(|c| c.path == path) else { return false };

        let (close, go) = c.draw(ui, l);
        if close || go.is_some() { self.past.compare = None; self.focus = Some("code"); self.ctx.request_repaint() }
        if let Some(line) = go { if let Some(d) = self.doc_mut() { d.text.go(line, 1) } self.reveal = true }
        true
    }

    /// Esc closes the comparison, then the history, when nothing over them wants it.
    pub fn escape_past(&mut self, busy: bool) {
        if !self.past.open || busy || self.palette.open || self.ask != Ask::No || self.object.is_some() || self.marking.is_some() || self.helper.asking() || Popup::is_any_open(&self.ctx) { return }
        if !self.ctx.input_mut(|i| i.consume_key(Modifiers::NONE, eframe::egui::Key::Escape)) { return }
        if self.past.compare.take().is_none() { self.close_past() }
        self.focus = Some("code");
    }
    /// After the editor: a press on an author opens the history of the line.
    pub fn author_pressed(&mut self, did: &edit::Did) { if did.who.is_some() { self.past.open = true } }
}

/// One version: its title, its author, what it has done with the line. True: it was pressed.
fn version(ui: &mut Ui, l: &Look, v: &Version, n: usize, saved: bool) -> bool {
    let wide = ui.available_width();
    let (title, note) = match &v.commit {
        Some(c) => (c.title.as_str(), format!("{}, {}, {}", c.author, blame::moment(c.at), &c.hash[..7.min(c.hash.len())])),
        None => (if saved { t!("Ещё не зафиксировано") } else { t!("Ещё не сохранено") }, String::new()),
    };
    let put = |t: &str, font, ink| LayoutJob::simple(t.into(), font, ink, wide);
    let (title_job, note_job) = (put(title, bold(TEXT), l.text), put(&note, sans(TEXT), l.muted));
    let mut lines = LayoutJob { wrap: egui::text::TextWrapping::wrap_at_width(wide - 16.0), ..Default::default() };
    let diff = close_up(&v.diff);
    for (k, (sign, t)) in diff.iter().enumerate() {
        let (mark, ink) = match sign { Sign::Come => ("+", l.acc), Sign::Gone => ("−", l.err), Sign::Same => (" ", l.muted) };
        let end = if k + 1 < diff.len() { "\n" } else { "" };
        lines.append(&format!("{mark} {t}{end}"), 0.0, egui::TextFormat { font_id: mono(SMALL), color: ink, line_height: Some(22.0), ..Default::default() });
    }
    let p = ui.painter().clone();
    let (title_g, note_g, lines_g) = (p.layout_job(title_job), p.layout_job(note_job), p.layout_job(lines));

    let head = title_g.size().y + if note.is_empty() { 0.0 } else { note_g.size().y + 3.0 };
    let code = lines_g.size().y + 16.0;
    let (r, e) = ui.allocate_exact_size(vec2(wide, 14.0 + head + 14.0 + code), Sense::click());
    if e.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand) }
    if e.has_focus() { p.rect_stroke(r.expand2(vec2(6.0, -6.0)), 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
    let top = r.top() + 14.0;
    let below = top + title_g.size().y + 3.0;
    p.galley(pos2(r.left(), top), title_g, l.text);
    if !note.is_empty() { p.galley(pos2(r.left(), below), note_g, l.muted); }
    let ground = Rect::from_min_size(pos2(r.left(), top + head + 14.0), vec2(wide, code));
    p.rect_filled(ground, CornerRadius::same(6), l.hover);
    p.galley(ground.min + vec2(8.0, 8.0), lines_g, l.text);
    look::named(e, Role::Button, &format!("{}. {title}", n + 1)).clicked()
}
/// A button without an edge, as those of a bar.
fn button(ui: &mut Ui, l: &Look, pic: &str, label: &str) -> bool {
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 32.0), Sense::click());
    if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
    look::icon(ui, pos2(r.left() + 19.0, r.center().y), pic, 18.0, l.acc);
    ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, l.text);
    look::focus(ui, &e, l);
    look::named(e, Role::Button, label).clicked()
}

/// Colours of the rows: a text that goes over lines is followed in the old and in the new version by itself.
fn coloured(rows: Vec<Row>) -> Vec<(Row, Spans)> {
    let (mut old, mut new) = (0, 0);
    rows.into_iter().map(|r| {
        let mut spans = vec![];
        if r.hidden > 0 { (old, new) = (0, 0); return (r, spans) }
        let end = bsl::paint(&r.text, if r.sign == Sign::Gone { old } else { new }, &mut spans);
        match r.sign { Sign::Gone => old = end, Sign::Come => new = end, Sign::Same => (old, new) = (end, end) }
        (r, spans)
    }).collect()
}
impl Compare {
    const ROW: f32 = 22.0;

    /// Closed? The line of the text that was pressed.
    fn draw(&self, ui: &mut Ui, l: &Look) -> (bool, Option<usize>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        look::icon(ui, pos2(r.left() + 25.0, r.center().y), icons::GIT_COMPARE, 18.0, l.acc);
        let title = t!("Версия {id} и текст сейчас", id = &self.hash[..7.min(self.hash.len())]);
        let at = r.left() + 42.0;
        let used = look::text(ui, pos2(at, r.center().y), &title, bold(TEXT), l.text, r.width() - 90.0);
        look::text(ui, pos2(at + used + 12.0, r.center().y), &self.title, sans(TEXT), l.muted, r.width() - used - 110.0);
        let mut side = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(8.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
        let close = icon_button(&mut side, l, icons::X, t!("Закрыть Esc"), false).clicked();
        if self.rows.iter().all(|r| r.0.sign == Sign::Same) {
            ui.horizontal(|ui| { ui.add_space(16.0); ui.label(RichText::new(t!("Отличий нет")).color(l.muted)) });
            return (close, None)
        }

        let font = mono(edit::SIZE);
        let cell = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж'));
        let digits = self.rows.last().map_or(1, |r| r.0.new.max(r.0.old).to_string().len()).max(3) as f32 * cell;
        let begin = 16.0 + 2.0 * digits + 44.0;
        let page = ui.available_height() - 2.0 * Self::ROW;
        let by = ui.input(|i| [(egui::Key::ArrowDown, -Self::ROW), (egui::Key::ArrowUp, Self::ROW), (egui::Key::PageDown, -page), (egui::Key::PageUp, page)].iter().filter(|x| i.key_pressed(x.0)).map(|x| x.1).sum::<f32>());
        let mut go = None;
        ScrollArea::both().id_salt(("compare", &self.hash)).auto_shrink(false).show_rows(ui, Self::ROW, self.rows.len(), |ui, seen: Range<usize>| {
            if by != 0.0 { ui.scroll_with_delta(vec2(0.0, by)) }
            let long = self.rows[seen.clone()].iter().map(|r| crate::text::column(&r.0.text, r.0.text.len())).max().unwrap_or(0) as f32 * cell;
            let wide = ui.available_width().max(begin + long + 24.0);
            for (r, spans) in &self.rows[seen] { if self.row(ui, l, r, spans, wide, digits, begin) { go = Some(r.new) } }
        });
        (close, go)
    }
    #[allow(clippy::too_many_arguments)]
    fn row(&self, ui: &mut Ui, l: &Look, r: &Row, spans: &Spans, wide: f32, digits: f32, begin: f32) -> bool {
        let (at, e) = ui.allocate_exact_size(vec2(wide, Self::ROW), Sense::click());
        let p = ui.painter();
        let (ground, mark) = match r.sign { Sign::Come => (l.come, "+"), Sign::Gone => (l.gone, "−"), Sign::Same => (if e.hovered() { l.hover } else { Color32::TRANSPARENT }, "") };
        p.rect_filled(at, 0.0, ground);
        let y = at.center().y;
        if r.hidden > 0 {
            p.text(pos2(at.left() + begin, y), egui::Align2::LEFT_CENTER, t!("… {n} {n|строка|строки|строк}", n = r.hidden), mono(SMALL), l.muted);
            return e.clicked()
        }
        let number = |right: f32, n: usize| { p.text(pos2(at.left() + right, y), egui::Align2::RIGHT_CENTER, n, mono(SMALL), l.muted); };
        if r.sign != Sign::Come { number(16.0 + digits, r.old) }
        if r.sign != Sign::Gone { number(28.0 + 2.0 * digits, r.new) }
        p.text(pos2(at.left() + begin - 16.0, y), egui::Align2::CENTER_CENTER, mark, mono(SMALL), if r.sign == Sign::Gone { l.err } else { l.acc });
        let g = p.layout_job(edit::job(&r.text, spans, l, &mono(edit::SIZE)));
        p.galley(pos2(at.left() + begin, y - g.size().y / 2.0), g, l.text);
        e.clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::{Stand, stand_of};
    use crate::blame::{Repo, now};
    use eframe::egui::Key as Button;
    use registr::value::DAY;

    const MODULE: &str = "cfg/Documents/Реализация/Ext/ObjectModule.bsl";
    /// The example under git: a line was changed three days ago by another author.
    fn stand(name: &str) -> (Stand, Repo) {
        let mut s = stand_of(name, "../examples/savdo");
        let r = Repo::new(s.dir.clone());
        std::fs::write(s.dir.join(".gitignore"), "drafts\n").unwrap();
        r.commit("Дилноза", now() - 800 * DAY, "Документ реализации");
        let f = s.dir.join(MODULE);
        let mut t = Disk::read(&f).unwrap();
        t.text = t.text.replacen("Процедура", "// остаток\nПроцедура", 1);
        t.write(&f).unwrap();
        r.commit("Азиз", now() - 3 * DAY, "Запретить продажу сверх остатка");
        let file = s.app.project.as_ref().unwrap().files.iter().position(|x| x.path == f).unwrap();
        s.app.look_at_git(None);
        s.until(|a| a.git.is_some());
        s.app.go(file, 1, 1);
        s.until(App::has_past);
        (s, r)
    }
    /// The number of the line, from 1.
    fn find(s: &Stand, t: &str) -> usize { s.code().split('\n').position(|l| l.contains(t)).unwrap() + 1 }
    fn at(s: &mut Stand, line: usize) { let f = s.app.doc().unwrap().0; s.app.go(f, line, 1); s.turn() }
    fn fresh(s: &mut Stand) { s.until(|a| { let (p, t) = a.text_now().unwrap(); a.past.known.get(&p).is_some_and(|k| k.stamp == t && !k.doubt) }) }
    fn titles(a: &App) -> Vec<String> { a.past.seen.iter().flat_map(|s| s.versions.iter()).map(|v| v.commit.as_ref().map_or(String::new(), |c| c.title.clone())).collect() }

    #[test]
    fn the_line_of_the_caret_has_its_author() {
        let (mut s, _r) = stand("past-line");
        let line = find(&s, "// остаток");
        at(&mut s, line);
        assert_eq!(s.app.author_here().unwrap(), format!("Строка {line}: Азиз, 3 дня назад"));
        at(&mut s, line + 1);
        assert_eq!(s.app.author_here().unwrap(), format!("Строка {}: Дилноза, 2 года назад", line + 1));
        s.app.command(Cmd::Author);
        assert_eq!(s.app.author_here(), None);
    }
    #[test]
    fn authors_go_with_their_lines_while_typing() {
        let (mut s, _r) = stand("past-type");
        let line = find(&s, "// остаток");
        at(&mut s, line);
        s.key(CTRL, Button::Home);
        s.press(Button::Enter);
        // git was not asked yet
        at(&mut s, line + 1);
        assert!(s.app.author_here().unwrap().contains("Азиз"), "{:?}", s.app.author_here());
        at(&mut s, 1);
        s.write("//");
        assert!(s.app.author_here().unwrap().ends_with("ещё не сохранено"));
        fresh(&mut s);
        assert!(s.app.author_here().unwrap().ends_with("ещё не сохранено"));
        at(&mut s, line + 1);
        assert!(s.app.author_here().unwrap().contains("Азиз"));
        s.app.command(Cmd::Save);
        fresh(&mut s);
        at(&mut s, 1);
        assert!(s.app.author_here().unwrap().ends_with("ещё не зафиксировано"), "{:?}", s.app.author_here());
        // a commit is seen at once
        s.app.message = "Заметка".into();
        s.app.commit();
        s.until(|a| a.author_here().is_some_and(|t| t.ends_with("Т, только что")));
    }
    #[test]
    fn the_history_follows_the_caret() {
        let (mut s, _r) = stand("past-history");
        let line = find(&s, "// остаток");
        at(&mut s, line);
        s.key(CTRL_SHIFT, Button::H);
        s.until(|a| titles(a) == ["Запретить продажу сверх остатка"]);
        at(&mut s, line + 1);
        s.until(|a| titles(a) == ["Документ реализации"]);
        // the same lines give the same history without git
        at(&mut s, line);
        assert_eq!(titles(&s.app), ["Запретить продажу сверх остатка"]);
        for dark in [true, false] { s.app.dark = dark; for lang in ["uz", "en"] { registr::tr::within(lang, || s.turn()) } }
        s.press(Button::Escape);
        assert!(!s.app.past.open);
    }
    #[test]
    fn a_version_is_compared_with_the_text() {
        let (mut s, _r) = stand("past-compare");
        let line = find(&s, "// остаток");
        at(&mut s, line + 1);
        s.app.command(Cmd::Past);
        s.until(|a| !titles(a).is_empty());
        let first = s.app.past.seen.as_ref().unwrap().versions[0].commit.clone();
        s.app.ask_compare(first);
        s.until(|a| a.past.compare.is_some());
        let changed: Vec<_> = s.app.past.compare.as_ref().unwrap().rows.iter().filter(|r| r.0.sign != Sign::Same).map(|r| (r.0.sign, r.0.new)).collect();
        assert_eq!(changed, [(Sign::Come, line)]);
        // Esc goes back one step at a time
        s.turn();
        s.press(Button::Escape);
        assert!(s.app.past.compare.is_none() && s.app.past.open);
        s.press(Button::Escape);
        assert!(!s.app.past.open);
    }
    #[test]
    fn the_column_is_drawn_and_kept() {
        let (mut s, _r) = stand("past-column");
        s.key(CTRL_SHIFT, Button::A);
        assert!(s.app.sight.authors && s.app.doc().unwrap().1.text.selection().is_none());
        for dark in [true, false] { s.app.dark = dark; s.turn() }
        let mut kept = String::new();
        s.app.sight.write(&mut kept);
        assert!(crate::sight::Sight::read(&kept).authors);
        // a press on an author opens the history of his line
        let e = s.app.ctx.read_response(edit::id()).unwrap().interact_rect;
        let p = e.min + vec2(40.0, 30.0);
        for pressed in [true, false] { s.frame(vec![egui::Event::PointerMoved(p), egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]) }
        assert!(s.app.past.open && s.line() == 2, "{}", s.line());
        assert!(s.app.points.values().all(|m| m.is_empty()));
    }
    #[test]
    fn a_module_that_is_not_in_git_is_left_alone() {
        let (mut s, r) = stand("past-none");
        r.run(&["rm", "-q", "--cached", MODULE]);
        r.run(&["commit", "-q", "-m", "Без модуля"]);
        s.app.look_at_git(None);
        s.until(|a| a.past.reading.is_none() && !a.has_past());
        assert_eq!(s.app.author_here(), None);
        s.app.command(Cmd::Past);
        assert!(!s.app.past.open && s.app.status.contains("нет в истории"));
        // typing does not ask git again
        s.write("1");
        std::thread::sleep(Past::QUIET);
        s.turn();
        assert!(s.app.past.reading.is_none());
    }
    #[test]
    fn a_change_is_shown_without_its_indent() {
        let d = [(Sign::Gone, "\t\tА;".to_string()), (Sign::Come, "\t\t\tБ;".into()), (Sign::Come, "\t\t\t\tВ;".into()), (Sign::Come, String::new())];
        assert_eq!(close_up(&d), [(Sign::Gone, "А;".into()), (Sign::Come, "Б;".into()), (Sign::Come, "    В;".into()), (Sign::Come, String::new())]);
        // only moved to the side: this is what is seen
        assert_eq!(close_up(&[(Sign::Gone, "\tА;".into()), (Sign::Come, "\t\tА;".into())]), [(Sign::Gone, "А;".into()), (Sign::Come, "    А;".into())]);
    }
}
