//! How the page «Сравнение» looks: a heading with the second side, filters, the tree of differences and two texts beside each other.
use crate::compare::{Act, Board, Half, Note, Panel, Row, View};
use crate::look::{self, Look, SMALL, TEXT, bold, icon, icon_button, main_button, mono, plain_button, sans, text};
use crate::{edit, icons, project};
use eframe::egui::{self, Align, Color32, Frame, Id, Key, Label, Layout, Margin, Modifiers, Popup, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use registr::compare::{Mark, Node, What};
use registr::compare_side::Other;
use registr::join::Pick;
use registr::merge::{Links, Rule};
use registr::meta::Kind;
use std::sync::atomic::Ordering::Relaxed;

/// The height of a line of the tree and of a line of a text.
const HIGH: f32 = 32.0;
const CODE: f32 = 22.0;
/// How far a line stands from the one above it in the tree.
const DEEP: f32 = 36.0;

fn sign(x: &Node, l: &Look) -> (&'static str, Color32, &'static str) { match x.mark { Mark::Changed => ("~", l.warn, t!("изменено")), Mark::Added => ("+", l.acc, t!("добавлено")), Mark::Removed => ("−", l.err, t!("удалено")) } }
fn picture(x: &Node) -> &'static str {
    match x.what {
        What::Module => icons::BRACES, What::Form => icons::APP_WINDOW, What::Template => icons::FILE_TEXT, What::Right => icons::KEY, What::Predefined => icons::TAG, What::Property => icons::SLIDERS_HORIZONTAL, What::File => icons::FILES,
        What::Part => match x.tag.as_str() { "TabularSection" => icons::TABLE_2, "Command" => icons::MOUSE_POINTER_CLICK, "EnumValue" => icons::LIST, _ => icons::HASH },
        What::Object => match x.tag.as_str() {
            "CommonModule" => icons::BRACES, "Role" => icons::KEY, "Subsystem" => icons::FOLDER_TREE, "CommonForm" => icons::APP_WINDOW, "CommonTemplate" => icons::FILE_TEXT, "CommonPicture" => icons::IMAGE, "ScheduledJob" => icons::CLOCK, "Language" => icons::GLOBE, "Configuration" => icons::SETTINGS,
            t => Kind::by_tag(t).map_or(icons::BOX, project::icon),
        },
    }
}
fn words(rule: Rule, mark: Mark) -> &'static str { match (rule, mark) { (Rule::Keep, _) => t!("Оставить своё"), (Rule::Take, Mark::Removed) => t!("Удалить"), (Rule::Take, _) => t!("Взять новое"), (Rule::Join, _) => t!("Соединить") } }
/// A frame with an icon and a name; the arrow says that it opens a list.
fn framed(ui: &mut Ui, l: &Look, pic: &str, label: &str, list: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(TEXT), l.text);
    let wide = g.size().x.min(320.0);
    let (left, right) = (if pic.is_empty() { 12.0 } else { 36.0 }, if list { 36.0 } else { 12.0 });
    let (r, e) = ui.allocate_exact_size(vec2(wide + left + right, 32.0), Sense::click());
    ui.painter().rect(r, 6.0, if e.hovered() { l.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0, l.line), StrokeKind::Inside);
    if !pic.is_empty() { icon(ui, pos2(r.left() + 20.0, r.center().y), pic, 16.0, l.text) }
    text(ui, pos2(r.left() + left, r.center().y), label, sans(TEXT), l.text, wide + 1.0);
    if list { icon(ui, pos2(r.right() - 20.0, r.center().y), icons::CHEVRON_DOWN, 14.0, l.text) }
    look::focus(ui, &e, l);
    look::named(e, Role::Button, label)
}
/// A round filter with its number.
fn pill(ui: &mut Ui, l: &Look, label: &str, on: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(label.into(), sans(13.0), l.text);
    let (r, e) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 28.0), Sense::click());
    let (fill, edge) = if on { (l.sel, l.acc) } else { (if e.hovered() { l.hover } else { Color32::TRANSPARENT }, l.line) };
    ui.painter().rect(r, 14.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    ui.painter().galley(pos2(r.left() + 11.0, r.center().y - g.size().y / 2.0), g, l.text);
    if e.has_focus() { ui.painter().rect_stroke(r, 14.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }
    let name = label.to_string();
    e.widget_info(move || egui::WidgetInfo::selected(Role::CheckBox, true, on, &name));
    e
}

impl Panel {
    /// The whole page.
    pub fn draw(&mut self, ui: &mut Ui, l: &Look) -> Option<Act> {
        let mut act = self.hear();
        if self.work.is_some() { ui.ctx().request_repaint_after(std::time::Duration::from_millis(100)) }
        ui.spacing_mut().item_spacing.y = 0.0;
        self.heading(ui, l);
        if self.board.is_some() { self.filters(ui, l) }
        let r = ui.available_rect_before_wrap();
        look::rule(ui, r, l);

        egui::Panel::bottom("compare-foot").exact_size(52.0).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::symmetric(16, 10))).show(ui, |ui| if let Some(a) = self.foot(ui, l) { act = act.or(Some(a)) });
        if self.work.is_some() { self.waiting(ui, l) } else if self.board.as_ref().is_some_and(|b| !b.c.nodes.is_empty()) {
            self.keys(ui);
            self.tree(ui, l);
            self.texts(ui, l);
        } else { self.empty(ui, l) }
        if let Some(links) = self.lost(ui.ctx(), l) { act = Some(Act::Merge { links }) }
        act
    }
    fn heading(&mut self, ui: &mut Ui, l: &Look) {
        Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 6, bottom: 6 }).show(ui, |ui| ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 32.0), Sense::hover());
            icon(ui, r.center(), icons::GIT_COMPARE, 16.0, l.text);
            ui.label(RichText::new(t!("Сравнение")).font(bold(18.0)));
            let (wide, name) = (ui.available_width(), self.other.as_ref().map_or(t!("Выбрать").to_string(), Other::title));
            if wide > 700.0 { framed(ui, l, "", t!("Эта конфигурация"), false).on_hover_text(self.root.display().to_string()); }
            ui.label(RichText::new(t!("и")).color(l.muted));
            let pic = match &self.other { Some(Other::Git { .. }) => icons::GIT_BRANCH, Some(Other::File { .. }) => icons::FILES, _ => icons::FOLDER };
            ui.add_enabled_ui(self.work.is_none() && !self.busy, |ui| {
                let b = framed(ui, l, pic, &name, true).on_hover_text(t!("С чем сравнить"));
                Popup::menu(&b).width(300.0).show(|ui| self.sides(ui, l));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| if self.board.is_some() && !self.busy && framed(ui, l, icons::FILE_DOWN, t!("Отчёт"), false).on_hover_text(t!("Сохранить сравнение одним файлом HTML")).clicked() { self.report() });
        }));
    }
    /// What can stand on the other side.
    fn sides(&mut self, ui: &mut Ui, l: &Look) {
        let line = |ui: &mut Ui, icon, label: &str| look::line(ui, l, look::Line { icon, label, ..Default::default() }).clicked();
        if line(ui, icons::FOLDER, t!("Папка с выгрузкой в XML…")) { self.pick(true) }
        if line(ui, icons::FILES, t!("Файл .cf…")) { self.pick(false) }
        if self.branches.is_empty() { return }
        ui.separator();
        let mut go = None;
        ScrollArea::vertical().max_height(280.0).auto_shrink([false, true]).show(ui, |ui| for b in &self.branches { if line(ui, icons::GIT_BRANCH, b) { go = Some(b.clone()) } });
        if let Some(name) = go { self.note = None; self.start(Other::Git { name }); ui.close() }
    }
    fn filters(&mut self, ui: &mut Ui, l: &Look) {
        let Some(b) = &mut self.board else { return };
        let n = b.c.counts;
        Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 0, bottom: 8 }).show(ui, |ui| ui.horizontal(|ui| {
            for (k, t) in [t!("Изменено {n}", n = n.changed), t!("Добавлено {n}", n = n.added), t!("Удалено {n}", n = n.removed)].iter().enumerate() {
                if pill(ui, l, t, b.seen[k]).clicked() { b.seen[k] = !b.seen[k]; b.lay() }
            }
            ui.label(RichText::new(t!("одинаковые {n} {n|объект|объекта|объектов} скрыты", n = n.same)).size(SMALL).color(l.muted));
        }));
    }
    /// Nothing to show yet, or nothing at all.
    fn empty(&mut self, ui: &mut Ui, l: &Look) {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.5 - 140.0).max(16.0));
            if self.board.is_some() { ui.label(RichText::new(t!("Различий нет")).color(l.muted)); return }
            ui.label(RichText::new(t!("С чем сравнить эту конфигурацию?")).font(bold(TEXT)));
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(vec2(320.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(320.0); ui.add_enabled_ui(!self.busy, |ui| self.sides(ui, l)) });
        });
    }
    fn waiting(&mut self, ui: &mut Ui, l: &Look) {
        let Some(p) = self.work.clone() else { return };
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.5 - 60.0).max(16.0));
            let (done, all) = (p.done.load(Relaxed), p.all.load(Relaxed));
            ui.label(RichText::new(if all > 0 { t!("{step}: {done} из {all}", step = p.step(), done, all) } else { format!("{}…", p.step()) }).color(l.muted));
            ui.add_space(12.0);
            let (r, _) = ui.allocate_exact_size(vec2(280.0, 4.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, l.line);
            // a step of unknown length has a bar that runs
            let (from, to) = if all > 0 { (0.0, done as f32 / all as f32) } else { let t = (ui.input(|i| i.time) * 0.6).fract() as f32; (t * 0.75, t * 0.75 + 0.25) };
            ui.painter().rect_filled(Rect::from_x_y_ranges(r.left() + r.width() * from..=r.left() + r.width() * to.min(1.0), r.y_range()), 2.0, l.acc);
            ui.add_space(16.0);
            if plain_button(ui, l, "", if p.cancel.load(Relaxed) { t!("Останавливаю…") } else { t!("Отменить") }, "Esc").clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) { self.stop() }
        });
    }
    fn foot(&mut self, ui: &mut Ui, l: &Look) -> Option<Act> {
        let mut act = None;
        let r = ui.max_rect().expand2(vec2(16.0, 10.0));
        look::rule(ui, r, l);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let free = self.work.is_none() && !self.busy;
            let n = self.board.as_ref().map_or(0, |b| b.marked);
            if self.board.as_ref().is_some_and(|b| !b.c.nodes.is_empty()) {
                ui.add_enabled_ui(free && n > 0, |ui| if main_button(ui, l, icons::MERGE, &t!("Объединить отмеченные, {n}", n), "").clicked() { act = Some(Act::Merge { links: Links::Checked }) });
                ui.add_space(4.0);
            }
            if framed(ui, l, "", t!("Закрыть"), false).clicked() { act = Some(Act::Close) }
            if self.back { ui.add_space(4.0); ui.add_enabled_ui(free, |ui| if framed(ui, l, icons::UNDO_2, t!("Вернуть"), false).on_hover_text(t!("Вернуть файлы такими, какими они были до последнего объединения")).clicked() { self.undo() }); }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let (t, ink) = match &self.note { Some(Note::Good { text }) => (text.as_str(), l.acc), Some(Note::Bad { text }) => (text.as_str(), l.err), None => (t!("Перед объединением сохранится копия, вернуть можно одной кнопкой"), l.muted) };
                ui.add(Label::new(RichText::new(t).color(ink)).truncate()).on_hover_text(t);
            });
        });
        act
    }
    fn keys(&mut self, ui: &Ui) {
        let Some(b) = &mut self.board else { return };
        if !self.missing.is_empty() || Popup::is_any_open(ui.ctx()) { return }
        let hit = |m, k| ui.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::SHIFT, Key::F7) { b.walk(-1) }
        if hit(Modifiers::NONE, Key::F7) { b.walk(1) }
        // a button that has the keyboard takes these itself
        if ui.memory(|m| m.focused().is_some()) { return }
        if hit(Modifiers::NONE, Key::ArrowDown) { b.step(1) }
        if hit(Modifiers::NONE, Key::ArrowUp) { b.step(-1) }
        let Some(n) = b.at else { return };
        if hit(Modifiers::NONE, Key::ArrowRight) && b.c.nodes[n].group { b.fold(n, true) }
        if hit(Modifiers::NONE, Key::ArrowLeft) && b.c.nodes[n].group { b.fold(n, false) }
        if hit(Modifiers::NONE, Key::Space) { let on = b.rule(n) == Rule::Keep; b.flag(n, on) }
    }
    fn tree(&mut self, ui: &mut Ui, l: &Look) {
        let Some(b) = &mut self.board else { return };
        let most = (ui.available_width() * 0.6).max(240.0);
        let panel = egui::Panel::left("compare-tree").resizable(true).default_size(400.0f32.min(most)).size_range(240.0..=most).show_separator_line(false).frame(Frame::NONE.inner_margin(Margin::same(8)));
        let r = panel.show(ui, |ui| ScrollArea::vertical().id_salt("compare-tree").auto_shrink(false).show_rows(ui, HIGH, b.rows.len(), |ui, seen| {
            for n in seen { if let Some(r) = b.rows.get(n).cloned() { b.row(ui, l, &r) } }
        })).response.rect;
        ui.painter().vline(r.right(), r.y_range(), Stroke::new(1.0, l.line));
    }
    fn texts(&mut self, ui: &mut Ui, l: &Look) {
        let Some(b) = &mut self.board else { return };
        let Some(n) = b.at else { return };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        let at = r.left() + 16.0;
        let title = short(&b.c.nodes[n], &b.c.nodes[b.c.top(n)]);
        let used = text(ui, pos2(at, r.center().y), &title, bold(TEXT), l.text, r.width() * 0.5);
        let mut side = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(16.0, 2.0))).layout(Layout::right_to_left(Align::Center)));
        side.spacing_mut().item_spacing.x = 8.0;
        if icon_button(&mut side, l, icons::ARROW_DOWN, t!("Следующее место F7"), false).clicked() { b.walk(1) }
        if icon_button(&mut side, l, icons::ARROW_UP, t!("Предыдущее место Shift+F7"), false).clicked() { b.walk(-1) }
        let (words, ink) = b.said(l);
        text(ui, pos2(at + used + 8.0, r.center().y), &words, sans(TEXT), ink, r.width() - used - 130.0);
        let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        look::rule(ui, rule, l);

        b.settling(ui, l);
        let Some(v) = b.view.take() else { return };
        if let Some(x) = &v.fault { ui.label(RichText::new(x).color(l.err)); }
        b.beside(ui, l, &v);
        // a choice in between may have asked for another view
        if b.at == Some(v.node) && b.view.is_none() { b.view = Some(v) }
    }
    /// Links to what will not be there: what to do with them.
    fn lost(&mut self, ctx: &egui::Context, l: &Look) -> Option<Links> {
        if self.missing.is_empty() { return None }
        let (mut take, mut anyway, mut no) = (false, false, false);
        let m = egui::Modal::new(Id::unique("compare-lost")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
            ui.set_width(560.0f32.min(ctx.content_rect().width() - 64.0));
            ui.label(RichText::new(t!("Отмеченное ссылается на то, чего не будет")).font(bold(18.0)));
            ui.add_space(8.0);
            ScrollArea::vertical().max_height(280.0).auto_shrink([false, true]).show(ui, |ui| for x in &self.missing {
                ui.add_space(6.0);
                ui.label(RichText::new(&x.what).font(bold(TEXT)));
                let files = if x.files.len() > 3 { t!("{first} и ещё {n}", first = x.files[..3].join(", "), n = x.files.len() - 3) } else { x.files.join(", ") };
                ui.add(Label::new(RichText::new(files).size(SMALL).color(l.muted)).wrap());
            });
            ui.add_space(20.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.missing.iter().any(|x| x.node.is_some()) { take = main_button(ui, l, icons::MERGE, t!("Взять и их"), t!("Недостающее возьмётся, а то, что удалялось, останется")).clicked() }
                anyway = plain_button(ui, l, "", t!("Объединить всё равно"), t!("Ссылки останутся, исправите их сами")).clicked();
                no = plain_button(ui, l, "", t!("Отмена"), "Esc").clicked();
            });
        });
        if take { self.take_missing() } else if anyway || no || m.should_close() { self.missing.clear() }
        anyway.then_some(Links::Allowed)
    }
}
/// `ОбщийМодуль.Торговля` → `Торговля`; a part says its object, too.
fn short(x: &Node, top: &Node) -> String {
    let name = top.title.split_once('.').map_or(top.title.as_str(), |t| t.1);
    if x.up.is_none() || x.what == What::Module && top.tag == "CommonModule" { name.into() } else { format!("{name}, {}", x.title) }
}

