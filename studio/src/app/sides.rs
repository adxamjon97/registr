//! Extensions beside the configuration: which of them run, a method taken into one, both sides of a method next to each other. The mock-up is `docs/yangi-oynalar.html`.
use super::*;
use crate::card::card;
use crate::look::{Look, SMALL, main_button, plain_button};
use crate::sides::of_file;
use eframe::egui::{self, Align2, Rect, RichText, Ui, pos2, vec2};
use registr::ext_code::Hook;
use registr::ext_own::{self, Stands, Taken};
use registr::route_code::find;

/// A narrower window shows only the side of the extension.
const TWO: f32 = 820.0;
const CAPTION: f32 = 28.0;

/// The module of the configuration at the left; it is only read.
struct Main { file: usize, doc: Box<Doc>, reveal: bool }
/// Where the caret was when its method was looked for: the module, the edit, the line.
type Spot = (usize, u64, usize);
#[derive(Default)]
pub struct Sides {
    /// Folders of those that run with the program.
    lit: HashSet<PathBuf>,
    main: Option<Main>,
    seen: Option<Spot>,
    /// The method under the caret, when it stands on one of the configuration.
    pub stand: Option<Stands>,
    pub differs: bool,
    lines: (HashSet<usize>, HashSet<usize>),
    /// The name of a new one, while it is asked, and what is wrong with it.
    asks: Option<(String, String)>,
    /// A module to open when the project has been read again.
    goes: Option<(String, usize)>,
}

impl Sides { pub fn is_open(&self) -> bool { self.asks.is_some() } }

/// What a method of an extension does, in the head of its module.
#[must_use]
pub fn told(hook: Hook) -> &'static str {
    match hook { Hook::Around => t!("работает вместо"), Hook::Before => t!("работает перед"), Hook::After => t!("работает после"), Hook::Change => t!("изменение и контроль") }
}

/// Lines from `one` and `two` that the other does not have, by the longest common part.
fn different(one: &[&str], two: &[&str]) -> (Vec<usize>, Vec<usize>) {
    let mut long = vec![vec![0u32; two.len() + 1]; one.len() + 1];
    for left in (0..one.len()).rev() {
        for right in (0..two.len()).rev() {
            long[left][right] = if one[left].trim() == two[right].trim() { long[left + 1][right + 1] + 1 } else { long[left + 1][right].max(long[left][right + 1]) };
        }
    }
    let (mut left, mut right, mut gone, mut come) = (0, 0, vec![], vec![]);
    while left < one.len() || right < two.len() {
        if left < one.len() && right < two.len() && one[left].trim() == two[right].trim() { (left, right) = (left + 1, right + 1); continue }
        if right == two.len() || left < one.len() && long[left + 1][right] >= long[left][right + 1] { gone.push(left); left += 1 } else { come.push(right); right += 1 }
    }
    (gone, come)
}

impl App {
    pub fn is_lit(&self, side: usize) -> bool { self.project.as_ref().and_then(|project| project.sides.get(side)).is_some_and(|side| self.sides.lit.contains(&side.about.root)) }

    /// For the program: which extensions its base runs.
    pub(super) fn asked_sides(&self) -> Option<String> {
        let project = self.project.as_ref().filter(|project| !project.sides.is_empty())?;
        Some(ext_own::asked(project.sides.iter().map(|side| (side.about.root.clone(), self.sides.lit.contains(&side.about.root)))))
    }

    pub fn switch_side(&mut self, side: usize) {
        let Some(project) = self.project.clone() else { return };
        let about = &project.sides[side].about;
        let is_on = !self.sides.lit.remove(&about.root);
        if is_on { self.sides.lit.insert(about.root.clone()); }
        self.keep_side(&about.root, is_on);
        self.status = if is_on { t!("«{name}» работает со следующего запуска", name = about.title) } else { t!("«{name}» выключено, со следующего запуска", name = about.title) };
    }

    fn keep_side(&mut self, folder: &Path, is_on: bool) {
        if cfg!(test) { return }
        let Some(project) = &self.project else { return };
        let mut kept = crate::bases::Bases::load();
        kept.keep_side(&project.source.path, folder, is_on);
        if let Err(why) = kept.save() { self.status = why }
    }

    /// After the project was read: what was chosen before, and the module that waited for this.
    pub(super) fn sides_placed(&mut self) {
        (self.sides.main, self.sides.seen, self.sides.stand) = (None, None, None);
        if let (Some(project), false) = (&self.project, cfg!(test)) {
            self.sides.lit.extend(crate::bases::Bases::load().sides_of(&project.source.path).into_iter().filter(|(_, is_on)| *is_on).map(|(folder, _)| folder));
        }
        let Some((name, line)) = self.sides.goes.take() else { return };
        if let Some(file) = self.project.as_ref().and_then(|project| project.file(&name)) { self.go(file, line, 1) }
    }

