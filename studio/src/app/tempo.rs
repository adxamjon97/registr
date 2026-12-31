//! Measuring how fast the code runs: the program is asked through the debugger, what it answers opens in a tab and stands beside lines of modules.
use super::*;
use crate::tempo::{Act, Board, Got, Place, State, Tab, Why};
use registr::profile::Data;

impl App {
    /// So long an answer of a program that has ended is waited for.
    const LAST: Duration = Duration::from_secs(5);

    /// Begins to measure or ends it. Without a program one is started, then it is measured from its very beginning.
    pub(super) fn measure(&mut self) {
        match (self.tempo.state, &self.session) {
            (State::Off, Some(s)) => { s.link.measure(true); self.tempo.state = State::On; self.status = t!("Замер идёт. Сделайте в программе то, что нужно измерить, и нажмите кнопку ещё раз").into() }
            (State::Off, None) => { self.tempo.state = State::Asked; self.run_or_go() }
            (State::Asked, _) => { self.tempo.state = State::Off; self.status = t!("Замер отменён").into() }
            (State::On, Some(s)) => { s.link.measure(false); self.tempo.state = State::Waits; self.status = t!("Замер закончится со следующей строкой кода…").into() }
            _ => {}
        }
    }
    /// In the bar beside the buttons of the debugger.
    pub fn measure_button(&mut self, l: &crate::look::Look, ui: &mut eframe::egui::Ui) {
        let on = matches!(self.tempo.state, State::On | State::Waits);
        if crate::look::icon_button(ui, l, icons::GAUGE, if on { t!("Закончить замер производительности") } else { t!("Начать замер производительности") }, on).clicked() { self.measure() }
    }
    /// A new program is measured from the start when that was asked for.
    pub(super) fn measure_first(&mut self) {
        let Some(s) = self.session.as_ref().filter(|_| self.tempo.state != State::Off) else { return };
        s.link.measure(true);
        (self.tempo.state, self.tempo.kill) = (State::On, false);
        self.status = t!("Замер идёт с начала работы программы").into();
    }
    /// The program is to be stopped: what was measured is taken first. False: there is nothing to wait for.
    pub(super) fn stop_measured(&mut self) -> bool {
        let Some(s) = self.session.as_ref().filter(|_| !self.tempo.kill && matches!(self.tempo.state, State::On | State::Waits)) else { return false };
        if self.tempo.state == State::On { s.link.measure(false) }
        (self.tempo.state, self.tempo.kill) = (State::Waits, true);
        self.status = t!("Жду замер от программы. Ещё раз «Остановить»: закрыть её без замера").into();
        true
    }
    pub(super) fn measured(&mut self, r: Result<Box<Data>, String>) {
        self.tempo.state = State::Off;
        if std::mem::take(&mut self.tempo.kill) { if let Some(s) = &mut self.session { let _ = s.child.kill(); } }
        match r { Ok(d) => { self.status = t!("Готовлю замер…").into(); self.bring(Why::Measured, move || Ok(*d)) } Err(x) => self.status = t!("Замер не получен: {x}", x) }
    }
    /// The program has ended; whether its answer may still be on the way.
    pub(super) fn late(&mut self) -> bool {
        if !matches!(self.tempo.state, State::On | State::Waits) { return false }
        self.ended_at.get_or_insert_with(Instant::now).elapsed() < Self::LAST
    }
    pub(super) fn measured_none(&mut self) {
        self.ended_at = None;
        if matches!(self.tempo.state, State::On | State::Waits) { self.status = t!("{status}. Замер пропал вместе с ней", status = self.status) }
        (self.tempo.state, self.tempo.kill) = (State::Off, false);
    }
    /// Reads and counts in another thread.
    fn bring(&self, why: Why, data: impl FnOnce() -> Result<Data, String> + Send + 'static) {
        let (tx, wake) = (self.tempo.news.0.clone(), self.wake());
        std::thread::spawn(move || { let _ = tx.send(match data() { Ok(d) => Got::Board(Box::new(Board::new(d)), why), Err(x) => Got::Said(x) }); wake() });
    }
    pub(super) fn tempo_look(&mut self) {
        while let Ok(x) = self.tempo.news.1.try_recv() {
            match x {
                Got::Said(t) => self.status = t,
                Got::Board(b, why) => {
                    // it was asked to compare with one that is not here any more
                    let why = if self.tempo.board().is_none() { Why::Opened } else { why };
                    self.tempo.put(*b, why);
                    self.show_tempo();
                    if why != Why::Against { self.status = self.tempo.told() }
                }
            }
        }
    }
    fn show_tempo(&mut self) {
        let from = self.place();
        let at = self.pages.iter().position(|p| matches!(p, Page::Tempo)).unwrap_or_else(|| { self.pages.push(Page::Tempo); self.pages.len() - 1 });
        self.select(at);
        (self.focus, self.reveal) = (None, true);
        self.came(from);
    }
    pub(super) fn on_tempo(&self) -> bool { !self.setting_seen && matches!(self.pages.get(self.cur), Some(Page::Tempo)) }

