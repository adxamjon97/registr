//! Tables without a heading whose columns stand under one another: cards of goods, tiles of groups, a receipt.
//! The mockup is `docs/yangi-oynalar.html`. Nothing here asks for a property of our own:
//! 1C shows the same form as rows with columns under one another.
use super::*;
use registr::shown;

/// How rows are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tiling {
    /// A picture with its name under it.
    Icons,
    /// A picture on a ground of its own, a name, figures under it.
    Cards,
    /// Rows of several lines.
    Lines,
    /// Small cards without a picture, one under another: a column of a board.
    Notes,
}
const ON_MAIN: egui::Color32 = egui::Color32::WHITE;
const GAP: f32 = 12.0;
const CARD: f32 = 150.0;
const PHOTO: f32 = 104.0;
/// On a phone two cards stand side by side and are low.
const SMALL_PHOTO: f32 = 56.0;
fn photo_high(ui: &Ui) -> f32 { if crate::phone::is_phone(ui.ctx()) { SMALL_PHOTO } else { PHOTO } }
const ICON_HIGH: f32 = 84.0;
const ICON_WIDE: f32 = 92.0;
const LINE_HIGH: f32 = 26.0;
/// Cards of a column of a board that are seen when the board stands in several lines.
const SEEN: usize = 6;
/// What a finger presses.
const FINGER: f32 = 44.0;

/// The icon of a thing by its name, until it has a photograph. Beginnings of words: Russian, Uzbek, English.
const SIGNS: &[(&str, &[&str])] = &[
    (icons::LAYOUT_GRID, &["все", "hamma", "barça", "all"]),
    (icons::COFFEE, &["чай", "кофе", "какао", "çoy", "qahva", "tea", "coffee"]),
    (icons::CROISSANT, &["хлеб", "булк", "булоч", "выпеч", "батон", "круассан", "kruassan", "croissant", "non", "bulka", "bread", "bakery"]),
    (icons::MILK, &["молок", "молоч", "кефир", "сметан", "творог", "масло", "сыр", "sut", "qatiq", "qaymoq", "pişloq", "milk", "dairy", "cheese"]),
    (icons::CUP_SODA, &["вода", "воды", "напит", "сок", "лимонад", "suv", "içim", "şarbat", "water", "drink", "juice"]),
    (icons::CANDY, &["конфет", "шоколад", "сладост", "сахар", "konfet", "şokolad", "şirin", "şakar", "candy", "chocolate", "sweet", "sugar"]),
    (icons::COOKIE, &["печень", "пряник", "вафл", "peçen", "cookie", "biscuit"]),
    (icons::CAKE_SLICE, &["торт", "пирож", "кекс", "tort", "keks", "cake"]),
    (icons::SPRAY_CAN, &["мыло", "порошок", "хозяйств", "хозтовар", "чист", "бытов", "sovun", "kukun", "xöjalik", "soap", "clean", "household"]),
    (icons::APPLE, &["яблок", "фрукт", "овощ", "olma", "meva", "sabzavot", "apple", "fruit", "vegetable"]),
    (icons::WHEAT, &["мука", "рис", "круп", "макарон", "гречк", "un", "guruç", "makaron", "flour", "rice", "pasta"]),
    (icons::GEM, &["кольц", "серьг", "цепоч", "браслет", "ювелир", "uzuk", "sirğa", "zanjir", "ring", "jewel"]),
    (icons::SHIRT, &["одежд", "рубаш", "футбол", "kiyim", "köylak", "shirt", "clothes"]),
    (icons::SMARTPHONE, &["телефон", "смартфон", "telefon", "phone"]),
];
fn sign_of(name: &str) -> &'static str {
    let low = name.to_lowercase();
    let words: Vec<&str> = low.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let is_word = |begin: &&str| words.iter().any(|word| if begin.chars().count() < 4 { word == begin } else { word.starts_with(*begin) });
    SIGNS.iter().find(|(_, begins)| begins.iter().any(|begin| is_word(&begin))).map_or(icons::PACKAGE, |(icon, _)| icon)
}
/// The same name has the same colour everywhere.
fn ink_of(name: &str) -> egui::Color32 {
    const INKS: [[u8; 3]; 8] = [[0x4c, 0xc3, 0x8a], [0xe3, 0x9a, 0x1f], [0x6f, 0xa8, 0xdc], [0xc2, 0x71, 0x4f], [0xd9, 0x77, 0xb0], [0x9b, 0x8b, 0xd6], [0x4f, 0x9f, 0xe8], [0xe0, 0x7a, 0x5f]];
    let sum = name.bytes().fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
    let [red, green, blue] = INKS[sum % INKS.len()];
    egui::Color32::from_rgb(red, green, blue)
}

