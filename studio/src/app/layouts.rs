//! The editor of templates as a page of the studio.
use super::*;
use crate::layout_edit::{LayoutPage, Out as Asks};
use crate::card::card;
use crate::layouts;
use crate::look::{Look, SMALL, main_button, plain_button};
use eframe::egui::{Context, RichText};

/// A new template that is asked for: its object, or none for a common one.
#[derive(Default)]
pub struct NewLayout { pub owner: Option<usize>, pub name: String, pub bad: String }

impl App {
    pub fn layout_page(&mut self) -> Option<&mut LayoutPage> { if let Page::Layout(page) = self.pages.get_mut(self.cur)? { Some(page) } else { None } }
    pub fn go_layout(&mut self, layout: usize) {
        let from = self.place();
        let Some(project) = self.project.clone() else { return };
        let about = &project.layouts[layout];
        let at = match self.pages.iter().position(|page| matches!(page, Page::Layout(own) if own.name == about.name)) {
            Some(at) => at,
            None => match LayoutPage::open(&project, about) {
                Ok(page) => { self.pages.push(Page::Layout(Box::new(page))); self.pages.len() - 1 }
                Err(why) => { self.status = why; return }
            },
        };
        self.select(at);
        self.came(from);
        match about.object {
            Some(object) => { let own = &project.cfg.objects[object]; self.unfolded.extend([own.kind.title().to_string(), format!("{}.{}", own.kind.ru(), own.name)]) }
            None => { self.unfolded.insert(layouts::COMMON.into()); }
        }
        self.show_tree();
    }
    /// What the page of a template asks for.
    pub fn laid(&mut self, asked: Vec<Asks>) {
        for one in asked { match one {
            Asks::Say(words) => self.status = words,
            Asks::Undo => self.command(Cmd::Undo),
            Asks::Redo => self.command(Cmd::Redo),
            Asks::Save => self.command(Cmd::Save),
            Asks::Picture => self.pick_picture(),
            Asks::Code(area) => self.go_layout_code(area.as_deref()),
        } }
    }
    fn go_layout_code(&mut self, area: Option<&str>) {
        let (Some(project), Some(name)) = (self.project.clone(), self.layout_page().map(|page| page.name.clone())) else { return };
        let Some(layout) = project.layout(&name) else { return };
        let texts = self.texts();
        let read = |file: usize| texts.get(&file).cloned().or_else(|| Disk::read(&project.files[file].path).ok().map(|disk| disk.text)).unwrap_or_default();
        match layouts::used(&project, layout, area, &read) {
            Some((file, line)) => self.go(file, line, 0),
            None => self.status = area.map_or_else(|| t!("Модули не называют этот макет").into(), |area| t!("Модули не выводят область «{area}»", area)),
        }
    }
    fn pick_picture(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter(t!("Картинка"), &["png", "jpg", "jpeg"]).pick_file() else { return };
        match std::fs::read(&path) { Ok(bytes) => if let Some(page) = self.layout_page() { page.put_picture(&bytes) }, Err(why) => self.status = format!("{}: {why}", path.display()) }
    }
    /// `None`: the page is not a template.
    pub(super) fn save_layout(&mut self, at: usize) -> Option<bool> {
        let Some(Page::Layout(page)) = self.pages.get_mut(at) else { return None };
        if !page.dirty() { return Some(true) }
        if let Err(why) = page.draft.save() { self.status = t!("Не сохранено: {x}", x = why); return Some(false) }
        self.status = t!("Сохранено: {name}", name = page.title);
        self.look_at_git(None);
        Some(true)
    }
    /// The question about a new template; true: it is on the screen.
    pub fn layout_window(&mut self, look: &Look, ctx: &Context) -> bool {
        let (Some(asked), Some(project)) = (&mut self.new_layout, self.project.clone()) else { return false };
        let (mut is_made, mut is_left) = (false, false);
        let owner = asked.owner.map_or_else(|| tr(layouts::COMMON).to_string(), |object| project.cfg.objects[object].name.clone());
        let is_closed = card(ctx, look, "layout-new", t!("Новый макет"), 440.0, |ui| {
            let field = crate::look::field(ui, look, "layout-name", t!("Имя: буквы и цифры, без пробелов"), &mut asked.name);
            if field.changed() { asked.bad.clear() }
            if ui.memory(|memory| memory.focused().is_none()) { field.request_focus() }
            ui.add_space(8.0);
            ui.label(RichText::new(owner).size(SMALL).color(look.muted));
            if !asked.bad.is_empty() { ui.add_space(8.0); ui.label(RichText::new(asked.bad.as_str()).color(look.err)); }
        }, |ui| {
            is_made = main_button(ui, look, icons::PLUS, t!("Создать"), "Enter").clicked() || ui.input(|input| input.key_pressed(Key::Enter));
            is_left = plain_button(ui, look, "", t!("Отмена"), "Esc").clicked();
        });
        if is_closed || is_left { self.new_layout = None } else if is_made { self.make_layout() }
        true
    }
    pub fn ask_layout(&mut self, owner: Option<usize>) { self.new_layout = Some(NewLayout { owner, ..Default::default() }) }
    /// Makes the template that was asked for and opens it.
    pub fn make_layout(&mut self) {
        let (Some(asked), Some(project)) = (&mut self.new_layout, self.project.clone()) else { return };
        let owner = asked.owner.map(|object| project.cfg.objects[object].dir.with_extension("xml"));
        let name = asked.name.trim().to_string();
        if let Err(why) = registr::sheet_draft::create(&project.source.xml, owner.as_deref(), &name, &registr::change::title_of(&name), &project.cfg.lang) { asked.bad = why; return }
        let full = asked.owner.map_or(format!("ОбщийМакет.{name}"), |object| { let own = &project.cfg.objects[object]; format!("{}.{}.Макет.{name}", own.word(), own.name) });
        self.new_layout = None;
        match Project::load(project.source.clone()) {
            Ok(new) => { self.placed(new); if let Some(layout) = self.project.as_ref().and_then(|project| project.layout(&full)) { self.go_layout(layout) } }
            Err(why) => self.status = why,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand_of};
    use super::*;
    use registr::sheet_draft::Axis;
    use eframe::egui::{Event as Input, Pos2};

    fn page(stand: &mut Stand) -> &mut LayoutPage { stand.app.layout_page().unwrap() }
    fn opened(name: &str) -> Stand {
        let mut stand = stand_of(name, "../examples/savdo");
        let layout = stand.app.project.as_ref().unwrap().layout("Документ.Реализация.Макет.Накладная").unwrap();
        stand.app.unfolded.insert("Документы".into());
        stand.app.unfold("Документ.Реализация");
        let node = stand.app.tree.iter().find(|node| node.what == What::Layout(layout)).unwrap().clone();
        stand.app.click(&node);
        stand.turn();
        stand
    }
    fn letters(stand: &mut Stand, words: &str) { stand.frame(vec![Input::Text(words.into())]); stand.turn(); }

    #[test]
    fn a_template_is_typed_undone_and_saved() {
        let mut stand = opened("layout-type");
        page(&mut stand).pick(7, 2);
        assert_eq!((page(&mut stand).told().as_str(), page(&mut stand).areas()[0].0.clone().as_str()), ("<Товар>", "Строка"));
        letters(&mut stand, "<Номенклатура>");
        stand.press(Key::Enter);
        assert_eq!((page(&mut stand).data.rows[7].cells.get(&2).unwrap().param.clone().as_str(), page(&mut stand).on), ("Номенклатура", [8, 2, 8, 2]), "typed, and the cell below is next");
        page(&mut stand).pick(1, 1);
        letters(&mut stand, "Договор [Договор]");
        stand.press(Key::Escape);
        assert!(page(&mut stand).data.rows[1].cells.get(&1).is_none(), "Escape leaves the cell as it was");
        assert!(stand.app.pages[stand.app.cur].dirty());
        stand.app.command(Cmd::Undo);
        assert!(!stand.app.pages[stand.app.cur].dirty());
        stand.app.command(Cmd::Redo);
        assert!(stand.app.save(stand.app.cur, false));
        let path = page(&mut stand).draft.path().to_path_buf();
        assert!(std::fs::read_to_string(path).unwrap().contains("<parameter>Номенклатура</parameter>"));
    }
    #[test]
    fn a_sample_shows_values_and_the_code_is_found() {
        let mut stand = opened("layout-sample");
        assert_eq!(page(&mut stand).drawn.rows[7].cells.get(&6).unwrap().text, "<Сумма>");
        page(&mut stand).is_sample = true;
        page(&mut stand).redraw();
        assert_eq!(page(&mut stand).drawn.rows[7].cells.get(&6).unwrap().text.replace('\u{a0}', " "), "32 000,00");
        assert!(!page(&mut stand).drawn.rows[0].cells.get(&1).unwrap().text.contains('['), "names inside of a text have values, too");
        stand.app.laid(vec![Asks::Code(Some("Строка".into()))]);
        let (file, doc) = stand.app.doc().unwrap();
        assert!(stand.app.project.as_ref().unwrap().files[file].name.contains("Реализация") && doc.text.lines()[doc.text.caret.0].contains("\"Строка\""));
    }
    #[test]
    fn cells_are_chosen_by_the_pointer_and_joined() {
        let mut stand = opened("layout-join");
        let at = |stand: &mut Stand, row: usize, column: usize| -> Pos2 { page(stand).spot(row, column) };
        let button = |pos: Pos2, pressed: bool| Input::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let (from, till) = (at(&mut stand, 10, 1), at(&mut stand, 10, 3));
        for events in [vec![Input::PointerMoved(from)], vec![button(from, true)], vec![Input::PointerMoved(from + (till - from) / 2.0)], vec![Input::PointerMoved(till)], vec![button(till, false)]] { stand.frame(events) }
        assert_eq!(page(&mut stand).on, [10, 1, 10, 3]);
        page(&mut stand).join();
        assert_eq!((page(&mut stand).data.rows[10].cells.get(&1).unwrap().span, page(&mut stand).is_joined()), ((2, 0), true));
        page(&mut stand).frame(true, true);
        page(&mut stand).join();
        assert_eq!(page(&mut stand).data.rows[10].cells.get(&1).unwrap().style.border, [Some(1); 4]);
        page(&mut stand).pick_whole(Axis::Rows, 1, 1);
        page(&mut stand).insert(Axis::Rows, true);
        assert_eq!((page(&mut stand).size.0, page(&mut stand).on[0]), (13, 2));
        page(&mut stand).name_area("Договор");
        page(&mut stand).name_area("два слова");
        assert!(page(&mut stand).bad.is_some(), "a bad name is said by its field");
        assert!(page(&mut stand).areas().iter().any(|area| area.0 == "Договор"));
    }
    #[test]
    fn a_new_template_opens_at_once() {
        let mut stand = opened("layout-new");
        let sales = stand.app.project.as_ref().unwrap().cfg.objects.iter().position(|own| own.name == "Реализация").unwrap();
        stand.app.ask_layout(Some(sales));
        stand.app.new_layout.as_mut().unwrap().name = "Акт".into();
        stand.app.make_layout();
        assert_eq!(page(&mut stand).name, "Документ.Реализация.Макет.Акт");
        stand.app.ask_layout(None);
        stand.app.new_layout.as_mut().unwrap().name = "1 плохое".into();
        stand.app.make_layout();
        assert!(!stand.app.new_layout.as_ref().unwrap().bad.is_empty());
    }
}
