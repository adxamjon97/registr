//! Several windows of the configurator: a page of its own window, two pages side by side, an arrangement that is kept. The mock-up is `docs/yangi-oynalar.html`.
use crate::edit;
use super::*;
use crate::look::Look;
use eframe::egui::{self, Id, Pos2, Rect, Ui, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

/// How a new window opens.
const SIZE: [f32; 2] = [900.0, 640.0];

/// A page in a window of its own.
#[derive(Clone, Debug)]
pub struct Extra { pub page: usize, number: u64, /** Where it was seen last, in points of the desktop. */ pub place: Option<Rect>, /** Where it has to open. */ wish: Option<Rect> }
/// Two pages side by side. The active one is that of the window; this is the other.
#[derive(Clone, Copy, Debug)]
pub struct Split { pub other: usize, /** The active one is the right one. */ pub is_right: bool }
/// A monitor in points: its name and place on the desktop.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor { pub name: String, pub place: Rect }
/// Windows with their pages, under a name. Pages are kept by their names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout { pub name: String, pub split: Option<(String, String)>, pub windows: Vec<(String, Rect)> }

#[derive(Default)]
pub struct Windows {
    pub all: Vec<Extra>, pub split: Option<Split>, next: u64,
    /// The window under the keyboard; `None`: the main one.
    pub active: Option<u64>,
    /// The window whose page is being drawn.
    drawn: Option<u64>,
    /// The page that is being drawn is not the one under the keyboard.
    pub quiet: bool,
    pub monitors: Vec<Monitor>, /** The main window on the desktop. */ pub main: Option<Rect>,
    pub layouts: Vec<Layout>, /** The name for a new one. */ pub name: String, read: bool,
}
impl Windows {
    /// The page at this number is gone: those behind it move.
    fn closed(&mut self, page: usize) {
        self.all.retain(|extra| extra.page != page);
        self.all.iter_mut().filter(|extra| extra.page > page).for_each(|extra| extra.page -= 1);
        self.split = self.split.filter(|split| split.other != page).map(|split| Split { other: split.other - usize::from(split.other > page), ..split });
    }
}

impl Layout {
    fn numbers(place: &Rect) -> String { [place.left(), place.top(), place.width(), place.height()].map(|side| side.round().to_string()).join(" ") }
    /// One line of the settings.
    #[must_use]
    pub fn to_text(&self) -> String {
        let split = self.split.as_ref().map(|(left, right)| format!("\t|{left}\t|{right}")).unwrap_or_default();
        let windows: String = self.windows.iter().map(|(page, place)| format!("\t{}={page}", Self::numbers(place))).collect();
        format!("{}{split}{windows}", self.name)
    }
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let mut parts = text.split('\t');
        let name = parts.next().filter(|name| !name.is_empty())?.to_string();
        let (halves, windows): (Vec<&str>, Vec<&str>) = parts.partition(|part| part.starts_with('|'));
        let split = if let [left, right] = halves[..] { Some((left[1..].to_string(), right[1..].to_string())) } else { None };
        let window = |part: &str| {
            let (sides, page) = part.split_once('=')?;
            let sides: Vec<f32> = sides.split(' ').filter_map(|side| side.parse().ok()).collect();
            let [left, top, wide, high] = sides[..] else { return None };
            Some((page.to_string(), Rect::from_min_size(pos2(left, top), vec2(wide, high))))
        };
        Some(Self { name, split, windows: windows.into_iter().filter_map(window).collect() })
    }
}

impl App {
    /// The editor of code under the keyboard.
    pub fn pane(&self) -> Id {
        match (self.windows.drawn, self.windows.split) {
            (Some(number), _) => edit::id().with(number),
            (None, Some(Split { is_right: true, .. })) => edit::id().with("right"),
            _ => edit::id(),
        }
    }

    pub(super) fn page_closed(&mut self, page: usize) { self.windows.closed(page) }