impl Managed {
    /// `None`: an ordinary table.
    pub(super) fn tiling(&self, i: &Interp, table: usize) -> Option<Tiling> {
        let is_headless = self.items[table].look.iter().any(|look| look.0 == "шапка" && matches!(look.1, Value::Bool(false)));
        // a switch is pressed where it stands, other fields need a table
        let is_typed = |column: &usize| !self.is_switch(*column) && !matches!(self.items[*column].what, What::Label | What::Picture) && i.editable(&self.f, *column);
        if !is_headless || self.drawn.is_some() || i.twigs(&self.f, table).is_some() || !i.is_list(&self.f, table) && i.editable(&self.f, table) && self.columns(table).iter().any(is_typed) { return None }
        let kids = self.kids(table);
        let is_stack = |kid: &usize| self.items[*kid].what == What::Columns && self.items[*kid].down;
        let inner = match kids[..] { [only] if is_stack(&only) => self.kids(only), _ => vec![] };
        match inner.first() {
            Some(first) if self.is_picture(*first) => Some(if inner.len() > 2 { Tiling::Cards } else { Tiling::Icons }),
            Some(_) if inner.iter().all(|column| self.items[*column].what != What::Columns && !self.items[*column].link) => Some(Tiling::Notes),
            _ => kids.iter().any(is_stack).then_some(Tiling::Lines),
        }
    }

