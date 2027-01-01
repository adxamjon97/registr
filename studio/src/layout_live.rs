//! The code that fills a template at the left of it and the document that comes out at the right: both change as a person types. The mockup is `docs/maket.html`.
//! The code is tried on the base of the project, which is only read. It is kept beside the settings of the studio, a module gets it by a copy.
use crate::icons;
use crate::layout_edit::LayoutPage;
use crate::look::{self, Look, SMALL, TEXT, bold, icon_button, sans};
use crate::project::Project;
use crate::sheets::Draw;
use crate::text::Text;
use eframe::egui::{self, Align, Color32, Context, Frame, Id, Layout, Margin, Panel, Popup, Rect, RichText, ScrollArea, Sense, Ui, vec2};
use registr::db::Stopper;
use registr::layout_try::{self as trial, Ask, Tried};
use registr::pages::Lay;
use registr::sheet::Data;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long nobody types before the code runs.
const PAUSE: Duration = Duration::from_millis(400);
/// The narrowest window with three panes beside each other.
const WIDE: f32 = 760.0;

/// What a run was of: the template, the code, the sample.
type Of = (usize, u64, Option<[u8; 16]>);

pub struct Live {
    pub text: Text, kept: PathBuf,
    sample: Option<[u8; 16]>,
    /// What was seen the last time and since when it stands still.
    seen: Option<(Of, Instant)>, run: Option<Of>,
    wait: Option<Receiver<Result<Tried, String>>>, stop: Arc<Mutex<Option<Stopper>>>,
    pub done: Option<Result<Tried, String>>, shown: Option<(Data, Lay)>,
}

/// The file of a template: its name by the path, whatever signs the path has.
fn file_of(path: &Path) -> PathBuf {
    let mut made = std::hash::DefaultHasher::new();
    path.hash(&mut made);
    crate::bases::trials().join(format!("{:016x}.bsl", made.finish()))
}

impl Live {
    pub fn open(page: &LayoutPage, project: &Project) -> Self {
        let kept = file_of(page.draft.path());
        let text = std::fs::read_to_string(&kept).unwrap_or_else(|_| trial::outline(&project.cfg, page.object, &page.data));
        Self { text: Text::new(&text), kept, sample: None, seen: None, run: None, wait: None, stop: Default::default(), done: None, shown: None }
    }
    /// The first code again.
    fn anew(&mut self, page: &LayoutPage, project: &Project) { self.text.put_lines(0, self.text.lines().len(), trial::outline(&project.cfg, page.object, &page.data).trim_end_matches('\n')); }
    fn halt(&mut self) { if let Some(stop) = self.stop.lock().ok().and_then(|mut stop| stop.take()) { stop.stop() } self.wait = None }
    /// Takes what has come and runs again when something has changed and nobody types.
    fn tick(&mut self, context: &Context, page: &LayoutPage, project: &Project, base: &str) {
        let come = self.wait.as_ref().and_then(|wait| match wait.try_recv() { Ok(done) => Some(done), Err(TryRecvError::Disconnected) => Some(Err(t!("Внутренняя ошибка").into())), Err(TryRecvError::Empty) => None });
        if let Some(done) = come {
            self.wait = None;
            // the last good document stays while the code has an error
            if let Some(data) = done.as_ref().ok().filter(|done| done.fault.is_empty() || self.shown.is_none()).and_then(Tried::data) { let lay = Lay::of(&data, &BTreeSet::new()); self.shown = Some((data, lay)) }
            self.done = Some(done);
        }
        let of = (page.version, self.text.edits, self.sample);
        if self.run == Some(of) { return }
        let since = match self.seen { Some((seen, since)) if seen == of => since, _ => { self.seen = Some((of, Instant::now())); Instant::now() } };
        let left = if self.run.is_none() { Duration::ZERO } else { PAUSE.saturating_sub(since.elapsed()) };
        if !left.is_zero() { return context.request_repaint_after(left) }
        self.halt();
        self.run = Some(of);
        let code = self.text.text();
        let _ = std::fs::create_dir_all(crate::bases::trials()).and_then(|()| std::fs::write(&self.kept, &code));
        let ask = Ask { cfg: project.cfg.clone(), base: base.trim().into(), layout: page.draft.text().into(), path: page.draft.path().into(), code, object: page.object, sample: self.sample };
        let (give, take) = channel();
        self.wait = Some(take);
        // a run that was stopped keeps its own handle
        let stop: Arc<Mutex<Option<Stopper>>> = Default::default();
        self.stop = stop.clone();
        let context = context.clone();
        std::thread::spawn(move || {
            let begun = |own| if let Ok(mut stop) = stop.lock() { *stop = Some(own) };
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| trial::run(&ask, begun))).unwrap_or_else(|_| Err(t!("Внутренняя ошибка").into()));
            if let Ok(mut stop) = stop.lock() { *stop = None }
            let _ = give.send(done);
            context.request_repaint();
        });
    }
}
impl Drop for Live { fn drop(&mut self) { self.halt() } }

