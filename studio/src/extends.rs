//! Extensions of the configuration in a base: what there is, what each of them changes, adding, saving and removing.
use crate::icons;
use crate::look::{self, Look, ROW, SMALL, TEXT, bold, icon, icon_button, main_button, plain_button, sans, text};
use crate::order::red;
use eframe::egui::{self, Align, Context, Frame, Id, Key, Label, Layout, Margin, Modifiers, Rect, Response, RichText, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use registr::ext::{Extension, Parcel, Proof, Purpose, Trial};
use registr::ext_says::{Change, Seen, counted, trouble};
use registr::interp::Interp;
use registr::tr::tr;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// What threads tell the window.
enum Got { Parcel(Result<Parcel, String>), /** The configuration loads with what is wanted, or not. */ Proved { wish: Wish, proof: Result<Proof, String> }, Seen { of: usize, all: Vec<Seen> }, Saved(Result<String, String>), /** No file was chosen. */ Nothing }
/// What waits until the configuration was read with it. `On`: the number and the name.
enum Wish { Add(Parcel), On { id: String, name: String } }
enum Note { Good(String), Bad(String) }

pub struct Extends {
    all: Vec<Extension>, seen: Vec<Seen>,
    /// The number of the chosen one.
    at: String,
    /// How many people work now, when this user may know it.
    people: Option<usize>, counted: Instant,
    note: Option<Note>,
    /// The one to be removed: its number and name.
    ask: Option<(String, String)>,
    /// A dialog of the system is open, or a file is being read.
    busy: bool,
    /// The configuration is being read with one more extension.
    checks: bool,
    /// Number of the last review: older ones are thrown away.
    review: usize, wanted: bool,
    news: (Sender<Got>, Receiver<Got>),
}

/// Left edges of the columns as parts of the width.
const COLUMNS: [(f32, &str); 6] = words!([(0.0, "Название"), (0.205, "Версия"), (0.28, "Назначение"), (0.43, "Включено"), (0.53, "Безопасный режим"), (0.70, "Что затрагивает")]);
const LINE: f32 = 44.0;

fn purpose(p: Purpose) -> &'static str { match p { Purpose::Patch => t!("Исправление"), Purpose::Customization => t!("Адаптация"), Purpose::AddOn => t!("Дополнение") } }
/// A switch without words; `name` is for those who do not see it.
fn toggle(ui: &mut Ui, l: &Look, at: Rect, on: bool, name: &str) -> Response {
    let mut now = on;
    let place = UiBuilder::new().max_rect(at).layout(Layout::left_to_right(Align::Center));
    // a child of its own: the place of the next row does not move
    let r = look::switch(&mut ui.new_child(place), l, &mut now, "", "");
    let n = name.to_string();
    r.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, now, &n));
    r
}

