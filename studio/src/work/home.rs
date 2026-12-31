//! The first page: what is needed often, forms the configuration puts here, what was opened. The mockup is `docs/jurnal.html`.
use super::*;
use crate::page::{self as paper, Board, Go as Way};
use registr::pageboard::Kept;
use registr::home::Home as Plan;
use registr::settings::Store;
use registr::value::{DAY, date_text, now};

/// A form in its place on the page. `Err`: why it has not opened; `None`: it did not want to.
struct Piece { name: String, high: u32, w: Result<Option<Box<Managed>>, String> }
/// What stands among the things that are often needed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Often { Open(usize), New(usize), Act(usize) }
pub(super) struct Home { columns: Vec<Vec<Piece>>, wide: bool, /** The form a person works in: keys and messages are for it. */ at: Option<(usize, usize)>, /** Forms this user has put away, with their titles: a form that is not open has none to tell. */ hidden: Vec<(String, String)>, often: Vec<Often>, /** Pages of blocks for this user and the one that is seen. */ boards: Vec<Kept>, pub(super) board: Option<Box<Board>> }
/// The most of them that are shown, and so many are there from the beginning.
const OFTEN: (usize, usize) = (6, 4);
/// And so many at the top of a section.
const IN_SECTION: usize = 5;
/// Under this name the base keeps what a user has put away.
const KEPT: (&str, &str) = ("НачальнаяСтраница", "Скрыто");
/// The page this user looks at first.
const PAGE: &str = "Страница";
/// A line of a form, the measure of heights in the configuration.
const LINE: f32 = 28.0;
/// Without a height a form gets so many lines.
const LINES: u32 = 11;

impl Home {
    pub(super) fn active(&self) -> Option<&Managed> { let (c, k) = self.at?; self.columns.get(c)?.get(k)?.w.as_ref().ok()?.as_deref() }
    pub(super) fn active_mut(&mut self) -> Option<&mut Managed> { let (c, k) = self.at?; self.columns.get_mut(c)?.get_mut(k)?.w.as_mut().ok()?.as_deref_mut() }
    pub(super) fn all(&mut self) -> impl Iterator<Item = &mut Managed> { self.columns.iter_mut().flatten().filter_map(|p| p.w.as_mut().ok()?.as_deref_mut()) }
    /// Its module has closed the form.
    pub(super) fn closed(&mut self, f: &Rc<registr::objects::Obj>) { for c in &mut self.columns { for p in c { if matches!(&p.w, Ok(Some(w)) if Rc::ptr_eq(&w.f, f)) { p.w = Ok(None) } } } }
}
/// When a thing was opened, in one word.
fn when(t: i64) -> String { if t == 0 { return String::new() } match now().div_euclid(DAY) - t.div_euclid(DAY) { 0 => date_text(t, "HH:mm"), 1 => t!("вчера").into(), _ => look::day(t) } }

