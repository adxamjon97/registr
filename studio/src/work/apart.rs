//! Pages of the program in windows of their own, for those who have several monitors. A window has the state that a tab has in the main one; the base, the session and the modules are common.
use super::tabs::{Face, Place};
use super::*;
use eframe::egui::{Rect, ViewportBuilder, ViewportCommand, ViewportId};

/// How a new window opens.
const SIZE: [f32; 2] = [980.0, 700.0];

/// Everything that belongs to one window. While a window is drawn, that of the main one lies here instead.
struct Inner {
    tabs: Vec<Place>, at: usize, page: Page, over: Vec<Managed>, under: Vec<Waits>, find: String, back: Option<Box<Window>>, all: bool, section: usize,
    preview: Option<Preview>, pdf: Option<PaperView>, paper: Option<(Rc<registr::objects::Obj>, String)>, uses: Option<Uses>, cook: Cook, note: String, told: (String, Instant),
    focus: Option<Id>, reach: bool, goal: Option<(usize, usize)>, rest: Option<usize>, sought: (String, Instant), asked: Vec<Question>, leave: Option<Leave>, clash: Option<(Merge, Again)>, rows: rows::Rows, jump: Option<Box<crate::input::Dialog>>,
}
/// A window beside the main one. `depth`: how long the way to its page was; when it is shorter, the page has been left.
pub(super) struct Apart { number: u64, inner: Inner, depth: usize, /** On the desktop, to put it there again. */ place: Option<Rect> }
impl Apart {
    fn has(&self, form: &Rc<registr::objects::Obj>) -> bool { self.inner.over.iter().any(|own| Rc::ptr_eq(&own.f, form)) || self.inner.page.own().is_some_and(|own| Rc::ptr_eq(&own.f, form)) }
    pub(super) fn form_of(&mut self, form: &Rc<registr::objects::Obj>) -> Option<&mut Managed> { self.inner.over.iter_mut().find(|own| Rc::ptr_eq(&own.f, form)).or_else(|| self.inner.page.form_of(form)) }
}

impl Work {
    fn swap(&mut self, index: usize) {
        let Some(Apart { inner, .. }) = self.apart.get_mut(index) else { return };
        macro_rules! change { ($($name:ident),*) => { $(std::mem::swap(&mut self.$name, &mut inner.$name);)* } }
        change!(tabs, at, page, over, under, find, back, all, section, preview, pdf, paper, uses, cook, note, told, focus, reach, goal, rest, sought, asked, leave, clash, rows, jump);
    }
    fn index_of(&self, number: u64) -> Option<usize> { self.apart.iter().position(|own| own.number == number) }

    /// Whether a tab may have a window of its own: a workplace and a kiosk are one window.
    pub(super) fn may_part(&self, tab: usize) -> bool { !self.mode().is_bare() && !self.pinned(tab) && self.free() && !self.is_apart }
    /// The tab goes into a window of its own.
    pub(super) fn part(&mut self, tab: usize) {
        if !self.may_part(tab) { return }
        let seen = self.at;
        self.turn(tab);
        let depth = self.names().len();
        self.store();
        let place = self.tabs.remove(tab);
        if self.tabs.is_empty() { self.tabs.push(Place::default()) }
        let next = if seen > tab { seen - 1 } else { seen.min(self.tabs.len() - 1) };
        self.load(next);

        let base = self.cook.base().to_string();
        let cook = Cook::new(&self.i.cfg.root.clone(), &base, Login::Pass(self.i.pass()));
        let inner = Inner {
            tabs: vec![Place::default()], at: 0, page: place.page, over: place.over, under: place.under, find: place.find, back: place.back, all: place.all, section: place.section,
            preview: place.preview, pdf: place.pdf, paper: place.paper, uses: place.uses, cook, note: String::new(), told: (String::new(), Instant::now()),
            focus: None, reach: false, goal: None, rest: None, sought: (String::new(), Instant::now()), asked: vec![], leave: None, clash: None, rows: Default::default(), jump: None,
        };
        self.parted += 1;
        self.apart.push(Apart { number: self.parted, inner, depth, place: None });
    }
    /// A thing of a list: over it, or in a window of its own when the person wants so.
    pub(super) fn show_object(&mut self, meta: usize, id: [u8; 16]) {
        if !self.taste.apart || self.is_apart || self.mode().is_bare() || !self.free() { return self.open_object(meta, Some(id)) }
        let list = self.at;
        self.aside((meta, id));
        // what has not opened says why in the tab
        if self.at != list && self.names().len() > 1 { self.part(self.at); if self.at != list { self.turn(list) } }
    }