    /// Objects of the configuration that an extension has taken, by their lines of the tree.
    pub fn is_taken(&self, node: &str) -> bool {
        self.project.as_ref().is_some_and(|project| project.sides.iter().flat_map(|side| &side.parts).any(|part| part.is_taken && part.main == node))
    }

    /// The text of a module as its file keeps it, with what was typed.
    fn whole_text(&self, file: usize) -> Option<String> {
        let open = self.pages.iter().find_map(|page| if let Page::Module(own, doc) = page { (*own == file).then(|| doc.file_text()) } else { None });
        open.or_else(|| Disk::read(&self.project.as_ref()?.files[file].path).ok().map(|disk| disk.text))
    }

    /// The method that may be taken now: its module in the configuration and its name.
    pub fn may_take(&self) -> Option<(usize, String, bool)> {
        let project = self.project.as_ref().filter(|project| !project.sides.is_empty())?;
        let (file, doc) = self.doc()?;
        let (file, doc) = if project.files[file].side.is_some() { let main = self.sides.main.as_ref()?; (main.file, &*main.doc) } else { (file, doc) };
        if project.files[file].of_form() { return None }

        let line = doc.text.caret.0 + 1;
        let method = bsl::methods(&doc.text.text()).into_iter().find(|method| method.line <= line && line <= method.end)?;
        Some((file, method.name, method.func))
    }

    /// Takes a method into an extension and shows it there; one that is there already is only shown.
    pub fn take_into(&mut self, side: usize, hook: Hook) {
        let (Some(project), Some((file, method, _))) = (self.project.clone(), self.may_take()) else { return };
        let (about, root) = (&project.sides[side].about, &project.source.xml);
        let Ok(module) = project.files[file].path.strip_prefix(root).map(Path::to_path_buf) else { return };
        let name = format!("{}/{}", about.name, project.files[file].name);
        let own = project.file(&name);
        let place = about.root.join(&module);
        let was = own.map_or_else(|| Disk::read(&place).ok().map(|disk| disk.text), |own| self.whole_text(own)).unwrap_or_default();
        let taken = self.whole_text(file).ok_or_else(String::new).and_then(|text| ext_own::take(about, root, &module, (&text, &was), &method, hook));

        match (taken, own) {
            (Err(why), _) => self.status = why,
            (Ok(taken), Some(own)) => self.show_taken(own, &taken),
            (Ok(taken), None) => {
                let disk = Disk { text: taken.text, bom: true, crlf: true };
                if let Err(why) = disk.write(&place) { self.status = t!("Не сохранено: {x}", x = why); return }
                self.sides.goes = Some((name, taken.line + 1));
                self.said = t!("Метод взят в расширение «{name}»", name = about.title);
                self.reread(None);
            }
        }
    }

    fn show_taken(&mut self, file: usize, taken: &Taken) {
        self.go(file, 0, 0);
        if taken.is_new {
            if let Some(doc) = self.doc_mut() { doc.put_file_text(&taken.text) }
            self.edited();
            self.check(self.cur);
        }
        self.go(file, taken.line + 1, 1);
        self.status = if taken.is_new { t!("Метод взят в расширение. Ctrl+Z вернёт как было") } else { t!("Метод уже в этом расширении") }.into();
    }

    pub fn ask_side(&mut self) { self.sides.asks = Some(Default::default()) }
    /// An extension that stands somewhere else.
    pub fn pick_side(&mut self) { if let Some(folder) = rfd::FileDialog::new().pick_folder() { self.add_side(&folder) } }
    fn add_side(&mut self, folder: &Path) {
        let folder = folder.canonicalize().unwrap_or_else(|_| folder.into());
        let Some(about) = ext_own::about(&folder) else { self.status = t!("{path}: здесь нет расширения в XML", path = folder.display()); return };
        self.keep_side(&about.root, true);
        self.sides.lit.insert(about.root);
        self.said = t!("Расширение «{name}» добавлено", name = about.title);
        self.reread(None);
    }