/// The code and the result around the template, which is drawn after them: at its sides, or under it in a narrow window.
pub fn panes(ui: &mut Ui, look: &Look, live: &mut Live, page: &LayoutPage, project: &Project, base: &str) {
    live.tick(ui.ctx(), page, project, base);
    let room = ui.available_rect_before_wrap();
    let frame = || Frame::NONE.fill(look.bg).inner_margin(Margin::symmetric(10, 8));
    if room.width() > WIDE {
        Panel::left("layout-code").default_size(room.width() * 0.32).size_range(220.0..=room.width() * 0.5).frame(frame()).show(ui, |ui| code(ui, look, live, page, project));
        Panel::right("layout-result").default_size(room.width() * 0.32).size_range(220.0..=room.width() * 0.5).frame(frame()).show(ui, |ui| result(ui, look, live));
    } else {
        Panel::bottom("layout-result-low").exact_size(room.height() * 0.34).frame(frame()).show(ui, |ui| result(ui, look, live));
        Panel::bottom("layout-code-low").exact_size(room.height() * 0.3).frame(frame()).show(ui, |ui| code(ui, look, live, page, project));
    }
}
/// The name of a pane with its buttons at the right.
fn title(ui: &mut Ui, words: &str, buttons: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
        buttons(ui);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(words).font(bold(TEXT))).truncate()));
    });
}
fn code(ui: &mut Ui, look: &Look, live: &mut Live, page: &LayoutPage, project: &Project) {
    title(ui, t!("Запрос или код"), |ui| {
        if icon_button(ui, look, icons::COPY, t!("Скопировать код для модуля"), false).clicked() { ui.ctx().copy_text(live.text.text()) }
        if icon_button(ui, look, icons::UNDO_2, t!("Код по областям макета"), false).clicked() { live.anew(page, project) }
    });
    look::caption(ui, look, &t!("Код видит {layout}, {paper} и {printed}. База только читается", layout = trial::SEEN[0], paper = trial::SEEN[1], printed = trial::SEEN[2]));
    ui.add_space(4.0);
    let none = Default::default();
    let show = crate::edit::Show {
        id: Id::unique("layout-code-text"), still: false, differs: None, first: None, marks: &[], points: &none, stop: 0, popup: false, reveal: false, change: None, times: None,
        sight: crate::sight::Sight { burden: false, author: false, authors: false, ..Default::default() }, who: None, burdens: &[], explained: None,
    };
    let place = ui.available_rect_before_wrap();
    ui.scope_builder(egui::UiBuilder::new().max_rect(place).id_salt("layout-code-text"), |ui| crate::edit::show(ui, look, &mut live.text, &show));
}
fn result(ui: &mut Ui, look: &Look, live: &mut Live) {
    let samples = live.done.as_ref().and_then(|done| done.as_ref().ok()).map(|done| (done.samples.clone(), done.sample)).unwrap_or_default();
    title(ui, t!("Результат"), |ui| {
        if live.wait.is_some() { ui.spinner(); }
        if samples.0.is_empty() { return }
        let now = samples.0.iter().find(|one| Some(one.0) == samples.1).map_or("", |one| one.1.as_str());
        let chosen = look::plain_button(ui, look, icons::CHEVRON_DOWN, t!("Образец"), "").on_hover_text(now);
        Popup::menu(&chosen).width(300.0).gap(4.0).show(|ui| ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (id, name) in &samples.0 { if look::line(ui, look, look::Line { icon: if Some(*id) == samples.1 { icons::CHECK } else { "" }, label: name, ..Default::default() }).clicked() { live.sample = Some(*id) } }
        }));
    });
    let (fault, messages) = match &live.done { Some(Ok(done)) => (done.fault.as_str(), &done.messages[..]), Some(Err(why)) => (why.as_str(), &[][..]), None => ("", &[][..]) };
    if !fault.is_empty() { ui.label(RichText::new(fault).color(look.err).font(sans(SMALL))); }
    for message in messages.iter().take(5) { look::caption(ui, look, message) }
    ui.add_space(4.0);
    let Some((data, lay)) = &live.shown else { return };
    let size = vec2(lay.wide, lay.tops.last().copied().unwrap_or(0.0));
    // the whole width is seen, as on paper
    let zoom = ((ui.available_width() - 14.0) / size.x.max(1.0)).clamp(0.45, 1.3);
    ScrollArea::both().id_salt("layout-result").auto_shrink(false).show(ui, |ui| {
        let (place, _) = ui.allocate_exact_size(size * zoom, Sense::hover());
        let paper = Rect::from_min_size(place.min, vec2(place.width().max(ui.clip_rect().width() - 14.0), place.height().max(40.0)));
        ui.painter().rect_filled(paper, 2.0, if look.dark { Color32::from_rgb(30, 32, 36) } else { Color32::WHITE });
        lay.draw(ui.painter(), data, 0, lay.rows(), place.min, zoom, look.dark);
    });
}