impl Board {
    fn row(&mut self, ui: &mut Ui, l: &Look, r: &Row) {
        let c = self.c.clone();
        let x = &c.nodes[r.node];
        let (b, e) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click());
        let (on, rule, y) = (self.at == Some(r.node), self.rule(r.node), b.center().y);
        if on || e.hovered() { ui.painter().rect_filled(b, 6.0, if on { l.sel } else { l.hover }); }
        let left = b.left() + 8.0 + r.depth as f32 * DEEP;

        let flag = ui.interact(Rect::from_center_size(pos2(left + 9.0, y), vec2(26.0, HIGH)), e.id.with("flag"), Sense::click());
        look::flag(ui, l, pos2(left + 9.0, y), rule != Rule::Keep, flag.hovered(), true);
        let (name, marked) = (r.label.clone(), rule != Rule::Keep);
        flag.widget_info(move || egui::WidgetInfo::selected(Role::CheckBox, true, marked, &name));
        if flag.has_focus() { ui.painter().rect_stroke(flag.rect.shrink2(vec2(1.0, 4.0)), 6.0, Stroke::new(2.0, l.acc), StrokeKind::Inside); }

        // the object of a line with a module gives the sign and the icon
        let (sign, ink, hint) = sign(x, l);
        ui.painter().text(pos2(left + 35.0, y), egui::Align2::CENTER_CENTER, sign, bold(TEXT), ink);
        icon(ui, pos2(left + 61.0, y), picture(if r.depth == 0 { &c.nodes[c.top(r.node)] } else { x }), 16.0, if on { l.acc } else { l.muted });
        let said = words(rule, x.mark);
        let g = ui.painter().layout_no_wrap(said.into(), sans(SMALL), l.muted);
        let menu = Rect::from_min_max(pos2(b.right() - g.size().x - 38.0, b.top()), b.right_bottom());
        let m = ui.interact(menu, e.id.with("rule"), Sense::click());
        let ink = if m.hovered() { l.text } else { l.muted };
        ui.painter().galley_with_override_text_color(pos2(menu.left() + 8.0, y - g.size().y / 2.0), g, ink);
        icon(ui, pos2(b.right() - 16.0, y), icons::CHEVRON_DOWN, 14.0, ink);
        look::focus(ui, &m, l);
        let m = look::named(m, Role::Button, &format!("{}: {said}", r.label)).on_hover_text(t!("Что сделать с этим изменением"));
        Popup::menu(&m).width(200.0).show(|ui| for k in [Rule::Take, Rule::Keep, Rule::Join] {
            // to join is of sense only where both sides have something
            if k == Rule::Join && x.mark != Mark::Changed { continue }
            if look::line(ui, l, look::Line { icon: if k == rule { icons::CHECK } else { " " }, label: words(k, x.mark), on: k == rule, ..Default::default() }).clicked() { self.set(r.node, k) }
        });