    /// The question about the name of a new extension; true: it is on the screen.
    pub fn side_window(&mut self, look: &Look, ctx: &Context) -> bool {
        let (Some(project), Some((name, fault))) = (self.project.clone(), &mut self.sides.asks) else { return false };
        let folder = project.source.xml.canonicalize().ok().and_then(|root| root.parent().map(Path::to_path_buf)).unwrap_or_default();
        let (mut is_made, mut is_left) = (false, false);
        let is_closed = card(ctx, look, "side-new", t!("Новое расширение"), 440.0, |ui| {
            let field = crate::look::field(ui, look, "side-name", t!("Имя: буквы и цифры, без пробелов"), name);
            if field.changed() { fault.clear() }
            if ui.memory(|memory| memory.focused().is_none()) { field.request_focus() }
            ui.add_space(8.0);
            ui.label(RichText::new(folder.join(name.trim()).display().to_string()).size(SMALL).color(look.muted));
            if !fault.is_empty() { ui.add_space(8.0); ui.label(RichText::new(fault.as_str()).color(look.err)); }
        }, |ui| {
            is_made = main_button(ui, look, icons::PLUS, t!("Создать"), "Enter").clicked() || ui.input(|input| input.key_pressed(Key::Enter));
            is_left = plain_button(ui, look, "", t!("Отмена"), "Esc").clicked();
        });
        if is_closed || is_left { self.sides.asks = None; return true }
        if !is_made { return true }

        let to = folder.join(name.trim());
        let made = if to.exists() { Err(t!("{path}: уже есть", path = to.display())) } else { ext_own::create(&to, &project.source.xml, name.trim()) };
        match made { Ok(()) => { self.sides.asks = None; self.add_side(&to) } Err(why) => *fault = why }
        true
    }

    /// Finds the method under the caret and its fellow in the configuration.
    fn look_beside(&mut self) {
        let Some(project) = self.project.clone() else { return };
        let Some((file, twin)) = self.doc().and_then(|(file, _)| Some((file, project.files[file].twin?))) else { (self.sides.stand, self.sides.seen) = (None, None); return };
        if self.sides.main.as_ref().is_none_or(|main| main.file != twin) {
            let Some(text) = self.whole_text(twin) else { return };
            let doc = Box::new(Doc::open(Disk::of(&text), self.sight.tongue, &self.own_names()));
            (self.sides.main, self.sides.seen) = (Some(Main { file: twin, doc, reveal: false }), None);
        }
        let Some((_, doc)) = self.doc() else { return };
        let spot = (file, doc.text.edits, doc.text.caret.0);
        if self.sides.seen == Some(spot) { return }

        let (code, shown) = (doc.file_text(), doc.text.text());
        let line = spot.2 + 1;
        // names are the same in every language of the code
        let own = bsl::methods(&shown).into_iter().find(|method| method.line.saturating_sub(3) <= line && line <= method.end);
        let stand = own.as_ref().and_then(|own| ext_own::stands(&code).into_iter().find(|stand| stand.name.to_lowercase() == own.name.to_lowercase()));
        let Some(main) = &mut self.sides.main else { return };
        let there = main.doc.text.text();
        if let Some(line) = stand.as_ref().filter(|stand| self.sides.stand.as_ref() != Some(stand)).and_then(|stand| find(&there, &stand.target)).map(|found| found.line) {
            main.doc.text.go(line, 1);
            main.reveal = true;
        }

        let part = |text: &str, name: &str| bsl::methods(text).into_iter().find(|method| method.name.to_lowercase() == name.to_lowercase()).map(|method| (method.line, text.lines().skip(method.line).take(method.end.saturating_sub(method.line + 1)).map(String::from).collect::<Vec<_>>()));
        self.sides.lines = stand.as_ref().and_then(|stand| Some((part(&there, &stand.target)?, part(&shown, &stand.name)?))).map(|((left, one), (right, two))| {
            let (gone, come) = different(&one.iter().map(String::as_str).collect::<Vec<_>>(), &two.iter().map(String::as_str).collect::<Vec<_>>());
            (gone.into_iter().map(|line| line + left).collect(), come.into_iter().map(|line| line + right).collect())
        }).unwrap_or_default();
        (self.sides.stand, self.sides.seen) = (stand, Some(spot));
    }

    /// Lines of the extension that the configuration does not have, while differences are shown.
    pub fn come_lines(&self) -> Option<HashSet<usize>> { (self.sides.differs && self.sides.stand.is_some()).then(|| self.sides.lines.1.clone()) }

