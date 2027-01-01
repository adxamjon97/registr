//! Plugins among the other commands: they are chosen in the palette or by keys, work in a program of their own, and what they give comes back as one step of the history.
use super::*;
use crate::card::card;
use crate::look::{Look, SMALL, main_button, plain_button};
use crate::plugins::{BUNDLED, Store};
use crate::plugins_page::{Asks, PluginsPage};
use eframe::egui::{Context, RichText};
use registr::plugin::{self, About, Answer, Desk, Rights, When};

/// How long a plugin may work.
const PATIENCE: Duration = Duration::from_secs(30);

/// A plugin that is to be installed: the person sees what it asks for.
pub struct Consent { pub file: String, pub code: String, pub about: About }
/// What a plugin has given. `was`: the text it has seen.
pub struct Done { name: String, file: Option<usize>, was: String, got: Result<Answer, String> }

pub struct Plugins { pub store: Store, pub consent: Option<Consent>, news: (Sender<Done>, Receiver<Done>), /** Errors of the last check, so that the same ones are not told twice. */ seen: Option<Vec<(String, usize, String)>>, /** How many work now. */ busy: usize }
impl Default for Plugins { fn default() -> Self { Self { store: Store::default(), consent: None, news: channel(), seen: None, busy: 0 } } }

/// `Ctrl+Alt+S`
fn keys_of(text: &str) -> Option<(Modifiers, Key)> {
    let mut modifiers = Modifiers::NONE;
    let mut key = None;
    for word in text.split('+').map(str::trim).filter(|word| !word.is_empty()) {
        match word.to_lowercase().as_str() {
            "ctrl" | "cmd" => modifiers = modifiers | Modifiers::COMMAND,
            "alt" => modifiers = modifiers | Modifiers::ALT,
            "shift" => modifiers = modifiers | Modifiers::SHIFT,
            _ => key = Some(Key::from_name(&word.to_uppercase()).or_else(|| Key::from_name(word))?),
        }
    }
    // a letter alone is for typing
    key.filter(|_| modifiers.command || modifiers.alt).map(|key| (modifiers, key))
}

impl App {
    pub(super) fn go_plugins(&mut self) {
        self.plugins.store.renew();
        let from = self.place();
        let at = self.pages.iter().position(|page| matches!(page, Page::Plugins(_))).unwrap_or_else(|| { self.pages.push(Page::Plugins(Box::default())); self.pages.len() - 1 });
        self.select(at);
        self.focus = None;
        self.came(from);
    }
    pub fn on_plugins(&self) -> bool { !self.setting_seen && matches!(self.pages.get(self.cur), Some(Page::Plugins(_))) }
    fn plugins_open(&mut self) -> Option<&mut PluginsPage> { self.pages.iter_mut().find_map(|page| if let Page::Plugins(page) = page { Some(&mut **page) } else { None }) }

    pub fn plugins_page(&mut self, look: &Look, ui: &mut eframe::egui::Ui) {
        let Some(Page::Plugins(page)) = self.pages.get_mut(self.cur) else { return };
        for ask in page.show(ui, look, &self.plugins.store) {
            match ask {
                Asks::File => self.pick_plugin(),
                Asks::New => self.new_plugin(),
                Asks::Install(file) => if let Some((file, code)) = BUNDLED.iter().find(|own| own.0 == file) { self.ask_plugin(file, code) },
                Asks::Agree(file) => if let Some(code) = self.plugins.store.at(&file).map(|own| own.code.clone()) { self.ask_plugin(&file, &code) },
                Asks::Switch(file, is_on) => { let done = self.plugins.store.switch(&file, is_on); self.told(done) }
                Asks::Fill(file, settings) => { let done = self.plugins.store.fill(&file, settings); if done.is_ok() { self.status = t!("Настройки плагина сохранены").into() } self.told(done) }
                Asks::Remove(file) => { let done = self.plugins.store.remove(&file); if let Some(page) = self.plugins_open() { page.close() } self.told(done) }
                Asks::Save => { let _ = self.save_plugin(self.cur); }
            }
        }
    }
    /// After a change of the store: colours of a theme, or what has gone wrong.
    fn told(&mut self, done: Result<(), String>) { if let Err(why) = done.and_then(|()| self.plugins.store.dress()) { self.status = why } }

