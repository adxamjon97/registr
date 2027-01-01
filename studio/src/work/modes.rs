//! The window of a workplace and of a kiosk: no sections and no tabs, the first page is the whole program. The mock-up is `docs/rejim.html`.
use super::*;
use crate::chrome;
use crate::kiosk::{Kiosk, Wish};
use crate::manner::{FINGER_SCALE, Manner};
use registr::window_mode::WindowMode;

/// How the window is open and what belongs to it.
pub(super) struct View { pub mode: WindowMode, pub manner: Manner, pub kiosk: Option<Kiosk>, /** A finger has touched the screen. */ pub touched: bool, /** A worker has left the kiosk. */ pub to_list: bool, /** What lies over the page of a phone. */ pub sheet: Option<super::phone::Sheet> }

impl View {
    pub fn new(manner: Manner) -> View { View { mode: WindowMode::Normal, manner, kiosk: None, touched: false, to_list: false, sheet: None } }
    /// The modules have had their word: the window is made.
    pub fn settle(&mut self, mode: WindowMode) {
        self.mode = mode;
        self.kiosk = (mode == WindowMode::Kiosk).then(|| Kiosk::new(self.manner.code.clone(), self.manner.idle()));
    }
    pub fn is_phone(&self, ui: &Ui) -> bool { !self.mode.is_bare() && crate::phone::is_phone(ui.ctx()) }
    pub fn scale(&self) -> f32 { if self.manner.is_for_finger(self.touched) { FINGER_SCALE } else { 1.0 } }
}

impl Work {
    #[must_use]
    pub fn mode(&self) -> WindowMode { self.view.mode }
    #[must_use]
    pub fn manner(&self) -> &Manner { &self.view.manner }
    /// The kiosk was left: the list of bases comes.
    #[must_use]
    pub fn goes_to_list(&self) -> bool { self.view.to_list }
    pub fn set_touched(&mut self, touched: bool) { self.view.touched = touched }

    /// A locked kiosk is not closed by the system: it asks for the code. True: the question is there.
    pub(super) fn is_kept_open(&mut self) -> bool {
        let locked = self.view.kiosk.as_mut().filter(|kiosk| kiosk.is_locked());
        locked.map(Kiosk::ask).is_some()
    }

    /// Watches a kiosk. True: a question is over the page.
    pub(super) fn watch_kiosk(&mut self, look: &Look, ctx: &Context) -> bool {
        let Some(kiosk) = &mut self.view.kiosk else { return false };
        let wish = kiosk.watch(ctx, look);
        let is_asking = kiosk.is_asking();
        match wish {
            Some(Wish::Leave) => if self.ends() { self.view.to_list = true },
            Some(Wish::Again) => self.begin_anew(),
            None => {}
        }
        is_asking
    }

    /// Everything a customer has left is dropped, the first page opens again.
    pub(super) fn begin_anew(&mut self) {
        self.cook.cancel();
        self.asked.clear();
        self.note.clear();
        (self.leave, self.clash, self.goal, self.rest, self.help) = (None, None, None, None, false);
        self.close_forms();
        for number in (0..self.tabs.len()).filter(|number| *number != self.at).collect::<Vec<_>>() {
            self.load_for_closing(number);
            self.close_forms();
        }
        (self.tabs, self.at) = (vec![Default::default()], 0);
        self.section = 0;
        self.begin_home();
    }
    fn close_forms(&mut self) {
        let mut forms: Vec<_> = self.over.drain(..).map(|window| window.f).collect();
        for wait in self.under.drain(..) { forms.extend(wait.over.into_iter().map(|window| window.f)) }
        match &mut self.page {
            Page::Own(_, window) => forms.push(window.f.clone()),
            Page::Home(home) => forms.extend(home.all().map(|window| window.f.clone())),
            _ => {}
        }
        // what a form answers to its closing does not matter: nobody is there to read it
        forms.iter().for_each(|form| { let _ = self.i.close_form(form, Value::Undefined, true); });
        self.i.asks.borrow_mut().clear();
        self.i.messages.borrow_mut().clear();
        (self.page, self.back, self.preview, self.pdf, self.paper, self.uses) = (Page::Start, None, None, None, None, None);
        self.find.clear();
    }