impl Work {
    /// The first page opens before anything else and stays: it is the first tab, without a cross.
    pub(super) fn begin_home(&mut self) {
        let plan = match self.i.home() { Ok(p) => p.unwrap_or_default(), Err(x) => { self.note = t!("Начальная страница: {x}", x); Plan::default() } };
        let plan = match (self.mode(), self.manner().form.trim()) {
            (registr::window_mode::WindowMode::Kiosk, form) if !form.is_empty() => Plan { columns: vec![vec![registr::home::Piece { form: form.into(), height: 0 }]], wide: false },
            _ => plan,
        };
        let hidden: Vec<(String, String)> = self.i.settings(Store::System, KEPT.0).unwrap_or_default().into_iter().find(|x| x.0 == KEPT.1).map(|x| x.1.text()).unwrap_or_default().lines().map(|l| l.split_once('\t').unwrap_or((l, ""))).map(|(n, t)| (n.into(), t.into())).collect();
        let columns = plan.columns.into_iter().map(|c| c.into_iter().map(|p| Piece { w: if hidden.iter().any(|x| x.0 == p.form) { Ok(None) } else { self.piece(&p.form) }, name: p.form, high: p.height }).collect()).collect();
        self.page = Page::Home(Home { columns, wide: plan.wide, at: None, hidden, often: self.often(), boards: vec![], board: None }.into());
        self.begin_boards(None);
        self.homed = true;
        self.asks()
    }
    /// Finds the pages anew and opens one: with this key, or the one the user has chosen, or the first.
    fn begin_boards(&mut self, key: Option<&str>) {
        let all = match self.i.boards() { Ok(v) => v, Err(x) => { self.note = x.to_string(); vec![] } };
        let kept = key.map(String::from).or_else(|| self.i.settings(Store::System, KEPT.0).unwrap_or_default().into_iter().find(|x| x.0 == PAGE).map(|x| x.1.text()));
        let one = match kept.as_deref() { Some("") => None, k => k.and_then(|k| all.iter().find(|x| x.key == k)).or_else(|| all.iter().find(|x| x.page.is_ok())) }.cloned();
        if let Page::Home(h) = &mut self.page { (h.boards, h.board) = (all, one.map(|k| Board::open(k).into())) }
    }
    pub(super) fn page_changed(&self) -> bool { matches!(&self.page, Page::Home(h) if h.board.as_ref().is_some_and(|b| b.unsaved())) }
    /// What the page of blocks has asked for.
    pub(super) fn go_page(&mut self, x: Way, new: bool) {
        match x {
            Way::Turn(n) => {
                let Page::Home(h) = &mut self.page else { return };
                let k = n.and_then(|n| h.boards.get(n)).cloned();
                let key = k.as_ref().map_or(String::new(), |k| k.key.clone());
                h.board = k.map(|k| Board::open(k).into());
                if let Err(x) = self.i.keep_settings(&[(Store::System, KEPT.0, PAGE, Some(Value::str(&key)))]) { self.note = x.to_string() }
            }
            Way::Fresh => if let Page::Home(h) = &mut self.page { h.board = Some(Board::fresh().into()) },
            Way::Again(k) => self.begin_boards(Some(&k)),
            Way::Thing(m, id) => self.aside((m, id)),
            Way::List(m) => { self.visit(m, new); self.count(Often::Open(m)) }
            Way::New(m) => self.to_often(Often::New(m), true),
            Way::Report(m, v, span) => { self.visit(m, true); if let Page::Report(w) = &mut self.page { if w.r.meta == m { w.show(&self.i, &v, span) } } }
        }
    }
    fn piece(&self, name: &str) -> Result<Option<Box<Managed>>, String> {
        // a form that opens itself is not for a tab of its own
        let r = self.i.create_form(name, &Value::Undefined).and_then(|f| match f { Some(f) => self.i.show_form(&f).map(|y| { self.i.asks.borrow_mut().retain(|a| !matches!(a, Ask::Open(x) if Rc::ptr_eq(x, &f))); y.then_some(f) }), None => Ok(None) });
        match r { Ok(f) => Ok(f.map(|f| { let mut w = Managed::new(f); w.small = true; w.say(&self.i, Ok(())); w.into() })), Err(x) => { self.i.messages.borrow_mut().clear(); self.i.marks.borrow_mut().clear(); Err(x.to_string()) } }
    }
    pub(super) fn to_home(&mut self) { if self.homed { self.turn(0); self.goal = (self.names().len() > 1).then_some((0, usize::MAX)) } }
    /// Something else opens: the page stays in its tab, a new one is beside it.
    pub(super) fn step_aside(&mut self) { if matches!(self.page, Page::Home(_)) { let note = std::mem::take(&mut self.note); self.beside_tab(); self.note = note } }

