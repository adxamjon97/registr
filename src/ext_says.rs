//! What an extension changes, in words for a person: its hooks in modules, its own objects, new parts of objects and elements of forms. The files of the extension alone say it all.
use crate::ext::{described, files, full_name, text_at, Extension};
use crate::ext_code::{methods, Hook, Note};
use crate::ext_xml::{form_news, parts_news, Call, PartNews};
use crate::tr::{fill, tr};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

/// One thing an extension does to an object.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The object itself is new.
    New,
    /// A method of the module, and when the code of the extension runs.
    Method { how: Hook, name: String },
    /// An event of a form or a command of it.
    Event { how: Call, name: String },
    /// New parts of one kind: `Реквизит`, `Поле`, `Метод`.
    Added { kind: String, names: Vec<String> },
    Rights, Content, Predefined, Interface, Properties,
}

/// An object of the configuration, or a form of one, and what is done to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// `ОбщийМодуль`, `Документ`, `Форма`, `ОбщаяФорма`.
    pub kind: String,
    /// `Касса`, `Реализация.ФормаДокумента`.
    pub name: String,
    pub what: Vec<What>, pub modules: usize,
}

/// Words that are shown as they are, with those of other files of the window.
const KINDS: &[&str] = words!(&[
    "Общий модуль", "Общая команда", "Общая картинка", "Общий реквизит", "Регламентное задание", "Элемент стиля", "HTTP сервис", "Web сервис", "Нумератор документов", "Группа команд", "Критерий отбора", "Хранилище настроек", "Пакет XDTO",
    "Роль", "Подсистема", "Общая форма", "Общий макет", "Функциональная опция", "Определяемый тип", "Подписка на событие", "Параметр сеанса", "Форма", "Макет", "Конфигурация",
]);
const PARTS: &[(&str, &str)] = &[
    ("Реквизит", words!("реквизит")), ("ТабличнаяЧасть", words!("табличная часть")), ("Измерение", words!("измерение")), ("Ресурс", words!("ресурс")), ("ЗначениеПеречисления", words!("значение")), ("Команда", words!("команда")), ("Метод", words!("метод")), ("Графа", words!("графа")),
    ("Поле", words!("поле")), ("Кнопка", words!("кнопка")), ("Таблица", words!("таблица")), ("Группа", words!("группа")),
];
/// Events that people have words for.
const EVENTS: &[(Hook, &str, &str)] = &[
    (Hook::After, "ПриЗаписи", words!("после записи")), (Hook::Before, "ПередЗаписью", words!("перед записью")), (Hook::After, "ОбработкаПроведения", words!("после проведения")), (Hook::Before, "ОбработкаПроведения", words!("перед проведением")), (Hook::After, "ОбработкаЗаполнения", words!("после заполнения")),
];
/// The numbers of things: the last one is of all others.
const COUNTS: &[(&str, &str)] = &[
    ("", words!("{n} {n|модуль|модуля|модулей}")), ("Форма", words!("{n} {n|форма|формы|форм}")), ("Отчет", words!("{n} {n|отчёт|отчёта|отчётов}")), ("Обработка", words!("{n} {n|обработка|обработки|обработок}")), ("Справочник", words!("{n} {n|справочник|справочника|справочников}")),
    ("Документ", words!("{n} {n|документ|документа|документов}")), ("Регистр", words!("{n} {n|регистр|регистра|регистров}")), ("Роль", words!("{n} {n|роль|роли|ролей}")), ("*", words!("{n} {n|объект|объекта|объектов}")),
];

/// `РегистрСведений` as people write it: `Регистр сведений`.
fn spaced(code: &str) -> String {
    let c: Vec<char> = code.chars().collect();
    let mut out = String::new();
    for (i, x) in c.iter().enumerate() {
        let short = |k: usize| c.get(k).is_some_and(|x| x.is_uppercase());
        // `HTTPСервис`: the letters of a short name stay together
        let starts = i > 0 && x.is_uppercase() && (!short(i - 1) || c.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if starts { out.push(' ') }
        if starts && !short(i + 1) { out.extend(x.to_lowercase()) } else { out.push(*x) }
    }
    out
}

impl Change {
    /// The word for its kind: `Общий модуль`.
    pub fn title(&self) -> String {
        let words = spaced(&self.kind);
        if KINDS.contains(&&*words) { return tr(&words).into() }
        let by_code = tr(&self.kind);
        if by_code == self.kind { words } else { by_code.into() }
    }
    /// All that is done, in one line.
    pub fn words(&self) -> String { self.what.iter().map(What::words).collect::<Vec<_>>().join(", ") }
    fn count(&self) -> &'static str {
        match &*self.kind {
            "Форма" | "ОбщаяФорма" => "Форма",
            "ОбщийМодуль" => "",
            _ if self.modules > 0 && !self.what.contains(&What::New) => "",
            k if k.starts_with("Регистр") && !k.starts_with("Регламент") => "Регистр",
            k => COUNTS.iter().find(|c| !c.0.is_empty() && c.0 == k).map_or("*", |c| c.0),
        }
    }
}