    /// The bar of a workplace: where the person is and the way back. A kiosk has it only away from its first page.
    pub(super) fn bare_bar(&mut self, look: &Look, ui: &mut Ui) {
        let is_framed = !self.view.mode.is_whole_screen();
        let full = ui.max_rect();
        if is_framed { chrome::bar(ui, full) }
        let is_kiosk = self.view.kiosk.is_some();
        let title = if self.at == 0 { self.caption.clone().unwrap_or_else(|| self.name.clone()) } else { self.names().pop().unwrap_or_default() };
        let (mut goes_back, mut menu) = (false, None);
        ui.horizontal_centered(|ui| {
            if !is_kiosk { sign(ui, self.dark); }
            if self.at > 0 { goes_back = if is_kiosk { plain_button(ui, look, icons::ARROW_LEFT, t!("Назад"), "").clicked() } else { icon_button(ui, look, icons::ARROW_LEFT, t!("Назад"), false).clicked() } }
            ui.add_space(4.0);
            let right = if is_framed { chrome::width() } else { 8.0 };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(right);
                if !is_kiosk {
                    let button = icon_button(ui, look, icons::ELLIPSIS, t!("Ещё"), false);
                    menu = egui::Popup::menu(&button).width(260.0).show(|ui| self.bare_menu(look, ui)).and_then(|shown| shown.inner);
                    if !self.user.0.is_empty() { caption(ui, look, &self.user.0) }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(title).font(bold(TEXT)).color(look.text)).truncate().selectable(false)));
            });
        });
        if goes_back { self.close_tab(self.at) }
        match menu { Some(Choice::User) => self.try_go(Leave::Out), Some(Choice::Quit) => self.try_go(Leave::Quit), Some(Choice::Keys) => self.help = true, None => {} }
    }
    fn bare_menu(&self, look: &Look, ui: &mut Ui) -> Option<Choice> {
        let has_users = !self.user.0.is_empty() && std::env::var_os("REGISTR_DEBUG").is_none();
        let lines = [
            (has_users, icons::USER, t!("Сменить пользователя"), "", Choice::User),
            (true, icons::CIRCLE_HELP, t!("Клавиши"), "F1", Choice::Keys),
            (true, icons::LOG_OUT, t!("Закрыть программу"), "", Choice::Quit),
        ];
        let chosen = lines.into_iter().filter(|line| line.0).fold(None, |chosen, (_, icon, label, note, choice)| if line(ui, look, Line { icon, label, note, ..Default::default() }).clicked() { Some(choice) } else { chosen });
        if chosen.is_some() { ui.close() }
        chosen
    }
}
#[derive(Debug, Clone, Copy)]
enum Choice { User, Keys, Quit }

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, RawInput, Rect};

    fn opened(mode: WindowMode, manner: Manner) -> (Work, Context) {
        let mut work = Work::begin(Path::new("../examples/savdo"), ":memory:", "Проба", false, Login::Env).unwrap();
        work.view.manner = manner;
        work.view.settle(mode);
        let ctx = Context::default();
        (0..3).for_each(|_| frame(&mut work, &ctx, vec![]));
        (work, ctx)
    }
    fn frame(work: &mut Work, ctx: &Context, events: Vec<Event>) { frame_of(work, ctx, 1024.0, events) }
    fn frame_of(work: &mut Work, ctx: &Context, wide: f32, events: Vec<Event>) {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(wide, 768.0))), events, focused: true, ..RawInput::default() };
        let _ = ctx.run_ui(input, |ui| work.draw(ui));
    }
    fn press(work: &mut Work, ctx: &Context, modifiers: Modifiers, key: Key) { frame(work, ctx, vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]); (0..3).for_each(|_| frame(work, ctx, vec![])) }

    #[test]
    fn workplace_opens_things_and_comes_back() {
        let (mut work, ctx) = opened(WindowMode::Workplace, Manner::default());
        let list = work.i.cfg.objects.iter().position(|object| object.kind == Kind::Catalog).unwrap();
        work.visit(list, false);
        frame(&mut work, &ctx, vec![]);
        assert_eq!(work.at, 1, "the list is beside the first page");
        press(&mut work, &ctx, Modifiers::COMMAND, Key::T);
        assert_eq!(work.tabs.len(), 2, "there are no tabs for a person here");
        press(&mut work, &ctx, Modifiers::COMMAND, Key::W);
        assert!(work.at == 0 && matches!(work.page, Page::Home(_)), "back on the first page");
    }

    #[test]
    fn field_keeps_the_focus_in_every_mode() {
        let monitor = [WindowMode::Normal, WindowMode::Workplace, WindowMode::FullscreenWorkplace, WindowMode::Kiosk].map(|mode| (mode, 1024.0));
        // the last one is a phone
        for (mode, wide) in monitor.into_iter().chain([(WindowMode::Normal, 390.0)]) {
            let (mut work, ctx) = opened(mode, Manner::default());
            let document = work.i.cfg.objects.iter().position(|object| object.name == "Реализация").unwrap();
            work.create(document, None, false);
            (0..3).for_each(|_| frame_of(&mut work, &ctx, wide, vec![]));
            // somewhere in the form there is a field to type into
            let has_field = (100..700).step_by(20).any(|height| {
                let pos = pos2(wide * 0.58, height as f32);
                let button = |pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                frame_of(&mut work, &ctx, wide, vec![Event::PointerMoved(pos), button(true)]);
                frame_of(&mut work, &ctx, wide, vec![button(false)]);
                frame_of(&mut work, &ctx, wide, vec![]);
                ctx.text_edit_focused()
            });
            assert!(has_field, "nothing takes the focus in {mode:?}, {wide}");
        }
    }

    #[test]
    fn locked_kiosk_does_not_close_without_the_code() {
        let manner = Manner { code: registr::users::sealed_code("2580").unwrap(), ..Manner::default() };
        let (mut work, ctx) = opened(WindowMode::Kiosk, manner);
        assert!(!work.may_close(), "the system may not close it");
        frame(&mut work, &ctx, vec![Event::Text("2580".into())]);
        assert!(work.goes_to_list(), "a worker with the code leaves it");
    }

    #[test]
    fn kiosk_without_a_code_closes() {
        let (mut work, _) = opened(WindowMode::Kiosk, Manner::default());
        assert!(work.may_close(), "nothing guards it");
    }

    #[test]
    fn kiosk_begins_anew_and_forgets_the_customer() {
        let (mut work, ctx) = opened(WindowMode::Kiosk, Manner::default());
        let list = work.i.cfg.objects.iter().position(|object| object.kind == Kind::Catalog).unwrap();
        work.visit(list, false);
        work.open_object(list, None);
        frame(&mut work, &ctx, vec![Event::Text("чужое".into())]);
        work.begin_anew();
        (0..3).for_each(|_| frame(&mut work, &ctx, vec![]));
        assert!(work.tabs.len() == 1 && work.at == 0, "only the first page is left");
        assert!(matches!(work.page, Page::Home(_)) && work.leave.is_none() && work.over.is_empty(), "nobody is asked about the changes");
    }

    #[test]
    fn kiosk_shows_the_form_that_was_chosen() {
        let (mut work, ctx) = opened(WindowMode::Kiosk, Manner { form: "CommonForm.РабочийСтолРуководителя".into(), ..Manner::default() });
        work.begin_anew();
        (0..3).for_each(|_| frame(&mut work, &ctx, vec![]));
        let Page::Home(home) = &mut work.page else { panic!("the first page is open") };
        assert_eq!(home.all().count(), 1, "one form and nothing else");
    }

    #[test]
    fn things_grow_for_a_finger() {
        let (mut work, _) = opened(WindowMode::Workplace, Manner::default());
        assert_eq!(work.view.scale(), 1.0, "a mouse");
        work.set_touched(true);
        assert_eq!(work.view.scale(), FINGER_SCALE, "after a touch");
    }
}