    // ---- what is often needed
    fn often_file(&self) -> PathBuf { self.kept.with_file_name("recent").join(format!("{:016x}.often.txt", mark(&self.mine()))) }
    fn often_name(&self, x: Often) -> String { let of = |m: usize| { let o = &self.i.cfg.objects[m]; format!("{}.{}", o.kind.ru(), o.name) }; match x { Often::Open(m) => of(m), Often::New(m) => format!("+{}", of(m)), Often::Act(k) => format!(">{}", self.i.cfg.actions[k].path) } }
    pub(super) fn read_often(&mut self) {
        let t = std::fs::read_to_string(self.often_file()).unwrap_or_default();
        let thing = |n: &str| self.i.cfg.objects.iter().position(|o| n.split_once('.') == Some((o.kind.ru(), &*o.name)));
        self.used = t.lines().filter_map(|l| { let (n, name) = l.split_once('\t')?; let x = if let Some(n) = name.strip_prefix('+') { Often::New(thing(n)?) } else if let Some(p) = name.strip_prefix('>') { Often::Act(self.i.cfg.actions.iter().position(|a| a.path == p)?) } else { Often::Open(thing(name)?) }; Some((x, n.parse().ok()?)) }).collect();
    }
    /// A person has gone there by himself.
    pub(super) fn count(&mut self, x: Often) {
        match self.used.iter_mut().find(|u| u.0 == x) { Some(u) => u.1 += 1, None => self.used.push((x, 1)) }
        // what was needed long ago gives way
        if self.used.iter().map(|u| u.1).sum::<u32>() > 400 { for u in &mut self.used { u.1 /= 2 } self.used.retain(|u| u.1 > 0) }
        if cfg!(test) { return }
        let s: String = self.used.iter().map(|u| format!("{}\t{}\n", u.1, self.often_name(u.0))).collect();
        let f = self.often_file();
        // it is only a help: without the file the work goes on
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(f, s);
    }
    /// The most used first; until there is enough of them, the first things of each section.
    pub(super) fn often(&self) -> Vec<Often> {
        let can = |x: Often| match x { Often::Open(m) | Often::New(m) => self.parts.iter().any(|s| s.has(m)), Often::Act(k) => self.parts.iter().any(|s| s.actions.iter().any(|a| a.1.contains(&k))) };
        let mut used: Vec<_> = self.used.iter().filter(|u| u.1 > 1 && can(u.0)).collect();
        used.sort_by_key(|u| std::cmp::Reverse(u.1));
        let mut v: Vec<Often> = used.into_iter().take(OFTEN.0).map(|u| u.0).collect();
        for m in self.parts.iter().filter_map(|s| s.groups.first()?.1.first()).chain(self.parts.iter().flat_map(|s| s.groups.iter().flat_map(|g| &g.1))) { if v.len() >= OFTEN.1 { break } if !v.contains(&Often::Open(*m)) { v.push(Often::Open(*m)) } }
        v
    }
    /// What this person opens most in a section, his own choice only.
    pub(super) fn often_in(&self, s: &Section) -> Vec<Often> {
        let has = |x: Often| match x { Often::Open(m) => s.has(m), Often::New(_) => false, Often::Act(k) => s.actions.iter().any(|a| a.1.contains(&k)) };
        let mut used: Vec<_> = self.used.iter().filter(|u| u.1 > 1 && has(u.0)).collect();
        used.sort_by_key(|u| std::cmp::Reverse(u.1));

        used.into_iter().take(IN_SECTION).map(|u| u.0).collect()
    }
    fn folded_file(&self) -> PathBuf { self.often_file().with_extension("folded.txt") }
    pub(super) fn read_folded(&mut self) { self.folded = std::fs::read_to_string(self.folded_file()).unwrap_or_default().lines().map(String::from).collect() }
    /// Folds a group of a section or opens it again; it stays so for this person.
    pub(super) fn fold(&mut self, key: String) {
        if !self.folded.remove(&key) { self.folded.insert(key); }
        if cfg!(test) { return }
        let f = self.folded_file();
        let all: String = self.folded.iter().map(|k| format!("{k}\n")).collect();
        // it is only a help: without the file the work goes on
        if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(f, all);
    }
    /// A new thing of this kind can be made from the panel.
    pub(super) fn makes(&self, m: usize) -> bool { matches!(self.i.cfg.objects[m].kind, Kind::Catalog | Kind::Document) && self.i.lets("insert", m) }
    fn often_label(&self, x: Often) -> (&'static str, String) {
        match x {
            Often::Open(m) => (project::icon(self.i.cfg.objects[m].kind), title(&self.i, m)),
            Often::New(m) => (icons::PLUS, t!("Создать: {name}", name = title(&self.i, m))),
            Often::Act(k) => (forms::own_sign(&self.i, k, icons::PLAY), self.i.cfg.actions[k].title.clone()),
        }
    }
    pub(super) fn to_often(&mut self, x: Often, new: bool) {
        match x {
            Often::Open(m) => { self.visit(m, new); self.count(x) }
            Often::Act(k) => self.act(k),
            Often::New(m) => { if !self.free() { return } self.count(x); self.new_tab(); self.focus = None; self.go(m); self.create(m, None, false); self.place() }
        }
    }