        let room = menu.left() - left - 78.0;
        let used = text(ui, pos2(left + 78.0, y), &r.label, sans(TEXT), l.text, room - if r.fold.is_some() { 18.0 } else { 0.0 });
        if let Some(open) = r.fold { icon(ui, pos2(left + 78.0 + used + 12.0, y), if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 12.0, l.muted) }
        look::focus(ui, &e, l);
        let full = format!("{}: {hint}", r.label);
        let e = look::named(e, Role::Button, &full).on_hover_text(full);
        if flag.clicked() { self.flag(r.node, rule == Rule::Keep) }
        if e.clicked() { self.choose(r.node); if let Some(open) = r.fold { self.fold(r.node, !open) } }
    }
    /// How many places differ and what becomes of them.
    fn said(&self, l: &Look) -> (String, Color32) {
        let (Some(n), Some(v)) = (self.at, &self.view) else { return (t!("Читаю…").into(), l.muted) };
        let places = t!("{n} {n|место|места|мест}", n = v.places.len());
        let open = v.disputes.iter().filter(|(q, _)| !self.plan.settled.contains_key(&(q.node, q.place))).count();
        let x = &self.c.nodes[n];
        let what = match self.rule(n) {
            Rule::Join if open > 0 => return (t!("{places}, {n} {n|спор|спора|споров} решаете вы", places, n = open), l.err),
            Rule::Join if x.group => t!("соединяется то, что под ним"),
            Rule::Join => t!("соединяется без споров"),
            Rule::Keep => t!("останется своё"),
            Rule::Take if x.mark == Mark::Removed => t!("будет удалено"),
            Rule::Take => t!("берётся новое"),
        };
        (format!("{places}, {what}"), l.muted)
    }
    /// Disputes of the node, one line for each: whose text goes in.
    fn settling(&mut self, ui: &mut Ui, l: &Look) {
        let Some(all) = self.view.as_ref().map(|v| v.disputes.clone()).filter(|d| !d.is_empty()) else { return };
        let (mut pick, mut go) = (None, None);
        ScrollArea::vertical().id_salt("disputes").max_height(144.0).auto_shrink([false, true]).show(ui, |ui| for (q, row) in &all {
            let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
            if e.hovered() { ui.painter().rect_filled(r, 0.0, l.hover); }
            let now = self.plan.settled.get(&(q.node, q.place)).copied();
            icon(ui, pos2(r.left() + 24.0, r.center().y), if now.is_some() { icons::CIRCLE_CHECK } else { icons::CIRCLE_ALERT }, 16.0, if now.is_some() { l.acc } else { l.err });
            let name = q.title.rsplit(", ").next().unwrap_or(&q.title).to_string();
            text(ui, pos2(r.left() + 40.0, r.center().y), &name, sans(TEXT), l.text, r.width() - 260.0);
            let mut side = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(16.0, 2.0))).layout(Layout::right_to_left(Align::Center)));
            for (p, t) in [(Pick::Other, t!("Взять новое")), (Pick::Own, t!("Оставить своё"))] {
                if look::tile(&mut side, l, if now == Some(p) { icons::CHECK } else { " " }, t, now == Some(p), 28.0).clicked() { pick = Some((q.node, q.place, p)) }
            }
            look::rule(ui, r.translate(vec2(0.0, 36.0)), l);
            if look::named(e, Role::Button, &q.title).on_hover_text(&q.title).clicked() { go = Some(*row) }
        });
        if let Some((n, k, p)) = pick { self.settle(n, k, p) }
        if let (Some(row), Some(v)) = (go, &self.view) { self.place = v.places.iter().rposition(|p| *p <= row).or(v.places.iter().position(|p| *p >= row)).unwrap_or(0); self.go = true }
    }
    /// Two texts that move together.
    fn beside(&mut self, ui: &mut Ui, l: &Look, v: &View) {
        let font = mono(13.0);
        let cell = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж'));
        let gone = self.at.is_some_and(|n| self.rule(n) == Rule::Take);
        let area = ui.available_rect_before_wrap();
        let half = (area.width() / 2.0).floor();
        let page = area.height() - 2.0 * CODE;
        let id = Id::unique(("compare-shift", v.node));
        // long lines of both sides go aside together
        let most = (v.wide as f32 * cell + 24.0 - half).max(0.0);
        let hot = ui.rect_contains_pointer(area);
        let aside = (ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0) - if hot { ui.input(|i| i.smooth_scroll_delta().x) } else { 0.0 }).clamp(0.0, most);
        ui.data_mut(|d| d.insert_temp(id, aside));

        let (head, _) = ui.allocate_exact_size(vec2(area.width(), CODE), Sense::hover());
        for (k, t) in self.c.names.iter().enumerate() { text(ui, pos2(head.left() + 8.0 + k as f32 * half, head.center().y), t, mono(13.0), l.muted, half - 16.0); }
        let mut scroll = ScrollArea::vertical().id_salt(("compare-text", v.node)).auto_shrink(false);
        if std::mem::take(&mut self.go) { if let Some(p) = v.places.get(self.place) { scroll = scroll.vertical_scroll_offset((*p as f32 * CODE - page * 0.3).max(0.0)) } }
        let current = v.places.get(self.place).copied();
        scroll.show_rows(ui, CODE, v.pairs.len(), |ui, seen| for n in seen {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), CODE), Sense::hover());
            let p = &v.pairs[n];
            let part = p.part.map(|k| v.bare[k]);
            for (k, h) in [&p.own, &p.other].into_iter().enumerate() {
                let at = Rect::from_min_size(pos2(area.left() + k as f32 * half, r.top()), vec2(half, CODE));
                // lines that only we have stay unless the new text is taken
                let ground = match (part, k) { (None, _) => None, (Some(true), 0) if !gone => Some(l.come), (Some(_), 0) => Some(l.gone), _ => Some(l.come) };
                if let (Some(g), Some(_)) = (ground, h) { ui.painter().rect_filled(at, 0.0, g); }
                if let Some(h) = h { write(ui, l, h, at, aside, &font) }
            }
            if v.places.len() > 1 && p.part.is_some() && p.part == Some(self.place) && current.is_some() { ui.painter().rect_filled(Rect::from_min_size(pos2(area.left(), r.top()), vec2(2.0, CODE)), 0.0, l.acc); }
        });
        ui.painter().vline(area.left() + half, area.y_range(), Stroke::new(1.0, l.line));
    }
}
fn write(ui: &Ui, l: &Look, h: &Half, at: Rect, aside: f32, font: &egui::FontId) {
    let p = ui.painter().with_clip_rect(at.shrink2(vec2(4.0, 0.0)).intersect(ui.clip_rect()));
    let g = p.layout_job(edit::job(&h.text, &h.spans, l, font));
    p.galley(pos2(at.left() + 8.0 - aside, at.center().y - g.size().y / 2.0), g, l.text);
}