    /// Rows of a table that is not drawn as one.
    pub(super) fn tiles(&mut self, ui: &mut Ui, look: &Look, i: &Interp, table: usize, tiling: Tiling, count: usize, bottom: f32) {
        if count == 0 {
            ui.add_space(12.0);
            caption(ui, look, match tiling { Tiling::Lines => t!("Пока ничего не выбрано"), Tiling::Notes => t!("Пусто"), _ => t!("Ничего не найдено") });
            return
        }
        if self.items[table].row.is_none() { self.acts.push(Act::First(table)) }
        // on a phone groups of goods are one line that is moved by a finger: a column of them would push the goods away
        if tiling == Tiling::Icons && crate::phone::is_phone(ui.ctx()) {
            ScrollArea::horizontal().id_salt(("strip", &form(&self.f).id, table)).auto_shrink([false, true]).show(ui, |ui| ui.horizontal(|ui| for row in 0..count {
                let (place, pressed) = ui.allocate_exact_size(vec2(ICON_WIDE, ICON_HIGH), Sense::click());
                self.tile(ui, look, i, (table, row), tiling, place, &pressed);
            }));
            return
        }
        let per = if tiling == Tiling::Cards { (((ui.available_width() + GAP) / (CARD + GAP)) as usize).max(if crate::phone::is_phone(ui.ctx()) { 2 } else { 1 }) } else { 1 };
        let line = match tiling { Tiling::Icons => ICON_HIGH, Tiling::Cards => self.card_high(ui, table), Tiling::Lines | Tiling::Notes => self.lines_high(table) };
        let gap = match tiling { Tiling::Icons => 4.0, Tiling::Cards => GAP, Tiling::Lines => 0.0, Tiling::Notes => 8.0 };
        // a board that has gone into several lines: each column is as high as its cards; on a phone the sum stands right under a short receipt
        let high = (bottom - ui.cursor().top() - 8.0).max(if tiling == Tiling::Notes { (line + gap) * count.min(SEEN) as f32 } else if !crate::phone::is_phone(ui.ctx()) { 240.0 } else if tiling == Tiling::Lines { line * count.min(4) as f32 } else { 300.0 });
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, gap);
            ScrollArea::vertical().id_salt(("tiles", &form(&self.f).id, table)).max_height(high).auto_shrink([false, false]).show_rows(ui, line, count.div_ceil(per), |ui, seen| for at in seen {
                let wide = (ui.available_width() - GAP * (per - 1) as f32) / per as f32;
                ui.horizontal(|ui| for row in at * per..((at + 1) * per).min(count) {
                    let (place, pressed) = ui.allocate_exact_size(vec2(wide, line), Sense::click());
                    self.tile(ui, look, i, (table, row), tiling, place, &pressed);
                });
            });
        });
    }

    /// Texts of a card: its picture is the first column.
    fn told_in(&self, i: &Interp, table: usize, row: usize) -> (Option<usize>, Vec<String>) {
        let columns = self.columns(table);
        (columns.first().copied(), columns.iter().skip(1).map(|column| i.show_text(&self.f, *column, Some(row))).collect())
    }
    /// Name of two lines, and a line of figures. The last of four columns is the badge in the corner.
    fn card_high(&self, ui: &Ui, table: usize) -> f32 { photo_high(ui) + 62.0 + if self.columns(table).len() > 2 { 24.0 } else { 0.0 } }

    #[allow(clippy::too_many_arguments)]
    fn tile(&mut self, ui: &mut Ui, look: &Look, i: &Interp, (table, row): (usize, usize), tiling: Tiling, place: Rect, pressed: &egui::Response) {
        let is_current = self.items[table].row == Some(row);
        if pressed.clicked() {
            self.picked(table, row, Default::default());
            form(&self.f).current.set(Some(table));
            // a finger does not press twice
            if matches!(tiling, Tiling::Icons | Tiling::Cards) || tiling == Tiling::Notes && pressed.double_clicked() { self.acts.push(Act::Open(table, self.columns(table).get(1).copied())) }
        }
        let painter = ui.painter().clone();
        if tiling == Tiling::Notes {
            // every column has a current card, the one that is meant is where the person stands
            let is_meant = is_current && i.stands_on(&self.f) == Some(table);
            painter.rect(place.shrink(0.5), 10.0, if is_meant { look.sel } else if pressed.hovered() { look.hover } else { look.bg }, Stroke::new(1.0, if is_meant { look.acc } else { look.line }), egui::StrokeKind::Inside);
            look::focus(ui, pressed, look);
            let words = self.columns(table).into_iter().map(|column| i.show_text(&self.f, column, Some(row))).collect::<Vec<_>>().join(", ");
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_meant, &words));
            let kids = self.kids(table);
            self.beside(ui, look, i, &kids, row, place.shrink2(vec2(12.0, 6.0)));
            return
        }
        if tiling == Tiling::Lines {
            let is_opened = pressed.double_clicked() || pressed.clicked() && crate::phone::is_phone(ui.ctx());
            let columns = self.columns(table);
            if is_opened && self.items[table].event("selection").is_some() && !columns.iter().any(|column| self.items[*column].link) { self.acts.push(Act::Open(table, columns.first().copied())) }
            look::focus(ui, pressed, look);
            let words = columns.into_iter().map(|column| i.show_text(&self.f, column, Some(row))).collect::<Vec<_>>().join(", ");
            pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_current, &words));
            if is_current || pressed.hovered() { painter.rect_filled(place, 0.0, if is_current { look.sel } else { look.hover }); }
            look::rule(ui, place, look);
            let kids = self.kids(table);
            self.beside(ui, look, i, &kids, row, place.shrink2(vec2(12.0, 6.0)));
            return
        }
        let (picture, words) = self.told_in(i, table, row);
        let name = words.first().cloned().unwrap_or_default();
        let has_photo = picture.is_some_and(|column| self.has_pixels(i, column, row));
        look::focus(ui, pressed, look);
        pressed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words.join(", ")));
        if tiling == Tiling::Icons {
            if is_current || pressed.hovered() { painter.rect_filled(place, 10.0, if is_current { look.sel } else { look.hover }); }
            let middle = pos2(place.center().x, place.top() + 30.0);
            if has_photo { if let Some(column) = picture { self.value_picture(ui, look, i, column, Some(row), Rect::from_center_size(middle, vec2(32.0, 32.0))) } } else { icon(ui, middle, sign_of(&name), 28.0, if is_current { look.acc } else { look.muted }) }
            Self::middle_text(&painter, place.with_min_y(place.top() + 50.0).shrink2(vec2(4.0, 0.0)), &name, if is_current { look.text } else { look.muted });
            return
        }
        let photo = place.with_max_y(place.top() + photo_high(ui));
        let ink = ink_of(&name);
        painter.rect_filled(photo, egui::CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 }, ink.gamma_multiply(0.14));
        if has_photo { if let Some(column) = picture { self.value_picture(ui, look, i, column, Some(row), photo.shrink(6.0)) } } else { icon(ui, photo.center(), sign_of(&name), photo_high(ui) / 2.0, ink) }
        painter.rect_stroke(place, 12.0, Stroke::new(1.0, if pressed.hovered() { look.acc } else { look.line }), egui::StrokeKind::Inside);
        let room = place.width() - 24.0;
        let title = Self::cut_text(&painter, &name, room, 2, look.text, egui::Align::LEFT);
        painter.galley(pos2(place.left() + 12.0, photo.bottom() + 10.0), title, look.text);
        if let Some(figure) = words.get(1) { text(ui, pos2(place.left() + 12.0, place.bottom() - 20.0), figure, sans(15.0), look.muted, room); }
        if let Some(badge) = words.get(2).filter(|badge| !badge.is_empty() && *badge != "0") {
            let words = painter.layout_no_wrap(badge.clone(), bold(TEXT), ON_MAIN);
            let wide = (words.size().x + 16.0).max(28.0);
            let round = Rect::from_min_size(pos2(place.right() - 8.0 - wide, place.top() + 8.0), vec2(wide, 28.0));
            painter.rect_filled(round, 14.0, look.main);
            painter.galley(round.center() - words.size() / 2.0, words, ON_MAIN);
        }
    }
    fn cut_text(painter: &egui::Painter, words: &str, room: f32, rows: usize, ink: egui::Color32, align: egui::Align) -> std::sync::Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::simple(words.into(), sans(if rows > 1 && align == egui::Align::LEFT { 15.0 } else { SMALL + 1.0 }), ink, room);
        (job.wrap.max_rows, job.halign) = (rows, align);
        painter.layout_job(job)
    }
    fn middle_text(painter: &egui::Painter, room: Rect, words: &str, ink: egui::Color32) {
        let words = Self::cut_text(painter, words, room.width(), 2, ink, egui::Align::Center);
        painter.galley(pos2(room.center().x, room.top()), words, ink);
    }
    fn has_pixels(&self, i: &Interp, column: usize, row: usize) -> bool {
        let value = i.show_value(&self.f, column, Some(row)).unwrap_or(Value::Undefined);
        if matches!(value, Value::Undefined) || matches!(&value, Value::Str(words) if words.is_empty()) { return false }
        shown::picture_name(&value).is_some() || self.pixels(i, &value).is_some()
    }

    // ---- rows of several lines

    fn lines(&self, item: usize) -> usize {
        let column = &self.items[item];
        if column.what != What::Columns { return 1 }
        let kids = self.kids(item).into_iter().map(|kid| self.lines(kid));
        if column.down { kids.sum::<usize>().max(1) } else { kids.max().unwrap_or(1) }
    }
    fn lines_high(&self, table: usize) -> f32 {
        let lines = self.kids(table).into_iter().map(|kid| self.lines(kid)).max().unwrap_or(1) as f32;
        let has_button = self.columns(table).into_iter().any(|column| self.items[column].link);
        12.0 + lines * LINE_HIGH + if has_button { FINGER - LINE_HIGH } else { 0.0 }
    }
    /// Columns side by side: those that have a width take it, the others share the rest.
    fn beside(&mut self, ui: &mut Ui, look: &Look, i: &Interp, columns: &[usize], row: usize, place: Rect) {
        let own: Vec<Option<f32>> = columns.iter().map(|column| self.own_width(*column)).collect();
        let free = own.iter().filter(|wide| wide.is_none()).count().max(1) as f32;
        let share = ((place.width() - own.iter().flatten().sum::<f32>()) / free).max(20.0);
        // buttons stand at the right edge, under the sum
        let mut left = if own.iter().all(Option::is_some) { place.right() - own.iter().flatten().sum::<f32>() } else { place.left() };
        for (column, wide) in columns.iter().zip(&own) {
            let wide = wide.unwrap_or(share);
            self.part(ui, look, i, *column, row, Rect::from_min_size(pos2(left, place.top()), vec2(wide, place.height())));
            left += wide;
        }
    }
    fn own_width(&self, column: usize) -> Option<f32> {
        let item = &self.items[column];
        if item.width > 0.0 { return Some(item.width * 9.0) }
        if item.link { return Some(FINGER) }
        if item.what == What::Check { return Some(place::SWITCH + 12.0) }
        if item.what != What::Columns { return None }
        let kids: Vec<Option<f32>> = self.kids(column).into_iter().map(|kid| self.own_width(kid)).collect();
        if item.down { return kids.into_iter().collect::<Option<Vec<f32>>>().map(|all| all.into_iter().fold(0.0, f32::max)) }
        kids.into_iter().sum()
    }
    fn part(&mut self, ui: &mut Ui, look: &Look, i: &Interp, column: usize, row: usize, place: Rect) {
        let item = self.items[column].clone();
        if item.what == What::Columns {
            let kids = self.kids(column);
            if !item.down { return self.beside(ui, look, i, &kids, row, place) }
            // the last line takes what is left: buttons for a finger are higher than words
            let mut top = place.top();
            for (at, kid) in kids.iter().enumerate() {
                let high = if at + 1 == kids.len() { place.bottom() - top } else { self.lines(*kid) as f32 * LINE_HIGH };
                self.part(ui, look, i, *kid, row, Rect::from_min_size(pos2(place.left(), top), vec2(place.width(), high)));
                top += high;
            }
            return
        }
        if self.is_picture(column) { return self.value_picture(ui, look, i, column, Some(row), place) }
        if let (What::Check, Ok(Value::Bool(is_on))) = (item.what, i.show_value(&self.f, column, Some(row))) {
            if !self.is_switch(column) { return place::mark(ui, look, place.center().x, place.center().y, is_on) }
            return if i.editable(&self.f, column) { self.switch(ui, look, i, column, Some(row), place.center(), is_on) } else { place::switch(ui, look, place.center(), is_on, false) }
        }
        let words = i.show_text(&self.f, column, Some(row));
        if item.link { return self.link_button(ui, look, i, column, row, place, &words) }
        let align = match shown::word(&item, "горизонтальноеположение") { "Право" | "Right" => 1.0, "Центр" | "Center" => 0.5, _ => 0.0 };
        let is_first = self.columns_of(column).first() == Some(&column);
        // the old sum is struck out, the new one is bold: the form says so
        let dress = self.dress(i, column, Some(row));
        if dress.font.is_some() || dress.fore.is_some() {
            const INSIDE: f32 = 10.0;
            return Self::cell_text(ui, look, place.expand2(vec2(INSIDE, 0.0)), &words, &dress, align > 0.5, if dress.font.as_ref().is_some_and(|font| font.strike) { look.muted } else { look.text })
        }
        let font = if is_first { bold(TEXT) } else { sans(TEXT) };
        let long = ui.painter().layout_no_wrap(words.clone(), font.clone(), look.text).size().x.min(place.width());
        text(ui, pos2(place.left() + (place.width() - long) * align, place.center().y), &words, font, if is_first { look.text } else { look.muted }, place.width());
    }
    /// Columns of the group a column stands in.
    fn columns_of(&self, column: usize) -> Vec<usize> { let up = self.items[column].parent; if self.items[up].what == What::Columns { self.kids(up) } else { vec![] } }

    /// A text that is pressed; plus and minus are signs.
    #[allow(clippy::too_many_arguments)]
    fn link_button(&mut self, ui: &mut Ui, look: &Look, i: &Interp, column: usize, row: usize, place: Rect, words: &str) {
        let sign = match words.trim() { "+" => icons::PLUS, "-" | "−" | "–" => icons::MINUS, "×" | "x" => icons::X, _ => "" };
        let round = if sign.is_empty() { place } else { Rect::from_center_size(place.center(), vec2(FINGER - 4.0, FINGER - 4.0).min(place.size())) };
        let pressed = ui.interact(round, Id::unique((&form(&self.f).id, column, row, "link")), Sense::click());
        if sign.is_empty() { text(ui, pos2(round.left(), round.center().y), words, sans(TEXT), look.acc, round.width()); } else {
            ui.painter().rect(round, 8.0, if pressed.hovered() { look.hover } else { egui::Color32::TRANSPARENT }, Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
            icon(ui, round.center(), sign, 18.0, look.text);
        }
        look::focus(ui, &pressed, look);
        let title = i.title_of(&self.f, column);
        pressed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &title));
        if pressed.clicked() { self.acts.push(Act::Stand(table_of(&self.items, column), row)); self.acts.push(Act::Press(column)) }
    }

    /// The form asks for a switch in place of a mark.
    pub(super) fn is_switch(&self, item: usize) -> bool { self.items[item].what == What::Check && matches!(shown::word(&self.items[item], "видфлажка"), "Выключатель" | "Switcher") }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn switch(&mut self, ui: &mut Ui, look: &Look, i: &Interp, item: usize, row: Option<usize>, middle: egui::Pos2, is_on: bool) {
        let pressed = ui.interact(Rect::from_center_size(middle, vec2(FINGER, 32.0)), Id::unique((&form(&self.f).id, item, row, "switch")), Sense::click());
        place::switch(ui, look, middle, is_on, true);
        look::focus(ui, &pressed, look);
        let title = i.title_of(&self.f, item);
        pressed.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, is_on, &title));
        if pressed.clicked() {
            if let Some(row) = row { self.acts.push(Act::Stand(table_of(&self.items, item), row)) }
            self.acts.push(Act::Enter(item, row, Value::Bool(!is_on)))
        }
    }

    /// A button as high as two lines or more: for a finger, on the screen of a cash desk.
    pub(super) fn is_large(&self, button: usize) -> bool { self.items[button].what == What::Button && self.items[button].height >= 2.0 }
    pub(super) fn large_width(&self, ui: &Ui, i: &Interp, button: usize) -> f32 { self.large_words(ui, i, button).max(self.items[button].width * 9.0) }
    /// The least it takes to show the picture and the words.
    pub(super) fn large_words(&self, ui: &Ui, i: &Interp, button: usize) -> f32 {
        let title = i.title_of(&self.f, button);
        if self.bare(i, button, &title) { return LARGE }
        let words = ui.painter().layout_no_wrap(title.clone(), bold(18.0), egui::Color32::WHITE).size().x;
        words + if self.button_sign(button, &title).is_empty() { 40.0 } else { 76.0 }
    }
    pub(super) fn large_button(&self, ui: &mut Ui, look: &Look, i: &Interp, button: usize, title: &str, tip: &str) -> egui::Response {
        let (is_bare, sign, is_main) = (self.bare(i, button, title), self.button_sign(button, title), self.items[button].main);
        let is_on = ui.is_enabled();
        let (place, pressed) = ui.allocate_exact_size(vec2(self.large_width(ui, i, button).min(ui.available_width()), LARGE), Sense::click());
        let fade = if is_on { 1.0 } else { 0.45 };
        let ground = if is_main { look.main.gamma_multiply(fade) } else if pressed.hovered() { look.hover } else { egui::Color32::TRANSPARENT };
        ui.painter().rect(place, 10.0, ground, Stroke::new(if is_main { 0.0 } else { 1.0 }, look.ctl), egui::StrokeKind::Inside);
        let ink = if is_main { ON_MAIN } else { look.text }.gamma_multiply(fade);
        if is_bare { icon(ui, place.center(), sign, 24.0, ink) } else {
            let words = ui.painter().layout_no_wrap(title.into(), bold(18.0), ink);
            // the picture and the words stand together in the middle
            let before = if sign.is_empty() { 0.0 } else { 34.0 };
            let left = place.center().x - (words.size().x + before) / 2.0;
            if !sign.is_empty() { icon(ui, pos2(left + 12.0, place.center().y), sign, 24.0, ink) }
            ui.painter().galley(pos2(left + before, place.center().y - words.size().y / 2.0), words, ink);
        }
        look::focus(ui, &pressed, look);
        pressed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, is_on, title));
        let tip = if tip.is_empty() && is_bare { title } else { tip };
        if tip.is_empty() { pressed } else { pressed.on_hover_text(tip) }
    }
}
const LARGE: f32 = 52.0;
fn table_of(items: &[Item], mut item: usize) -> usize { while item > 0 && items[item].what != What::Table { item = items[item].parent } item }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_thing_without_a_photograph_gets_an_icon_by_its_name() {
        assert_eq!(sign_of("Чай чёрный, 100 г"), icons::COFFEE, "a word at the beginning");
        assert_eq!(sign_of("Oq non"), icons::CROISSANT, "a short word is whole");
        assert_eq!(sign_of("Nonuşta uçun"), icons::PACKAGE, "a short word is not the beginning of another one");
        assert_eq!(sign_of("Все"), icons::LAYOUT_GRID, "all groups");
        assert_eq!(ink_of("Чай"), ink_of("Чай"), "one name, one colour");
    }
    #[test]
    fn buttons_of_a_till_have_icons_in_three_languages() {
        let same = |titles: [&str; 3], icon: &str| titles.iter().for_each(|title| assert_eq!(super::super::sign("", title), icon, "{title}"));
        same(["Наличные", "Naqd", "Cash"], icons::BANKNOTE);
        same(["Карта", "Karta", "Card"], icons::CREDIT_CARD);
        same(["Оплачено, чек", "Tölandi, çek çiqariş", "Paid, print the receipt"], icons::CHECK);
        same(["Открыть смену", "Smenani oçiş", "Open the shift"], icons::LOCK_OPEN);
        same(["Закрыть смену", "Smenani yopiş", "Close the shift"], icons::LOCK);
    }
}