    // ---- drawing
    pub(super) fn home(&mut self, l: &Look, ui: &mut Ui) {
        let Page::Home(h) = &mut self.page else { return };
        let mut h = std::mem::replace(h, Home { columns: vec![], wide: false, at: None, hidden: vec![], often: vec![], boards: vec![], board: None }.into());
        if let Some(b) = &mut h.board {
            b.fixed = self.mode() == registr::window_mode::WindowMode::Kiosk;
            b.draw(ui, l, &self.i, &self.cook, &h.boards);
            if let Some(t) = b.note.take() { self.note = t }
            let go = b.go.take();
            self.page = Page::Home(h);
            if let Some(x) = go { let new = ui.input(|i| i.modifiers.command); self.go_page(x, new) }
            return
        }
        let mut way = None;
        let (mut go, mut open, mut apart, mut turn) = (None, None, None, None);
        let forms = h.columns.iter().any(|c| !c.is_empty());
        // a workplace shows its forms and nothing else
        let bare = self.mode().is_bare() && forms;
        let page = ui.ctx().content_rect();
        Frame::NONE.inner_margin(Margin { left: 16, right: 0, top: 8, bottom: 0 }).show(ui, |ui| {
            if !bare { ui.horizontal(|ui| {
                way = paper::heading(ui, l, &self.i, t!("Начальная страница"), &h.boards, None, ui.available_width() - 60.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(16.0);
                    if !forms { return }
                    let r = icon_button(ui, l, icons::SETTINGS, t!("Настроить страницу"), false);
                    egui::Popup::menu(&r).width(320.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                        look::heading(ui, l, t!("Показывать на странице"));
                        for (c, k) in h.columns.iter().enumerate().flat_map(|(c, v)| (0..v.len()).map(move |k| (c, k))) {
                            let p = &h.columns[c][k];
                            let off = h.hidden.iter().find(|x| x.0 == p.name);
                            let (on, t) = (off.is_none(), off.map(|x| x.1.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| self.piece_title(p)));
                            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                            if crate::object::tick(ui, l, r.shrink2(vec2(8.0, 0.0)), Id::unique(("home-form", c, k)), on, &t, &t) { turn = Some((c, k)) }
                        }
                    });
                });
            }); }
            ScrollArea::vertical().id_salt("home").auto_shrink(false).show(ui, |ui| {
                ui.set_width(ui.available_width() - 16.0);
                ui.add_space(4.0);
                if !bare { caption(ui, l, t!("Часто нужное")); ui.add_space(6.0); ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for x in &h.often { let (i, t) = self.often_label(*x); let r = look::tile(ui, l, i, &t, false, 36.0); if r.clicked() || r.middle_clicked() { go = Some((*x, r.middle_clicked() || ui.input(|i| i.modifiers.command))) } }
                });
                ui.add_space(20.0); }
                let shown = |p: &Piece| !matches!(p.w, Ok(None));
                if !h.columns.iter().flatten().any(shown) { ui.allocate_ui(vec2(ui.available_width().min(640.0), 0.0), |ui| open = self.home_recents(l, ui, 12)); return }
                let some: Vec<usize> = (0..h.columns.len()).filter(|c| h.columns[*c].iter().any(shown)).collect();
                // a narrow window has place for one column
                let narrow = some.len() < 2 || ui.available_width() < 700.0;
                const GAP: f32 = 24.0;
                let whole = ui.available_width();
                let room = (page.bottom() - ui.cursor().top()).max(200.0);
                let share = if h.wide { 2.0 / 3.0 } else { 0.5 };
                let at = ui.cursor().min;
                let mut low = at.y;
                for (n, c) in some.iter().enumerate() {
                    let w = if narrow { whole } else if n == 0 { ((whole - GAP) * share).floor() } else { whole - GAP - ((whole - GAP) * share).floor() };
                    let from = if narrow { pos2(at.x, low) } else { pos2(at.x + if n > 0 { whole - w } else { 0.0 }, at.y) };
                    let all: f32 = h.columns[*c].iter().filter(|p| shown(p)).map(|p| Self::high(p) + 60.0).sum();
                    // where there is more place than the configuration asks for, the forms share it
                    let grow = if narrow { 1.0 } else { (room / all).max(1.0) };
                    let mut b = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(from, vec2(w, 100_000.0))).id_salt(("home-column", *c)).layout(Layout::top_down(Align::Min)));
                    for (k, p) in h.columns[*c].iter_mut().enumerate() {
                        let high = Self::high(p) * grow;
                        let t = match &mut p.w {
                            Ok(None) => continue,
                            Err(x) => { b.horizontal(|ui| ui.label(RichText::new(label(p.name.rsplit('.').next().unwrap_or(""))).font(bold(TEXT)))); b.add_space(4.0); b.add(egui::Label::new(RichText::new(t!("Форма не открылась: {x}", x)).color(l.err)).wrap()); b.add_space(20.0); continue }
                            Ok(Some(w)) => w,
                        };
                        t.room = high;
                        let top = b.cursor().top();
                        t.draw(&mut b, l, &self.i, true, &mut Default::default());
                        let r = egui::Rect::from_min_max(pos2(from.x, top), pos2(from.x + w, b.cursor().top()));
                        if b.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| r.contains(p))) { h.at = Some((*c, k)) }
                        if std::mem::take(&mut t.apart) { apart = Some(p.name.clone()) }
                        b.add_space(20.0);
                    }
                    if n == 0 && !bare { if let Some(x) = self.home_recents(l, &mut b, 6) { open = Some(x) } }
                    low = low.max(b.min_rect().bottom());
                }
                ui.allocate_rect(egui::Rect::from_min_max(at, pos2(at.x + whole, low + 12.0)), Sense::hover());
            });
        });
        // what the forms have asked for, each for itself; the page is in its place again before that
        let work: Vec<(usize, usize)> = h.columns.iter().enumerate().flat_map(|(c, v)| (0..v.len()).map(move |k| (c, k))).collect();
        let was = h.at;
        if let Some((c, k)) = turn { self.put_away(&mut h, c, k) }
        self.page = Page::Home(h);
        for at in work { if self.home_work(ui.ctx(), at) { return } }
        if let Page::Home(h) = &mut self.page { h.at = was }
        if let Some((x, new)) = go { return self.to_often(x, new) }
        if let Some((x, new)) = open { return self.to_recent(x, new) }
        if let Some(n) = apart { if self.free() { self.open_form(&n) } }
    }
    /// A form by its name, in a tab of its own.
    pub(super) fn open_form(&mut self, name: &str) {
        if let Err(x) = self.i.open_named(name, &Value::Undefined).and_then(|f| f.map_or(Ok(true), |f| self.i.show_form(&f))) { self.note = x.to_string() }
        self.asks()
    }
    /// Runs what a person has done in a form of the page. True: the page has given way to another one.
    fn home_work(&mut self, ctx: &Context, at: (usize, usize)) -> bool {
        let Page::Home(h) = &mut self.page else { return true };
        h.at = Some(at);
        let Some(w) = h.active_mut() else { return false };
        w.run(&self.i);
        let (far, link) = (w.far.take(), w.link.take());
        if let Some(f) = w.go.take() { self.focus = Some(f) }
        if let Some(t) = w.note.take() { self.note = t }
        if let Some(t) = link { self.copy_link(ctx, &t) }
        self.took_clash();
        self.asks();
        if let Some((k, row, did)) = far { if matches!(self.page, Page::Home(_)) { self.away(Target::Own(k, row), did) } }
        !matches!(self.page, Page::Home(_))
    }
    fn high(p: &Piece) -> f32 { (if p.high == 0 { LINES } else { p.high.clamp(3, 60) }) as f32 * LINE }
    fn piece_title(&self, p: &Piece) -> String { match &p.w { Ok(Some(w)) => self.i.form_title(&w.f), _ => { let v: Vec<&str> = p.name.split('.').collect(); let m = if let [k, n, ..] = v[..] { registr::meta::Kind::by_word(&k.to_lowercase()).and_then(|k| self.i.cfg.find(k, &n.to_lowercase())) } else { None }; m.map_or_else(|| label(v.get(1).unwrap_or(&"")), |m| title(&self.i, m)) } } }
    /// Shows a form on the page or takes it away; the base keeps it for the user.
    fn put_away(&mut self, h: &mut Home, c: usize, k: usize) {
        let p = &mut h.columns[c][k];
        if let Some(n) = h.hidden.iter().position(|x| x.0 == p.name) { h.hidden.remove(n); p.w = self.piece(&p.name) } else {
            let t = self.piece_title(p);
            h.hidden.push((p.name.clone(), t));
            if let Ok(Some(w)) = std::mem::replace(&mut p.w, Ok(None)) { let _ = self.i.close_form(&w.f, Value::Undefined, true); }
        }
        let v = (!h.hidden.is_empty()).then(|| Value::str(&h.hidden.iter().map(|(n, t)| format!("{n}\t{}", t.replace(['\t', '\n'], " "))).collect::<Vec<_>>().join("\n")));
        if let Err(x) = self.i.keep_settings(&[(Store::System, KEPT.0, KEPT.1, v)]) { self.note = x.to_string() }
    }
    fn home_recents(&self, l: &Look, ui: &mut Ui, most: usize) -> Option<(Obj, bool)> {
        let mut to = None;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        text(ui, r.left_center(), t!("Недавно открытое"), bold(TEXT), l.text, r.width());
        if self.recent.is_empty() { ui.label(RichText::new(t!("Здесь появится то, что вы открывали")).color(l.muted)); }
        for (x, t, at) in self.recent.iter().take(most) {
            let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
            if e.hovered() { ui.painter().rect_filled(r, 6.0, l.hover); }
            if e.has_focus() { ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, l.acc), egui::StrokeKind::Inside); }
            icon(ui, pos2(r.left() + 17.0, r.center().y), project::icon(self.i.cfg.objects[x.0].kind), 18.0, l.muted);
            let w = when(*at);
            let g = ui.painter().layout_no_wrap(w, sans(SMALL), l.muted);
            let right = r.right() - 8.0 - g.size().x;
            ui.painter().galley(pos2(right, r.center().y - g.size().y / 2.0), g, l.muted);
            text(ui, pos2(r.left() + 36.0, r.center().y), t, sans(TEXT), l.text, right - r.left() - 48.0);
            e.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t));
            let e = e.on_hover_text(title(&self.i, x.0));
            if e.clicked() || e.middle_clicked() { to = Some((*x, e.middle_clicked() || ui.input(|i| i.modifiers.command))) }
        }
        to
    }
}
