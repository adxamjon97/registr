//! The event journal on a page of its own: one plain sentence for each event. The mockup is `docs/jurnal.html`.
use crate::icons;
use crate::look::{self, Look, SMALL, TEXT, bold, caption, chip, icon, icon_button, line, Line, link, mono, sans, text};
use crate::order::Obj;
use crate::roll;
use crate::work::PAUSE;
use eframe::egui::{self, Align, Context, Frame, Id, Key, Layout, Margin, Modifiers, Panel, RichText, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use registr::interp::Interp;
use registr::journal::{Entry, Filter, Level, Status};
use registr::journal_out::Saving;
use registr::report::Span;
use registr::value::{self, DAY, Value, date_text};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

const HIGH: f32 = 38.0;
/// How many events come at once.
const PAGE: usize = 100;
/// How many events are looked through at once in the beginning.
const STEP: usize = 10_000;
/// A frame gives no more time than this to reading.
const TIME: Duration = Duration::from_millis(12);
/// How often new events are looked for.
const EVERY: Duration = Duration::from_secs(2);
/// Written round every change of data: nobody needs them to understand what was done.
const SILENT: [&str; 3] = ["_$Transaction$_.Begin", "_$Transaction$_.Commit", "_$Transaction$_.Rollback"];
/// What may be chosen in «Что»: a name and the events it means.
const KINDS: [(&str, &[&str]); 11] = words!([
    ("Создание", &["_$Data$_.New", "_$Data$_.NewPredefinedData"]), ("Изменение", &["_$Data$_.Update", "_$Data$_.UpdatePredefinedData"]), ("Удаление", &["_$Data$_.Delete", "_$Data$_.DeletePredefinedData"]),
    ("Проведение", &["_$Data$_.Post", "_$Data$_.Unpost"]), ("Вход и выход", &["_$Session$_.Start", "_$Session$_.Finish", "_$Session$_.Authentication", "_$Session$_.AuthenticationError"]), ("Нет права", &["_$Access$_.AccessDenied"]),
    ("Ошибки программы", &["_$PerformError$_"]), ("Фоновые задания", &["_$Job$_.Start", "_$Job$_.Succeed", "_$Job$_.Fail", "_$Job$_.Cancel", "_$Job$_.Terminate"]), ("Пользователи", &["_$User$_.New", "_$User$_.Update", "_$User$_.Delete"]),
    ("Настройка базы", &["_$InfoBase$_.ConfigUpdate", "_$InfoBase$_.DBConfigUpdate", "_$InfoBase$_.EventLogReduce", "_$InfoBase$_.EventLogSettingsUpdate", "_$InfoBase$_.InfoBaseAdmParamsUpdate", "_$InfoBase$_.DumpStart", "_$InfoBase$_.DumpFinish", "_$InfoBase$_.RestoreStart", "_$InfoBase$_.RestoreFinish"]), ("Транзакции", &SILENT),
]);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Tone { #[default] Plain, Warn, Bad }
/// How an event is read: what was done, to what, what else there is to know.
#[derive(Default, Debug, PartialEq)]
struct Says { icon: &'static str, tone: Tone, did: String, what: String, more: String, /** The object is called by its name alone. */ aside: String }
struct Row { e: Entry, says: Says }
/// Lines of the list: a day stands over its events.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seen { Day(i64), Event(usize) }
/// What an event is about, for the panel on the right.
struct Thing { id: i64, title: String, to: Option<Obj>, /** It was, and is no more. */ lost: bool }

pub struct Log {
    /// The last seven days; else `span`, `None`: from the beginning.
    week: bool, span: Option<Span>, dates: [String; 2], faults: bool, kind: Option<usize>, /** An event of the configuration itself. */ own: Option<String>, who: Option<([u8; 16], String)>, /** Kind and name of the metadata, how it is called. */ meta: Option<(String, String)>, /** One object: its bytes, its name. */ thing: Option<(Vec<u8>, String)>,
    find: String, /** The text the rows are for, and since when another one is typed. */ sought: (String, Instant),
    rows: Vec<Row>, lines: Vec<Seen>, /** Where to read on, when there is something. */ next: Option<Option<(i64, i64)>>, /** How many events are looked through at once. */ step: usize,
    /// Lines seen in the last frame.
    sight: (usize, usize), picked: Option<i64>, reveal: bool, live: bool, read: Instant, /** The newest place that is known. */ newest: (i64, i64),
    people: Option<Vec<([u8; 16], String)>>, events: Vec<String>, things: Vec<(String, String)>, seek: String, called: HashMap<String, (String, String)>, about: Option<Thing>,
    ask: Option<Receiver<Option<PathBuf>>>, saving: Option<(Saving, PathBuf)>,
    pub note: Option<String>, /** An object to open. */ pub go: Option<Obj>,
}

fn ago_day(t: i64) -> String { match value::now().div_euclid(DAY) - t.div_euclid(DAY) { 0 => t!("Сегодня").into(), 1 => t!("Вчера").into(), _ => look::day(t) } }
fn first_line(t: &str) -> &str { t.trim().lines().next().unwrap_or("").trim() }
/// The first letter small: the words go on after others.
fn small(t: &str) -> String { let mut c = t.chars(); c.next().map(|x| x.to_lowercase().chain(c).collect()).unwrap_or_default() }
/// `Заказ 000125 от 25.12.2026 14:32:00` without its date: the time stands beside.
fn undated(t: &str) -> &str { t.rfind(" от ").filter(|k| t[k + " от ".len()..].starts_with(|c: char| c.is_ascii_digit())).map_or(t, |k| &t[..k]) }

/// `called`: how one object is called and how all of them are, for the metadata of the event.
fn says(e: &Entry, called: &(String, String)) -> Says {
    let gone = e.status == Status::RolledBack;
    let (one, all) = called;
    let comment = first_line(&e.comment).to_string();
    let with = |icon, tone, did: &str, more: &str| Says { icon, tone, did: did.into(), more: more.into(), ..Default::default() };
    // an object: a document says itself what it is
    let data = |icon, did: &str, not: &str| {
        let name = undated(e.data_text.trim());
        let doc = e.metadata.starts_with("Документ.") || e.metadata.starts_with("БизнесПроцесс.");
        let (what, aside) = if name.is_empty() { (all.clone(), String::new()) } else if doc { (name.to_string(), String::new()) } else if one.is_empty() { (name.to_string(), all.clone()) } else { (format!("{one} {name}"), String::new()) };
        Says { icon: if gone { icons::CIRCLE_ALERT } else { icon }, tone: if gone { Tone::Bad } else { Tone::Plain }, did: if gone { not } else { did }.into(), what, more: comment.clone(), aside }
    };
    let of = |a: &str, b: &str| if a.trim().is_empty() { b.to_string() } else { first_line(a).to_string() };
    let level = match e.level { Level::Error => Tone::Bad, Level::Warning => Tone::Warn, _ => Tone::Plain };
    match e.event.as_str() {
        "_$Data$_.New" => data(icons::PLUS, t!("Создан"), t!("Не создан")),
        "_$Data$_.Update" => data(icons::PENCIL, t!("Изменён"), t!("Не изменён")),
        "_$Data$_.Delete" => data(icons::TRASH_2, t!("Удалён"), t!("Не удалён")),
        "_$Data$_.Post" => data(icons::CIRCLE_CHECK, t!("Проведён"), t!("Не проведён")),
        "_$Data$_.Unpost" => data(icons::CIRCLE_DASHED, t!("Отменено проведение"), t!("Не отменено проведение")),
        "_$Access$_.AccessDenied" => with(icons::LOCK, Tone::Warn, t!("Нет права"), &[small(&e.data_text), if all.is_empty() { String::new() } else { format!("«{all}»") }].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ")),
        "_$PerformError$_" => with(icons::CIRCLE_ALERT, Tone::Bad, t!("Ошибка"), &comment),
        "_$Session$_.Authentication" => with(icons::LOG_IN, Tone::Plain, t!("Вход в программу"), ""),
        "_$Session$_.AuthenticationError" => with(icons::CIRCLE_ALERT, Tone::Bad, t!("Вход не удался"), &of(&e.data_text, &comment)),
        "_$Session$_.Start" => with(icons::MONITOR, Tone::Plain, t!("Начало работы"), ""),
        "_$Session$_.Finish" => with(icons::LOG_OUT, Tone::Plain, t!("Конец работы"), ""),
        "_$Job$_.Start" => with(icons::PLAY, Tone::Plain, t!("Задание запущено"), &of(&e.data_text, &comment)),
        "_$Job$_.Succeed" => with(icons::PLAY, Tone::Plain, t!("Задание выполнено"), &of(&e.data_text, &comment)),
        "_$Job$_.Fail" => with(icons::CIRCLE_ALERT, Tone::Bad, t!("Задание не выполнено"), &of(&e.comment, &e.data_text)),
        "_$User$_.New" => Says { what: e.data_text.clone(), ..with(icons::USER, Tone::Plain, t!("Добавлен пользователь"), &comment) },
        "_$User$_.Update" => Says { what: e.data_text.clone(), ..with(icons::USER, Tone::Plain, t!("Изменён пользователь"), &comment) },
        "_$User$_.Delete" => Says { what: e.data_text.clone(), ..with(icons::USER, Tone::Plain, t!("Удалён пользователь"), &comment) },
        n => {
            let sign = match level { Tone::Bad => icons::CIRCLE_ALERT, Tone::Warn => icons::TRIANGLE_ALERT, _ if n.starts_with("_$User") => icons::USER, _ if n.starts_with("_$") => icons::DATABASE, _ => icons::PLAY };
            let name = Interp::event_title(n);
            // `Информационная база. Изменение конфигурации`: the part of the program is told by the picture
            let name = if n.starts_with("_$") { name.split_once(". ").map_or(name, |x| x.1) } else { name };
            with(sign, level, name, &[e.data_text.trim(), &comment].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": "))
        }
    }
}
fn who(e: &Entry) -> String { if !e.user_name.is_empty() { e.user_name.clone() } else if e.app == "BackgroundJob" { t!("Фоновое задание").into() } else { t!("Без имени").into() } }
/// The last days that a person thinks of as a week: today and six before.
fn week() -> Span { let d = value::now().div_euclid(DAY) * DAY; Span::dates(d - 6 * DAY, d + DAY - 1) }

impl Log {
    pub fn open(i: &Interp) -> Log {
        let mut x = Log { week: true, span: None, dates: Default::default(), faults: false, kind: None, own: None, who: None, meta: None, thing: None, find: String::new(), sought: (String::new(), Instant::now()), rows: vec![], lines: vec![], next: None, step: STEP, sight: (0, 0), picked: None, reveal: false, live: true, read: Instant::now(), newest: (0, 0), people: None, events: vec![], things: vec![], seek: String::new(), called: HashMap::new(), about: None, ask: None, saving: None, note: None, go: None };
        x.begin(i);
        x
    }
    fn filter(&self) -> Filter {
        let s = if self.week { Some(week()) } else { self.span };
        let events: Vec<String> = match (self.kind, &self.own) { (Some(k), _) => KINDS[k].1.iter().map(|e| e.to_string()).collect(), (_, Some(e)) => vec![e.clone()], _ => vec![] };
        Filter {
            // a clock that is a little ahead hides nothing
            from: s.map(|s| s.from), to: s.filter(|_| !self.week).map(|s| s.to), without: if events.is_empty() { SILENT.iter().map(|e| e.to_string()).collect() } else { vec![] }, events, faults: self.faults,
            // somebody without a name has no number either
            users: self.who.iter().filter(|w| w.0 != [0; 16]).map(|w| w.0).collect(), names: self.who.iter().filter(|w| w.0 == [0; 16]).map(|w| w.1.clone()).collect(),
            metadata: self.meta.iter().map(|m| m.0.clone()).collect(), data: self.thing.as_ref().map(|t| t.0.clone()), text: self.sought.0.clone(), ..Default::default()
        }
    }
    /// The page is seen again: what is new is looked for at once.
    pub fn again(&mut self) { if let Some(t) = Instant::now().checked_sub(EVERY) { self.read = t } }
    /// Reads from the beginning.
    pub fn begin(&mut self, i: &Interp) {
        (self.rows, self.lines, self.next, self.newest, self.read) = (vec![], vec![], Some(None), (value::now(), i64::MAX), Instant::now());
        self.sight = (0, 20);
        self.step = STEP;
        self.reveal = true;
        self.fill(i);
        if let Some(r) = self.rows.first() { self.newest = r.e.place() }
        if self.picked.is_some_and(|p| self.rows.iter().all(|r| r.e.id != p)) { self.picked = None }
    }
    /// Reads on until there is enough for what is seen, but not longer than a frame may take.
    fn fill(&mut self, i: &Interp) {
        let since = Instant::now();
        while let (Some(at), true) = (self.next, self.lines.len() < self.sight.1 + PAGE / 2) {
            let one = Instant::now();
            let whole = match i.events_some(&self.filter(), at, PAGE, self.step) {
                Ok((v, next)) => { let n = v.len(); self.next = next.map(Some); for e in v { self.push(i, e) } n < PAGE }
                Err(x) => { self.note = Some(x.to_string()); self.next = None; return }
            };
            // a slow machine looks through fewer at once; a page that was full early says nothing of the speed
            let took = one.elapsed();
            if took > TIME { self.step = (self.step / 2).max(1000) } else if whole && took < TIME / 4 { self.step = (self.step * 2).min(100_000) }
            if since.elapsed() + took > TIME { break }
        }
    }
    fn row(&mut self, i: &Interp, e: Entry) -> Row {
        let called = self.called.entry(e.metadata.clone()).or_insert_with(|| { let all = i.event_meta(&e.metadata); (i.event_thing(&e.metadata), all.split_once(". ").map_or(all.clone(), |x| x.1.into())) });
        if !e.event.starts_with("_$") && !self.events.contains(&e.event) { self.events.push(e.event.clone()); self.events.sort() }
        Row { says: says(&e, called), e }
    }
    fn push(&mut self, i: &Interp, e: Entry) {
        let day = e.date.div_euclid(DAY);
        if self.rows.last().is_none_or(|r| r.e.date.div_euclid(DAY) != day) { self.lines.push(Seen::Day(day * DAY)) }
        let r = self.row(i, e);
        self.lines.push(Seen::Event(self.rows.len()));
        self.rows.push(r);
    }
    /// What has come since the last look goes above; the rows a person reads stay where they are.
    fn renew(&mut self, i: &Interp, ctx: &Context) {
        self.read = Instant::now();
        let f = self.filter();
        let from = f.from.unwrap_or(i64::MIN).max(self.newest.0 - 1);
        let v = match i.events(&Filter { from: Some(from), ..f }, None, PAGE * 5) { Ok(v) => v, Err(x) => { self.note = Some(x.to_string()); self.live = false; return } };
        let last = self.rows.first().map(|r| r.e.place());
        let (new, old): (Vec<Entry>, Vec<Entry>) = v.into_iter().partition(|e| last.is_none_or(|l| e.place() > l));
        for e in old { if let Some(k) = self.rows.iter().take(PAGE).position(|r| r.e.id == e.id && r.e != e) { self.rows[k] = self.row(i, e) } }
        if new.is_empty() { return }
        if new.len() >= PAGE * 5 { return self.begin(i) }
        self.newest = new[0].place();
        let was = self.lines.len();
        let old = std::mem::take(&mut self.rows);
        self.lines.clear();
        for e in new { self.push(i, e) }
        for r in old { let day = r.e.date.div_euclid(DAY); if self.rows.last().is_none_or(|x| x.e.date.div_euclid(DAY) != day) { self.lines.push(Seen::Day(day * DAY)) } self.lines.push(Seen::Event(self.rows.len())); self.rows.push(r) }
        let more = (self.lines.len() - was) as f64 * HIGH as f64;
        ctx.data_mut(|d| { let top = d.get_temp_mut_or(Id::unique("journal-rows"), 0.0f64); if *top > 0.0 { *top += more } });
    }
    fn narrowed(&self) -> bool { !self.week || self.faults || self.kind.is_some() || self.own.is_some() || self.who.is_some() || self.meta.is_some() || self.thing.is_some() || !self.find.is_empty() }
    fn clear(&mut self, i: &Interp) {
        (self.week, self.span, self.faults, self.kind, self.own, self.who, self.meta, self.thing) = (true, None, false, None, None, None, None, None);
        self.find.clear();
        self.sought.0.clear();
        self.begin(i)
    }
    fn at(&self) -> Option<usize> { let p = self.picked?; self.lines.iter().position(|l| matches!(l, Seen::Event(k) if self.rows[*k].e.id == p)) }
    fn step_by(&mut self, by: isize) {
        let n = self.lines.len() as isize;
        let mut k = self.at().map_or(if by > 0 { -1 } else { n }, |k| k as isize);
        let way = by.signum();
        let mut to = None;
        for _ in 0..by.unsigned_abs() { loop { k += way; if k < 0 || k >= n { break } if let Seen::Event(r) = self.lines[k as usize] { to = Some(self.rows[r].e.id); break } } }
        if to.is_some() { self.picked = to; self.reveal = true }
    }
    pub fn keys(&mut self, ctx: &Context, i: &Interp) {
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND, Key::F) { ctx.memory_mut(|m| m.request_focus(Id::unique("journal-find"))) }
        if hit(Modifiers::NONE, Key::F5) { self.people = None; self.begin(i) }
        if hit(Modifiers::NONE, Key::Escape) { if self.picked.is_some() { self.picked = None } else if !self.find.is_empty() { self.find.clear() } }
        for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 15), (Key::PageUp, -15)] { if hit(Modifiers::NONE, k) { self.step_by(by) } }
        if ctx.memory(|m| m.focused().is_none()) && self.picked.is_some() && hit(Modifiers::NONE, Key::Enter) { self.look(i); self.go = self.about.as_ref().and_then(|t| t.to) }
    }
    /// What the chosen event is about.
    fn look(&mut self, i: &Interp) {
        let Some(e) = self.picked.and_then(|p| self.rows.iter().find(|r| r.e.id == p)).map(|r| r.e.clone()) else { self.about = None; return };
        if self.about.as_ref().is_some_and(|t| t.id == e.id) { return }
        let (mut title, mut to, mut lost) = (e.data_text.trim().to_string(), None, false);
        if let (Value::Ref(m, id), false) = (i.event_data(&e), e.data.is_empty()) {
            match i.is_there(m, id) { Ok(true) => { to = Some((m, id)); if let Ok(t) = i.text(&Value::Ref(m, id)) { title = t } } Ok(false) => lost = true, Err(_) => {} }
        }
        if title.is_empty() { title = i.event_meta(&e.metadata) }
        self.about = Some(Thing { id: e.id, title, to, lost });
    }

    // ---- into a file
    fn choose_file(&mut self, ctx: &Context) {
        let (tx, rx) = channel();
        let (ctx, title, name) = (ctx.clone(), t!("Сохранить журнал").to_string(), format!("{} {}", t!("Журнал"), date_text(value::now(), "yyyy-MM-dd")));
        let kinds = [(t!("Журнал XML").to_string(), "xml"), (t!("Таблица CSV для Excel").to_string(), "csv")];
        std::thread::spawn(move || {
            let mut d = crate::saving::dialog().set_title(&title).set_file_name(format!("{name}.xml"));
            for (n, k) in &kinds { d = d.add_filter(n, &[*k]) }
            let _ = tx.send(d.save_file());
            ctx.request_repaint()
        });
        self.ask = Some(rx);
    }
    pub fn save(&mut self, i: &Interp, to: PathBuf) { match i.save_events(&to.to_string_lossy(), &self.filter()) { Ok(s) => self.saving = Some((s, to)), Err(x) => self.note = Some(x.to_string()) } }
    /// A part of the file in each frame; true: there is more.
    fn write(&mut self, i: &Interp) -> bool {
        if let Some(rx) = &self.ask { match rx.try_recv() { Ok(p) => { self.ask = None; if let Some(p) = p { self.save(i, p) } } Err(TryRecvError::Disconnected) => self.ask = None, Err(TryRecvError::Empty) => {} } }
        let Some((s, to)) = &mut self.saving else { return false };
        let since = Instant::now();
        while since.elapsed() < TIME * 2 {
            match s.step(i) {
                Ok(false) => {}
                Ok(true) => { self.note = Some(t!("Журнал сохранён, событий: {n}. {path}", n = s.count, path = to.display())); self.saving = None; return false }
                Err(x) => { self.note = Some(x.to_string()); self.saving = None; return false }
            }
        }
        true
    }

    // ---- drawing
    pub fn draw(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let ctx = ui.ctx().clone();
        if self.find.trim() != self.sought.0 {
            let id = Id::unique("journal-typed");
            let typed: Option<String> = ctx.data(|d| d.get_temp(id));
            if typed.as_deref() != Some(self.find.trim()) { self.sought.1 = Instant::now(); ctx.data_mut(|d| d.insert_temp(id, self.find.trim().to_string())); }
            if self.sought.1.elapsed() >= PAUSE || self.find.is_empty() { self.sought.0 = self.find.trim().into(); self.begin(i) } else { ctx.request_repaint_after(PAUSE) }
        }
        if self.live { if self.read.elapsed() >= EVERY { self.renew(i, &ctx) } ctx.request_repaint_after(EVERY) }
        self.fill(i);
        if self.write(i) || self.next.is_some() && self.lines.len() < self.sight.1 + PAGE / 2 { ctx.request_repaint() }
        self.look(i);
        if self.about.is_some() {
            let w = 340.0f32.min(ui.available_width() * 0.6);
            Panel::right("journal-event").exact_size(w).resizable(false).show_separator_line(true).frame(Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 12 })).show(ui, |ui| self.details(ui, l, i));
        }
        Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 8, bottom: 0 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(t!("Журнал")).font(bold(20.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, l, icons::FILE_DOWN, t!("Сохранить в файл"), false).clicked() && self.ask.is_none() && self.saving.is_none() { self.choose_file(&ctx) }
                    if icon_button(ui, l, icons::CLOCK, if self.live { t!("Обновляется само") } else { t!("Обновлять само") }, self.live).clicked() { self.live = !self.live; if self.live { self.again() } }
                    if let Some((s, _)) = &self.saving { if icon_button(ui, l, icons::X, t!("Не сохранять"), false).clicked() { self.saving = None } else { caption(ui, l, &t!("Сохраняется: {n}", n = s.count)) } }
                });
            });
            ui.add_space(8.0);
            self.chips(ui, l, i);
            ui.add_space(10.0);
        });
        if self.rows.is_empty() { return self.nothing(ui, l, i) }
        Frame::NONE.inner_margin(Margin { left: 8, right: 4, top: 0, bottom: 4 }).show(ui, |ui| self.list(ui, l));
    }
    fn chips(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let mut again = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let w = (ui.available_width() * 0.3).clamp(200.0, 320.0);
            ui.allocate_ui(vec2(w, 32.0), |ui| {
                let e = ui.add(egui::TextEdit::singleline(&mut self.find).id(Id::unique("journal-find")).hint_text(RichText::new(t!("Найти в журнале")).color(l.muted)).desired_width(f32::INFINITY).margin(Margin { left: 34, right: 10, top: 7, bottom: 7 }));
                icon(ui, pos2(e.rect.left() + 18.0, e.rect.center().y), icons::SEARCH, 16.0, l.muted);
            });
            let t = if self.week { t!("7 дней").to_string() } else { self.span.map_or(t!("Всё время").into(), |s| s.text()) };
            let r = chip(ui, l, icons::CALENDAR, &t, self.week || self.span.is_some());
            egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                if ui.selectable_label(self.week, t!("7 дней")).clicked() { (self.week, self.span, again) = (true, None, true); ui.close() }
                let now = if self.week { Some(week()) } else { self.span };
                if let Some(s) = roll::periods(ui, l, now, &mut self.dates, true) { (self.week, self.span, again) = (false, s, true); self.dates = roll::dates_of(s); ui.close() }
            });
            if chip(ui, l, icons::CIRCLE_ALERT, t!("Ошибки"), self.faults).on_hover_text(t!("Ошибки, предупреждения и то, что не записалось")).clicked() { self.faults = !self.faults; again = true }
            let t = match (self.kind, &self.own) { (Some(k), _) => registr::tr::tr(KINDS[k].0).into(), (_, Some(e)) => e.clone(), _ => t!("Что: всё").to_string() };
            let r = chip(ui, l, icons::ZAP, &t, self.kind.is_some() || self.own.is_some());
            menu(&r, |ui| {
                if line(ui, l, Line { label: t!("Всё"), on: self.kind.is_none() && self.own.is_none(), ..Default::default() }).clicked() { (self.kind, self.own, again) = (None, None, true); ui.close() }
                for (k, x) in KINDS.iter().enumerate() { if line(ui, l, Line { label: registr::tr::tr(x.0), on: self.kind == Some(k), ..Default::default() }).clicked() { (self.kind, self.own, again) = (Some(k), None, true); ui.close() } }
                if !self.events.is_empty() { look::heading(ui, l, t!("События конфигурации")) }
                for e in &self.events { if line(ui, l, Line { label: e, on: self.own.as_ref() == Some(e), ..Default::default() }).clicked() { (self.kind, self.own, again) = (None, Some(e.clone()), true); ui.close() } }
            });
            let named = |n: &str| if n.is_empty() { t!("Без имени").to_string() } else { n.to_string() };
            let r = chip(ui, l, icons::USER, &self.who.as_ref().map_or(t!("Кто: все").into(), |w| t!("Кто: {name}", name = named(&w.1))), self.who.is_some());
            menu(&r, |ui| {
                let all = self.people.get_or_insert_with(|| i.events_users().unwrap_or_default());
                if line(ui, l, Line { label: t!("Все"), on: self.who.is_none(), ..Default::default() }).clicked() { (self.who, again) = (None, true); ui.close() }
                for u in all.iter() { if line(ui, l, Line { icon: icons::USER, label: &named(&u.1), on: self.who.as_ref() == Some(u), ..Default::default() }).clicked() { (self.who, again) = (Some(u.clone()), true); ui.close() } }
            });
            let t = self.thing.as_ref().map(|t| &t.1).or(self.meta.as_ref().map(|m| &m.1)).map_or(t!("Объект: любой").into(), |t| t!("Объект: {name}", name = t));
            let r = chip(ui, l, icons::BOX, &t, self.thing.is_some() || self.meta.is_some());
            let was = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r));
            if r.clicked() && !was { self.seek.clear(); ui.memory_mut(|m| m.request_focus(Id::unique("journal-meta"))) }
            egui::Popup::menu(&r).width(320.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                if self.things.is_empty() { self.things = things(i) }
                look::field(ui, l, "journal-meta", t!("Найти справочник, документ, регистр"), &mut self.seek);
                ui.add_space(4.0);
                if line(ui, l, Line { label: t!("Любой"), on: self.thing.is_none() && self.meta.is_none(), ..Default::default() }).clicked() { (self.thing, self.meta, again) = (None, None, true); ui.close() }
                let f = self.seek.trim().to_lowercase();
                let v: Vec<&(String, String)> = self.things.iter().filter(|t| f.is_empty() || t.1.to_lowercase().contains(&f)).collect();
                if v.is_empty() { caption(ui, l, t!("Ничего не найдено")) }
                ScrollArea::vertical().max_height(360.0).show_rows(ui, look::ROW, v.len(), |ui, seen| for t in &v[seen] {
                    if line(ui, l, Line { label: &t.1, note: t.0.split('.').next().map_or("", |k| registr::tr::tr(k)), on: self.meta.as_ref().is_some_and(|m| m.0 == t.0), ..Default::default() }).clicked() { (self.thing, self.meta, again) = (None, Some((*t).clone()), true); ui.close() }
                });
            });
        });
        if again { self.begin(i) }
    }
    fn nothing(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let looking = self.next.is_some();
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.35).max(16.0));
            let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            icon(ui, r.center(), icons::SCROLL_TEXT, 32.0, l.muted);
            ui.add_space(8.0);
            if looking { ui.label(RichText::new(t!("Ищу…")).font(bold(TEXT))); if let Some(Some((d, _))) = self.next { ui.add_space(8.0); caption(ui, l, &t!("Просмотрено до {date}", date = look::day(d))) } return }
            ui.label(RichText::new(if self.week { t!("За 7 дней ничего не найдено") } else { t!("За это время ничего не найдено") }).font(bold(TEXT)));
            ui.add_space(8.0);
            let word = self.find.trim();
            ui.label(RichText::new(if word.is_empty() { t!("Возьмите больший период или снимите отбор.").to_string() } else { t!("Проверьте слово «{word}» или возьмите больший период.", word) }).color(l.muted));
            ui.add_space(12.0);
            if self.narrowed() {
                // in the middle like the words above
                let w = ui.painter().layout_no_wrap(t!("Сбросить отбор").into(), sans(TEXT), l.text).size().x + 46.0;
                if ui.allocate_ui(vec2(w, 32.0), |ui| chip(ui, l, icons::X, t!("Сбросить отбор"), false)).inner.clicked() { self.clear(i) }
            }
        });
    }
    fn list(&mut self, ui: &mut Ui, l: &Look) {
        // the day of the first line that is seen stays above; it takes the place of its own line at the beginning
        let day = ago_day;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let top = ui.data(|d| d.get_temp::<f64>(Id::unique("journal-rows"))).unwrap_or(0.0);
        let first = (top / HIGH as f64) as usize + 1;
        if let Some(t) = self.lines.get(..=first.min(self.lines.len() - 1)).and_then(|v| v.iter().rev().find_map(|x| if let Seen::Day(t) = x { Some(*t) } else { None })) { text(ui, pos2(r.left() + 8.0, r.center().y + 1.0), &day(t), sans(SMALL), l.muted, r.width()); }
        let wide = ui.available_width() > 620.0;
        let reveal = self.at().filter(|_| std::mem::take(&mut self.reveal)).map(|k| k.saturating_sub(1));
        let (mut low, mut pick) = (0, None);
        let (lines, rows, picked) = (&self.lines[1..], &self.rows, self.picked);
        roll::rows(ui, l, Id::unique("journal-rows"), ui.available_size(), HIGH, lines.len(), reveal, |ui, k| {
            low = low.max(k);
            let e = match lines[k] { Seen::Day(t) => { let r = ui.max_rect(); text(ui, pos2(r.left() + 8.0, r.bottom() - 11.0), &day(t), sans(SMALL), l.muted, r.width()); return } Seen::Event(n) => &rows[n] };
            let (r, a) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
            let on = picked == Some(e.e.id);
            if on || a.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
            ui.painter().hline(r.left() + 4.0..=r.right() - 4.0, r.bottom(), Stroke::new(1.0, l.line));
            let y = r.center().y;
            text(ui, pos2(r.left() + 8.0, y), &date_text(e.e.date, "HH:mm"), sans(TEXT), l.muted, 64.0);
            let s = &e.says;
            icon(ui, pos2(r.left() + 93.0, y), s.icon, 18.0, match s.tone { Tone::Bad => l.err, Tone::Warn => l.warn, Tone::Plain => l.muted });
            let end = r.right() - if wide { 168.0 } else { 8.0 };
            let mut j = egui::text::LayoutJob::default();
            let mut put = |t: &str, strong: bool, c| j.append(t, 0.0, egui::TextFormat { font_id: if strong { bold(TEXT) } else { sans(TEXT) }, color: c, ..Default::default() });
            let bad = s.tone == Tone::Bad;
            put(&s.did, bad, if bad { l.err } else { l.text });
            if !s.what.is_empty() { put(" ", false, l.text); put(&s.what, !bad, l.text) }
            if !s.more.is_empty() { put(": ", false, l.text); put(&s.more, false, l.text) }
            if !s.aside.is_empty() { put("   ", false, l.muted); put(&s.aside, false, l.muted) }
            j.wrap = egui::text::TextWrapping::truncate_at_width((end - r.left() - 114.0).max(0.0));
            let g = ui.painter().layout_job(j);
            ui.painter().galley(pos2(r.left() + 114.0, y - g.size().y / 2.0), g, l.text);
            if wide { text(ui, pos2(r.right() - 158.0, y), &who(&e.e), sans(TEXT), l.muted, 150.0); }
            if a.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
            a.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{} {}", s.did, s.what).trim()));
            if a.clicked() { pick = Some((e.e.id, on)) }
        });
        if let Some((id, on)) = pick { self.picked = (!on).then_some(id) }
        self.sight = (first, low + 1);
    }
    fn details(&mut self, ui: &mut Ui, l: &Look, i: &Interp) {
        let (Some(t), Some(r)) = (&self.about, self.rows.iter().find(|r| self.picked == Some(r.e.id))) else { return };
        let (e, s) = (&r.e, &r.says);
        let (mut shut, mut whole, mut go) = (false, false, None);
        ui.horizontal(|ui| {
            let w = ui.available_width() - 40.0;
            ui.allocate_ui(vec2(w, 32.0), |ui| { ui.set_width(w); ui.add(egui::Label::new(RichText::new(format!("{} {}", s.did, s.what).trim()).font(bold(15.0))).wrap()) });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| shut = icon_button(ui, l, icons::X, t!("Закрыть Esc"), false).clicked());
        });
        ui.add_space(12.0);
        ScrollArea::vertical().id_salt(("journal-details", e.id)).auto_shrink(false).show(ui, |ui| {
            if !e.comment.trim().is_empty() {
                Frame::NONE.fill(l.side).stroke(Stroke::new(1.0, l.line)).corner_radius(6.0).inner_margin(10).show(ui, |ui| { ui.set_width(ui.available_width()); ScrollArea::vertical().max_height(320.0).show(ui, |ui| ui.add(egui::Label::new(RichText::new(e.comment.trim()).font(mono(12.5))).wrap().selectable(true))) });
                ui.add_space(4.0);
                if link(ui, l, icons::COPY, t!("Скопировать текст")).clicked() { ui.ctx().copy_text(e.comment.trim().into()); self.note = Some(t!("Скопировано").into()) }
                ui.add_space(4.0);
            }
            let row = |ui: &mut Ui, n: &str, add: &mut dyn FnMut(&mut Ui)| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.allocate_ui(vec2(110.0, 20.0), |ui| { ui.set_width(110.0); ui.label(RichText::new(n).color(l.muted)) });
                    ui.vertical(|ui| add(ui));
                });
                ui.add_space(8.0);
            };
            let plain = |ui: &mut Ui, n: &str, t: &str| row(ui, n, &mut |ui| { ui.add(egui::Label::new(t).wrap().selectable(true)); });
            plain(ui, t!("Когда"), &date_text(e.date, "dd.MM.yyyy HH:mm:ss"));
            plain(ui, t!("Кто"), &who(e));
            plain(ui, t!("Компьютер"), &t!("{computer}, сеанс {n}", computer = e.computer, n = e.session));
            if !t.title.is_empty() && !e.event.starts_with("_$User$_") {
                if t.to.is_some() {
                    row(ui, t!("Объект"), &mut |ui| { ui.spacing_mut().interact_size.y = 20.0; ui.horizontal(|ui| {
                        let w = ui.available_width() - 28.0;
                        let a = ui.allocate_ui(vec2(w, 20.0), |ui| ui.add(egui::Label::new(RichText::new(&t.title).color(l.acc)).wrap().sense(Sense::click()))).inner.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let (r, b) = ui.allocate_exact_size(vec2(18.0, 20.0), Sense::click());
                        icon(ui, r.center(), icons::EXTERNAL_LINK, 16.0, l.acc);
                        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Открыть объект")));
                        if a.clicked() || b.clicked() { go = t.to }
                    }); })
                } else { plain(ui, t!("Объект"), &if t.lost { t!("{name} (удалён или недоступен)", name = t.title) } else { t.title.clone() }) }
            }
            if e.status != Status::None { plain(ui, t!("Транзакция"), match e.status { Status::Committed => t!("Завершена"), Status::RolledBack => t!("Отменена"), _ => t!("Ещё идёт") }) }
            plain(ui, t!("Событие"), Interp::event_title(&e.event));
            if (t.to.is_some() || t.lost) && link(ui, l, icons::HISTORY, t!("Вся история этого объекта")).clicked() { whole = true }
        });
        if whole { (self.thing, self.meta, self.week, self.span, self.faults, self.kind, self.own, self.who) = (Some((e.data.clone(), t.title.clone())), None, false, None, false, None, None, None); self.find.clear(); self.sought.0.clear(); self.begin(i) }
        if go.is_some() { self.go = go }
        if shut { self.picked = None }
    }
}
#[cfg(test)]
impl Log {
    pub fn sentences(&self) -> Vec<String> { self.rows.iter().map(|r| format!("{} {}", r.says.did, r.says.what)).collect() }
    pub fn pick(&mut self, k: usize) { self.picked = Some(self.rows[k].e.id) }
}
/// A list to choose from under a chip.
fn menu(r: &egui::Response, add: impl FnOnce(&mut Ui)) { egui::Popup::menu(r).width(260.0).show(|ui| ScrollArea::vertical().max_height(440.0).show(ui, add)); }
/// Objects that the journal speaks of: full names and titles.
fn things(i: &Interp) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = i.cfg.objects.iter().enumerate().filter(|o| o.1.outer.is_none() && !matches!(o.1.kind, registr::meta::Kind::Enum | registr::meta::Kind::Report | registr::meta::Kind::Processor)).map(|(m, o)| (format!("{}.{}", o.kind.ru(), o.name), registr::ui::title(i, m))).collect();
    v.sort_by_key(|x| x.1.to_lowercase());
    v
}
