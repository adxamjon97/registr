//! Events of the module on the screen: which of them have a procedure, and new ones made as the configurator does; methods laid into regions.
use super::*;
use registr::form_draft::{self, Command, Draft, Element, FORM};
use registr::form_words::{self, Event};
use registr::module_events::{self, Module};
use registr::regions::{self, Refusal};

/// Whose events are shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner { Module, Element(i64), Command(String) }
/// A line of the list. `method`: the procedure it has already; `event`: `None` for the action of a command.
#[derive(Clone, Debug)]
pub struct Row { pub event: Option<&'static Event>, pub label: String, pub told: &'static str, pub method: Option<String> }
/// What the head of a module shows; read when a list is opened.
#[derive(Default)]
pub struct Handlers { file: usize, tree: Vec<Element>, commands: Vec<Command>, pub owners: Vec<(Owner, &'static str, String)>, pub at: usize, pub rows: Vec<Row> }
impl Handlers {
    pub fn owner(&self) -> Option<&(Owner, &'static str, String)> { self.owners.get(self.at) }
    /// The owner that was chosen for this module.
    pub fn owner_of(&self, file: usize) -> Option<&(Owner, &'static str, String)> { self.owner().filter(|_| self.file == file) }
}

/// What the platform calls: by its place among the files.
fn module_of(project: &Project, file: usize) -> Module {
    let own = &project.files[file];
    if own.of_form() { return Module::Form }
    let part = own.name.rsplit('.').next().unwrap_or("");
    let stem = own.path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");

    Module::of(if part.ends_with("Module") { part } else { stem }, own.object.map(|object| project.cfg.objects[object].kind))
}
fn method_for(code: &str, event: &Event) -> Option<String> { [event.ru.to_string(), regions::own_name(code, event.ru), event.name.to_string()].into_iter().find(|name| registr::route_code::find(code, name).is_some()) }

impl App {
    /// Whether the head of this module has a list of events.
    pub fn has_events(&self, file: usize) -> bool {
        self.project.as_ref().is_some_and(|project| match module_of(project, file) { Module::Form => form_edit::drawable(project, file), module => !module.events().is_empty() })
    }

    pub fn is_form_module(&self, file: usize) -> bool { self.project.as_ref().is_some_and(|project| project.files[file].of_form()) }

    /// The page of the form of a module; made behind the module when there is none, so that both are saved together.
    fn form_behind(&mut self, file: usize) -> Option<usize> {
        if let Some(index) = self.pages.iter().position(|page| matches!(page, Page::Form(own, _) if *own == file)) { return Some(index) }
        let project = self.project.clone()?;
        match FormEdit::open(&project, file) {
            Ok(page) => { self.pages.push(Page::Form(file, Box::new(page))); Some(self.pages.len() - 1) }
            Err(why) => { self.status = why; None }
        }
    }

    /// Elements and commands of a form, from its page or from the disk.
    fn read_form(&self, file: usize) -> (Vec<Element>, Vec<Command>) {
        if let Some(page) = self.pages.iter().find_map(|page| if let Page::Form(own, page) = page { (*own == file).then_some(page) } else { None }) { return (page.tree.clone(), page.commands.clone()) }
        let Some(project) = &self.project else { return Default::default() };
        let draft = project.files[file].path.parent().and_then(|folder| Draft::open(&folder.with_extension("xml"), &project.cfg.lang).ok());
        draft.map(|draft| (draft.tree().unwrap_or_default(), draft.commands().unwrap_or_default())).unwrap_or_default()
    }

    /// Reads whose events there may be, when a list of the head is opened.
    pub fn look_at_events(&mut self) {
        let (Some(project), Some((file, _))) = (self.project.clone(), self.doc()) else { return };
        let was = if self.handlers.file == file { self.handlers.owner().map(|(owner, ..)| owner.clone()) } else { None };
        let mut owners = vec![(Owner::Module, icons::BRACES, project.files[file].shown())];
        let (mut tree, mut commands) = (vec![], vec![]);
        if module_of(&project, file) == Module::Form {
            (tree, commands) = self.read_form(file);
            owners = vec![(Owner::Module, icons::APP_WINDOW, t!("Форма").to_string())];
            owners.extend(tree.iter().filter(|element| element.id != FORM && !form_words::events(&element.tag).is_empty()).map(|element| (Owner::Element(element.id), if element.tag == "Table" { icons::TABLE_2 } else { icons::TEXT_CURSOR_INPUT }, element.name.clone())));
            owners.extend(commands.iter().map(|command| (Owner::Command(command.name.clone()), icons::ZAP, command.name.clone())));
        }
        let at = was.and_then(|was| owners.iter().position(|(owner, ..)| *owner == was)).unwrap_or(0);
        self.handlers = Handlers { file, tree, commands, owners, at, rows: vec![] };
        self.choose_owner(at);
    }

    pub fn choose_owner(&mut self, at: usize) {
        let (Some(project), Some(code)) = (self.project.clone(), self.module_code(self.handlers.file)) else { return };
        self.handlers.at = at;
        let handlers = &self.handlers;
        let row = |event: &'static Event, method| Row { event: Some(event), label: event.ru.into(), told: module_events::told(event.name), method };
        let of_element = |id: i64| {
            let element = handlers.tree.iter().find(|element| element.id == id);
            let events = element.map_or(&[][..], |element| form_words::events(&element.tag));
            events.iter().map(|event| row(event, element.and_then(|element| element.events.iter().find(|own| own.0 == event.name)).map(|own| own.1.clone()))).collect()
        };
        let rows = match handlers.owner().map(|(owner, ..)| owner) {
            Some(Owner::Module) if module_of(&project, handlers.file) == Module::Form => of_element(FORM),
            Some(Owner::Module) => module_of(&project, handlers.file).events().iter().map(|event| row(event, method_for(&code, event))).collect(),
            Some(Owner::Element(id)) => of_element(*id),
            Some(Owner::Command(name)) => handlers.commands.iter().filter(|command| command.name == *name).map(|command| Row { event: None, label: name.clone(), told: t!("Команда нажата"), method: Some(command.action.clone()).filter(|action| !action.is_empty()) }).collect(),
            None => vec![],
        };
        self.handlers.rows = rows;
    }

    /// The text of a module: from its page or from the disk.
    pub(super) fn module_code(&self, file: usize) -> Option<String> {
        let open = self.pages.iter().find_map(|page| if let Page::Module(own, doc) = page { (*own == file).then(|| doc.text.text()) } else { None });
        open.or_else(|| Disk::read(&self.project.as_ref()?.files[file].path).ok().map(|disk| disk.text))
    }

    /// Goes to the procedure of a line, or makes it, names it in the form and goes to its body.
    pub fn take_event(&mut self, at: usize) {
        let file = self.handlers.file;
        let (Some(row), Some(owner), Some(code)) = (self.handlers.rows.get(at).cloned(), self.handlers.owner().map(|(owner, ..)| owner.clone()), self.module_code(file)) else { return };
        if let Some(found) = row.method.as_ref().and_then(|method| registr::route_code::find(&code, method)) { return self.go(file, found.line, 1) }

        let Some(project) = self.project.clone() else { return };
        let module = module_of(&project, file);
        if module != Module::Form {
            let Some(event) = row.event else { return };
            let put = form_draft::put_method(&code, event.ru, event.at, event.params, regions::EVENTS);
            return self.show_new(file, &put);
        }

        let Some(form) = self.form_behind(file) else { return };
        let element = if let Owner::Element(id) = &owner { Some(*id) } else { None };
        match (owner, row.event) {
            (Owner::Command(command), _) => self.new_command_method(form, file, &command),
            (_, Some(event)) => self.new_event_method(form, file, element.unwrap_or(FORM), event),
            _ => {}
        }
    }

    /// Methods outside of regions go into the regions of the standards.
    pub fn lay_regions(&mut self) {
        let (Some(project), Some((file, _))) = (self.project.clone(), self.doc()) else { return };
        let Some(code) = self.module_code(file) else { return };
        let module = module_of(&project, file);
        let of_form = if module == Module::Form { let (tree, commands) = self.read_form(file); regions::of_form(&tree, &commands) } else { HashMap::new() };
        let place = |method: &str, is_export: bool| of_form.get(&method.to_lowercase()).cloned().unwrap_or_else(|| module.region(method, is_export).into());

        match regions::lay(&code, place) {
            Ok(None) => self.status = t!("Все методы уже в областях").into(),
            Err(Refusal::Condition) => self.status = t!("Между методами стоит #Если: области не расставлены").into(),
            Err(Refusal::Unfinished) => self.status = t!("Метод или область без конца: области не расставлены").into(),
            Ok(Some(new)) => {
                let here = self.doc().map(|(_, doc)| doc.text.caret.0 + 1).unwrap_or(1);
                let method = bsl::methods(&code).into_iter().find(|method| method.line <= here && here <= method.end);
                let line = method.and_then(|method| Some(registr::route_code::find(&new, &method.name)?.line + here - method.line)).unwrap_or(1);
                self.show_new(file, &form_draft::Put { code: new, line });
                self.status = t!("Методы разложены по областям. Ctrl+Z вернёт как было").into();
            }
        }
    }

    /// The new text of a module, with the caret on its line.
    pub(super) fn show_new(&mut self, file: usize, put: &form_draft::Put) {
        self.go(file, 0, 0);
        let Some(doc) = self.doc_mut() else { return };
        doc.text.act(Do::All, false);
        doc.text.insert(&put.code);
        (doc.dirty, doc.lines, doc.touched) = (!doc.text.is(doc.kept()), doc.text.lines().len() - 1, Instant::now());
        self.go(file, put.line, 1);
        if let Some(doc) = self.doc_mut() { doc.text.act(Do::End, false); }
        self.check(self.cur);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand_of};
    use super::*;

    fn opened(name: &str, module: &str) -> (Stand, usize) {
        let mut stand = stand_of(name, "../examples/savdo");
        let file = stand.app.project.as_ref().unwrap().file(module).unwrap();
        stand.app.go(file, 0, 0);
        stand.turn();
        stand.app.look_at_events();
        (stand, file)
    }
    fn choose(stand: &mut Stand, owner: &str) { let at = stand.app.handlers.owners.iter().position(|(.., name)| name == owner).unwrap(); stand.app.choose_owner(at) }
    fn take(stand: &mut Stand, event: &str) { let at = stand.app.handlers.rows.iter().position(|row| row.label == event).unwrap(); stand.app.take_event(at); stand.turn() }

    #[test]
    fn an_event_of_a_document_gets_its_procedure() {
        let (mut stand, _) = opened("events-object", "Документ.Реализация.ObjectModule");
        let is_made = |stand: &Stand, event: &str| stand.app.handlers.rows.iter().find(|row| row.label == event).unwrap().method.is_some();
        assert!(is_made(&stand, "ОбработкаПроведения") && !is_made(&stand, "ПриКопировании"), "what the module has already is known");

        take(&mut stand, "ПриКопировании");
        assert!(stand.code().contains("Процедура ПриКопировании(ОбъектКопирования)\n  \nКонецПроцедуры"), "{}", stand.code());
        assert_eq!(stand.code().lines().nth(stand.line() - 1), Some("  "), "the caret is in the body");

        stand.app.look_at_events();
        let lines = stand.code().lines().count();
        take(&mut stand, "ОбработкаПроведения");
        assert_eq!(stand.code().lines().count(), lines, "a press on a made one only goes there");
        assert!(stand.code().lines().nth(stand.line() - 1).unwrap().contains("ОбработкаПроведения"), "line {}", stand.line());
    }

    #[test]
    fn an_event_of_a_form_is_named_in_the_form() {
        let (mut stand, file) = opened("events-form", "Документ.Реализация.Форма.ФормаДокумента");
        choose(&mut stand, "Комментарий");
        take(&mut stand, "Очистка");
        assert!(stand.code().contains("&НаКлиенте\nПроцедура КомментарийОчистка(Элемент, СтандартнаяОбработка)"), "{}", stand.code());

        let form = stand.app.pages.iter().find_map(|page| if let Page::Form(own, page) = page { (*own == file).then_some(page) } else { None }).unwrap();
        assert!(form.dirty() && form.draft.text().contains(">КомментарийОчистка</Event>"), "the form names the procedure");
        assert!(matches!(stand.app.pages[stand.app.cur], Page::Module(..)), "the module stays on the screen");

        stand.app.command(Cmd::Save);
        assert!(!stand.app.pages.iter().any(Page::dirty), "the form is saved with its module: {}", stand.app.status);
    }

    #[test]
    fn methods_go_into_regions_and_the_tree_shows_them() {
        let (mut stand, file) = opened("regions", "Документ.Реализация.ObjectModule");
        stand.app.command(Cmd::Regions);
        stand.turn();
        assert!(stand.code().contains("#Область ОбработчикиСобытий\n\n"), "{}", stand.code());
        assert!(registr::parser::parse_module("", &stand.code(), &Default::default()).is_ok(), "the module is whole");

        let name = stand.app.project.as_ref().unwrap().files[file].name.clone();
        stand.app.unfold(&name);
        let region = stand.app.tree.iter().position(|node| node.label == "ОбработчикиСобытий").unwrap();
        let (region, method) = (stand.app.tree[region].clone(), stand.app.tree[region + 1].clone());
        assert!(method.depth == region.depth + 1 && region.fold == Some(true), "a method stands inside its region");

        stand.app.click(&method);
        assert!(stand.code().lines().nth(stand.line() - 1).unwrap().contains(&method.label), "a press goes to the line");
    }
}