    /// A plugin that asks for nothing is installed at once.
    fn ask_plugin(&mut self, file: &str, code: &str) {
        match plugin::about(code) {
            Err(why) => self.status = t!("Плагин не установлен: {why}", why),
            Ok(about) if about.rights.is_empty() => self.put_plugin(file, code, Rights::default()),
            Ok(about) => self.plugins.consent = Some(Consent { file: file.into(), code: code.into(), about }),
        }
    }
    fn put_plugin(&mut self, file: &str, code: &str, given: Rights) {
        let done = self.plugins.store.install(file, code, given);
        if done.is_ok() {
            let name = self.plugins.store.at(file).map(|own| own.name().to_string()).unwrap_or_default();
            self.status = t!("Плагин «{name}» установлен", name);
            if let Some(page) = self.plugins_open() { page.open(file, code, true) }
        }
        self.told(done);
    }
    fn pick_plugin(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter(t!("Плагин"), &["bsl"]).pick_file() else { return };
        self.take_plugin(&path);
    }
    pub fn take_plugin(&mut self, path: &Path) {
        let code = match std::fs::read_to_string(path) { Ok(code) => code, Err(why) => { self.status = format!("{}: {why}", path.display()); return } };
        let stem: String = path.file_stem().map(|stem| stem.to_string_lossy().chars().filter(|letter| letter.is_alphanumeric() || matches!(letter, '-' | '_')).collect()).unwrap_or_default();
        let file = self.plugins.store.free_name(if stem.is_empty() { "plugin" } else { &stem });
        self.ask_plugin(&file, &code);
    }
    /// A new plugin begins as the simplest of ours; its author agrees to what it does by making it.
    fn new_plugin(&mut self) {
        let file = self.plugins.store.free_name("plugin");
        let code = BUNDLED[0].1.lines().map(|line| if line.starts_with("// Плагин:") { format!("// Плагин: {}", t!("Мой плагин")) } else if line.starts_with("// Описание:") { format!("// Описание: {}", t!("Ставит дату и имя автора над методом")) } else if line.starts_with("// Клавиши:") { "// Клавиши: Ctrl+Alt+1".into() } else { line.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
        self.put_plugin(&file, &code, Rights { reads: true, changes: true, ..Rights::default() });
    }
    /// `None`: the page is not that of plugins.
    pub(super) fn save_plugin(&mut self, at: usize) -> Option<bool> {
        let Some(Page::Plugins(page)) = self.pages.get_mut(at) else { return None };
        let Some((file, code)) = page.unsaved() else { return Some(true) };
        if let Err(why) = self.plugins.store.write(&file, &code) { self.status = t!("Не сохранено: {x}", x = why); return Some(false) }
        page.kept();
        let own = self.plugins.store.at(&file).cloned();
        match own {
            Some(own) if own.wants_more() => self.ask_plugin(&file, &code),
            Some(own) => self.status = own.about.map_or_else(|why| why, |about| t!("Сохранено: {name}", name = about.name)),
            None => {}
        }
        let done = self.plugins.store.dress();
        self.told(done);
        Some(true)
    }

    /// What a plugin asks for; true: the question is on the screen.
    pub fn plugin_window(&mut self, look: &Look, ctx: &Context) -> bool {
        let Some(asked) = &self.plugins.consent else { return false };
        let (mut is_given, mut is_left) = (false, false);
        let wishes = crate::plugins_page::wishes(&asked.about.rights);
        let is_closed = card(ctx, look, "plugin-consent", &t!("Разрешить плагину «{name}»?", name = asked.about.name), 480.0, |ui| {
            for (icon, text) in &wishes {
                ui.horizontal(|ui| {
                    let (place, _) = ui.allocate_exact_size(eframe::egui::vec2(24.0, 28.0), eframe::egui::Sense::hover());
                    crate::look::icon(ui, place.center(), icon, 17.0, look.acc);
                    ui.add(eframe::egui::Label::new(text).wrap());
                });
            }
            ui.add_space(8.0);
            ui.label(RichText::new(t!("Больше ничего он сделать не сможет: файлы, программы и другие сайты для него закрыты")).size(SMALL).color(look.muted));
        }, |ui| {
            is_given = main_button(ui, look, icons::CHECK, t!("Разрешить"), "Enter").clicked() || ui.input(|input| input.key_pressed(Key::Enter));
            is_left = plain_button(ui, look, "", t!("Отмена"), "Esc").clicked();
        });
        if is_given {
            if let Some(Consent { file, code, about }) = self.plugins.consent.take() { self.put_plugin(&file, &code, about.rights) }
        } else if is_closed || is_left { self.plugins.consent = None }
        true
    }

    // ---- at work ----

    /// Plugins of the palette: the number in the store, the icon, the name, the keys.
    pub fn plugin_commands(&self) -> Vec<(usize, &'static str, String, String)> {
        let ready = self.plugins.store.all.iter().enumerate().filter(|(_, own)| self.doc().is_some() && own.answers(When::Pressed));
        ready.filter_map(|(index, own)| own.about.as_ref().ok().map(|about| (index, crate::plugins::icon(&about.icon), about.name.clone(), about.keys.clone()))).collect()
    }
    pub fn plugin_keys(&mut self, ctx: &Context) {
        for (index, _, _, keys) in self.plugin_commands() {
            // a command of the editor keeps its keys
            let own = keys_of(&keys).filter(|own| !COMMANDS.iter().any(|command| command.3 == Some(*own)));
            if let Some((modifiers, key)) = own { if ctx.input_mut(|input| input.consume_key(modifiers, key)) { self.press_plugin(index) } }
        }
    }
    pub fn press_plugin(&mut self, index: usize) {
        let (Some(own), Some(project), Some((file, doc))) = (self.plugins.store.all.get(index), self.project.clone(), self.doc()) else { return };
        let text = doc.text.text();
        let rights = own.given.clone();
        let line = doc.text.caret.0;
        let letters = |place: (usize, usize)| (place.0, doc.text.lines().get(place.0).and_then(|line| line.get(..place.1)).map_or(0, |part| part.chars().count()));
        let mut desk = Desk { author: self.plugin_author(), settings: own.settings.clone(), ..Desk::default() };
        // the program of the plugin does not even get what it may not see
        if rights.reads || rights.changes {
            desk.module = project.files[file].name.clone();
            desk.caret = letters(doc.text.caret);
            desk.selection = doc.text.selection().map(|(from, till)| (letters(from), letters(till)));
            desk.method = bsl::methods(&text).into_iter().find(|method| method.line <= line + 1 && line < method.end).map(|method| (method.name, method.line - 1));
            desk.text = text.clone();
        }
        self.start_plugin(index, When::Pressed, desk, Some(file), text);
    }
    fn plugin_author(&self) -> String {
        let from_git = self.project.as_ref().and_then(|project| crate::git::author(&project.source.path));
        from_git.or_else(|| ["USER", "USERNAME"].iter().find_map(|name| std::env::var(name).ok()).filter(|name| !name.is_empty())).unwrap_or_default()
    }
    fn start_plugin(&mut self, index: usize, when: When, mut desk: Desk, file: Option<usize>, was: String) {
        let (Some(own), Some(project)) = (self.plugins.store.all.get(index).cloned(), self.project.clone()) else { return };
        let (texts, sender, wake) = (self.texts(), self.plugins.news.0.clone(), self.wake());
        self.plugins.busy += 1;
        self.status = t!("Плагин «{name}» работает…", name = own.name());
        std::thread::spawn(move || {
            if own.given.config { desk.modules = project.files.iter().enumerate().filter_map(|(file, about)| Some((about.name.clone(), texts.get(&file).cloned().or_else(|| Disk::read(&about.path).ok().map(|disk| disk.text))?))).collect() }
            let got = work(&own.code, when, desk, &own.given);
            let _ = sender.send(Done { name: own.name().into(), file, was, got });
            wake();
        });
    }
    /// The check of the whole configuration has ended: plugins hear of errors that were not there before.
    pub(super) fn plugins_after_check(&mut self) {
        let Some(project) = self.project.clone() else { return };
        let now: Vec<(String, usize, String)> = self.problems.iter().enumerate().flat_map(|(file, all)| { let name = &project.files[file].name; all.iter().filter(|own| !own.warn).map(move |own| (name.clone(), own.line, own.text.clone())) }).collect();
        // what was there at the opening is not news
        let Some(was) = self.plugins.seen.replace(now.clone()) else { return };
        let is_known = |one: &(String, usize, String)| was.iter().any(|own| own.0 == one.0 && own.2 == one.2);
        let new: Vec<_> = now.into_iter().filter(|one| !is_known(one)).collect();
        if new.is_empty() { return }
        for index in 0..self.plugins.store.all.len() {
            let own = &self.plugins.store.all[index];
            if !own.answers(When::Checked) { continue }
            let problems = if own.given.reads { new.clone() } else { vec![] };
            let desk = Desk { author: self.plugin_author(), settings: own.settings.clone(), problems, ..Desk::default() };
            self.start_plugin(index, When::Checked, desk, None, String::new());
        }
    }
    /// Another configuration: its errors are not news either.
    pub(super) fn forget_checks(&mut self) { self.plugins.seen = None }

    pub fn hear_plugins(&mut self) {
        while let Ok(done) = self.plugins.news.1.try_recv() {
            self.plugins.busy -= 1;
            self.take_answer(done);
        }
    }
    fn take_answer(&mut self, done: Done) {
        let Done { name, file, was, got } = done;
        let answer = match got { Ok(answer) => answer, Err(why) => { self.status = format!("{name}: {why}"); return } };
        if let Some(why) = answer.fault { self.status = format!("{name}: {why}"); return }

        self.status = answer.said.last().map_or_else(|| t!("Плагин «{name}» готов", name), |said| format!("{name}: {said}"));
        for said in answer.said.iter().rev().skip(1).rev() { self.print(format!("{name}: {said}")) }
        let Some(file) = file else { return };
        if let Some(new) = answer.text { if !self.take_text(file, &was, &new, answer.line) { self.status = t!("Модуль изменился, пока плагин «{name}» работал: его правка не принята", name) } }
        if answer.notes.is_empty() { return }
        self.usages = answer.notes.into_iter().map(|(line, text)| Hit { file, line, col: 1, text }).collect();
        (self.usages_of, self.are_remarks, self.bottom) = (name, true, Some(Bottom::Usages));
    }
    /// Only lines that differ are touched, as one step of the history. False: the text is no longer the one the plugin saw.
    fn take_text(&mut self, file: usize, was: &str, new: &str, line: usize) -> bool {
        let Some(at) = self.pages.iter().position(|page| matches!(page, Page::Module(own, _) if *own == file)) else { return false };
        let Some(Page::Module(_, doc)) = self.pages.get_mut(at) else { return false };
        if doc.text.text() != was { return false }
        let (old, new): (Vec<&str>, Vec<&str>) = (was.split('\n').collect(), new.split('\n').collect());
        let head = old.iter().zip(&new).take_while(|(one, two)| one == two).count();
        let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(one, two)| one == two).count();
        if head == old.len() && head == new.len() { return true }

        let end = old.len() - tail;
        let part = new[head..new.len() - tail].join("\n");
        if part.is_empty() && new.len() - tail > head {
            // one empty line is not the same as no line
            if end > head { doc.text.put((head, 0), (end - 1, old[end - 1].len()), "") } else { doc.text.put((head, 0), (head, 0), "\n") }
        } else { doc.text.put_lines(head, end, &part) }
        (doc.dirty, doc.lines, doc.touched) = (!doc.text.is(doc.kept()), doc.text.lines().len() - 1, Instant::now());
        doc.text.go(line + 1, 1);
        doc.text.act(Do::End, false);
        self.check(at);
        true
    }
}
/// In a program of its own, which can be stopped.
#[cfg(not(test))]
fn work(code: &str, when: When, desk: Desk, given: &Rights) -> Result<Answer, String> {
    let own = std::env::current_exe().map_err(|why| why.to_string())?;
    plugin::ask(&own, &plugin::order(code, when, &desk, given), PATIENCE)
}
/// The program of the tests is not the editor.
#[cfg(test)]
fn work(code: &str, when: When, desk: Desk, given: &Rights) -> Result<Answer, String> {
    let _ = PATIENCE;
    let mut answer = vec![];
    plugin::answer(plugin::order(code, when, &desk, given).as_slice(), &mut answer)?;
    plugin::answered(&answer)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand_of};
    use super::*;