    pub fn tempo_act(&mut self, a: Act) { match a { Act::Go(p) => self.to_code(&p), Act::Save => self.save_tempo(), Act::Open(why) => self.open_tempo(why) } }
    /// The dialog of the system has its own thread, the window goes on.
    pub(super) fn open_tempo(&mut self, why: Why) { self.bring_file(why, || rfd::FileDialog::new().add_filter(t!("Замер Registr"), &["json"]).pick_file()) }
    fn bring_file(&self, why: Why, ask: impl FnOnce() -> Option<PathBuf> + Send + 'static) {
        let status = self.status.clone();
        self.bring(why, move || ask().map_or(Err(status), |f| Data::load(&f)))
    }
    fn save_tempo(&mut self) {
        let Some(b) = self.tempo.board().cloned() else { return };
        let (tx, wake, status) = (self.tempo.news.0.clone(), self.wake(), self.status.clone());
        let name = format!("{} {}.json", t!("Замер"), b.data.made.replace(':', "-").replace('T', " "));
        std::thread::spawn(move || {
            let d = rfd::FileDialog::new().set_file_name(name).add_filter(t!("Замер Registr"), &["json"]).add_filter(t!("Текст"), &["txt"]).add_filter("LCOV", &["info"]);
            let said = d.save_file().map_or(status, |f| {
                let lcov = f.extension().is_some_and(|e| e == "info");
                let r = if lcov { std::fs::write(&f, b.data.lcov()).map_err(|x| x.to_string()) } else { b.data.save(&f) };
                match r { Ok(()) => t!("Сохранено: {name}", name = f.display()), Err(x) => t!("Не сохранено: {x}", x) }
            });
            let _ = tx.send(Got::Said(said));
            wake();
        });
    }
    fn to_code(&mut self, p: &Place) {
        let Some(f) = self.project.as_ref().and_then(|x| x.file(&p.module)) else { self.status = t!("Модуля «{name}» нет в этой конфигурации", name = p.module); return };
        let method = p.method.to_lowercase();
        let line = if p.line > 0 { p.line as usize } else { self.methods[f].iter().find(|m| m.name.to_lowercase() == method).map_or(1, |m| m.line) };
        self.tempo.beside = true;
        self.go(f, line, 1);
        self.status = if self.numbers().is_some() { t!("У строк: сколько раз и как долго. Красный край: строка не выполнялась. Esc: убрать").into() } else { t!("Модуль изменился после замера: чисел у строк нет").into() };
    }
    /// The measurement whose numbers stand beside the open module, and which part of it: only while the text is the same.
    pub fn numbers(&mut self) -> Option<(Arc<Board>, usize)> {
        if !self.tempo.beside { return None }
        let b = self.tempo.board()?.clone();
        let (f, edits, long) = self.doc().map(|(f, d)| (f, d.text.edits, d.text.lines().iter().map(|l| l.len() + 1).sum::<usize>() - 1))?;
        let key = (f, edits, b.data.made.clone());
        if self.beside.as_ref().is_none_or(|x| x.0 != key) {
            let name = &self.project.as_ref()?.files[f].name;
            let at = b.beside.iter().position(|x| x.module == *name && x.long == long).filter(|k| self.doc().is_some_and(|(_, d)| b.beside[*k].fits(&d.text.text())));
            self.beside = Some((key, at));
        }
        Some((b, self.beside.as_ref()?.1?))
    }
    pub(super) fn switch_numbers(&mut self) {
        self.tempo.beside = !self.tempo.beside;
        self.status = if !self.tempo.beside { t!("Числа замера у строк убраны").into() } else if self.numbers().is_some() { t!("У строк: сколько раз и как долго. Красный край: строка не выполнялась. Esc: убрать").into() } else { t!("Для этого текста нет замера").into() };
        self.focus = Some("code");
    }
    /// Keys of the tab, and Esc that takes the numbers away from the code. Called before other keys.
    pub fn tempo_keys(&mut self) {
        let ctx = self.ctx.clone();
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if !self.on_tempo() {
            let busy = self.doc().is_none() || self.marking.is_some() || !self.complete.rows.is_empty() || eframe::egui::Popup::is_any_open(&ctx);
            if !busy && !self.setting_seen && self.numbers().is_some() && hit(Modifiers::NONE, Key::Escape) { self.tempo.beside = false; self.status.clear() }
            return
        }
        if eframe::egui::Popup::is_any_open(&ctx) { return }
        if hit(CTRL, Key::F) { self.focus = Some("tempo-find") }
        if hit(CTRL, Key::S) { self.save_tempo() }
        if hit(Modifiers::NONE, Key::Escape) { self.tempo.back(); }
        if self.tempo.compares() || self.tempo.tab == Tab::Flame { return }
        const FAR: isize = isize::MAX / 2;
        for (k, by) in [(Key::ArrowDown, 1), (Key::ArrowUp, -1), (Key::PageDown, 10), (Key::PageUp, -10)] { if hit(Modifiers::NONE, k) { self.tempo.step(by) } }
        // these belong to the search while it is typed in
        let typed = ctx.memory(|m| m.focused()) == Some(eframe::egui::Id::unique("tempo-find"));
        if !typed { for (k, by) in [(Key::Home, -FAR), (Key::End, FAR)] { if hit(Modifiers::NONE, k) { self.tempo.step(by) } } }
        // a button that has the focus is pressed by Enter itself
        if (typed || ctx.memory(|m| m.focused().is_none())) && hit(Modifiers::NONE, Key::Enter) { if let Some(p) = self.tempo.chosen() { self.to_code(&p) } }
    }
}