    /// The page on the screen goes into a window of its own; the main one shows its neighbour.
    pub fn put_out(&mut self) {
        if self.pages.is_empty() { return }
        let page = self.windows.active.and_then(|number| self.windows.all.iter().find(|extra| extra.number == number)).map_or(self.cur, |extra| extra.page);
        self.open_window(page, None);
        if self.windows.active.is_none() && self.pages.len() > 1 {
            let next = if self.cur > 0 { self.cur - 1 } else { 1 };
            self.select(next);
        }
    }
    fn open_window(&mut self, page: usize, wish: Option<Rect>) {
        self.windows.next += 1;
        self.windows.all.push(Extra { page, number: self.windows.next, place: None, wish });
        self.ctx.request_repaint();
    }

    /// Two pages side by side, or one again.
    pub fn split(&mut self) {
        if self.windows.split.take().is_some() || self.pages.is_empty() { return }
        // the same module may stand at both sides: the top of it and its end
        self.windows.split = Some(Split { other: self.cur, is_right: true });
        self.focus = Some("code");
    }
    /// A press in the other half makes it the active one.
    pub fn turn_split(&mut self) {
        let Some(split) = &mut self.windows.split else { return };
        std::mem::swap(&mut split.other, &mut self.cur);
        split.is_right = !split.is_right;
        self.complete.rows.clear();
        self.windows.active = None;
    }

    pub fn watch_monitors(&mut self, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else { return };
        // sizes of the desktop are in dots of the screen
        let scale = window.scale_factor() as f32;
        let monitors = window.available_monitors().enumerate().map(|(index, monitor)| {
            let (at, size) = (monitor.position(), monitor.size());
            Monitor { name: monitor.name().unwrap_or_else(|| (index + 1).to_string()), place: Rect::from_min_size(pos2(at.x as f32, at.y as f32) / scale, vec2(size.width as f32, size.height as f32) / scale) }
        }).collect();
        self.windows.monitors = monitors;
        self.windows.main = self.ctx.input(|input| input.viewport().outer_rect);
    }