    /// Draws the configuration at the left of a module of an extension; gives the place that is left for the module.
    pub fn beside_main(&mut self, ui: &mut Ui, look: &Look) -> Rect {
        let whole = ui.available_rect_before_wrap();
        self.look_beside();
        let Some(project) = self.project.clone() else { return whole };
        let Some(side) = self.doc().and_then(|(file, _)| of_file(&project.sides, &project.files[file])) else { return whole };
        let caption = |ui: &mut Ui, place: Rect, icon: &str, words: &str| {
            crate::look::icon(ui, pos2(place.left() + 20.0, place.center().y), icon, 15.0, look.muted);
            ui.painter().text(pos2(place.left() + 34.0, place.center().y), Align2::LEFT_CENTER, words, crate::look::sans(SMALL), look.muted);
        };
        let has_main = self.doc().is_some_and(|(file, _)| project.files[file].twin.is_some()) && whole.width() > TWO;
        let middle = if has_main { whole.center().x.round() } else { whole.left() };
        caption(ui, Rect::from_min_size(pos2(middle, whole.top()), vec2(200.0, CAPTION)), icons::PUZZLE, &side.about.title);
        let rest = Rect::from_min_max(pos2(middle, whole.top() + CAPTION), whole.max);
        let Some(main) = self.sides.main.as_mut().filter(|_| has_main) else { return rest };

        caption(ui, Rect::from_min_size(whole.min, vec2(200.0, CAPTION)), icons::BOXES, &t!("{name}, только чтение", name = project.name));
        ui.painter().vline(middle, whole.y_range(), eframe::egui::Stroke::new(1.0, look.line));
        let place = Rect::from_min_max(pos2(whole.left(), whole.top() + CAPTION), pos2(middle - 1.0, whole.bottom()));
        let none = Default::default();
        let gone = self.sides.differs.then_some((&self.sides.lines.0, false));
        let show = crate::edit::Show {
            id: egui::Id::unique("code-main"), still: true, differs: gone, first: None, marks: &[], points: &none, stop: 0, popup: false, reveal: std::mem::take(&mut main.reveal), change: None, times: None,
            sight: crate::sight::Sight { burden: false, author: false, authors: false, ..self.sight }, who: None, burdens: &[], explained: None,
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(place).id_salt("code-main"), |ui| crate::edit::show(ui, look, &mut main.doc.text, &show));
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand_of};
    use super::*;

    /// The shop with an empty extension beside it.
    fn stand(name: &str) -> Stand {
        let mut stand = stand_of(name, "../examples/savdo");
        let root = stand.app.project.as_ref().unwrap().source.xml.clone();
        stand.app.ask_side();
        ext_own::create(&stand.dir.join("Soliq"), &root, "Soliq").unwrap();
        stand.app.add_side(&stand.dir.join("Soliq"));
        stand.until(|app| !app.reading && !app.checking);
        stand
    }

    #[test]
    fn a_method_goes_into_the_extension_and_both_are_seen() {
        let mut stand = stand("sides");
        assert!(stand.app.tree.iter().any(|node| node.what == What::Head(Some(0))), "the extension is in the tree");
        assert!(stand.app.is_lit(0), "a new one runs");

        let main = stand.app.project.as_ref().unwrap().file("ОбщийМодуль.Торговля").unwrap();
        let line = find(&stand.app.whole_text(main).unwrap(), "ОсновнойСклад").unwrap().line;
        stand.app.go(main, line, 1);
        assert_eq!(stand.app.may_take().map(|found| (found.1, found.2)), Some(("ОсновнойСклад".into(), true)), "a function under the caret");

        stand.app.take_into(0, Hook::Around);
        stand.until(|app| !app.reading && !app.checking);
        stand.turn();
        assert!(stand.code().starts_with("&Вместо(\"ОсновнойСклад\")\nФункция Soliq_ОсновнойСклад()"), "{} {}", stand.code(), stand.app.status);
        assert_eq!(stand.app.sides.stand.as_ref().map(|own| own.target.as_str()), Some("ОсновнойСклад"), "its fellow is known");
        assert_eq!(stand.app.sides.main.as_ref().map(|main| main.doc.text.caret.0 + 1), Some(line), "and shown at the left");
        assert!(stand.app.is_taken("ОбщийМодуль.Торговля"), "the object has the sign of an extension");
        assert!(stand.app.asked_sides().unwrap().starts_with('+'), "the program is told of it");

        stand.app.switch_side(0);
        assert!(stand.app.asked_sides().unwrap().starts_with('-'), "and that it is off");
    }

    #[test]
    fn different_lines_are_found_on_both_sides() {
        assert_eq!(different(&["Чек = 1;", "", "Возврат Чек;"], &["  Чек = 2;", "", "  Возврат Чек;"]), (vec![0], vec![0]), "spaces at the start do not count");
        assert_eq!(different(&[], &["А"]), (vec![], vec![0]), "all is new");
    }
}