    fn opened(name: &str) -> (Stand, usize) {
        let mut stand = stand_of(name, "../examples/savdo");
        stand.app.plugins.store = Store::of(&stand.dir.join("plugins"));
        let file = stand.app.project.as_ref().unwrap().file("Документ.Реализация.ObjectModule").unwrap();
        stand.app.go(file, 0, 0);
        stand.turn();
        (stand, file)
    }
    fn installed(stand: &mut Stand, file: &str) {
        let code = BUNDLED.iter().find(|own| own.0 == file).unwrap().1;
        stand.app.ask_plugin(file, code);
        if stand.app.plugins.consent.is_some() { stand.turn(); stand.press(Key::Enter) }
        assert!(stand.app.plugins.store.at(file).is_some_and(|own| own.works()), "{}", stand.app.status);
    }

    #[test]
    fn keys_are_read_as_people_write_them() {
        assert_eq!(keys_of("Ctrl+Alt+S"), Some((Modifiers::COMMAND | Modifiers::ALT, Key::S)));
        assert_eq!(keys_of("Ctrl+Shift+F5"), Some((Modifiers::COMMAND | Modifiers::SHIFT, Key::F5)));
        assert_eq!((keys_of("S"), keys_of(""), keys_of("Ctrl+Нет")), (None, None, None), "a letter alone is for typing");
    }
    #[test]
    fn a_plugin_works_only_after_the_word_of_the_person() {
        let (mut stand, _) = opened("plugin-consent");
        stand.app.ask_plugin("signature.bsl", BUNDLED[0].1);
        stand.turn();
        stand.press(Key::Escape);
        assert!(stand.app.plugins.consent.is_none() && stand.app.plugins.store.all.is_empty(), "nothing is installed without the word");
        installed(&mut stand, "signature.bsl");

        let was = stand.code();
        let line = was.lines().position(|line| line.starts_with("Процедура ")).unwrap();
        let (file, _) = stand.app.doc().unwrap();
        stand.app.go(file, line + 2, 1);
        stand.turn();
        stand.key(Modifiers::COMMAND | Modifiers::ALT, Key::S);
        stand.until(|app| app.plugins.busy == 0);
        let now = stand.code();
        assert!(now.lines().nth(line).unwrap().starts_with("// ") && now.lines().count() == was.lines().count() + 1, "{now}");
        assert_eq!(stand.line(), line + 3, "the caret stays with its line");
        stand.app.command(Cmd::Undo);
        assert_eq!(stand.code(), was, "one step of the history");
    }
    #[test]
    fn a_text_that_has_changed_is_left_alone() {
        let (mut stand, file) = opened("plugin-late");
        let was = stand.code();
        let done = |was: &str| Done { name: "Проба".into(), file: Some(file), was: was.into(), got: Ok(Answer { text: Some("другое".into()), ..Answer::default() }) };
        stand.app.take_answer(done("не то"));
        assert_eq!(stand.code(), was);
        assert!(stand.app.status.contains("не принята"));
        stand.app.take_answer(done(&was));
        assert_eq!(stand.code(), "другое");
    }
    #[test]
    fn lines_are_added_and_taken_away_exactly() {
        let (mut stand, file) = opened("plugin-lines");
        for new in ["а\nб\nв", "а\n\nб\nв", "а\nв", "а\n\nв", "а\nв\n", "", "\n", "х"] {
            let was = stand.code();
            assert!(stand.app.take_text(file, &was, new, 0));
            assert_eq!(stand.code(), new, "after {was:?}");
        }
    }
    #[test]
    fn remarks_lead_to_their_lines() {
        let (mut stand, file) = opened("plugin-remarks");
        installed(&mut stand, "languages.bsl");
        stand.app.doc_mut().unwrap().text.put((0, 0), (0, 0), "// первая\n// НСтр(\"ru = 'а'\")\n");
        stand.app.edited();
        let index = stand.app.plugin_commands()[0].0;
        stand.app.press_plugin(index);
        stand.until(|app| app.plugins.busy == 0);
        assert_eq!((stand.app.bottom, stand.app.usages[0].file, stand.app.usages[0].line), (Some(Bottom::Usages), file, 2));
    }
    #[test]
    fn only_new_errors_are_news() {
        let (mut stand, file) = opened("plugin-news");
        installed(&mut stand, "telegram.bsl");
        stand.app.plugins_after_check();
        assert_eq!(stand.app.plugins.busy, 0, "nothing new");
        stand.app.problems[file].push(Problem { line: 1, from: 0, to: 0, warn: false, text: "новая".into() });
        stand.app.plugins_after_check();
        assert_eq!(stand.app.plugins.busy, 1);
        stand.until(|app| app.plugins.busy == 0);
        assert!(stand.app.status.contains("впишите токен"), "{}", stand.app.status);
        stand.app.plugins_after_check();
        assert_eq!(stand.app.plugins.busy, 0, "it is told once");
    }
    #[test]
    fn a_plugin_is_written_on_its_page() {
        let (mut stand, _) = opened("plugin-page");
        stand.app.go_plugins();
        stand.turn();
        stand.app.new_plugin();
        stand.turn();
        let page = stand.app.plugins_open().unwrap();
        page.text().unwrap().insert("// Права: интернет: api.example.ru\n");
        assert!(stand.app.pages[stand.app.cur].dirty());
        stand.app.command(Cmd::Save);
        assert!(stand.app.plugins.consent.is_some(), "it asks for more now: {}", stand.app.status);
        assert!(!stand.app.pages[stand.app.cur].dirty() && !stand.app.plugins.store.all[0].works());
        stand.turn();
        stand.press(Key::Enter);
        assert!(stand.app.plugins.store.all[0].works(), "{}", stand.app.status);
    }
}