impl What {
    fn words(&self) -> String {
        match self {
            Self::New => t!("новый объект").into(),
            Self::Method { how, name } => {
                if let Some(e) = EVENTS.iter().find(|e| e.0 == *how && e.1 == name) { return tr(e.2).into() }
                match how { Hook::Before => t!("перед {name}", name), Hook::After => t!("после {name}", name), Hook::Around => t!("вместо {name}", name), Hook::Change => t!("правка внутри {name}", name) }
            }
            Self::Event { how, name } => match how { Call::Before => t!("перед событием {name}", name), Call::After => t!("после события {name}", name), Call::Override => t!("вместо события {name}", name) },
            Self::Added { kind, names } => {
                let kind = PARTS.iter().find(|p| p.0 == kind).map_or(t!("элемент"), |p| tr(p.1));
                t!("добавлено: {kind} {names}", kind, names = names.iter().map(|n| format!("«{n}»")).collect::<Vec<_>>().join(", "))
            }
            Self::Rights => t!("изменены права").into(),
            Self::Content => t!("изменён состав").into(),
            Self::Predefined => t!("изменены предопределённые элементы").into(),
            Self::Interface => t!("изменён командный интерфейс").into(),
            Self::Properties => t!("изменены свойства").into(),
        }
    }
}

/// `3 модуля, 1 форма`.
pub fn counted(all: &[Change]) -> String {
    let number = |key: &str| all.iter().filter(|c| c.count() == key).map(|c| if key.is_empty() { c.modules.max(1) } else { 1 }).sum::<usize>();
    COUNTS.iter().map(|(key, words)| (number(key), words)).filter(|x| x.0 > 0).map(|(n, words)| fill(tr(words), &[("n", &n)])).collect::<Vec<_>>().join(", ")
}

/// What was not applied, for a person: the place by its name and the reason.
pub fn trouble(n: &Note) -> String {
    let known: &[&str] = words!(&["в конфигурации нет такого объекта, расширение к нему не применено", "такой объект уже есть, объект расширения не добавлен"]);
    let Some((place, why)) = n.text.split_once(": ") else { return n.text.clone() };
    let place = named(Path::new(place)).map_or(place.into(), |(kind, name)| format!("{} {name}", Change { kind, name: String::new(), what: vec![], modules: 0 }.title()));
    format!("{place}: {}", if known.contains(&why) { tr(why) } else { why })
}

/// `Documents/Продажа/Forms/Список`: `Форма` and `Продажа.Список`.
fn named(at: &Path) -> Option<(String, String)> {
    let full = full_name(at)?;
    let words: Vec<&str> = full.split('.').collect();
    let kind = words[words.len().checked_sub(2)?];
    Some((kind.into(), words.iter().skip(1).step_by(2).copied().collect::<Vec<_>>().join(".")))
}

