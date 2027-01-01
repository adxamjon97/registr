//! The editor of a module: draws only the lines that are seen, so the length of the text does not matter.
use crate::bsl::Problem;
use registr::burden::{Burden, Why};
use crate::icons;
use crate::look::{LEVELS, Look, mono};
use crate::shape::{Bracket, Guide, Shape};
use crate::sight::Sight;
use crate::bsl::is_word;
use crate::text::{Do, Pos, TAB, Text, byte_at, column};
use eframe::egui::{self, Align2, Color32, Event, FontId, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Stroke, Ui, pos2, text::LayoutJob, vec2};

pub const SIZE: f32 = 14.0;
const ROW: f32 = 22.0;
const POINT: f32 = 20.0;
/// The place of the sign that folds, between a number and its line.
const FOLD: f32 = 16.0;

pub struct Show<'a> { /** Of the editor among others on the screen. */ pub id: egui::Id, /** It can only be read. */ pub still: bool, /** Lines that the other side does not have; true: they are new. */ pub differs: Option<(&'a std::collections::HashSet<usize>, bool)>, /** The row to stand first, when the map was pressed. */ pub first: Option<f32>, pub marks: &'a [Problem], pub points: &'a crate::stops::Marks, /** Where the program stands. */ pub stop: usize, /** The list of completion is open: it takes some keys. */ pub popup: bool, /** Bring the caret to the middle. */ pub reveal: bool, /** A change that waits for a yes: lines `from..to` go away, the others come after them. */ pub change: Option<(usize, usize, &'a [String])>, /** What was measured, by lines. */ pub times: Option<&'a [crate::tempo::Side]>, pub sight: Sight, /** Who changed the lines. */ pub who: Option<&'a Authors<'a>>, /** How hard each method is to follow. */ pub burdens: &'a [Burden], /** The method whose reasons are shown. */ pub explained: Option<&'a str> }
#[derive(Default)]
pub struct Did { /** Rows on the screen. */ pub seen: crate::code_map::Seen, /** The number beside the heading of this method was pressed. */ pub burden: Option<String>, /** The author of this line was pressed. */ pub who: Option<usize>, pub edited: bool, pub moved: bool, /** The caret was put by the pointer. */ pub clicked: bool, /** A click beside this line. */ pub gutter: Option<usize>, /** The other button beside a line: a menu is wanted here. */ pub menu: Option<(usize, egui::Pos2)>, pub popup: Option<Key>, pub caret: Option<Rect>, pub focused: bool }

/// What is said of the author of a line; `ink`: the colour of its age.
pub struct Said { pub who: String, pub when: String, pub title: String, pub ink: Color32 }
/// `of`: by the number of a line from 0. `all`: a column beside the numbers, otherwise words after the line of the caret.
pub struct Authors<'a> { pub all: bool, pub of: &'a dyn Fn(usize) -> Option<Said> }
impl Authors<'_> {
    const WIDE: f32 = 190.0;
    /// Between a line and the words after it.
    const FAR: f32 = 32.0;
}

/// What stands after a line on how hard its method is; `name`: it is the number of this method and may be pressed.
struct Told { words: String, is_hard: bool, name: Option<String> }
impl Told {
    /// Between a line and the words after it.
    const FAR: f32 = 20.0;

    /// Numbers are counted a moment after an edit: until then a heading that has moved has none.
    fn of(show: &Show, lines: &[String], line: usize) -> Option<Self> {
        let number = line + 1;
        let burden = &show.burdens[show.burdens.partition_point(|burden| burden.end < number)..].first().filter(|burden| burden.head <= number)?;
        if !lines.get(burden.head - 1)?.contains(&burden.name) { return None }
        if number == burden.after { return Some(Self { words: t!("сложность {n}", n = burden.sum()), is_hard: burden.is_hard(), name: Some(burden.name.clone()) }) }

        let words: Vec<String> = burden.reasons.iter().filter(|reason| reason.line == number && show.explained == Some(&burden.name)).map(|reason| {
            let why = Self::say(reason.why);
            if reason.depth > 0 { t!("+{n} {why}, глубина {depth}", n = reason.cost, why, depth = reason.depth) } else { format!("+{} {why}", reason.cost) }
        }).collect();
        (!words.is_empty()).then(|| Self { words: words.join("   "), is_hard: false, name: None })
    }

