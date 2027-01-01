//! Where the elements of a form stand and what they look like: rows and groups, bars that put what has no room under «Ещё», pictures, texts under the fields, colours and fonts.
use super::*;
use crate::fields::busy;
use super::tiles::Tiling;
use crate::look::{focus, icon, line};
use registr::folds;
use registr::shown::{self, Dress};

/// A row of parts with the widths given; each begins at the top and nothing moves aside when a part is wider than its place.
pub(super) fn row(ui: &mut Ui, w: &[f32], gap: f32, mut part: impl FnMut(&mut Ui, usize)) {
    let all = ui.available_rect_before_wrap();
    let (at, mut x, mut low) = (all.min, all.min.x, all.min.y);
    for (n, w) in w.iter().enumerate() {
        let r = Rect::from_min_max(pos2(x, at.y), pos2(x + w, all.max.y.max(at.y)));
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("part", n)).max_rect(r).layout(Layout::top_down(Align::Min)));
        c.set_width(*w);
        part(&mut c, n);
        low = low.max(c.min_rect().bottom());
        x += w + gap;
    }
    ui.advance_cursor_after_rect(Rect::from_min_max(at, pos2((x - gap).max(at.x), low)));
}
/// A colour of a form on our background: too near to it, it goes away to be read.
/// A check box that is only looked at.
/// The width of a switch.
pub(super) const SWITCH: f32 = 36.0;
/// A switch: on is at the right and coloured.
pub(super) fn switch(ui: &Ui, look: &Look, middle: egui::Pos2, is_on: bool, is_live: bool) {
    let track = Rect::from_center_size(middle, vec2(SWITCH, 20.0));
    let share = if is_on { 1.0 } else { 0.0 };
    ui.painter().rect_filled(track, 10.0, look.ctl.lerp_to_gamma(look.main, share).gamma_multiply(if is_live { 1.0 } else { 0.5 }));
    ui.painter().circle_filled(pos2(track.left() + 10.0 + 16.0 * share, middle.y), 8.0, egui::Color32::WHITE);
}
pub(super) fn mark(ui: &Ui, l: &Look, x: f32, y: f32, on: bool) {
    crate::look::flag(ui, l, pos2(x, y), on, false, false)
}
pub(super) fn ink(l: &Look, c: Option<[u8; 3]>, usual: egui::Color32) -> egui::Color32 {
    let Some([r, g, b]) = c else { return usual };
    let c = egui::Color32::from_rgb(r, g, b);
    let light = |c: egui::Color32| 0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32;
    if (light(c) - light(l.bg)).abs() < 70.0 { if (light(c) - light(l.bg)).abs() < 12.0 && !l.dark { return usual } c.lerp_to_gamma(l.text, 0.55) } else { c }
}
/// A background of a form: in the dark look only a shade of it.
fn paper(l: &Look, c: Option<[u8; 3]>) -> Option<egui::Color32> { let [r, g, b] = c?; let c = egui::Color32::from_rgb(r, g, b); Some(if l.dark { l.bg.lerp_to_gamma(c, 0.22) } else { c }) }
/// The text of an element with its colour and font.
fn styled(l: &Look, t: &str, d: &Dress, usual: egui::Color32) -> RichText {
    let mut r = RichText::new(t).color(ink(l, d.fore, usual));
    if let Some(f) = &d.font {
        let size = if f.size >= 12.0 { (f.size * 1.35).min(26.0) } else { TEXT };
        r = r.font(if f.bold { bold(size) } else { sans(size) });
        if f.italic { r = r.italics() }
        if f.under { r = r.underline() }
        if f.strike { r = r.strikethrough() }
    }
    r
}
/// The icon that stands for a picture of the platform, by either name.
fn std_icon(n: &str) -> &'static str {
    match n.to_lowercase().as_str() {
        "refresh" | "обновить" | "reread" | "перечитать" => icons::REFRESH_CW, "checkall" | "установитьфлажки" => icons::LIST_CHECKS, "uncheckall" | "снятьфлажки" => icons::SQUARE,
        "dialogexclamation" | "диалогвосклицание" => icons::TRIANGLE_ALERT, "dialogstop" | "диалогстоп" => icons::CIRCLE_X, "information" | "информация" | "dialoginformation" | "диалогинформация" | "dialogquestion" | "диалогвопрос" | "help" | "справка" => icons::CIRCLE_HELP,
        "change" | "изменить" => icons::PENCIL, "createlistitem" | "создатьэлементсписка" => icons::PLUS, "createfolder" | "создатьгруппу" => icons::FOLDER_PLUS, "writeandclose" | "записатьизакрыть" | "write" | "записать" | "savefile" | "сохранитьфайл" => icons::SAVE,
        "print" | "печать" | "printimmediately" | "печатьсразу" => icons::PRINTER, "marktodelete" | "пометитьнаудаление" | "delete" | "удалить" | "deletedirectly" | "удалитьнепосредственно" => icons::TRASH_2, "moveleft" | "переместитьвлево" => icons::ARROW_LEFT, "moveright" | "переместитьвправо" => icons::CHEVRON_RIGHT,
        "moveup" | "переместитьвверх" => icons::ARROW_UP, "movedown" | "переместитьвниз" => icons::ARROW_DOWN, "report" | "отчет" | "generatereport" | "сформироватьотчет" => icons::CHART_COLUMN, "openfile" | "открытьфайл" => icons::FOLDER_OPEN, "find" | "найти" => icons::SEARCH,
        "sortlistasc" | "сортироватьсписокповозрастанию" => icons::ARROW_UP_NARROW_WIDE, "sortlistdesc" | "сортироватьсписокпоубыванию" => icons::ARROW_DOWN_WIDE_NARROW, "post" | "провести" => icons::CIRCLE_CHECK, "scheduledjob" | "регламентноезадание" | "setdateinterval" | "установитьинтервал" => icons::CALENDAR_CLOCK,
        "eventlog" | "журналрегистрации" => icons::NOTEBOOK_TEXT, "inputfieldclear" | "полевводаочистить" => icons::X, "inputfieldopen" | "полевводаоткрыть" => icons::EYE, "choosevalue" | "выбратьзначение" => icons::CHECK, "businessprocessstart" | "бизнеспроцессстарт" => icons::PLAY, "gotoexternalurl" | "перейтиповнешнейссылке" => icons::LINK,
        "user" | "пользователь" => icons::USER, "settings" | "настройки" | "customizeform" | "изменитьформу" => icons::SETTINGS, "executetask" | "выполнитьзадачу" => icons::CIRCLE_CHECK, "inputonbasis" | "вводнаосновании" => icons::FILES, "clone" | "скопировать" => icons::COPY,
        _ => "",
    }
}
/// `ОтображениеПодсказки` that is seen without the mouse: before the element, or after it.
fn told_beside(x: &Item) -> Option<bool> { match shown::word(x, "отображениеподсказки") { "ОтображатьСверху" | "ОтображатьСлева" => Some(true), "ОтображатьСнизу" | "ОтображатьСправа" | "ОтображатьАвто" => Some(false), _ => None } }

