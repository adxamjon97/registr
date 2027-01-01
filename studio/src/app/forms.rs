//! The editor of forms as a page: its procedures go to the page of its module, both are written by one saving.
use super::*;
use crate::form_edit::Out as Asks;
use registr::form_draft::{self, FORM, Section};

impl App {
    pub fn form_page(&mut self) -> Option<&mut FormEdit> { if let Page::Form(_, s) = self.pages.get_mut(self.cur)? { Some(s) } else { None } }
    pub fn go_form(&mut self, f: usize) {
        let from = self.place();
        let at = match self.pages.iter().position(|p| matches!(p, Page::Form(x, _) if *x == f)) {
            Some(i) => i,
            None => {
                let Some(p) = self.project.clone() else { return };
                match FormEdit::open(&p, f) { Ok(mut s) => {
                    // the form needs the place of the tree
                    if self.side == Some(Side::Tree) && self.ctx.content_rect().width() < 1500.0 { s.gave = self.side.take() }
                    self.pages.push(Page::Form(f, Box::new(s)))
                } Err(x) => { self.status = x; return } }
                self.pages.len() - 1
            }
        };
        self.select(at);
        self.came(from);
        if let Some(p) = &self.project { let above = p.above(f); self.unfolded.extend(above) }
        self.show_tree();
    }
    /// What the page of a form asks for.
    pub fn formed(&mut self, f: usize, v: Vec<Asks>) {
        for x in v { match x {
            Asks::Say(t) => self.status = t,
            Asks::Run => self.command(Cmd::Run),
            Asks::Undo => self.command(Cmd::Undo),
            Asks::Redo => self.command(Cmd::Redo),
            Asks::Save => self.command(Cmd::Save),
            Asks::Code(None) => self.go(f, 0, 0),
            Asks::Code(Some(m)) => {
                self.go(f, 0, 0);
                let Some((_, d)) = self.doc() else { continue };
                match registr::route_code::find(&d.text.text(), &m) { Some(x) => self.go(f, x.line, 0), None => self.status = t!("В модуле нет процедуры «{name}»", name = m) }
            }
            Asks::Handler(id, e) => self.new_event_method(self.cur, f, id, e),
            Asks::Action(c) => self.new_command_method(self.cur, f, &c),
        } }
    }
    /// A procedure for an event of an element, on the page number `form`; one that waits under its usual name is only named in the form.
    pub(super) fn new_event_method(&mut self, form: usize, file: usize, element: i64, event: &'static registr::form_words::Event) {
        let Some(Page::Form(_, page)) = self.pages.get(form) else { return };
        let owner = if element == FORM { String::new() } else { page.tree.iter().find(|one| one.id == element).map(|one| one.name.clone()).unwrap_or_default() };
        let region = form_draft::region(&page.tree, element);
        let usual = format!("{owner}{}", event.ru);
        let is_free = !page.tree.iter().any(|one| one.events.iter().any(|(_, method)| method.to_lowercase() == usual.to_lowercase()));
        let name = |code: &str| if is_free && registr::route_code::find(code, &usual).is_some() { usual.clone() } else { form_draft::method_name(code, &owner, event) };

        self.new_method(form, file, &region, event.at, event.params, name, |page, method| page.edit("", "", |draft| draft.set_event(element, event.name, Some(method))).is_some());
    }
    pub(super) fn new_command_method(&mut self, form: usize, file: usize, command: &str) {
        let name = |code: &str| if registr::route_code::find(code, command).is_none() { command.to_string() } else { registr::route_code::free(code, command, "") };
        self.new_method(form, file, registr::regions::COMMANDS, "НаКлиенте", "Команда", name, |page, method| page.edit("", "", |draft| draft.set_part(Section::Commands, command, None, "Action", method)).is_some());
    }
    /// Puts a procedure into the module of the form, names it in the form and shows it.
    #[allow(clippy::too_many_arguments)]
    fn new_method(&mut self, form: usize, file: usize, region: &str, at: &str, params: &str, name: impl FnOnce(&str) -> String, link: impl FnOnce(&mut FormEdit, &str) -> bool) {
        let Some(project) = self.project.clone() else { return };
        let open = self.pages.iter().find_map(|page| if let Page::Module(own, doc) = page { (*own == file).then(|| doc.text.text()) } else { None });
        let code = match open.map_or_else(|| Disk::read(&project.files[file].path).map(|disk| disk.text), Ok) { Ok(code) => code, Err(why) => { self.status = why; return } };
        let name = name(&code);
        let is_linked = if let Some(Page::Form(_, page)) = self.pages.get_mut(form) { link(page, &name) } else { false };
        if !is_linked { return }

        match registr::route_code::find(&code, &name) {
            Some(found) => self.go(file, found.line, 1),
            None => self.show_new(file, &form_draft::put_method(&code, &name, at, params, region)),
        }
    }
    /// `None`: the page is not a form.
    pub(super) fn save_form(&mut self, i: usize, sure: bool) -> Option<bool> {
        let Some(Page::Form(f, s)) = self.pages.get(i) else { return None };
        let (f, dirty) = (*f, s.dirty());
        // the module goes first: a form without its procedures does not work
        if let Some(m) = self.pages.iter().position(|x| matches!(x, Page::Module(y, d) if *y == f && d.dirty)) { if !self.save(m, sure) { return Some(false) } }
        if !dirty { return Some(true) }
        let Some(Page::Form(_, s)) = self.pages.get_mut(i) else { return None };
        if let Err(x) = s.draft.save() { self.status = t!("Не сохранено: {x}", x); return Some(false) }
        self.status = t!("Сохранено: {name}", name = self.title(i).1);
        self.look_at_git(None);
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand_of};
    use super::*;
    use crate::form_edit::{Held, Pick};
    use eframe::egui::{Event as In, Pos2, pos2};
    use registr::form_draft::Place;