/// What the extension in this folder changes; the code first, forms last.
pub fn changes(dir: &Path) -> R<Vec<Change>> {
    let own = files(dir)?;
    let mut out: BTreeMap<PathBuf, (Vec<What>, usize)> = BTreeMap::new();
    let mut fresh: Vec<PathBuf> = vec![];

    // descriptions go before what lies in the folders of their objects
    let is_xml = |p: &Path| p.extension().is_some_and(|e| e == "xml");
    let told = |p: &Path| is_xml(p) && !p.iter().any(|w| w == "Ext") && p.components().count() > 1;
    for rel in own.iter().filter(|p| told(p)) {
        let at = rel.with_extension("");
        if fresh.iter().any(|f| at.starts_with(f)) { continue }
        let text = text_at(&dir.join(rel))?;
        let text = text.trim_start_matches('\u{feff}');
        let Some((_, adopted)) = described(text) else { continue };
        if !adopted {
            fresh.push(at.clone());
            out.insert(at, (vec![What::New], 0));
            continue;
        }

        let mut news: Vec<What> = vec![];
        for n in parts_news(rel, text)? {
            match n { PartNews::Part { kind, name } => add(&mut news, kind, name), PartNews::Content => news.push(What::Content), PartNews::Properties => news.push(What::Properties) }
        }
        if !news.is_empty() { out.insert(at, (news, 0)); }
    }

    for rel in own.iter().filter(|p| p.iter().any(|w| w == "Ext")) {
        let at: PathBuf = rel.iter().take_while(|w| *w != "Ext").collect();
        if fresh.iter().any(|f| at.starts_with(f)) { continue }
        let mut news = vec![];
        let code = rel.extension().is_some_and(|e| e == "bsl");
        if code {
            for m in methods(&text_at(&dir.join(rel))?) {
                if m.hooks.is_empty() { add(&mut news, "Метод".into(), m.name) } else { news.extend(m.hooks.into_iter().map(|(how, name)| What::Method { how, name })) }
            }
        } else {
            match rel.file_name().and_then(|n| n.to_str()).unwrap_or("") {
                "Form.xml" => for (how, kind, name) in form_news(rel, &text_at(&dir.join(rel))?)? {
                    match how { Some(how) => news.push(What::Event { how, name }), None if kind.is_empty() => news.push(What::Properties), None => add(&mut news, kind, name) }
                },
                "Rights.xml" => news.push(What::Rights),
                "Predefined.xml" => news.push(What::Predefined),
                "CommandInterface.xml" | "MainSectionCommandInterface.xml" | "HomePageWorkArea.xml" | "ClientApplicationInterface.xml" => news.push(What::Interface),
                "Content.xml" | "Template.xml" | "Template.bin" | "Template.txt" => news.push(What::Content),
                _ => {}
            }
        }
        if news.is_empty() { continue }
        let (all, modules) = out.entry(at).or_default();
        news.into_iter().for_each(|w| match w { What::Added { kind, names } => names.into_iter().for_each(|n| add(all, kind.clone(), n)), w if all.contains(&w) => {} w => all.push(w) });
        *modules += usize::from(code);
    }

    let mut all: Vec<_> = out.into_iter().filter_map(|(at, (what, modules))| {
        let (kind, name) = if at.as_os_str().is_empty() { ("Конфигурация".into(), String::new()) } else { named(&at)? };
        Some(Change { kind, name, what, modules })
    }).collect();
    all.sort_by_key(|c| match &*c.kind { "ОбщийМодуль" => 0, "Форма" | "ОбщаяФорма" => 2, _ => 1 });
    Ok(all)
}
/// Parts of one kind stand together.
fn add(to: &mut Vec<What>, kind: String, name: String) {
    match to.iter_mut().find_map(|w| match w { What::Added { kind: k, names } if *k == kind => Some(names), _ => None }) { Some(names) => names.push(name), None => to.push(What::Added { kind, names: vec![name] }) }
}

/// What is known of one extension of a base.
#[derive(Clone, Debug)]
pub struct Seen { pub id: String, pub changes: R<Vec<Change>>, /** What was not applied. */ pub notes: Vec<Note> }

/// The extensions of a base taken out of it, to be looked at in another thread.
pub struct Review { pub(crate) root: PathBuf, pub(crate) all: Vec<(Extension, Vec<u8>)> }
impl Review {
    /// Reads what each of them changes and what of it does not fit the configuration.
    pub fn run(self) -> Vec<Seen> {
        let dirs: Vec<_> = self.all.iter().map(|(x, data)| crate::ext::folder(x, data)).collect();
        let notes = crate::ext::misfits(&self.root, self.all.iter().map(|x| &x.0).zip(&dirs).filter_map(|(x, d)| Some((x, d.as_ref().ok()?))));
        self.all.iter().zip(dirs).map(|((x, _), dir)| Seen { id: x.id.clone(), changes: dir.and_then(|d| changes(&d)), notes: notes.iter().filter(|n| n.who == x.name).cloned().collect() }).collect()
    }
}