    fn say(why: Why) -> &'static str {
        match why {
            Why::Branch => t!("ветка"),
            Why::Loop => t!("цикл"),
            Why::Error => t!("обработка ошибки"),
            Why::Choice => t!("выбор"),
            Why::Logic => t!("И / ИЛИ"),
            Why::Jump => t!("переход"),
            Why::Itself => t!("вызов себя"),
        }
    }

    /// The number is hardly seen until the pointer comes to it; `at`: the upper left corner.
    fn draw(&self, p: &Painter, l: &Look, at: Pos2, pointer: Option<Pos2>) -> Rect {
        let font = crate::look::sans(crate::look::SMALL);
        let size = p.layout_no_wrap(self.words.clone(), font.clone(), l.muted).size();
        let place = Rect::from_min_size(at, vec2(size.x, ROW));
        let is_near = pointer.is_some_and(|pointer| place.contains(pointer));
        let ink = if self.is_hard { l.warn } else { l.muted };
        let ink = if self.name.is_some() && !is_near { ink.gamma_multiply(if self.is_hard { 0.8 } else { 0.55 }) } else { ink };
        p.text(pos2(at.x, at.y + ROW / 2.0), Align2::LEFT_CENTER, &self.words, font, ink);
        place
    }
}

pub fn id() -> egui::Id { egui::Id::unique("code") }

fn command(key: Key, m: Modifiers, page: usize) -> Option<(Do, bool)> {
    // on a Mac words go by Alt, elsewhere by Ctrl
    let word = if cfg!(target_os = "macos") { m.alt } else { m.command };
    Some((match key {
        Key::ArrowUp if m.alt => Do::MoveUp,
        Key::ArrowDown if m.alt => Do::MoveDown,
        Key::ArrowLeft => if word { Do::WordLeft } else { Do::Left },
        Key::ArrowRight => if word { Do::WordRight } else { Do::Right },
        Key::ArrowUp => Do::Up(1),
        Key::ArrowDown => Do::Down(1),
        Key::PageUp => Do::Up(page),
        Key::PageDown => Do::Down(page),
        Key::Home => if m.command { Do::DocHome } else { Do::Home },
        Key::End => if m.command { Do::DocEnd } else { Do::End },
        Key::A if m.command => Do::All,
        Key::Z if m.command => if m.shift { Do::Redo } else { Do::Undo },
        Key::Y if m.command => Do::Redo,
        Key::D if m.command => Do::CopyLine,
        Key::Slash if m.command => Do::Comment,
        Key::Backspace => if word { Do::BackWord } else { Do::Back },
        Key::Delete => if word { Do::DeleteWord } else { Do::Delete },
        Key::Enter => Do::Enter,
        Key::Tab => if m.shift { Do::Unindent } else { Do::Indent },
        _ => return None,
    }, m.shift))
}