    /// The form stands in another window: that one comes forward.
    pub(super) fn in_window(&mut self, form: &Rc<registr::objects::Obj>) -> bool {
        let Some(own) = self.apart.iter().find(|own| own.has(form)) else { return false };
        self.forward = Some(own.number);
        true
    }
    pub(super) fn close_in_windows(&mut self, form: &Rc<registr::objects::Obj>) { for own in &mut self.apart { own.inner.over.retain(|own| !Rc::ptr_eq(&own.f, form)) } }

    /// All windows become tabs again: before the end, so that each is asked about.
    pub(super) fn gather(&mut self) {
        for index in 0..self.apart.len() {
            self.swap(index);
            self.store();
            self.swap(index);
        }
        for own in std::mem::take(&mut self.apart) { self.tabs.extend(own.inner.tabs.into_iter().filter(|place| !place.is_empty())) }
    }
    /// The face of each window, for the question whether anything is unsaved.
    pub(super) fn are_windows_clean(&self) -> bool { self.apart.iter().all(|own| own.inner.over.is_empty() && own.inner.under.is_empty() && !matches!(&own.inner.page, Page::Form(form) if form.changed)) }

    pub(super) fn draw_apart(&mut self, look: &Look, ctx: &Context) {
        let numbers: Vec<u64> = self.apart.iter().map(|own| own.number).collect();
        for number in numbers {
            let Some(index) = self.index_of(number) else { continue };
            // a form that lets nothing else be touched stands in one of the others
            let is_blocked = self.held() || self.apart.iter().any(|own| own.number != number && own.inner.over.last().is_some_and(|own| self.i.blocks_all(&own.f)));
            let forward = self.forward.take_if(|own| *own == number).is_some();
            self.swap(index);
            self.is_apart = true;
            let place = self.window(look, ctx, number, is_blocked, forward);
            self.is_apart = false;

            // what has opened beside the page goes to the main window
            if self.at != 0 { self.turn(0) }
            let more: Vec<Place> = if self.at == 0 { self.tabs.drain(1..).collect() } else { vec![] };
            let is_left = self.free() && (self.bare() || self.names().len() < self.apart[index].depth && !self.dirty());
            if is_left { self.drop_own() }
            self.swap(index);
            self.apart[index].place = place.or(self.apart[index].place);
            if is_left { self.apart.remove(index); self.refreshed(); ctx.request_repaint(); }
            if !more.is_empty() { let first = self.tabs.len(); self.tabs.extend(more); self.turn(first); ctx.request_repaint(); }
        }
    }
    /// What is under the closed window may show what was written in it.
    fn refreshed(&mut self) { if self.over.is_empty() { if let Page::List(list) = &mut self.page { list.refresh(&self.i, None) } else { self.i.refresh_lists() } } }

    /// One window; gives its place on the desktop.
    fn window(&mut self, look: &Look, ctx: &Context, number: u64, is_blocked: bool, forward: bool) -> Option<Rect> {
        let Face { names, dirty, .. } = self.face();
        let title = format!("{}{} — {}", if dirty { "● " } else { "" }, names.last().map_or("", String::as_str), self.name);
        let builder = ViewportBuilder::default().with_title(title).with_inner_size(SIZE).with_icon(crate::view::logo(64));
        let mut place = None;
        ctx.show_viewport_immediate(ViewportId::from_hash_of(("apart", number)), builder, |ui, _| {
            let ctx = ui.ctx().clone();
            if forward { ctx.send_viewport_cmd(ViewportCommand::Focus) }
            let (is_closed, has_events, spot) = ctx.input(|input| (input.viewport().close_requested(), !input.events.is_empty(), input.viewport().outer_rect));
            place = spot;
            if has_events { self.i.act(true); }
            self.climb();
            if self.free() && !is_blocked {
                if is_closed || ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::W)) { self.try_go(Leave::Shut) }
                self.keys(&ctx);
            }
            egui::CentralPanel::default().frame(Frame::NONE.fill(look.bg)).show(ui, |ui| {
                if is_blocked { ui.disable() }
                self.body(look, ui);
            });
            self.toast(look, &ctx);
            if self.questions(look, &ctx) { return }
            if let Some(focus) = self.focus.take() { ctx.memory_mut(|memory| memory.request_focus(focus)); ctx.request_repaint() }
        });
        place
    }

    #[cfg(test)]
    pub(super) fn apart_titles(&mut self) -> Vec<String> { (0..self.apart.len()).map(|index| { self.swap(index); let names = self.names(); self.swap(index); names.last().cloned().unwrap_or_default() }).collect() }
    #[cfg(test)]
    pub(super) fn in_apart(&mut self, index: usize, act: impl FnOnce(&mut Work)) { self.swap(index); act(self); self.swap(index) }
}