    fn form<'a>(s: &'a mut Stand) -> &'a mut FormEdit { s.app.form_page().unwrap() }
    fn id(s: &mut Stand, n: &str) -> i64 { form(s).tree.iter().find(|e| e.name == n).unwrap().id }
    fn order(s: &mut Stand) -> Vec<String> { form(s).tree.iter().filter(|e| e.up == FORM && !e.inner && e.id != FORM).map(|e| e.name.clone()).collect() }
    fn button(at: Pos2, pressed: bool) -> In { In::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE } }
    fn opened(name: &str) -> (Stand, usize, PathBuf) {
        let mut s = stand_of(name, "../examples/savdo");
        let f = s.app.project.as_ref().unwrap().file("Документ.Реализация.Форма.ФормаДокумента").unwrap();
        s.app.unfolded.insert("Документы".into());
        s.app.unfold("Документ.Реализация");
        let n = s.app.tree.iter().find(|n| n.what == What::Form(f)).unwrap().clone();
        s.app.click(&n);
        s.turn();
        let xml = s.app.project.as_ref().unwrap().files[f].path.parent().unwrap().with_extension("xml");
        (s, f, xml)
    }

    #[test]
    fn a_form_is_changed_undone_and_saved() {
        let (mut s, _, xml) = opened("form-edit");
        let was = std::fs::read_to_string(&xml).unwrap();
        assert!(s.app.title(0).1 == "Реализация: ФормаДокумента" && !s.app.pages[0].dirty() && s.app.side.is_none());
        assert!(form(&mut s).drawn.is_ok());
        let last = id(&mut s, "Комментарий");
        form(&mut s).choose(Pick::Element(last));
        s.turn();
        assert_eq!(order(&mut s), ["ГруппаНомер", "ГруппаШапка", "Товары", "СуммаДокумента", "Комментарий"]);
        s.key(Modifiers::ALT, Key::ArrowUp);
        assert_eq!(order(&mut s)[3..], ["Комментарий", "СуммаДокумента"]);
        // the keys go along the tree and delete
        s.press(Key::ArrowDown);
        assert_eq!(form(&mut s).element().unwrap().name, "СуммаДокумента");
        s.press(Key::Delete);
        assert_eq!(order(&mut s).len(), 4);
        for _ in 0..2 { s.key(CTRL, Key::Z) }
        assert!(form(&mut s).draft.text() == was && !s.app.pages[0].dirty());
        s.key(CTRL, Key::Y);
        s.key(CTRL, Key::S);
        assert!(!s.app.pages[0].dirty() && std::fs::read_to_string(&xml).unwrap() != was, "{}", s.app.status);
        // closed: the tree is there again
        s.app.close(0, false);
        assert_eq!(s.app.side, Some(Side::Tree));
    }

    #[test]
    fn dragging_puts_where_the_line_is() {
        let (mut s, ..) = opened("form-drag");
        let of = |s: &mut Stand, n: &str| { let id = id(s, n); let m = form(s); let k = m.place_of(id).unwrap(); m.drawn.as_ref().unwrap().drawn.as_ref().unwrap().iter().find(|x| x.0 == k).unwrap().1 };
        let (a, b) = (of(&mut s, "Комментарий").center(), of(&mut s, "Товары"));
        let to = pos2(b.center().x, b.top() + 3.0);
        s.frame(vec![In::PointerMoved(a)]);
        s.frame(vec![button(a, true)]);
        for k in 1..5 { s.frame(vec![In::PointerMoved(a + (to - a) * (k as f32 / 4.0))]) }
        s.turn();
        let goods = id(&mut s, "Товары");
        assert!(matches!(form(&mut s).held, Some(Held::Element(..))) && matches!(form(&mut s).place, Some(Place::Before(_))), "{:?} {goods}", form(&mut s).place);
        s.frame(vec![button(to, false)]);
        s.turn();
        assert_eq!(order(&mut s), ["ГруппаНомер", "ГруппаШапка", "Комментарий", "Товары", "СуммаДокумента"]);
        assert!(form(&mut s).held.is_none());
    }

    #[test]
    fn an_event_makes_its_procedure() {
        let (mut s, f, xml) = opened("form-event");
        let module = s.app.project.as_ref().unwrap().files[f].path.clone();
        let who = id(&mut s, "Склад");
        form(&mut s).choose(Pick::Element(who));
        let e = registr::form_words::events("InputField").iter().find(|e| e.name == "OnChange").unwrap();
        s.app.formed(f, vec![Asks::Handler(who, e)]);
        s.turn();
        let (_, d) = s.app.doc().unwrap();
        assert!(d.dirty && d.text.text().contains("&НаКлиенте\nПроцедура СкладПриИзменении(Элемент)\n  \nКонецПроцедуры"));
        let line = d.text.place().0;
        assert_eq!(d.text.text().lines().nth(line - 2), Some("Процедура СкладПриИзменении(Элемент)"));
        // one saving of the form writes both
        assert!(matches!(s.app.beside(), Some((What::Form(x), ..)) if x == f));
        s.app.go_form(f);
        s.turn();
        s.key(CTRL, Key::S);
        assert!(std::fs::read_to_string(&xml).unwrap().contains("<Event name=\"OnChange\">СкладПриИзменении</Event>") && std::fs::read_to_string(&module).unwrap().contains("СкладПриИзменении"));
        // every part of the page is drawn, whatever is chosen
        for k in form(&mut s).tree.iter().map(|e| e.id).collect::<Vec<_>>() { for all in [false, true] { let m = form(&mut s); m.choose(Pick::Element(k)); m.all = all; s.turn() } }
        for side in 0..3 { form(&mut s).side = side; s.turn() }
        for p in [Pick::Part(Section::Attributes, "Объект".into(), None), Pick::Part(Section::Commands, "Накладная".into(), None)] { form(&mut s).choose(p.clone()); s.turn(); assert_eq!(form(&mut s).on, p) }
    }
}