pub fn show(ui: &mut Ui, l: &Look, t: &mut Text, s: &Show) -> Did {
    let mut did = Did::default();
    let own = s.id;
    let font = mono(SIZE);
    let cell = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж'));
    // the column of authors stands before everything
    let side = if s.who.is_some_and(|w| w.all) { Authors::WIDE } else { 0.0 };
    let gutter = side + POINT + (t.lines().len().max(100).to_string().len() as f32) * cell + 20.0 + FOLD + if s.times.is_some() { crate::tempo::BESIDE } else { 0.0 };
    let area = ui.available_rect_before_wrap();
    let bar = ui.spacing().scroll.allocated_width();
    let resp = ui.interact(Rect::from_min_max(area.min, area.max - vec2(bar + 4.0, 0.0)), own, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("Текст модуля")));
    ui.memory_mut(|m| m.set_focus_lock_filter(own, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: s.popup }));
    let before = (t.caret, t.edits);
    if resp.has_focus() {
        let page = ((area.height() / ROW) as usize).saturating_sub(2).max(1);
        let mut copied = None;
        for e in ui.input(|i| i.events.clone()) {
            match e {
                Event::Text(_) | Event::Ime(_) | Event::Paste(_) if s.still => {}
                Event::Cut if s.still => copied = Some(t.copy(false)),
                Event::Text(x) if !x.contains(['\n', '\r']) => t.insert(&x),
                Event::Ime(egui::ImeEvent::Commit(x)) => t.insert(&x),
                Event::Paste(x) => t.insert(&x.replace("\r\n", "\n")),
                Event::Copy => copied = Some(t.copy(false)),
                Event::Cut => copied = Some(t.copy(true)),
                Event::Key { key: key @ (Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Tab | Key::Escape), pressed: true, modifiers: Modifiers::NONE, .. } if s.popup => did.popup = Some(key),
                Event::Key { key, pressed: true, modifiers, .. } => if let Some((d, select)) = command(key, modifiers, page).filter(|(act, _)| !s.still || act.only_moves()) { t.act_seen(d, select); },
                _ => {}
            }
        }
        if let Some(x) = copied { ui.ctx().copy_text(x) }
    }
    let typed = before != (t.caret, t.edits);
    // lines that come stand among the others: rows of the screen are not lines of the text
    let (at, new) = s.change.map_or((usize::MAX, &[][..]), |c| (c.1, c.2));
    if let Some(c) = s.change { t.show_lines(c.0.saturating_sub(1), c.1) }
    t.show_caret();
    let (shape, rows) = (t.shape(), t.rows());
    let at_row = if at == usize::MAX { at } else { rows.row(at) };
    let row_of = |line: usize| rows.row(line) + if line >= at { new.len() } else { 0 };
    let line_of = |row: usize| rows.line(if row < at_row { row } else { row.saturating_sub(new.len()).max(at_row) });
    // the last line may be brought to the top
    let height = (rows.count() + new.len()) as f32 * ROW + (area.height() - ROW).max(0.0);
    let focused = resp.has_focus();
    let mut scroll = egui::ScrollArea::both().id_salt(own.with("scroll")).auto_shrink(false);
    if let Some(row) = s.first { scroll = scroll.vertical_scroll_offset(row * ROW) }
    scroll.show_viewport(ui, |ui, seen| {
        did.seen = crate::code_map::Seen { count: rows.count() + new.len(), first: seen.min.y / ROW, last: seen.max.y / ROW };
        let first = line_of((seen.min.y / ROW) as usize).saturating_sub(!new.is_empty() as usize);
        let last = (line_of((seen.max.y / ROW) as usize) + 1).min(t.lines().len());
        let first = first.min(last);
        let lines: Vec<usize> = rows.seen(first, last).collect();
        // the widest line that has been seen
        let width = lines.iter().map(|i| &t.lines()[*i]).chain(new).map(|x| column(x, x.len())).max().unwrap_or(0) as f32 * cell + gutter + 40.0;
        let wide = ui.data_mut(|d| { let w = d.get_temp_mut_or(own.with("width"), 0.0f32); if width > *w { *w = width } if seen.min.x == 0.0 { *w = width } *w });
        ui.set_min_size(vec2(wide, height));
        let origin = ui.min_rect().min;
        let clip = ui.clip_rect();
        let text_x = origin.x + gutter;
        let place = |p: egui::Pos2, t: &Text| -> Pos { let l = line_of((((p.y - origin.y) / ROW).max(0.0) as usize).min(rows.count() + new.len() - 1)).min(t.lines().len() - 1); (l, byte_at(&t.lines()[l], (p.x - text_x) / cell)) };
        let mut toggle = None;
        // the pointer
        if let Some(p) = resp.interact_pointer_pos().or(resp.hover_pos()) {
            let beside = p.x < clip.left() + gutter;
            let number = if beside { None } else { ui.data(|d| d.get_temp::<Vec<(String, Rect)>>(own.with("burdens"))).unwrap_or_default().into_iter().find(|(_, place)| place.contains(p)).map(|(name, _)| name) };
            let author = p.x < clip.left() + side;
            // the words were drawn at the last frame
            let words = !beside && s.who.is_some_and(|w| !w.all) && ui.data(|d| d.get_temp::<(usize, Rect)>(own.with("who"))).is_some_and(|(line, r)| line == t.caret.0 && r.contains(p));
            if resp.hovered() { ui.ctx().set_cursor_icon(if beside || words || number.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Text }) }
            let (pressed, shift) = ui.input(|i| (i.pointer.button_pressed(PointerButton::Primary), i.modifiers.shift));
            let start = ui.data(|d| d.get_temp::<bool>(own.with("select"))).unwrap_or(false);
            // the sign that folds has its own place beside the text
            let sign = Some(place(p, t).0).filter(|line| beside && p.x > clip.left() + gutter - FOLD - 10.0 && shape.block(*line).is_some());
            if beside && resp.contains_pointer() {
                let line = place(p, t).0 + 1;
                if resp.secondary_clicked() { did.menu = Some((line, pos2(clip.left() + gutter - 4.0, origin.y + row_of(line - 1) as f32 * ROW))) }
                if author { if let Some(w) = s.who.and_then(|w| (w.of)(line - 1)).filter(|w| !w.title.is_empty()) { resp.clone().on_hover_text_at_pointer(format!("{}\n{}, {}", w.title, w.who, w.when)); } }
                else if let Some(told) = s.points.get(&line).map(|m| m.told()).filter(|t| !t.is_empty()) { resp.clone().on_hover_text_at_pointer(told); }
            }
            if pressed && resp.contains_pointer() {
                resp.request_focus();
                if sign.is_some() { toggle = sign }
                else if number.is_some() { did.burden = number.clone() }
                else if author || words { let line = place(p, t).0; if author { t.go(line + 1, 1); did.clicked = true } did.who = Some(line) }
                else if beside { did.gutter = Some(place(p, t).0 + 1) }
                else {
                    let at = place(p, t);
                    // the words after a folded head open it
                    let end = text_x + column(&t.lines()[at.0], usize::MAX) as f32 * cell;
                    if rows.folded(at.0).is_some() && p.x > end + cell && p.x < end + MORE { toggle = Some(at.0) } else { t.click(at, 1, shift); did.clicked = true }
                }
                ui.data_mut(|d| d.insert_temp(own.with("select"), !beside && !words && number.is_none()));
            } else if !beside && resp.triple_clicked() { t.click(place(p, t), 3, false)
            } else if !beside && resp.double_clicked() { t.click(place(p, t), 2, false)
            } else if start && resp.dragged_by(PointerButton::Primary) { t.click(place(p, t), 1, true); if t.anchor == Some(t.caret) { t.anchor = None } }
        }
        if let Some(head) = toggle { t.toggle_fold(head); ui.ctx().request_repaint() }
        let caret_at = |t: &Text| Rect::from_min_size(pos2(text_x + column(&t.lines()[t.caret.0], t.caret.1) as f32 * cell, origin.y + row_of(t.caret.0) as f32 * ROW), vec2(2.0, ROW));
        let caret = caret_at(t);
        if s.reveal { ui.scroll_to_rect(caret.expand2(vec2(gutter + 40.0, 0.0)), Some(egui::Align::Center)) }
        else if typed || resp.dragged() && before.0 != t.caret { ui.scroll_to_rect(Rect::from_min_max(caret.min - vec2(gutter + 8.0, ROW), caret.max + vec2(40.0, ROW)), None) }
        let (warm, hot) = (l.bg.lerp_to_gamma(l.warn, 0.16), |i: usize| s.times.and_then(|t| t.get(i)).is_some_and(|x| x.hot));
        // the lines
        let sel = t.selection();
        let p = ui.painter().clone();
        let pen = Pen { p: &p, l, font: &font, cell, x: text_x, sight: s.sight };
        let guide = shape.guide(t.caret.0).filter(|_| focused);
        let word = t.word_here();
        let pair = shape.pair(t.caret).filter(|_| focused && s.sight.brackets);
        let mut numbers: Vec<(String, Rect)> = vec![];
        for i in lines.iter().copied() {
            let y = origin.y + row_of(i) as f32 * ROW;
            let row = Rect::from_min_max(pos2(clip.left(), y), pos2(clip.right(), y + ROW));
            if s.stop == i + 1 { p.rect_filled(row, 0.0, l.stop); } else if s.who.is_some() && i == t.caret.0 { p.rect_filled(row, 0.0, l.hover); }
            if s.change.is_some_and(|c| c.0 <= i && i < c.1) { p.rect_filled(row, 0.0, l.gone); }
            if let Some((_, is_new)) = s.differs.filter(|(lines, _)| lines.contains(&i)) { p.rect_filled(row, 0.0, if is_new { l.come } else { l.gone }); }
            if hot(i) { p.rect_filled(row, 0.0, warm); }
            pen.levels(&t.lines()[i], shape.level(i), y, guide.filter(|g| g.from <= i && i <= g.to));
            for (a, b) in word.as_deref().map_or(vec![], |w| same_words(&t.lines()[i], w)) { pen.ground(&t.lines()[i], a, b, y, l.text.gamma_multiply(0.11)) }
            if let Some((own, mate)) = pair { for b in [Some(own), mate].into_iter().flatten().filter(|b| b.line == i) { pen.ground(&t.lines()[i], b.at, b.at + 1, y, if mate.is_some() { l.acc } else { l.err }.gamma_multiply(0.35)) } }
            if let Some((a, b)) = sel.filter(|(a, b)| a.0 <= i && i <= b.0) {
                let line = &t.lines()[i];
                let x0 = if a.0 == i { column(line, a.1) } else { 0 } as f32;
                let x1 = if b.0 == i { column(line, b.1) as f32 } else { column(line, line.len()) as f32 + 0.6 };
                p.rect_filled(Rect::from_min_max(pos2(text_x + x0 * cell, y), pos2(text_x + x1 * cell, y + ROW)), 0.0, l.acc.gamma_multiply(if focused { 0.3 } else { 0.15 }));
            }
            let spans = t.colours(i);
            let line = &t.lines()[i];
            pen.line(line, spans, shape.brackets(i), y, true);
            if let Some(end) = rows.folded(i) { pen.more(column(line, line.len()), end - i, y) }
            let mut told = 0.0;
            if s.sight.burden {
                let x = text_x + column(line, line.len()) as f32 * cell + Told::FAR + if rows.folded(i).is_some() { MORE } else { 0.0 };
                if let Some(one) = Told::of(s, t.lines(), i) {
                    let place = one.draw(&p, l, pos2(x, y), resp.hover_pos());
                    told = place.width() + Told::FAR;
                    if let Some(name) = one.name { numbers.push((name, place)) }
                }
            }
            if let Some(w) = s.who.filter(|w| !w.all && i == t.caret.0).and_then(|w| (w.of)(i)) {
                let x = text_x + column(line, line.len()) as f32 * cell + Authors::FAR + told + if rows.folded(i).is_some() { MORE } else { 0.0 };
                let words = [[w.who, w.when].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "), w.title].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ");
                let wide = crate::look::text(ui, pos2(x, y + ROW / 2.0), &words, crate::look::sans(crate::look::SMALL), l.muted, (clip.right() - x - 16.0).max(80.0));
                ui.data_mut(|d| d.insert_temp(own.with("who"), (i, Rect::from_min_size(pos2(x, y), vec2(wide, ROW)))));
            }
            for m in s.marks.iter().filter(|m| m.line == i + 1) {
                let at = |n: usize| column(line, line.char_indices().nth(n).map_or(line.len(), |x| x.0)) as f32;
                let (a, b) = if m.to == 0 { (at(line.chars().take_while(|c| c.is_whitespace()).count()), at(usize::MAX - 1).max(3.0)) } else { (at(m.from - 1), at(m.to - 1)) };
                wave(&p, text_x + a * cell, text_x + b * cell, y + ROW - 3.0, if m.warn { l.warn } else { l.err });
            }
        }
        ui.data_mut(|d| d.insert_temp(own.with("burdens"), numbers));
        let (come, mut state) = (Shape::of(new), 0);
        for (k, line) in new.iter().enumerate() {
            let y = origin.y + (at_row + k) as f32 * ROW;
            let mut spans = vec![];
            state = crate::bsl::paint(line, state, &mut spans);
            if y > clip.bottom() || y + ROW < clip.top() { continue }
            p.rect_filled(Rect::from_min_max(pos2(clip.left(), y), pos2(clip.right(), y + ROW)), 0.0, l.come);
            pen.levels(line, come.level(k), y, None);
            // it may begin in the middle of a statement: a bracket without a pair says nothing here
            pen.line(line, spans, come.brackets(k), y, false);
        }
        if s.sight.ruler { p.vline((text_x + s.sight.wide as f32 * cell).round() + 0.5, clip.y_range(), Stroke::new(1.0, l.line)); }
        if focused && caret.top() < clip.bottom() { p.rect_filled(caret.shrink2(vec2(0.0, 2.0)), 0.0, l.text); }
        // numbers stay in place when the text goes to the side
        p.rect_filled(Rect::from_min_max(clip.min, pos2(clip.left() + gutter - 8.0, clip.bottom())), 0.0, l.bg);
        let beside = |y: f32, ink| { p.rect_filled(Rect::from_min_max(pos2(clip.left(), y - ROW / 2.0), pos2(clip.left() + gutter - 8.0, y + ROW / 2.0)), 0.0, ink); };
        for k in 0..new.len() {
            let y = origin.y + ((at_row + k) as f32 + 0.5) * ROW;
            beside(y, l.come);
            p.text(pos2(clip.left() + gutter - 16.0 - FOLD, y), Align2::RIGHT_CENTER, "+", mono(12.0), l.muted);
        }
        let over = resp.hover_pos().filter(|p| p.x < clip.left() + gutter).map(|p| ((p.y - origin.y) / ROW) as usize);
        for i in lines.iter().copied() {
            let y = origin.y + (row_of(i) as f32 + 0.5) * ROW;
            if s.change.is_some_and(|c| c.0 <= i && i < c.1) { beside(y, l.gone) }
            if s.stop == i + 1 { beside(y, l.stop) } else if hot(i) { beside(y, warm) } else if s.who.is_some() && i == t.caret.0 { beside(y, l.hover) }
            if let Some(w) = s.who.filter(|w| w.all).and_then(|w| (w.of)(i)) {
                p.rect_filled(Rect::from_min_size(pos2(clip.left(), y - ROW / 2.0), vec2(3.0, ROW)), 0.0, w.ink);
                let when = p.text(pos2(clip.left() + side - 16.0, y), Align2::RIGHT_CENTER, &w.when, crate::look::sans(crate::look::SMALL), l.muted);
                crate::look::text(ui, pos2(clip.left() + 15.0, y), &w.who, crate::look::sans(crate::look::SMALL), l.muted, when.left() - clip.left() - 23.0);
            }
            let mut number_x = clip.left() + gutter - 16.0 - FOLD;
            if let Some(took) = s.times.and_then(|t| t.get(i)) {
                if let Some(run) = took.run { p.rect_filled(Rect::from_min_size(pos2(clip.left() + side, y - ROW / 2.0), vec2(3.0, ROW)), 0.0, if run { l.acc } else { l.err }); }
                p.text(pos2(number_x, y), Align2::RIGHT_CENTER, took.told(), font.clone(), l.muted);
                number_x -= crate::tempo::BESIDE;
            }
            // what is folded is seen on its head
            let end = rows.folded(i);
            let own = i + 1..=end.unwrap_or(i) + 1;
            if let Some((_, m)) = s.points.range(own.clone()).next() { m.draw(&p, pos2(clip.left() + side + 12.0, y), l) }
            if shape.block(i).is_some() { p.text(pos2(clip.left() + gutter - 17.0, y + 1.0), Align2::CENTER_CENTER, if end.is_some() { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }, crate::look::icons(13.0), if over == Some(row_of(i)) { l.text } else if end.is_some() { l.acc } else { l.muted.gamma_multiply(0.7) }); }
            let bad = s.marks.iter().filter(|m| own.contains(&m.line)).map(|m| if m.warn { l.warn } else { l.err }).next();
            p.text(pos2(number_x, y), Align2::RIGHT_CENTER, i + 1, mono(12.0), bad.unwrap_or(if i == t.caret.0 { l.text } else { l.muted }));
        }
        if focused { ui.output_mut(|o| o.ime = Some(egui::output::IMEOutput { purpose: Default::default(), rect: area, cursor_rect: caret, should_interrupt_composition: false })) }
        did.caret = Some(caret);
    });
    did.edited = t.edits != before.1;
    did.moved = t.caret != before.0;
    did.focused = focused;
    did
}
/// One line in colours; a tab goes to its next stop.
pub fn job(line: &str, spans: &[(usize, usize, u8)], l: &Look, font: &egui::FontId) -> LayoutJob {
    let mut j = LayoutJob { wrap: egui::text::TextWrapping::no_max_width(), ..Default::default() };
    let (mut at, mut col) = (0, 0);
    let mut put = |t: &str, c| {
        let mut s = String::with_capacity(t.len());
        for x in t.chars() { if x == '\t' { let n = TAB - col % TAB; s.extend(std::iter::repeat_n(' ', n)); col += n } else { s.push(x); col += 1 } }
        j.append(&s, 0.0, egui::TextFormat { font_id: font.clone(), color: c, ..Default::default() });
    };
    for &(a, b, k) in spans {
        if a > at { put(&line[at..a], l.text) }
        put(&line[a..b], ink(l, k));
        at = b;
    }
    put(&line[at..], l.text);
    j
}
/// Numbers of colours after those of `bsl`: a bracket without a pair, then brackets by their depth.
const ALONE: u8 = 7;
const DEEP: u8 = 8;
fn ink(l: &Look, k: u8) -> Color32 { match k { ALONE => l.err, DEEP.. => l.deep[(k - DEEP) as usize], _ => l.code[k as usize] } }
/// So far after the end of a folded head its words go.
const MORE: f32 = 110.0;