impl Managed {
    /// What the conditional appearance says of elements outside of tables, once for a drawing.
    pub(super) fn dress_all(&mut self, i: &Interp) {
        self.rules = i.rules(&self.f);
        self.look.clear();
        for k in 1..self.items.len() {
            if self.items[k].gone || self.items[k].look.is_empty() && self.rules.is_empty() { continue }
            let d = i.dress(&self.f, &self.rules, k, None);
            if d == Dress::default() { continue }
            if d.visible == Some(false) { self.items[k].visible = false }
            if d.enabled == Some(false) { self.items[k].enabled = false }
            self.look.insert(k, d);
        }
    }
    /// How a cell or a field looks.
    pub(super) fn dress(&self, i: &Interp, k: usize, row: Option<usize>) -> Dress { match row { Some(_) if !self.rules.is_empty() => i.dress(&self.f, &self.rules, k, row), _ => self.look.get(&k).cloned().unwrap_or_default() } }
    pub(super) fn back(l: &Look, d: &Dress) -> Option<egui::Color32> { paper(l, d.back) }
    /// One line of a cell in its look.
    pub(super) fn cell_text(ui: &Ui, l: &Look, r: Rect, t: &str, d: &Dress, right: bool, usual: egui::Color32) {
        let f = d.font.clone().unwrap_or_default();
        let line = |on: bool| if on { Stroke::new(1.0, ink(l, d.fore, usual)) } else { Stroke::NONE };
        let mut j = egui::text::LayoutJob::single_section(t.into(), egui::TextFormat { font_id: if d.font.is_some() && f.bold { bold(TEXT) } else { sans(TEXT) }, color: ink(l, d.fore, usual), italics: f.italic, underline: line(f.under), strikethrough: line(f.strike), ..Default::default() });
        let wide = (r.width() - 20.0).max(0.0);
        j.wrap = egui::text::TextWrapping::truncate_at_width(wide);
        let g = ui.painter().layout_job(j);
        let x = if right && g.size().x < wide { r.right() - 10.0 - g.size().x } else { r.left() + 10.0 };
        ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, l.text);
    }

    // ---- places
    /// How wide an element wants to be: a fixed width, or `None` to share what is left.
    fn width(&self, ui: &Ui, l: &Look, i: &Interp, k: usize) -> Option<f32> {
        let x = &self.items[k];
        let long = |t: &str| ui.painter().layout_no_wrap(t.into(), bold(TEXT), l.text).size().x;
        match x.what {
            // what is told beside a button needs room to be read
            _ if told_beside(x).is_some() && !self.told(k).1.is_empty() => None,
            What::Button if self.is_large(k) => Some(self.large_width(ui, i, k)),
            // a strip of groups takes the whole line of a phone
            What::Table if phone::is_phone(ui.ctx()) && self.tiling(i, k) == Some(Tiling::Icons) => None,
            What::Table | What::Group if x.stretch == Some(false) && x.width > 0.0 => Some(x.width * 9.0),
            What::Button | What::Popup => Some(self.button_width(ui, l, i, k)),
            What::Text if x.stretch != Some(true) => Some((if x.title.is_empty() && x.link { long(&ui::label(&x.name)) } else { long(&x.title) } + 4.0).min(420.0)),
            What::Picture => Some(match self.image(i, k) { Some(p) => shown_size(p.width, p.height).x, None if !self.picture_icon(k).is_empty() => 24.0, None if x.link => long(&x.name) + 40.0, None => 0.0 }),
            What::Check => Some(long(&i.title_of(&self.f, k)).clamp(60.0, 560.0) + if self.is_switch(k) { SWITCH + 18.0 } else { 40.0 }),
            What::Bar | What::Buttons => Some(self.kids(k).iter().filter_map(|k| self.width(ui, l, i, *k)).map(|w| w + 8.0).sum::<f32>().max(8.0)),
            What::Input | What::Label if x.stretch != Some(true) && x.width > 0.0 => Some((x.width * 9.0 + 20.0).clamp(80.0, 600.0).max(ui.painter().layout_no_wrap(i.title_of(&self.f, k), sans(SMALL), l.muted).size().x)),
            // a calendar is as wide as its months, no wider than the form
            What::Other if i.is_calendar(&self.f, k) => { let w = days::MONTH * i.span(&self.f, k, 0).wide as f32; Some(w.min((ui.available_width() * 0.7 / days::MONTH).floor().max(1.0) * days::MONTH)) }
            _ => None,
        }
    }
    /// The narrowest an element without a width of its own may be before it goes to the next line.
    fn least(&self, ui: &Ui, l: &Look, i: &Interp, k: usize) -> f32 {
        if let Some(w) = self.width(ui, l, i, k) { return w }
        match self.items[k].what {
            What::Group if self.is_card(k) => 190.0,
            What::Other if self.items[k].tag == "ChartField" => 340.0,
            What::Table if self.tiling(i, k) == Some(Tiling::Notes) => if phone::is_phone(ui.ctx()) { 240.0 } else { 170.0 },
            What::Table => 280.0,
            What::Group | What::Page | What::Pages if shown::folded(&self.items[k]) != Some(true) => self.kids(k).iter().map(|k| self.least(ui, l, i, *k)).fold(130.0, f32::max).min(420.0),
            What::Button | What::Text => 180.0,
            // the name of a partner or of a thing is longer than half of a phone
            What::Input if phone::is_phone(ui.ctx()) && i.item_field(&self.f, k).is_some_and(|(field, _)| !field.ty.refs.is_empty()) => 240.0,
            _ => 130.0,
        }
    }
    pub(super) fn group(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let kids = self.kids(k);
        if kids.is_empty() && self.drawn.is_some() { return self.nothing(ui, l) }
        if self.items[k].down || kids.len() < 2 {
            let last = kids.len();
            for (n, x) in kids.into_iter().enumerate() {
                if n > 0 { ui.add_space(10.0) }
                // a list at the end takes the rest of the window
                self.element(ui, l, i, x, if n + 1 == last { bottom } else { 0.0 });
            }
            return
        }
        const GAP: f32 = 16.0;
        let all = ui.available_width();
        let mut w: Vec<Option<f32>> = kids.iter().map(|x| self.width(ui, l, i, *x).map(|w| w.min(all))).collect();
        // large buttons that are wider than their words share a narrow line before they go under one another
        let share = (all - GAP * (kids.len() - 1) as f32) / kids.len() as f32;
        if kids.iter().all(|x| self.is_large(*x) && self.large_words(ui, i, *x) <= share) { w.iter_mut().for_each(|w| *w = w.map(|w| w.min(share))) }
        let need: Vec<f32> = kids.iter().zip(&w).map(|(x, w)| w.unwrap_or_else(|| self.least(ui, l, i, *x)).min(all)).collect();
        // what has no room goes on the next line
        let mut lines: Vec<Vec<usize>> = vec![vec![]];
        let mut used = 0.0;
        for n in 0..kids.len() {
            if used > 0.0 && used + GAP + need[n] > all + 0.5 { lines.push(vec![]); used = 0.0 }
            used += need[n] + if used > 0.0 { GAP } else { 0.0 };
            if let Some(l) = lines.last_mut() { l.push(n) }
        }
        // cards stand in even lines: four are two and two, not three and one
        if lines.len() > 1 && kids.iter().all(|x| self.is_card(*x)) { let per = kids.len().div_ceil(lines.len()); lines = (0..kids.len()).collect::<Vec<_>>().chunks(per).map(<[usize]>::to_vec).collect() }
        let many = lines.len() > 1;
        // the first line takes what the others leave of the window: how high they are is known from the picture before
        let (under, start) = (egui::Id::unique((&form(&self.f).id, "under", k)), ui.cursor().top());
        let known: f32 = ui.data(|data| data.get_temp(under)).unwrap_or(f32::MAX);
        let first = if bottom - known - start > 260.0 { bottom - known } else { 0.0 };
        let mut second = start;
        for (at, line) in lines.iter().enumerate() {
            if at == 1 { second = ui.cursor().top() }
            if at > 0 { ui.add_space(10.0) }
            let mut left = all - GAP * (line.len() - 1) as f32 - line.iter().filter_map(|n| w[*n]).sum::<f32>();
            let mut free: Vec<usize> = line.iter().copied().filter(|n| w[*n].is_none()).collect();
            let mut wide: Vec<f32> = line.iter().map(|n| w[*n].unwrap_or(0.0)).collect();
            // those that need more than an equal share take it, the others share the rest
            while let Some(p) = free.iter().position(|n| need[*n] > left / free.len() as f32 + 0.5) { let n = free.remove(p); left -= need[n]; if let Some(p) = line.iter().position(|x| *x == n) { wide[p] = need[n] } }
            let share = left / free.len().max(1) as f32;
            for n in &free { if let Some(p) = line.iter().position(|x| x == n) { wide[p] = share } }
            let tall = line.iter().any(|n| self.tall(i, kids[*n]));
            let has_large = line.iter().any(|n| self.is_large(kids[*n]));
            row(ui, &wide, GAP, |ui, p| {
                let x = kids[line[p]];
                // a field stands in the middle of a line of large buttons
                if has_large && !self.is_large(x) && !tall { ui.add_space(10.0) }
                ui.spacing_mut().item_spacing.x = 8.0;
                // a button stands on the line of the fields beside it, not of their captions
                if tall && !self.tall(i, x) && !matches!(self.items[x].what, What::Group | What::Pages | What::Table | What::Page) { ui.add_space(18.0) }
                self.element(ui, l, i, x, if !many { bottom } else if at == 0 { first } else { 0.0 })
            });
        }
        if many && bottom > 0.0 {
            let now = ui.cursor().top() - second + 8.0;
            if (now - known).abs() > 1.0 { ui.data_mut(|data| data.insert_temp(under, now)); ui.ctx().request_repaint() }
        }
    }
    /// An empty place that waits for elements, in the editor of forms.
    pub(super) fn nothing(&self, ui: &mut Ui, l: &Look) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        ui.painter().rect_stroke(r, 6.0, egui::Stroke::new(1.0, l.line), egui::StrokeKind::Inside);
        text(ui, pos2(r.left() + 12.0, r.center().y), t!("Пусто"), sans(crate::look::SMALL), l.muted, r.width() - 24.0);
    }
    /// The heading of a group. False: the group is folded.
    pub(super) fn group_head(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) -> bool {
        let x = &self.items[k];
        if x.what != What::Group { return true }
        let d = i.title_dress(x);
        let mut head = styled(l, &x.title, &d, if x.link { l.acc } else { l.text });
        if d.font.is_none() { head = head.font(bold(TEXT)) }
        if let Some(shut) = shown::folded(x).map(|s| s && self.drawn.is_none()) {
            // without a heading only the module folds it
            if !x.show_title { return !shut }
            let (t, up, link) = (i.group_title(&self.f, k), folds::pops(x) && self.drawn.is_none(), folds::by_link(x));
            let font = bold(TEXT);
            let wide = ui.painter().layout_no_wrap(t.clone(), font.clone(), l.text).size().x;
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width().min(wide + 28.0), 28.0), Sense::click());
            let side = ui.available_width();
            // what folds has its mark before the words, what pops up after them, as a field with a list
            let (at, from) = if up { (r.left() + 4.0 + wide.min(r.width() - 24.0) + 12.0, r.left() + 4.0) } else { (r.left() + 9.0, r.left() + 22.0) };
            icon(ui, pos2(at, r.center().y), if shut && !up { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }, 15.0, l.muted);
            text(ui, pos2(from, r.center().y), &t, font, if link || resp.hovered() { l.acc } else { ink(l, d.fore, l.text) }, r.width() - 24.0);
            focus(ui, &resp, l);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, true, !shut, &t));
            // the mouse, or Space and Enter on the heading
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let turned = resp.clicked();
            if turned { resp.request_focus(); i.turn_group(&self.f, k, !shut) }
            if up { if !shut { self.pop(ui, l, i, k, r, side, turned) } return false }
            if !shut { ui.add_space(4.0) }
            return !shut
        }
        if x.show_title && !x.title.is_empty() {
            if x.link { if ui.add(egui::Label::new(head).sense(Sense::click())).clicked() { self.acts.push(Act::Press(k)) } } else { ui.label(head); }
            ui.add_space(6.0)
        }
        true
    }
    /// The group that has popped up over the form.
    pub(super) fn popped(&self) -> Option<usize> { (1..self.items.len()).find(|k| self.shown(*k) && folds::pops(&self.items[*k]) && shown::folded(&self.items[*k]) == Some(false)) }
    /// What a group that pops up holds, under its heading `head` until a press beside it.
    #[allow(clippy::too_many_arguments)]
    fn pop(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, head: Rect, side: f32, turned: bool) {
        // a press on the list of a field of this group is not beside it
        let deeper = busy(ui.ctx()) || egui::Popup::is_any_open(ui.ctx());
        let kids = self.kids(k);
        let need = if self.items[k].down || kids.len() < 2 { self.least(ui, l, i, k) } else { kids.iter().map(|x| self.least(ui, l, i, *x).max(180.0) + 16.0).sum() };
        let wide = (need + 24.0).clamp(280.0, 640.0).min((side - 24.0).max(200.0));
        let r = egui::Area::new(egui::Id::unique((&form(&self.f).id, "pops", k))).order(egui::Order::Middle).fixed_pos(head.left_bottom() + vec2(0.0, 2.0)).constrain(true).show(ui.ctx(), |ui| {
            egui::Frame::NONE.fill(l.bg).stroke(egui::Stroke::new(1.0, l.line)).corner_radius(8.0).inner_margin(12).shadow(ui.visuals().popup_shadow).show(ui, |ui| {
                ui.set_width(wide);
                self.group(ui, l, i, k, 0.0);
            });
        }).response.rect;
        let beside = ui.input(|x| x.pointer.any_pressed() && x.pointer.interact_pos().is_some_and(|p| !r.contains(p) && !head.contains(p)));
        if beside && !deeper && !turned { shown::fold(&self.f, k, true) }
    }
    /// A background the form gives to a group.
    pub(super) fn group_back(&self, l: &Look, k: usize) -> Option<egui::Color32> { if self.items[k].what == What::Group { self.look.get(&k).and_then(|d| paper(l, d.back)).filter(|c| *c != l.bg) } else { None } }

    // ---- texts beside
    /// The element that holds the extended tooltip, and its text; without one, the plain tooltip.
    fn told(&self, k: usize) -> (usize, String) { let x = &self.items[k]; match x.hint.map(|h| (h, &self.items[h])).filter(|h| !h.1.title.is_empty()) { Some((h, y)) => (h, if y.visible { y.title.clone() } else { String::new() }), None => (k, x.tip.clone()) } }
    /// The tooltip as the mouse shows it: without links.
    pub(super) fn tip(&self, k: usize) -> String { if told_beside(&self.items[k]).is_some() { return String::new() } registr::links::parts(&self.told(k).1).into_iter().map(|p| p.0).collect() }
    /// Draws an element with what is told above or below it.
    pub(super) fn with_told(&mut self, ui: &mut Ui, l: &Look, k: usize, draw: impl FnOnce(&mut Managed, &mut Ui)) {
        let x = &self.items[k];
        if matches!(x.what, What::Page | What::Columns | What::Bar | What::Buttons) || shown::folded(x) == Some(true) { return draw(self, ui) }
        let above = told_beside(x);
        let ask = shown::word(x, "отображениеподсказки") == "Кнопка";
        if above.is_none() && !ask { return draw(self, ui) }
        let (h, t) = self.told(k);
        if t.is_empty() { return draw(self, ui) }
        if ask {
            let all = ui.available_width();
            let mut draw = Some(draw);
            // the sign stands by the field, not at the edge of the window
            let w = if matches!(self.items[k].what, What::Input | What::Label | What::Radio) && self.items[k].stretch != Some(true) && !self.items[k].multiline { all.min(FIELD + 40.0) } else { all };
            let drop = if matches!(self.items[k].what, What::Input | What::Label) && self.items[k].title_at != TitleAt::None { 18.0 } else { 0.0 };
            row(ui, &[w - 40.0, 32.0], 8.0, |ui, n| {
                if n == 0 { if let Some(d) = draw.take() { d(self, ui) } return }
                ui.add_space(drop);
                let r = icon_button(ui, l, icons::CIRCLE_HELP, t!("Подсказка"), false);
                egui::Popup::menu(&r).show(|ui| { ui.set_max_width(420.0); ui.add_space(4.0); self.links(ui, l, h, &t, l.text, TEXT); ui.add_space(4.0) });
            });
            return
        }
        if above == Some(true) { self.links(ui, l, h, &t, l.muted, 13.0); ui.add_space(4.0) }
        draw(self, ui);
        if above == Some(false) { ui.add_space(2.0); self.links(ui, l, h, &t, l.muted, 13.0) }
    }
    /// A text with links in the colour of the element.
    pub(super) fn links(&mut self, ui: &mut Ui, l: &Look, k: usize, t: &str, usual: egui::Color32, size: f32) {
        let d = self.look.get(&k).cloned().unwrap_or_default();
        let say = |t: &str, c| { let r = styled(l, t, &d, c); if d.font.is_none() { r.size(size) } else { r } };
        let parts = registr::links::parts(t);
        if parts.iter().all(|p| p.1.is_none()) { ui.add(egui::Label::new(say(&parts.into_iter().map(|p| p.0).collect::<String>(), usual)).wrap()); return }
        let usual_height = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 0.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (t, url) in parts {
                let Some(url) = url else { ui.label(say(&t, usual)); continue };
                if ui.add(egui::Label::new(say(&t, l.acc).color(l.acc)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.acts.push(Act::Follow(k, url)) }
            }
        });
        ui.spacing_mut().interact_size.y = usual_height;
    }
    pub(super) fn styled_title(&self, l: &Look, i: &Interp, k: usize, t: &str, usual: egui::Color32) -> RichText { let d = i.title_dress(&self.items[k]); let r = styled(l, t, &d, usual); if d.font.is_none() { r.size(SMALL) } else { r } }
    pub(super) fn styled_text(&self, l: &Look, k: usize, t: &str, usual: egui::Color32) -> RichText { styled(l, t, &self.look.get(&k).cloned().unwrap_or_default(), usual) }

    // ---- buttons
    /// The picture of an element or of its command.
    fn picture_of(&self, k: usize) -> Option<Value> {
        let x = &self.items[k];
        let own = |v: &[(String, Value)]| v.iter().rev().find(|x| x.0 == "картинка" || x.0 == "picture").map(|x| x.1.clone()).filter(|v| !matches!(v, Value::Undefined));
        own(&x.look).or_else(|| { let low = x.command.to_lowercase(); let n = low.strip_prefix("form.command.")?; form(&self.f).commands.borrow().iter().find(|c| c.low == n).and_then(|c| own(&c.look)) })
    }
    fn picture_icon(&self, k: usize) -> &'static str { self.picture_of(k).as_ref().and_then(shown::picture_name).map_or("", std_icon) }
    /// The pixels of the picture of an element; what cannot be read is not tried again.
    fn image(&self, i: &Interp, k: usize) -> Option<Rc<registr::picture::Image>> { let v = self.picture_of(k)?; if !self.picture_icon(k).is_empty() { return None } self.pixels(i, &v) }
    pub(super) fn pixels(&self, i: &Interp, v: &Value) -> Option<Rc<registr::picture::Image>> {
        let key = match v { Value::Str(s) if !s.is_empty() => s.to_string(), v => match shown::picture_name(v) { Some(n) => format!("\0{n}"), None => return i.picture_seen(v) } };
        if let Some(p) = self.pictures.borrow().get(&key) { return p.clone() }
        let p = i.picture_seen(v);
        self.pictures.borrow_mut().insert(key, p.clone());
        p
    }
    pub(super) fn button_sign(&self, k: usize, t: &str) -> &'static str { match self.picture_icon(k) { "" => super::sign(&self.items[k].command, t), s => s } }
    /// A button that shows its picture without words.
    pub(super) fn bare(&self, i: &Interp, k: usize, t: &str) -> bool {
        let x = &self.items[k];
        let own = shown::word(x, "отображение");
        let low = x.command.to_lowercase();
        let of = || low.strip_prefix("form.command.").and_then(|n| form(&self.f).commands.borrow().iter().find(|c| c.low == n).and_then(|c| c.look.iter().rev().find(|x| x.0 == "отображение").and_then(|x| if let Value::Sys(_, n) = &x.1 { Some(n.to_string()) } else { None }))).unwrap_or_default();
        !x.link && (own == "Картинка" || matches!(own, "" | "Авто") && of() == "Картинка") && (!self.button_sign(k, t).is_empty() || self.image(i, k).is_some())
    }
    fn button_width(&self, ui: &Ui, l: &Look, i: &Interp, k: usize) -> f32 {
        let x = &self.items[k];
        let t = i.title_of(&self.f, k);
        if self.bare(i, k, &t) { return 32.0 }
        let w = ui.painter().layout_no_wrap(t.clone(), bold(TEXT), l.text).size().x;
        w + if x.link { 4.0 } else if x.main { 48.0 } else if x.what == What::Popup || !self.button_sign(k, &t).is_empty() { 50.0 } else { 28.0 }
    }
    /// A button without words, else `None`.
    pub(super) fn picture_button(&self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, t: &str, tip: &str) -> Option<egui::Response> {
        if !self.bare(i, k, t) { return None }
        let name = if tip.is_empty() { t } else { tip };
        let s = self.button_sign(k, t);
        if !s.is_empty() { return Some(icon_button(ui, l, s, name, false)) }
        let p = self.image(i, k)?;
        let r = icon_button(ui, l, "", name, false);
        if let Some(t) = sheets::texture(ui.painter(), &p) { let z = shown_size(p.width, p.height).min(vec2(20.0, 20.0)); ui.painter().image(t.id(), Rect::from_center_size(r.rect.center(), z), WHOLE, egui::Color32::WHITE); }
        Some(r)
    }
    /// A button that opens a menu.
    pub(super) fn popup(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) {
        let t = i.title_of(&self.f, k);
        let t = if t.is_empty() { ui::label(&self.items[k].name) } else { t };
        let tip = self.tip(k);
        let r = ui.add_enabled_ui(self.items[k].enabled, |ui| self.picture_button(ui, l, i, k, &t, &tip).unwrap_or_else(|| plain_button(ui, l, icons::CHEVRON_DOWN, &t, &tip))).inner;
        if let Some(x) = egui::Popup::menu(&r).show(|ui| { ui.set_width(300.0); self.own_lines(ui, l, i, k, &mut false) }).and_then(|r| r.inner) { self.acts.push(Act::Press(x)) }
    }
    /// Commands in a line; those that have no room, and those the form wants there, wait under «Ещё».
    pub(super) fn bar(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) {
        fn go(m: &Managed, k: usize, out: &mut Vec<usize>) { for x in m.kids(k) { if matches!(m.items[x].what, What::Buttons | What::Bar) { go(m, x, out) } else { out.push(x) } } }
        let mut all = vec![];
        go(self, k, &mut all);
        let under = |x: &Item| shown::word(x, "положениевкоманднойпанели") == "ВДополнительномПодменю" || x.look.iter().any(|x| x.0 == "толькововсехдействиях" && matches!(x.1, Value::Bool(true)));
        let (mut rest, all): (Vec<usize>, Vec<usize>) = all.into_iter().partition(|x| self.items[*x].what == What::Button && under(&self.items[*x]));
        let w: Vec<f32> = all.iter().map(|x| self.width(ui, l, i, *x).unwrap_or(200.0)).collect();
        const GAP: f32 = 8.0;
        let room = ui.available_width();
        let total: f32 = w.iter().map(|w| w + GAP).sum::<f32>() - GAP;
        let mut n = all.len();
        if total > room + 0.5 || !rest.is_empty() { let mut x = 40.0; n = 0; for w in &w { if x + w > room { break } x += w + GAP; n += 1 } }
        // one thing alone is seen in any case
        if n == 0 && rest.is_empty() && all.len() == 1 { n = 1 }
        let mut late = all[n..].to_vec();
        late.append(&mut rest);
        let mut places = w[..n].to_vec();
        if !late.is_empty() { places.push(32.0) }
        row(ui, &places, GAP, |ui, p| {
            if p < n {
                // words among buttons stand at the middle of the row
                if matches!((self.items[all[p]].what, self.items[all[p]].link), (What::Text, _) | (What::Button, true)) { ui.add_space(7.0) }
                let (at, wide) = (ui.cursor().min, ui.available_width());
                self.item(ui, l, i, all[p]);
                return self.saw(all[p], at, wide, ui)
            }
            let r = icon_button(ui, l, icons::ELLIPSIS, t!("Ещё"), false);
            let hit = egui::Popup::menu(&r).show(|ui| {
                ui.set_width(300.0);
                let mut hit = None;
                let mut first = true;
                for x in &late {
                    let y = &self.items[*x];
                    let t = i.title_of(&self.f, *x);
                    if y.what == What::Popup {
                        if !first { ui.separator(); }
                        ui.horizontal(|ui| { ui.add_space(8.0); caption(ui, l, &t) });
                        hit = self.own_lines(ui, l, i, *x, &mut false).or(hit);
                        ui.separator();
                    } else if y.what == What::Button && ui.add_enabled_ui(y.enabled, |ui| line(ui, l, look::Line { icon: self.button_sign(*x, &t), label: &t, ..Default::default() })).inner.clicked() { hit = Some(*x); ui.close() }
                    first = false;
                }
                hit
            }).and_then(|r| r.inner);
            if let Some(x) = hit { i.used(Place::Form(&self.f), Part::Item(x), Event::More); self.acts.push(Act::Press(x)) }
        });
    }

    // ---- pictures
    /// A picture on the form. False: there is nothing to show.
    pub(super) fn picture(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize) -> bool {
        let x = &self.items[k];
        let sense = if x.link || x.event("click").is_some() { Sense::click() } else { Sense::hover() };
        let r = if let Some(p) = self.image(i, k) {
            let z = shown_size(p.width, p.height);
            let z = z * (ui.available_width() / z.x).min(1.0);
            let (r, resp) = ui.allocate_exact_size(z, sense);
            if let Some(t) = sheets::texture(ui.painter(), &p) { ui.painter().image(t.id(), r, WHOLE, egui::Color32::WHITE); }
            resp
        } else {
            let s = self.picture_icon(k);
            if s.is_empty() { return self.picture_of(k).is_some() && !x.link }
            let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), sense);
            icon(ui, r.center(), s, 20.0, if s == icons::TRIANGLE_ALERT { l.warn } else if s == icons::CIRCLE_X { l.err } else { l.muted });
            resp
        };
        let tip = self.tip(k);
        let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
        if r.clicked() { self.acts.push(Act::Press(k)) }
        true
    }
    /// The picture of a value: one the value is, or one of a strip by its number.
    pub(super) fn value_picture(&self, ui: &Ui, l: &Look, i: &Interp, k: usize, row: Option<usize>, r: Rect) {
        let v = i.show_value(&self.f, k, row).unwrap_or(Value::Undefined);
        let strip = self.items[k].look.iter().rev().find(|x| x.0 == "картинказначений").map(|x| x.1.clone());
        self.picture_at(ui, l, i, v, strip, r)
    }
    /// The picture of a row of a table, before its first column.
    pub(super) fn row_picture(&self, ui: &Ui, l: &Look, i: &Interp, t: usize, row: usize, cell: Rect) -> Rect {
        let sign = match i.row_state(&self.f, t, row) { "deleted" => icons::TRASH_2, "folder" => icons::FOLDER_OPEN, "posted" => icons::CIRCLE_CHECK, "written" => icons::CIRCLE_DASHED, _ => "" };
        let ink = match sign { icons::TRASH_2 => l.err, icons::CIRCLE_DASHED => l.warn, _ => l.acc };
        if !sign.is_empty() { icon(ui, pos2(cell.left() + 17.0, cell.center().y), sign, 16.0, ink); return Rect::from_min_max(pos2(cell.left() + 22.0, cell.top()), cell.max) }
        let Some((v, strip)) = i.row_picture(&self.f, t, row) else { return cell };
        self.picture_at(ui, l, i, v, Some(strip).filter(|s| !matches!(s, Value::Undefined)), Rect::from_min_size(pos2(cell.left() + 8.0, cell.top()), vec2(18.0, cell.height())));
        Rect::from_min_max(pos2(cell.left() + 22.0, cell.top()), cell.max)
    }
    fn picture_at(&self, ui: &Ui, l: &Look, i: &Interp, v: Value, strip: Option<Value>, r: Rect) {
        let n = match &v { Value::Bool(b) => Some(*b as usize), Value::Num(n) => n.normalize().to_string().parse::<usize>().ok(), _ => None };
        match (strip, n) {
            (Some(s), Some(n)) => {
                let one = shown::picture_name(&s).map_or("", std_icon);
                if !one.is_empty() { if n > 0 { icon(ui, r.center(), one, 16.0, l.muted) } return }
                let Some(p) = self.pixels(i, &s) else { return };
                let side = p.height as f32;
                let many = (p.width as f32 / side).round().max(1.0);
                // a picture that is not a strip says yes
                let n = if many <= 1.0 { if n == 0 { return } 0 } else { n };
                if n as f32 >= many { return }
                if let Some(t) = sheets::texture(ui.painter(), &p) { let uv = Rect::from_min_max(pos2(n as f32 / many, 0.0), pos2((n + 1) as f32 / many, 1.0)); let z = side.min(20.0).min(r.width()); ui.painter().image(t.id(), Rect::from_center_size(r.center(), vec2(z, z)), uv, egui::Color32::WHITE); }
            }
            _ => {
                let one = shown::picture_name(&v).map_or("", std_icon);
                if !one.is_empty() { return icon(ui, r.center(), one, 16.0, l.muted) }
                let Some(p) = self.pixels(i, &v) else { return };
                let z = vec2(p.width as f32, p.height as f32);
                let z = z * (r.width() / z.x).min(r.height() / z.y).min(1.0);
                if let Some(t) = sheets::texture(ui.painter(), &p) { ui.painter().image(t.id(), Rect::from_center_size(r.center(), z), WHOLE, egui::Color32::WHITE); }
            }
        }
    }
    /// The heading of a column that is a picture; false: it has none, its words are written.
    pub(super) fn head_picture(&self, ui: &Ui, l: &Look, i: &Interp, k: usize, r: Rect) -> bool {
        let Some(v) = self.items[k].look.iter().rev().find(|x| x.0 == "картинкашапки").map(|x| x.1.clone()) else { return false };
        let one = shown::picture_name(&v).map_or("", std_icon);
        if !one.is_empty() { icon(ui, r.center(), one, 14.0, l.muted); return true }
        let Some(t) = self.pixels(i, &v).and_then(|p| sheets::texture(ui.painter(), &p).map(|t| (t, vec2(p.width as f32, p.height as f32)))) else { return false };
        let z = t.1 * (16.0 / t.1.y).min(1.0);
        if z.x > r.width() { return false }
        ui.painter().image(t.0.id(), Rect::from_center_size(r.center(), z), WHOLE, egui::Color32::WHITE);
        true
    }
    /// The field of a `ТекстовыйДокумент`: letters of one width, lines as they are.
    pub(super) fn written(&mut self, ui: &mut Ui, l: &Look, i: &Interp, k: usize, bottom: f32) {
        let was = match i.path_value(&self.f, &self.items[k].path) { Ok(Value::Obj(o)) => match &*o { Obj::Text(t) => t.borrow().clone(), _ => return }, Ok(Value::Str(t)) => t.to_string(), _ => String::new() };
        if self.items[k].title_at != TitleAt::None { super::caption(ui, l, &i.title_of(&self.f, k)); ui.add_space(2.0) }
        let mut now = was.clone();
        let can = i.editable(&self.f, k);
        let high = if self.items[k].height > 0.0 { self.items[k].height * 18.0 } else { bottom - ui.cursor().top() - 30.0 }.max(120.0);
        egui::ScrollArea::vertical().id_salt((&form(&self.f).id, k, "text")).max_height(high).show(ui, |ui| {
            let e = |t: &mut dyn egui::TextBuffer, ui: &mut Ui| ui.add(egui::TextEdit::multiline(t).id(Id::unique((&form(&self.f).id, k, "typed"))).code_editor().desired_rows(((high - 24.0) / 16.0) as usize).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 7)));
            if can { e(&mut now, ui) } else { e(&mut now.as_str(), ui) }
        });
        self.caret(ui.ctx(), i, k, Id::unique((&form(&self.f).id, k, "typed")));
        if can && now != was { self.acts.push(super::Act::Retype(k, now)) }
    }
    pub(super) fn writes(&self, i: &Interp, k: usize) -> bool { matches!(i.path_value(&self.f, &self.items[k].path), Ok(Value::Obj(o)) if matches!(&*o, Obj::Text(_))) || matches!(self.items[k].tag.as_str(), "TextDocumentField" | "ПолеТекстовогоДокумента") && matches!(i.path_value(&self.f, &self.items[k].path), Ok(Value::Str(_) | Value::Undefined)) }
    /// What a person has chosen in a field, for `ВыделенныйТекст`.
    pub(super) fn caret(&self, ctx: &egui::Context, i: &Interp, k: usize, id: Id) {
        if !ctx.memory(|m| m.has_focus(id)) { return }
        if let Some(r) = egui::text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range()) { i.stands(&self.f, k, r.primary.index.into(), r.secondary.index.into()) }
    }
    /// The panel of navigation of a form: links in a row under its title.
    pub(super) fn ways(&mut self, ui: &mut Ui, l: &Look, i: &Interp, ways: &[usize]) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(18.0, 6.0);
            for k in ways {
                let a = &i.cfg.actions[*k];
                let r = ui.add(egui::Label::new(RichText::new(&a.title).size(TEXT).color(l.acc)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                if (if a.tip.is_empty() { r } else { r.on_hover_text(&a.tip) }).clicked() { self.acts.push(super::Act::Own(*k)) }
            }
        });
    }
    pub(super) fn is_picture(&self, k: usize) -> bool { matches!(self.items[k].tag.as_str(), "PictureField" | "ПолеКартинки") && self.items[k].what == What::Other }
    /// A field that shows how much is done as a bar.
    pub(super) fn is_meter(&self, k: usize) -> bool { matches!(self.items[k].tag.as_str(), "ProgressBarField" | "ПолеИндикатора") && self.items[k].what == What::Other }
    /// How full the bar is, from 0 to 1, and what is written beside it: more than all is written as it is.
    pub(super) fn measured(&self, i: &Interp, k: usize, row: Option<usize>) -> (f32, String) {
        let Ok(Value::Num(number)) = i.show_value(&self.f, k, row) else { return (0.0, String::new()) };
        let whole = self.items[k].rule.as_ref().and_then(|r| r.max).and_then(|m| m.to_string().parse::<f32>().ok()).filter(|m| *m > 0.0).unwrap_or(100.0);
        let part = number.to_string().parse::<f32>().unwrap_or(0.0) / whole;
        (part.clamp(0.0, 1.0), format!("{} %", (part * 100.0).round()))
    }
    pub(super) fn meter(&self, ui: &Ui, l: &Look, i: &Interp, k: usize, row: Option<usize>, r: Rect) {
        let d = self.dress(i, k, row);
        if d.visible == Some(false) { return }
        let (part, said) = self.measured(i, k, row);
        let words = ui.painter().layout_no_wrap(said, sans(TEXT), ink(l, d.fore, l.text));
        let long = (r.width() - 28.0 - words.size().x).clamp(0.0, 90.0);
        let bar = Rect::from_min_size(pos2(r.left() + 10.0, r.center().y - 3.0), vec2(long, 6.0));
        ui.painter().rect_filled(bar, 3.0, l.line);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(long * part, 6.0)), 3.0, ink(l, d.fore, l.acc));
        ui.painter().galley(pos2(bar.right() + 8.0, r.center().y - words.size().y / 2.0), words, l.text);
    }
}
const WHOLE: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };
/// A big picture does not take the whole form.
fn shown_size(w: u32, h: u32) -> egui::Vec2 { let z = vec2(w as f32, h as f32); z * (420.0 / z.x).min(240.0 / z.y).min(1.0) }