    /// Draws the windows of their own. `page` draws a page, `over` what stands over it in the active window.
    pub fn draw_windows(&mut self, look: &Look, page: fn(&mut App, &Look, &mut Ui), over: fn(&mut App, &Look, &Context)) {
        let ctx = self.ctx.clone();
        if ctx.input(|input| input.viewport().focused == Some(true)) { self.windows.active = None }
        for extra in self.windows.all.clone() {
            if extra.page >= self.pages.len() { self.windows.all.retain(|own| own.number != extra.number); continue }
            let (_, title, is_dirty) = self.title(extra.page);
            let title = format!("{}{title}", if is_dirty { "● " } else { "" });
            let mut builder = ViewportBuilder::default().with_title(title).with_inner_size(SIZE).with_icon(crate::view::logo(64));
            if let Some(place) = extra.wish { builder = builder.with_position(place.min).with_inner_size(place.size()) }

            let (back, split) = (std::mem::replace(&mut self.cur, extra.page), self.windows.split.take());
            let mut is_closed = false;
            self.windows.drawn = Some(extra.number);
            ctx.show_viewport_immediate(ViewportId::from_hash_of(("page", extra.number)), builder, |ui, _| {
                let ctx = ui.ctx().clone();
                let (focused, closed, place) = ctx.input(|input| (input.viewport().focused, input.viewport().close_requested(), input.viewport().outer_rect));
                if focused == Some(true) { self.windows.active = Some(extra.number) }
                let is_active = self.windows.active == Some(extra.number);
                if let Some(own) = self.windows.all.iter_mut().find(|own| own.number == extra.number) { own.place = place.or(own.place) }
                // the page stays among the tabs of the main window
                is_closed = closed || is_active && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::W));
                if is_closed { ctx.send_viewport_cmd(ViewportCommand::Close); return }
                self.windows.quiet = !is_active;
                if is_active { crate::view::shortcuts(self, &ctx) }
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(look.bg)).show(ui, |ui| page(self, look, ui));
                if is_active { over(self, look, &ctx) }
                self.windows.quiet = false;
            });
            let shown = std::mem::replace(&mut self.cur, back.min(self.pages.len().saturating_sub(1)));
            self.windows.split = self.windows.split.or(split);
            self.windows.drawn = None;
            if is_closed { self.windows.all.retain(|own| own.number != extra.number); self.windows.active = None; ctx.request_repaint(); continue }
            // a way to another module stays in the window where it began
            if let Some(own) = self.windows.all.iter_mut().find(|own| own.number == extra.number) { own.page = shown }
        }
    }

    /// What a page is called between starts.
    fn page_name(&self, page: usize) -> Option<String> {
        let project = self.project.as_ref()?;
        Some(match self.pages.get(page)? {
            Page::Module(file, _) => format!("module:{}", project.files[*file].name),
            Page::Form(file, _) => format!("form:{}", project.files[*file].name),
            Page::Object(object, _) => { let object = &project.cfg.objects[*object]; format!("object:{}.{}", object.kind.ru(), object.name) }
            Page::Graph => "graph:".into(),
            Page::Layout(page) => format!("layout:{}", page.name),
            Page::Plugins(_) => "plugins".into(),
            _ => return None,
        })
    }
    /// Opens a page by that name; gives its number.
    fn page_of(&mut self, name: &str) -> Option<usize> {
        let project = self.project.clone()?;
        let (kind, name) = name.split_once(':')?;
        match kind {
            "module" => self.go(project.file(name)?, 0, 0),
            "form" => self.go_form(project.file(name)?),
            "layout" => self.go_layout(project.layout(name)?),
            "object" => { let (kind, name) = name.split_once('.')?; let kind = Kind::ALL.into_iter().find(|own| own.ru() == kind)?; self.go_object(project.cfg.find(kind, &name.to_lowercase())?) }
            _ => self.go_graph(),
        }
        Some(self.cur)
    }

    pub fn read_layouts(&mut self) {
        if std::mem::replace(&mut self.windows.read, true) || cfg!(test) { return }
        let Some(project) = &self.project else { return };
        self.windows.layouts = crate::bases::Bases::load().layouts_of(&project.source.path);
    }
    fn keep_layouts(&mut self) {
        if cfg!(test) { return }
        let Some(project) = &self.project else { return };
        let mut kept = crate::bases::Bases::load();
        kept.keep_layouts(&project.source.path, &self.windows.layouts);
        if let Err(why) = kept.save() { self.status = why }
    }

    /// Windows as they stand now, under the name that was typed.
    pub fn keep_layout(&mut self) {
        let name = self.windows.name.trim().replace(['\t', '\n', '='], " ");
        let name = if name.is_empty() { t!("Мониторов: {count}", count = self.windows.monitors.len().max(1)) } else { name };
        let split = self.windows.split.and_then(|split| { let (one, two) = (self.page_name(self.cur)?, self.page_name(split.other)?); Some(if split.is_right { (two, one) } else { (one, two) }) });
        let spot = |extra: &Extra| extra.place.or(extra.wish).unwrap_or(Rect::from_min_size(Pos2::ZERO, SIZE.into()));
        let windows = self.windows.all.iter().filter_map(|extra| Some((self.page_name(extra.page)?, spot(extra)))).collect();
        self.windows.layouts.retain(|layout| layout.name != name);
        self.windows.layouts.push(Layout { name: name.clone(), split, windows });
        self.windows.name.clear();
        self.keep_layouts();
        self.status = t!("Расположение «{name}» сохранено", name);
    }
    pub fn forget_layout(&mut self, index: usize) { self.windows.layouts.remove(index); self.keep_layouts() }

    pub fn take_layout(&mut self, index: usize) {
        let Some(layout) = self.windows.layouts.get(index).cloned() else { return };
        let here = self.cur;
        (self.windows.all, self.windows.split) = (vec![], None);
        for (name, place) in layout.windows { if let Some(page) = self.page_of(&name) { self.open_window(page, Some(place)) } }
        let halves = layout.split.and_then(|(left, right)| Some((self.page_of(&left)?, self.page_of(&right)?)));
        match halves { Some((other, right)) => { self.select(right); self.windows.split = Some(Split { other, is_right: true }) } None => self.select(here.min(self.pages.len().saturating_sub(1))) }
        self.status = t!("Открыто расположение «{name}»", name = layout.name);
    }

    pub fn keep_fresh(&mut self) {
        if cfg!(test) { return }
        let mut kept = crate::bases::Bases::load();
        kept.taste.stale = !self.fresh;
        if let Err(why) = kept.save() { self.status = why }
    }
    pub(super) fn go_windows(&mut self) {
        self.read_layouts();
        let at = self.pages.iter().position(|page| matches!(page, Page::Windows)).unwrap_or_else(|| { self.pages.push(Page::Windows); self.pages.len() - 1 });
        self.select(at);
        self.focus = None;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand_of};
    use super::*;
    fn opened(name: &str) -> Stand {
        let mut stand = stand_of(name, "../examples/savdo");
        for module in ["ОбщийМодуль.Торговля", "Документ.Реализация.ObjectModule"] { let file = stand.app.project.as_ref().unwrap().file(module).unwrap(); stand.app.go(file, 0, 0) }
        stand.turn();
        stand
    }

    #[test]
    fn a_page_goes_into_a_window_and_stays_a_tab() {
        let mut stand = opened("windows");
        stand.app.command(Cmd::NewWindow);
        assert_eq!((stand.app.windows.all[0].page, stand.app.cur, stand.app.pages.len()), (1, 0, 2), "the main window shows the other page");
        stand.turn();
        assert_eq!(stand.app.windows.all.len(), 1, "the window is drawn: {}", stand.app.status);
        stand.app.close(0, true);
        assert_eq!(stand.app.windows.all[0].page, 0, "the window keeps its page when another is closed");
        stand.app.close(0, true);
        assert!(stand.app.windows.all.is_empty(), "and goes with its own");
    }

    #[test]
    fn two_halves_have_editors_of_their_own() {
        let mut stand = opened("split");
        stand.app.command(Cmd::Split);
        stand.turn();
        let right = stand.app.pane();
        stand.app.select(0);
        assert_eq!((stand.app.cur, stand.app.windows.split.unwrap().other), (0, 1), "a tab opens in the active half");
        stand.turn();
        stand.app.turn_split();
        assert_eq!(stand.app.cur, 1, "a press makes the other half active");
        assert_ne!(stand.app.pane(), right, "each half has its own editor");
        stand.app.command(Cmd::Split);
        assert!(stand.app.windows.split.is_none(), "one page again");
    }

    #[test]
    fn an_arrangement_is_kept_and_opened() {
        let mut stand = opened("layout");
        stand.app.command(Cmd::NewWindow);
        stand.app.windows.all[0].place = Some(Rect::from_min_size(pos2(1920.0, 40.0), vec2(800.0, 600.0)));
        stand.app.windows.name = "Дома".into();
        stand.app.keep_layout();
        let kept = stand.app.windows.layouts[0].clone();
        assert_eq!(Layout::from_text(&kept.to_text()), Some(kept.clone()), "{}", kept.to_text());
        assert_eq!(kept.windows[0].0, "module:Документ.Реализация.ObjectModule", "a page is known by its name");

        while !stand.app.pages.is_empty() { stand.app.close(0, true) }
        stand.app.take_layout(0);
        assert_eq!((stand.app.windows.all.len(), stand.app.pages.len()), (1, 1), "the window is back with its page");
    }
}