impl Extends {
    pub fn open(i: &Interp) -> Result<Self, String> {
        let mut x = Self { all: vec![], seen: vec![], at: String::new(), people: None, counted: Instant::now(), note: None, ask: None, busy: false, checks: false, review: 0, wanted: true, news: channel() };
        x.read(i)?;
        x.count(i);
        Ok(x)
    }
    fn read(&mut self, i: &Interp) -> Result<(), String> {
        self.all = i.extensions()?;
        if !self.all.iter().any(|x| x.id == self.at) { self.at = self.all.first().map(|x| x.id.clone()).unwrap_or_default() }
        self.wanted = true;
        Ok(())
    }
    fn count(&mut self, i: &Interp) {
        self.counted = Instant::now();
        // one person may have several windows
        self.people = i.sessions().ok().map(|all| all.into_iter().map(|s| (s.user, s.computer)).collect::<HashSet<_>>().len());
    }
    /// Something in the base was changed, or not.
    fn done(&mut self, i: &Interp, r: Result<Option<String>, String>) {
        self.note = match r { Ok(t) => t.map(Note::Good), Err(x) => Some(Note::Bad(x)) };
        if let Err(x) = self.read(i) { self.note = Some(Note::Bad(x)) }
    }
    fn thread(&mut self, ctx: &Context, work: impl FnOnce() -> Got + Send + 'static) {
        let (tx, ctx) = (self.news.0.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = tx.send(work()); ctx.request_repaint() });
    }
    fn hear(&mut self, ctx: &Context, i: &Interp) {
        while let Ok(x) = self.news.1.try_recv() {
            match x {
                Got::Seen { of, all } => if of == self.review { self.seen = all },
                Got::Nothing => self.busy = false,
                Got::Saved(r) => { self.busy = false; self.note = Some(match r { Ok(f) => Note::Good(t!("Сохранено: {name}", name = f)), Err(x) => Note::Bad(t!("Не сохранено: {x}", x)) }) }
                Got::Parcel(r) => { self.busy = false; match r { Ok(p) => self.wish(ctx, i, Wish::Add(p)), Err(x) => self.done(i, Err(x)) } }
                Got::Proved { wish, proof } => { (self.busy, self.checks) = (false, false); match proof { Ok(p) => self.fulfil(ctx, i, wish, Some(p)), Err(x) => self.done(i, Err(x)) } }
            }
        }
        if std::mem::take(&mut self.wanted) {
            self.review += 1;
            let of = self.review;
            match i.extensions_review() { Ok(r) => self.thread(ctx, move || Got::Seen { of, all: r.run() }), Err(x) => self.note = Some(Note::Bad(x)) }
        }
    }
    fn trial(i: &Interp, w: &Wish) -> Result<Option<Trial>, String> { match w { Wish::Add(p) => i.add_trial(p, ""), Wish::On { id, .. } => i.on_trial(id) } }
    /// Reading a big configuration takes seconds: a thread does it, and what is wanted is done when its answer comes.
    fn wish(&mut self, ctx: &Context, i: &Interp, wish: Wish) {
        match Self::trial(i, &wish) {
            Ok(Some(t)) => { (self.busy, self.checks, self.note) = (true, true, None); self.thread(ctx, move || Got::Proved { wish, proof: t.run() }) }
            Ok(None) => self.fulfil(ctx, i, wish, None),
            Err(x) => self.done(i, Err(x)),
        }
    }
    fn fulfil(&mut self, ctx: &Context, i: &Interp, wish: Wish, proof: Option<Proof>) {
        // somebody has changed the extensions meanwhile: what was proved is not what would be
        if let (Some(p), Ok(Some(t))) = (&proof, Self::trial(i, &wish)) { if !t.is(p) { return self.wish(ctx, i, wish) } }
        match wish {
            Wish::Add(p) => self.add(i, p, proof),
            Wish::On { id, name } => {
                // its safe mode may have been switched meanwhile
                let r = i.extensions().and_then(|all| i.switch_proved(&id, true, all.iter().find(|x| x.id == id).is_none_or(|x| x.safe), proof.as_ref()));
                self.done(i, r.map(|_| Some(t!("Включено: {name}", name))))
            }
        }
    }
    fn add(&mut self, i: &Interp, p: Parcel, proof: Option<Proof>) {
        let r = i.add_proved(&p, "", proof.as_ref()).and_then(|was| {
            let name = p.new.name;
            self.at = i.extensions()?.into_iter().find(|x| x.name.to_lowercase() == name.to_lowercase()).map(|x| x.id).unwrap_or_default();
            Ok(Some(match was { Some(was) => t!("Обновлено: {name}, было {was}, стало {now}", name, was, now = p.new.version), None => t!("Добавлено: {name}", name) }))
        });
        self.done(i, r)
    }
    /// Asks for a file or a folder and reads it.
    fn bring(&mut self, ctx: &Context, folder: bool) {
        self.busy = true;
        self.note = None;
        self.thread(ctx, move || {
            let d = crate::saving::opening();
            let from = if folder { d.pick_folder() } else { d.add_filter(t!("Расширение"), &["cfe", "zip"]).pick_file() };
            from.map_or(Got::Nothing, |f| Got::Parcel(Parcel::read(&f)))
        })
    }
    fn save(&mut self, ctx: &Context, i: &Interp, x: &Extension) {
        let file = match i.extension_file(&x.id) { Ok(f) => f, Err(x) => { self.note = Some(Note::Bad(x)); return } };
        let name = format!("{} {}", x.name, x.version).trim().replace(['/', '\\', ':'], "-");
        self.busy = true;
        self.thread(ctx, move || {
            let Some(to) = crate::saving::dialog().set_file_name(format!("{name}.zip")).add_filter("ZIP, XML", &["zip"]).save_file() else { return Got::Nothing };
            Got::Saved(file().and_then(|d| std::fs::write(&to, d).map_err(|x| x.to_string())).map(|_| to.display().to_string()))
        })
    }
    fn chosen(&self) -> Option<&Extension> { self.all.iter().find(|x| x.id == self.at) }
    fn remove(&mut self) { self.ask = self.chosen().map(|x| (x.id.clone(), x.name.clone())) }
    fn step(&mut self, by: isize) {
        let now = self.all.iter().position(|x| x.id == self.at).unwrap_or(0);
        if let Some(x) = self.all.get(now.saturating_add_signed(by)) { self.at = x.id.clone() }
    }

    /// True: the window is closed.
    pub fn draw(&mut self, l: &Look, ctx: &Context, i: &Interp) -> bool {
        self.hear(ctx, i);
        if self.counted.elapsed() > Duration::from_secs(5) { self.count(i) }
        ctx.request_repaint_after(Duration::from_secs(5));
        if self.ask.is_none() && ctx.memory(|m| m.focused().is_none()) {
            let hit = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            if hit(Key::ArrowDown) { self.step(1) }
            if hit(Key::ArrowUp) { self.step(-1) }
            if hit(Key::Delete) { self.remove() }
            if hit(Key::Insert) && !self.busy { self.bring(ctx, false) }
        }

        let screen = ctx.content_rect();
        let mut close = false;
        let frame = Frame::popup(&ctx.global_style()).inner_margin(0).corner_radius(10).fill(l.bg);
        let m = egui::Modal::new(Id::unique("extends")).frame(frame).show(ctx, |ui| {
            ui.set_width(820.0f32.min(screen.width() - 32.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            Frame::NONE.inner_margin(Margin { left: 20, right: 8, top: 8, bottom: 8 }).show(ui, |ui| ui.horizontal(|ui| {
                ui.label(RichText::new(t!("Расширения")).font(bold(16.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| close = icon_button(ui, l, icons::X, t!("Закрыть Esc"), false).clicked());
            }));
            let room = screen.height() - 48.0 - 57.0 - 60.0;
            Frame::NONE.inner_margin(Margin { left: 20, right: 20, top: 8, bottom: 16 }).show(ui, |ui| self.body(l, ui, i, room));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            look::rule(ui, r, l);
            Frame::NONE.inner_margin(Margin::symmetric(20, 12)).show(ui, |ui| ui.with_layout(Layout::right_to_left(Align::Min), |ui| close |= plain_button(ui, l, "", t!("Закрыть"), "Esc").clicked()));
        });
        if self.ask.is_some() { self.question(l, ctx, i); return false }
        close || m.should_close()
    }
    fn body(&mut self, l: &Look, ui: &mut Ui, i: &Interp, room: f32) {
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.busy, |ui| {
                let b = main_button(ui, l, icons::PLUS, t!("Добавить из файла"), "Ins");
                egui::Popup::menu(&b).width(260.0).show(|ui| {
                    if look::line(ui, l, look::Line { icon: icons::PUZZLE, label: t!("Файл .cfe или .zip"), ..Default::default() }).clicked() { self.bring(ui.ctx(), false) }
                    if look::line(ui, l, look::Line { icon: icons::FOLDER_OPEN, label: t!("Папка с выгрузкой в XML"), ..Default::default() }).clicked() { self.bring(ui.ctx(), true) }
                });
            });
            let (t, ink) = match &self.note { _ if self.checks => (t!("Проверяю, загружается ли конфигурация…"), l.muted), _ if self.busy => (t!("Жду файл…"), l.muted), Some(Note::Good(t)) => (&**t, l.acc), Some(Note::Bad(t)) => (&**t, l.err), None => (t!("файл .cfe или папка XML"), l.muted) };
            ui.add(Label::new(RichText::new(t).size(SMALL).color(ink)).wrap());
        });
        ui.add_space(4.0);
        if self.all.is_empty() { ui.add_space(12.0); ui.label(RichText::new(t!("Расширений пока нет")).color(l.muted)); ui.add_space(12.0); return }

        self.head(l, ui);
        let most = (room * 0.5).max(2.0 * LINE);
        ScrollArea::vertical().id_salt("extends-list").max_height(most).auto_shrink([false, true]).show(ui, |ui| for x in self.all.clone() { self.row(l, ui, i, &x) });
        let rest = room - 32.0 - ROW - most.min(LINE * self.all.len() as f32) - 32.0;
        self.details(l, ui, rest.max(80.0));

        ui.add_space(4.0);
        let when = t!("Изменения заработают при следующем входе");
        let warning = match self.people { Some(n) if n > 0 => t!("{when}: сейчас работает {n} {n|человек|человека|человек}", when, n), _ => when.into() };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        icon(ui, pos2(r.left() + 8.0, r.center().y), icons::TRIANGLE_ALERT, 16.0, l.warn);
        text(ui, pos2(r.left() + 24.0, r.center().y), &warning, sans(SMALL), l.warn, r.width() - 24.0);
    }
    fn head(&self, l: &Look, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let next = |n: usize| COLUMNS.get(n + 1).map_or(0.93, |c| c.0);
        for (n, (at, t)) in COLUMNS.iter().enumerate() { text(ui, pos2(r.left() + at * r.width() + 10.0, r.center().y), tr(t), sans(SMALL), l.muted, (next(n) - at) * r.width() - 12.0); }
    }
    fn row(&mut self, l: &Look, ui: &mut Ui, i: &Interp, x: &Extension) {
        let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click());
        let on = self.at == x.id;
        if on || e.hovered() { ui.painter().rect_filled(r, 0.0, if on { l.sel } else { l.hover }); }
        look::rule(ui, r, l);
        look::focus(ui, &e, l);
        if on && e.has_focus() { e.scroll_to_me(None) }
        let left = |n: usize| r.left() + COLUMNS[n].0 * r.width() + 10.0;
        let wide = |n: usize| (COLUMNS.get(n + 1).map_or(0.93, |c| c.0) - COLUMNS[n].0) * r.width() - 14.0;
        let y = r.center().y;
        icon(ui, pos2(left(0) + 8.0, y), icons::PUZZLE, 16.0, l.muted);
        text(ui, pos2(left(0) + 24.0, y), &x.name, sans(TEXT), l.text, wide(0) - 24.0);
        text(ui, pos2(left(1), y), &x.version, sans(TEXT), l.text, wide(1));
        text(ui, pos2(left(2), y), purpose(x.purpose), sans(TEXT), l.text, wide(2));
        let touches = match self.seen.iter().find(|s| s.id == x.id).map(|s| &s.changes) { None => "…".into(), Some(Err(_)) => t!("не читается").into(), Some(Ok(v)) if v.is_empty() => t!("ничего").into(), Some(Ok(v)) => counted(v) };
        text(ui, pos2(left(5), y), &touches, sans(TEXT), l.muted, wide(5));

        let cell = |n: usize| Rect::from_min_size(pos2(left(n) - 10.0, r.top()), vec2(50.0, LINE));
        let active = toggle(ui, l, cell(3), x.active, &format!("{}: {}", t!("Включено"), x.name));
        let safe = toggle(ui, l, cell(4), x.safe, &format!("{}: {}", t!("Безопасный режим"), x.name)).on_hover_text(t!("Код расширения не открывает файлы, адреса и программы и не включает привилегированный режим"));
        if active.clicked() && !x.active {
            if !self.busy { self.wish(ui.ctx(), i, Wish::On { id: x.id.clone(), name: x.name.clone() }) }
        } else if active.clicked() || safe.clicked() {
            let r = i.switch_extension(&x.id, x.active != active.clicked(), x.safe != safe.clicked()).map(|_| None);
            self.done(i, r)
        }
        let end = Rect::from_min_size(pos2(r.right() - 40.0, y - 16.0), vec2(32.0, 32.0));
        let save = icon_button(&mut ui.new_child(UiBuilder::new().max_rect(end)), l, icons::UPLOAD, t!("Сохранить в файл: ZIP с выгрузкой в XML"), false);
        if save.clicked() && !self.busy { self.save(ui.ctx(), i, x) }

        let full = [x.name.clone(), x.synonym.clone(), if x.link.is_empty() { String::new() } else { t!("Читается из папки {path}", path = x.link) }, touches].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
        let (n, sel) = (x.name.clone(), on);
        e.widget_info(move || egui::WidgetInfo::selected(egui::Role::Button, true, sel, &n));
        if e.on_hover_text(full).clicked() { self.at = x.id.clone() }
    }
    /// What the chosen one changes.
    fn details(&mut self, l: &Look, ui: &mut Ui, room: f32) {
        let Some(x) = self.chosen().cloned() else { return };
        ui.add_space(12.0);
        let mut remove = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(t!("Что меняет {name}", name = x.name)).size(SMALL).color(l.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| remove = icon_button(ui, l, icons::TRASH_2, t!("Удалить расширение Del"), false).clicked());
        });
        if remove { self.remove() }

        let Some(seen) = self.seen.iter().find(|s| s.id == x.id) else { ui.label(RichText::new(t!("Читаю…")).color(l.muted)); return };
        let line = |ui: &mut Ui| { let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover()); look::rule(ui, r, l); (r, e) };
        ScrollArea::vertical().id_salt(("extends-changes", &x.id)).max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            match &seen.changes {
                Err(x) => { ui.add(Label::new(RichText::new(x).color(l.err)).wrap()); }
                Ok(v) if v.is_empty() => { let (r, _) = line(ui); text(ui, r.left_center(), t!("Ничего: расширение пустое"), sans(TEXT), l.muted, r.width()); }
                Ok(v) => v.iter().for_each(|c| { let at = line(ui); told(l, ui, c, at) }),
            }
            for n in &seen.notes {
                let (r, e) = line(ui);
                icon(ui, pos2(r.left() + 8.0, r.center().y), icons::CIRCLE_ALERT, 16.0, l.err);
                let t = t!("Не применяется: {what}", what = trouble(n));
                text(ui, pos2(r.left() + 24.0, r.center().y), &t, sans(TEXT), l.text, r.width() - 24.0);
                look::named(e, egui::Role::Label, &t).on_hover_text(&t);
            }
        });
    }
    fn question(&mut self, l: &Look, ctx: &Context, i: &Interp) {
        let Some((id, name)) = self.ask.clone() else { return };
        let (mut yes, mut no) = (false, false);
        let m = egui::Modal::new(Id::unique("extends-ask")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(t!("Удалить расширение «{name}»?", name)).font(bold(18.0)));
            ui.add_space(8.0);
            ui.add(Label::new(RichText::new(t!("Со следующего входа его изменений не будет. Данные, которые с ним ввели, останутся в базе и вернутся, если добавить его снова. Чтобы только остановить его, выключите его.")).color(l.muted)).wrap());
            ui.add_space(20.0);
            // Enter does not do what cannot be undone
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { yes = main_button(ui, &red(l), icons::TRASH_2, t!("Удалить"), "").clicked(); no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked() });
        });
        if yes { let r = i.remove_extension(&id).map(|_| Some(t!("Удалено: {name}", name))); self.done(i, r) }
        if yes || no || m.should_close() { self.ask = None; ctx.request_repaint() }
    }
}
/// One object: its kind, its name and what is done to it.
fn told(l: &Look, ui: &mut Ui, c: &Change, (r, e): (Rect, Response)) {
    let (title, words) = (c.title(), c.words());
    let mut x = r.left();
    for (t, font, ink) in [(&title, sans(TEXT), l.text), (&c.name, bold(TEXT), l.text), (&words, sans(TEXT), l.muted)] {
        if !t.is_empty() { x += text(ui, pos2(x, r.center().y), t, font, ink, r.right() - x) + 8.0 }
    }
    let full = format!("{title} {}: {words}", c.name);
    look::named(e, egui::Role::Label, &full).on_hover_text(full);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, RawInput};
    use std::path::PathBuf;

    const NS: &str = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" version="2.18""#;
    fn extension(at: &std::path::Path, name: &str) -> PathBuf {
        let d = at.join(name);
        std::fs::create_dir_all(d.join("CommonModules/Касса/Ext")).unwrap();
        std::fs::write(d.join("Configuration.xml"), format!("<MetaDataObject {NS}><Configuration><Properties><Name>{name}</Name><ConfigurationExtensionPurpose>Patch</ConfigurationExtensionPurpose><Version>1.0</Version></Properties></Configuration></MetaDataObject>")).unwrap();
        std::fs::write(d.join("CommonModules/Касса.xml"), format!("<MetaDataObject {NS}><CommonModule><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Касса</Name></Properties></CommonModule></MetaDataObject>")).unwrap();
        std::fs::write(d.join("CommonModules/Касса/Ext/Module.bsl"), "&После(\"Закрыть\")\nПроцедура А()\nКонецПроцедуры\n").unwrap();
        d
    }
    /// One frame; true: the window is closed.
    fn frame(x: &mut Extends, ctx: &Context, i: &Interp, events: Vec<Event>) -> bool {
        let mut closed = false;
        let _ = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, ..Default::default() }, |ui| { let ctx = ui.ctx().clone(); if look::ready(&ctx, false) { closed |= x.draw(&look::LIGHT, &ctx, i) } });
        closed
    }
    /// Frames until nothing is read in a thread.
    fn settled(x: &mut Extends, ctx: &Context, i: &Interp) {
        let t = Instant::now();
        frame(x, ctx, i, vec![]);
        while x.busy { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(5)); frame(x, ctx, i, vec![]); }
    }
    fn key(k: Key) -> Vec<Event> { vec![Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }] }

    #[test]
    fn extensions_are_added_seen_and_removed_after_a_question() {
        let at = std::env::temp_dir().join(format!("registr-extends-{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        let i = Interp::open(std::path::Path::new("../tests/cfg"), &at.join("base.db").to_string_lossy()).unwrap();
        let ctx = Context::default();
        let mut x = Extends::open(&i).unwrap();
        for _ in 0..2 { assert!(!frame(&mut x, &ctx, &i, vec![])) }

        for n in ["Первое", "Второе"] {
            x.news.0.send(Got::Parcel(Parcel::read(&extension(&at, n)))).unwrap();
            settled(&mut x, &ctx, &i);
        }
        assert_eq!((x.all.len(), x.chosen().unwrap().name.as_str()), (2, "Второе"));
        let t = Instant::now();
        while x.seen.len() < 2 { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(20)); frame(&mut x, &ctx, &i, vec![]); }
        let seen = x.seen.iter().find(|s| s.id == x.at).unwrap();
        assert_eq!(seen.changes.as_ref().unwrap()[0].name, "Касса");
        assert_eq!(seen.notes.len(), 1);

        // a file that cannot be read is said and changes nothing
        x.news.0.send(Got::Parcel(Err("не то".into()))).unwrap();
        frame(&mut x, &ctx, &i, vec![]);
        assert!(matches!(&x.note, Some(Note::Bad(t)) if t == "не то") && x.all.len() == 2);

        // one the configuration does not load with is read in a thread, refused with the reason and kept nowhere
        let bad = extension(&at, "Плохое");
        std::fs::create_dir_all(bad.join("Reports")).unwrap();
        std::fs::write(bad.join("Reports/Свой.xml"), format!("<MetaDataObject {NS}><Report><Properties><Name>Свой</Name></Properties></Report></MetaDataObject>")).unwrap();
        x.news.0.send(Got::Parcel(Parcel::read(&bad))).unwrap();
        frame(&mut x, &ctx, &i, vec![]);
        assert!(x.busy && x.checks && x.all.len() == 2);
        settled(&mut x, &ctx, &i);
        assert!(matches!(&x.note, Some(Note::Bad(t)) if t.contains("Плохое") && t.contains("нет Report с uuid и именем")), "{:?}", x.all);
        assert_eq!(i.extensions().unwrap().len(), 2);

        // turned on after a proof; what was changed meanwhile is proved again
        let (one, two) = (x.all[0].clone(), x.all[1].clone());
        i.switch_extension(&one.id, false, false).unwrap();
        x.wish(&ctx, &i, Wish::On { id: one.id.clone(), name: one.name.clone() });
        i.switch_extension(&two.id, false, true).unwrap();
        settled(&mut x, &ctx, &i);
        let now = i.extensions().unwrap();
        assert_eq!(now.iter().map(|x| (x.active, x.safe)).collect::<Vec<_>>(), [(true, false), (false, true)]);
        assert!(matches!(&x.note, Some(Note::Good(_))));

        // Del asks and names it, Esc leaves it and the window
        frame(&mut x, &ctx, &i, key(Key::Delete));
        assert_eq!(x.ask.as_ref().unwrap().1, "Второе");
        // the question is on top from the frame after the one it came in
        frame(&mut x, &ctx, &i, vec![]);
        assert!(!frame(&mut x, &ctx, &i, key(Key::Escape)));
        assert!(x.ask.is_none() && x.all.len() == 2);
        frame(&mut x, &ctx, &i, vec![]);
        assert!(frame(&mut x, &ctx, &i, key(Key::Escape)));
        drop(i);
        let _ = std::fs::remove_dir_all(&at);
    }
}