/// Draws parts of one line; `x`: where the text begins.
struct Pen<'a> { p: &'a Painter, l: &'a Look, font: &'a FontId, cell: f32, x: f32, sight: Sight }
impl Pen<'_> {
    const DOT: char = '·';

    fn ground(&self, line: &str, a: usize, b: usize, y: f32, ink: Color32) {
        let (a, b) = (column(line, a) as f32, column(line, b) as f32);
        self.p.rect_filled(Rect::from_min_max(pos2(self.x + a * self.cell, y + 2.0), pos2(self.x + b * self.cell, y + ROW - 2.0)), 3.0, ink);
    }

    /// The faint ground of each level and a line at its left side; an empty line has only the lines.
    fn levels(&self, line: &str, deep: usize, y: f32, guide: Option<Guide>) {
        if !self.sight.levels { return }
        let wide = TAB as f32 * self.cell;
        let empty = line.trim().is_empty();

        for k in 0..deep {
            let ink = self.l.deep[k % self.l.deep.len()];
            let left = self.x + k as f32 * wide;
            if !empty { self.p.rect_filled(Rect::from_min_size(pos2(left, y), vec2(wide, ROW)), 0.0, LEVELS[k % LEVELS.len()].gamma_multiply(self.l.tint)); }
            let strong = if guide.is_some_and(|g| g.level == k) { 0.95 } else { 0.4 };
            self.p.rect_filled(Rect::from_min_size(pos2(left.round(), y), vec2(1.0, ROW)), 0.0, ink.gamma_multiply(strong));
        }

        // a text of many lines has levels of its own after the bar
        let Some(body) = line.trim_start().strip_prefix('|').filter(|body| !body.trim().is_empty()) else { return };
        let bar = column(line, line.len() - body.len());
        let blanks = column(line, line.len() - body.trim_start().len()) - bar;
        for k in 0..blanks / TAB {
            let ink = LEVELS[(deep + k) % LEVELS.len()].gamma_multiply(self.l.tint);
            self.p.rect_filled(Rect::from_min_size(pos2(self.x + (bar + k * TAB) as f32 * self.cell, y), vec2(wide, ROW)), 0.0, ink);
        }
    }

    /// The text with its brackets, and signs in place of blanks.
    fn line(&self, line: &str, mut spans: Vec<(usize, usize, u8)>, brackets: &[Bracket], y: f32, whole: bool) {
        if self.sight.brackets && !brackets.is_empty() {
            let deep = |b: &Bracket| DEEP + (b.depth % self.l.deep.len()) as u8;
            spans.extend(brackets.iter().map(|b| (b.at, b.at + 1, if b.mate.is_none() && whole { ALONE } else { deep(b) })));
            spans.sort_unstable();
        }

        if self.sight.blanks && !line.trim().is_empty() { self.blanks(line, y) }
        let g = self.p.layout_job(job(line, &spans, self.l, self.font));
        self.p.galley(pos2(self.x, y + (ROW - g.size().y) / 2.0), g, self.l.text);
    }

    fn blanks(&self, line: &str, y: f32) {
        let ink = self.l.muted.gamma_multiply(0.38);
        let (mut dots, mut col, mut any) = (String::with_capacity(line.len()), 0, false);

        for c in line.chars() {
            if c != '\t' { any |= c == ' '; dots.push(if c == ' ' { Self::DOT } else { ' ' }); col += 1; continue }
            let next = (col / TAB + 1) * TAB;
            let (from, to) = (self.x + (col as f32 + 0.5) * self.cell, self.x + (next as f32 - 1.0) * self.cell);
            self.arrow(from, to.max(from + 4.0), y + ROW / 2.0, ink);
            dots.extend(std::iter::repeat_n(' ', next - col));
            col = next;
        }

        if !any { return }
        let g = self.p.layout_no_wrap(dots.trim_end().into(), self.font.clone(), ink);
        self.p.galley(pos2(self.x, y + (ROW - g.size().y) / 2.0), g, ink);
    }

    fn arrow(&self, from: f32, to: f32, y: f32, ink: Color32) {
        let (y, pen) = (y.round() + 0.5, Stroke::new(1.0, ink));
        self.p.line_segment([pos2(from, y), pos2(to, y)], pen);
        self.p.line(vec![pos2(to - 3.0, y - 3.0), pos2(to, y), pos2(to - 3.0, y + 3.0)], pen);
    }

    /// What stands after the head of a folded block.
    fn more(&self, col: usize, hidden: usize, y: f32) {
        let words = t!("… {n} {n|строка|строки|строк}", n = hidden);
        let g = self.p.layout_no_wrap(words, mono(12.0), self.l.muted);
        let at = pos2(self.x + (col as f32 + 1.0) * self.cell, y + (ROW - g.size().y) / 2.0);
        self.p.rect_filled(Rect::from_min_size(at, g.size()).expand2(vec2(6.0, 1.0)).translate(vec2(6.0, 0.0)), 4.0, self.l.sel);
        self.p.galley(at + vec2(6.0, 0.0), g, self.l.muted);
    }
}
/// Bytes of a line where this word stands, in any case of letters. `word`: in lower case.
fn same_words(line: &str, word: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while let Some(n) = line[i..].find(is_word) {
        let from = i + n;
        i = line[from..].find(|c| !is_word(c)).map_or(line.len(), |n| from + n);
        // most words differ in length: letters of these alphabets keep theirs in lower case
        if i - from == word.len() && line[from..i].to_lowercase() == word { out.push((from, i)) }
    }
    out
}
pub fn wave(p: &egui::Painter, a: f32, b: f32, y: f32, color: egui::Color32) {
    let pts: Vec<_> = (0..=((b - a) / 3.0).max(1.0) as usize).map(|i| pos2(a + i as f32 * 3.0, if i % 2 == 0 { y } else { y - 2.5 })).collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.0, color)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Event as In, MouseWheelUnit, RawInput};
    /// How long a frame takes while a long module is scrolled: `cargo test --release -- --ignored --nocapture long_module`.
    #[test]
    fn the_same_words_are_found() {
        assert_eq!(same_words("Цена = ЦЕНА + ценаБезНДС.Цена;", "цена").len(), 3);
        assert_eq!(same_words("А1 а А_ А", "а").len(), 2);
    }
    #[test]
    #[ignore]
    fn a_long_module_scrolls() {
        let part = std::fs::read_to_string("../examples/savdo/Documents/Реализация/Ext/ObjectModule.bsl").unwrap_or_else(|_| "\tЕсли А(Б[1]) = 2 Тогда // да нет\n\t\tВ = Новый Массив();\n\tКонецЕсли;\n".repeat(10));
        let mut s = String::new();
        while s.lines().count() < 20_000 { s += &part; s.push('\n') }
        let mut t = Text::new(&s);
        let (ctx, points) = (Context::default(), Default::default());
        let l = &crate::look::DARK;
        let frame = |t: &mut Text, events: Vec<In>| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 760.0))), events, focused: true, ..Default::default() };
            let out = ctx.run_ui(input, |ui| if crate::look::ready(ui.ctx(), true) { let s = Show { id: id(), still: false, differs: None, first: None, marks: &[], points: &points, stop: 0, popup: false, reveal: false, change: None, times: None, burdens: &[], explained: None, sight: Sight::default(), who: None }; show(ui, l, t, &s); ui.memory_mut(|m| m.request_focus(id())); });
            ctx.tessellate(out.shapes, 1.0).len()
        };
        for _ in 0..5 { frame(&mut t, vec![In::PointerMoved(pos2(600.0, 300.0))]); }
        t.go(20_000, 1); t.colours(19_999); t.go(1, 1);
        for (what, wheel) in [("scroll", true), ("type", false)] {
            let mut ms: Vec<f64> = (0..400).map(|_| {
                let e = if wheel { In::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -900.0), phase: egui::TouchPhase::Move, modifiers: Modifiers::NONE, source: egui::MouseWheelSource::Unknown } } else { In::Text("а".into()) };
                let at = std::time::Instant::now();
                frame(&mut t, vec![e]);
                at.elapsed().as_secs_f64() * 1000.0
            }).collect();
            ms.sort_by(f64::total_cmp);
            println!("{what}: median {:.2} ms, 95% {:.2} ms, worst {:.2} ms", ms[200], ms[380], ms[399]);
        }
    }
}
