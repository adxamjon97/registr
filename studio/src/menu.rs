//! Menus of the right button and the keys of commands: how a standard command looks, what is written beside it, which key a configuration has given.
use registr::tr::tr;
use crate::icons;
use crate::look::{self, Line, Look};
use eframe::egui::{Context, Event, Key, Modifiers, Ui};

/// Standard commands of tables: the picture, the title, the key. A line stands between groups.
const STD: [(&str, u8, &str, &str, &str); 23] = words!([
    ("choose", 0, icons::CHECK, "Выбрать", "Enter"),
    ("add", 0, icons::PLUS, "Добавить", "Ins"), ("create", 0, icons::PLUS, "Создать", "Ins"), ("createfolder", 0, icons::FOLDER_PLUS, "Создать папку", "Ctrl+F9"), ("copy", 0, icons::COPY_PLUS, "Скопировать", "F9"),
    ("change", 0, icons::PENCIL, "Изменить", "F2"), ("setdeletionmark", 0, icons::TRASH_2, "Пометка удаления", "Del"), ("delete", 0, icons::TRASH_2, "Удалить", "Del"),
    ("post", 1, icons::CIRCLE_CHECK, "Провести", ""), ("undoposting", 1, icons::CIRCLE_DASHED, "Отменить проведение", ""),
    ("moveup", 2, icons::ARROW_UP, "Вверх", "Ctrl+Shift+↑"), ("movedown", 2, icons::ARROW_DOWN, "Вниз", "Ctrl+Shift+↓"),
    ("sortlistasc", 2, icons::ARROW_UP_NARROW_WIDE, "По возрастанию", ""), ("sortlistdesc", 2, icons::ARROW_DOWN_WIDE_NARROW, "По убыванию", ""),
    ("checkall", 2, icons::SQUARE_CHECK, "Установить флажки", ""), ("uncheckall", 2, icons::SQUARE, "Снять флажки", ""),
    ("findbycurrentvalue", 3, icons::FUNNEL, "Найти по этому значению", "Ctrl+Alt+F"), ("cancelsearch", 3, icons::X, "Отменить поиск", "Ctrl+Q"),
    ("copytoclipboard", 4, icons::COPY, "Копировать", "Ctrl+C"), ("paste", 4, icons::CLIPBOARD_PASTE, "Вставить", "Ctrl+V"), ("selectall", 4, icons::LIST_CHECKS, "Выделить всё", "Ctrl+A"),
    ("outputlist", 5, icons::TABLE_2, "Вывести список", ""), ("refresh", 5, icons::REFRESH_CW, "Обновить", "F5"),
]);
/// Lines of these commands; the one that is pressed. `begun`: something stands above them.
pub fn standard(ui: &mut Ui, l: &Look, all: &[&'static str], begun: bool) -> Option<&'static str> {
    let (mut hit, mut last) = (None, begun.then_some(u8::MAX));
    for (c, g, pic, t, key) in STD.iter().filter(|s| all.contains(&s.0)) {
        if last.is_some_and(|x| x != *g) { ui.separator(); }
        last = Some(*g);
        if look::line(ui, l, Line { icon: pic, label: tr(t), note: key, ..Default::default() }).clicked() { hit = Some(*c); ui.close() }
    }
    hit
}
/// A line of a menu; true: it is pressed.
pub fn item(ui: &mut Ui, l: &Look, pic: &str, t: &str, key: &str) -> bool { let y = look::line(ui, l, Line { icon: pic, label: t, note: key, ..Default::default() }).clicked(); if y { ui.close() } y }

/// `Ctrl+Shift+F7` as the window understands it.
pub fn key(t: &str) -> Option<(Modifiers, Key)> {
    let (mut m, mut k) = (Modifiers::NONE, None);
    for p in t.split('+').map(str::trim) {
        match p.to_lowercase().as_str() {
            "ctrl" => m = m | Modifiers::COMMAND, "shift" => m = m | Modifiers::SHIFT, "alt" => m = m | Modifiers::ALT,
            "del" => k = Some(Key::Delete), "ins" => k = Some(Key::Insert), "return" => k = Some(Key::Enter), "esc" => k = Some(Key::Escape), "bksp" | "bs" | "back" => k = Some(Key::Backspace),
            "pgup" | "pageup" | "prior" => k = Some(Key::PageUp), "pgdn" | "pagedown" | "next" => k = Some(Key::PageDown),
            "up" => k = Some(Key::ArrowUp), "down" => k = Some(Key::ArrowDown), "left" => k = Some(Key::ArrowLeft), "right" => k = Some(Key::ArrowRight),
            "num" | "" | "none" => {}
            // `_0` and `Num5` are digits, too
            p => k = Some(Key::from_name(&p.trim_start_matches('_').trim_start_matches("num").to_uppercase()).or_else(|| Key::from_name(&capital(p)))?),
        }
    }
    k.map(|k| (m, k))
}
fn capital(t: &str) -> String { let mut c = t.chars(); c.next().map(|x| x.to_uppercase().chain(c).collect()).unwrap_or_default() }
/// The key was pressed with just these modifiers: it is taken, others do not see it.
pub fn struck(ctx: &Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| {
        let same = |e: &Event| matches!(e, Event::Key { key, pressed: true, modifiers: x, .. } if *key == k && x.alt == m.alt && x.shift == m.shift && (x.command || x.ctrl) == m.command);
        let n = i.events.len();
        i.events.retain(|e| !same(e));
        let y = n != i.events.len();
        // Alt with a letter is not a letter
        if y && m.alt { i.events.retain(|e| !matches!(e, Event::Text(_))) }
        y
    })
}
pub const CTRL_SHIFT: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: true };
pub const CTRL_ALT: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: true };

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_of_a_configuration() {
        assert_eq!(key("Ctrl+Shift+F7"), Some((CTRL_SHIFT, Key::F7)));
        assert_eq!(key("Alt+1"), Some((Modifiers::ALT, Key::Num1)));
        assert_eq!(key("Ctrl+Del"), Some((Modifiers::COMMAND, Key::Delete)));
        assert_eq!(key("Shift+PageUp"), Some((Modifiers::SHIFT, Key::PageUp)));
        assert_eq!(key("Ctrl+K"), Some((Modifiers::COMMAND, Key::K)));
        for t in ["", "None", "Ctrl", "Ctrl+Что"] { assert_eq!(key(t), None, "{t}") }
        assert!(STD.windows(2).all(|w| w[0].1 <= w[1].1));
    }
}
