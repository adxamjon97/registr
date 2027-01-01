//! A configuration on the disk as the studio shows it: tree, modules, search.
use registr::tr::tr;
use crate::bsl::{self, is_word, Exports, Method};
use crate::icons;
use registr::meta::{Config, Kind, Ty};
use crate::object::Use;
use registr::source::{Form, Source};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// A module: `name` is the one the debugger uses.
#[derive(Clone, Debug, Default)]
pub struct File { /** The name of the extension it is of. */ pub side: Option<String>, /** The same module of the configuration, for one of an extension. */ pub twin: Option<usize>, pub name: String, pub title: String, pub path: PathBuf, /** The same module in the dump that programs run, when it is another file. */ pub dump: Option<PathBuf>, pub object: Option<usize>, pub crumb: String }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What { Folder, /** A template, by its number in the project. */ Layout(usize), /** The configuration itself or one of its extensions, by the number. */ Head(Option<usize>), Object(usize), Module(usize), /** The map of a business process. */ Scheme(usize), /** The editor of a form, by the number of its module. */ Form(usize), /** The number among `Project::roles`. */ Role(usize), /** A region or a method of a module; `end`: the last line of a method, 0 for a region. */ Spot { file: usize, line: usize, end: usize } }
/// A line of the tree. `id` is stable between loads, so that open nodes stay open.
#[derive(Clone, Debug, PartialEq)]
pub struct Node { pub id: String, pub depth: usize, pub label: String, pub note: String, pub icon: &'static str, /** Has something under it; true: open. */ pub fold: Option<bool>, pub what: What }

pub struct Project { /** Templates that are spreadsheet documents. */ pub layouts: Vec<crate::layouts::Layout>, /** Extensions beside it. */ pub sides: Vec<crate::sides::Side>, /** Where git and a person see the configuration. */ pub root: PathBuf, pub source: Source, pub name: String, pub cfg: std::sync::Arc<Config>, pub files: Vec<File>, /** Names of roles; only XML is changed here, others have none. */ pub roles: Vec<String>, /** The number of the first module of an object, and of the first one after them all. */ first: Vec<usize> }
pub const MODULES: &str = words!("Общие модули");
const SCHEME: &str = words!("Карта маршрута");
pub const ROLES: &str = words!("Роли");
impl File {
    /// `Модуль объекта`: the title without the object.
    pub fn part(&self) -> &str { self.title.split_once(": ").map_or(&self.title, |x| x.1) }
    /// Its name on a tab: `Продажа: модуль объекта`.
    pub fn titled(&self, cfg: &Config) -> String { match self.object { Some(o) => { let t = crate::modules::said(self.part()); let (a, b) = t.split_at(t.chars().next().map_or(0, char::len_utf8)); format!("{}: {}{b}", cfg.objects[o].name, a.to_lowercase()) } None => self.shown() } }
    /// The title in the language of the window.
    pub fn shown(&self) -> String { self.title.split_once(": ").map_or_else(|| if self.common() { self.title.clone() } else { tr(&self.title).into() }, |(o, t)| format!("{o}: {}", crate::modules::said(t))) }
    /// Where it stands, as the files say it and in the language of the window: both are searched.
    pub fn found_by(&self) -> String { format!("{} {}", self.crumb, self.crumb.split(" › ").map(tr).collect::<Vec<_>>().join(" ")) }
}

/// Text of a module: kept as in the file (mark at the start, ends of lines) when it is written back.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Text { pub text: String, pub bom: bool, pub crlf: bool }
impl Text {
    /// A module that is not there yet is empty.
    pub fn read(p: &Path) -> Result<Text, String> {
        match std::fs::read(p) {
            Ok(b) => {
                let s = String::from_utf8(b).map_err(|_| t!("{file}: файл не в UTF-8", file = p.display()))?;
                Ok(Text::of(&s))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Text { text: String::new(), bom: true, crlf: true }),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }
    pub fn of(s: &str) -> Text { let t = s.strip_prefix('\u{feff}'); Text { text: t.unwrap_or(s).replace("\r\n", "\n"), bom: t.is_some(), crlf: s.contains("\r\n") } }
    /// As it stands in the file.
    pub fn bytes(&self) -> String { format!("{}{}", if self.bom { "\u{feff}" } else { "" }, if self.crlf { self.text.replace('\n', "\r\n") } else { self.text.clone() }) }
    /// Through a new file, so that a failure does not leave half of the module.
    pub fn write(&self, p: &Path) -> Result<(), String> {
        let err = |e: std::io::Error| format!("{}: {e}", p.display());
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(err)? }
        let tmp = p.with_extension("bsl.new");
        std::fs::write(&tmp, self.bytes()).map_err(err)?;
        std::fs::rename(&tmp, p).map_err(err)
    }
}

pub fn module_names(k: Kind) -> &'static [(&'static str, &'static str)] {
    words!(match k {
        Kind::Catalog | Kind::Document | Kind::Chart | Kind::Exchange | Kind::Process | Kind::Task | Kind::Report | Kind::Processor | Kind::Accounts | Kind::CalcTypes => &[("ObjectModule", "Модуль объекта"), ("ManagerModule", "Модуль менеджера")],
        Kind::Accum | Kind::Info | Kind::Ledger | Kind::Calc | Kind::Sequence => &[("RecordSetModule", "Модуль набора записей"), ("ManagerModule", "Модуль менеджера")],
        Kind::Recalc => &[("RecordSetModule", "Модуль набора записей")],
        Kind::Enum | Kind::Journal => &[("ManagerModule", "Модуль менеджера")],
        Kind::Constant => &[("ValueManagerModule", "Модуль менеджера значения"), ("ManagerModule", "Модуль менеджера")],
        Kind::Points => &[],
    })
}

impl Project {
    /// The dump of `source` has to be ready.
    pub fn load(source: Source) -> Result<Project, String> {
        let root = &source.xml;
        let head = root.join("Configuration.xml");
        let cfg = registr::meta::load(root)?;
        if cfg.objects.is_empty() && cfg.modules.is_empty() && !head.exists() { return Err(t!("{file}: здесь нет выгрузки конфигурации", file = root.display())); }
        let name = std::fs::read_to_string(head).ok().and_then(|t| Some(t.split_once("<Name>")?.1.split_once("</Name>")?.0.to_string()))
            .unwrap_or_else(|| root.canonicalize().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default());
        let mut files: Vec<File> = cfg.modules.iter().map(|(n, p, _)| File { name: format!("ОбщийМодуль.{n}"), title: n.clone(), path: p.clone(), dump: None, object: None, crumb: format!("Общие модули › {n}"), ..File::default() }).collect();
        let mut first = vec![];
        for (i, o) in cfg.objects.iter().enumerate() {
            first.push(files.len());
            for (f, t) in module_names(o.kind) {
                files.push(File { name: format!("{}.{}.{f}", o.kind.ru(), o.name), title: format!("{}: {t}", o.name), path: o.dir.join(format!("Ext/{f}.bsl")), dump: None, object: Some(i), crumb: format!("{} › {} › {t}", o.kind.title(), o.name), ..File::default() });
            }
            files.extend(crate::modules::of_object(o, i));
        }
        first.push(files.len());
        files.extend(crate::modules::of_configuration(root));
        for f in &mut files { let p = source.module(&f.path); if p != f.path { f.dump = Some(std::mem::replace(&mut f.path, p)) } }
        let sides = if source.form == Form::Xml { { let chosen = if cfg!(test) { vec![] } else { crate::bases::Bases::load().sides_of(&source.path).into_iter().map(|side| side.0).collect() }; crate::sides::read(root, chosen, &mut files) } } else { vec![] };
        let roles = if source.form == Form::Xml { registr::role_draft::roles(&source.xml) } else { vec![] };
        let layouts = if source.form == Form::Xml { crate::layouts::read(&source.xml, &cfg) } else { vec![] };
        Ok(Project { layouts, root: if source.form == Form::Edt { source.path.clone() } else { source.xml.clone() }, sides, source, name, cfg: cfg.into(), files, roles, first })
    }
    pub fn file(&self, name: &str) -> Option<usize> { self.files.iter().position(|f| f.name.eq_ignore_ascii_case(name) || f.name.to_lowercase() == name.to_lowercase()) }

    /// Lines of the tree under the open nodes.
    pub fn tree(&self, open: &HashSet<String>) -> Vec<Node> {
        let mut out = vec![];
        let mut add = |depth, id: String, label: &str, note: String, icon, folds: bool, what| { let fold = folds.then(|| open.contains(&id)); out.push(Node { id, depth, label: label.into(), note, icon, fold, what }); fold == Some(true) };
        if !self.cfg.modules.is_empty() && add(0, MODULES.into(), MODULES, self.cfg.modules.len().to_string(), icons::BRACES, true, What::Folder) {
            let mut m: Vec<usize> = (0..self.cfg.modules.len()).collect();
            m.sort_by_cached_key(|i| self.files[*i].title.to_lowercase());
            for i in m { add(1, self.files[i].name.clone(), &self.files[i].title, String::new(), icons::BRACES, false, What::Module(i)); }
        }
        out.extend(crate::modules::nodes(self, open));
        let mut add = |depth, id: String, label: &str, note: String, icon, folds: bool, what| { let fold = folds.then(|| open.contains(&id)); out.push(Node { id, depth, label: label.into(), note, icon, fold, what }); fold == Some(true) };
        for kind in Kind::ALL {
            let mut o: Vec<usize> = (0..self.cfg.objects.len()).filter(|i| self.cfg.objects[*i].kind == kind).collect();
            o.sort_by_key(|i| &self.cfg.objects[*i].low);
            let own = self.source.form == Form::Xml && registr::change::NEW.contains(&kind);
            if o.is_empty() && !own || !add(0, kind.title().into(), kind.title(), o.len().to_string(), icon(kind), true, What::Folder) { continue; }
            for i in o {
                let id = format!("{}.{}", kind.ru(), self.cfg.objects[i].name);
                let modules: Vec<usize> = self.modules(i).filter(|f| self.files[*f].path.exists() || self.files[*f].of_form()).collect();
                if !add(1, id, &self.cfg.objects[i].name, String::new(), icon(kind), !modules.is_empty() || kind == Kind::Process || self.layouts.iter().any(|layout| layout.object == Some(i)), What::Object(i)) { continue; }
                if kind == Kind::Process { add(2, format!("{}.{}.Flowchart", kind.ru(), self.cfg.objects[i].name), SCHEME, String::new(), icons::WORKFLOW, false, What::Scheme(i)); }
                for f in modules { let form = crate::form_edit::drawable(self, f); add(2, self.files[f].name.clone(), self.files[f].part(), String::new(), if form { icons::APP_WINDOW } else { icons::BRACES }, false, if form { What::Form(f) } else { What::Module(f) }); }
                for (number, layout) in self.layouts.iter().enumerate().filter(|(_, layout)| layout.object == Some(i)) { add(2, layout.name.clone(), &t!("Макет {name}", name = layout.title), String::new(), icons::LAYOUT_TEMPLATE, false, What::Layout(number)); }
            }
        }
        let common = self.layouts.iter().filter(|layout| layout.object.is_none()).count();
        if common > 0 && add(0, crate::layouts::COMMON.into(), crate::layouts::COMMON, common.to_string(), icons::LAYOUT_TEMPLATE, true, What::Folder) {
            for (number, layout) in self.layouts.iter().enumerate().filter(|(_, layout)| layout.object.is_none()) { add(1, layout.name.clone(), &layout.title, String::new(), icons::LAYOUT_TEMPLATE, false, What::Layout(number)); }
        }
        if !self.roles.is_empty() && add(0, ROLES.into(), ROLES, self.roles.len().to_string(), icons::KEY, true, What::Folder) {
            for (n, r) in self.roles.iter().enumerate() { add(1, format!("Role.{r}"), r, String::new(), icons::KEY, false, What::Role(n)); }
        }
        out
    }
    /// Modules an object may have, also those that are not written yet.
    pub fn modules(&self, object: usize) -> impl Iterator<Item = usize> + '_ { self.first[object]..self.first[object + 1] }
    /// Nodes above a module, to show it in the tree.
    pub fn above(&self, file: usize) -> Vec<String> {
        if let Some(side) = crate::sides::of_file(&self.sides, &self.files[file]) { return side.above(file) }
        match self.files[file].object { None if !self.files[file].common() => self.files[file].folder().into_iter().map(String::from).collect(), None => vec![MODULES.into()], Some(o) => { let o = &self.cfg.objects[o]; vec![o.kind.title().into(), format!("{}.{}", o.kind.ru(), o.name)] } }
    }
    pub fn ty(&self, t: &Ty) -> String {
        let mut v: Vec<String> = vec![];
        if let Some(l) = t.str { v.push(if l > 0 { t!("Строка({l})", l) } else { t!("Строка").into() }) }
        if let Some(f) = t.num { v.push(if f > 0 { t!("Число(,{f})", f) } else { t!("Число").into() }) }
        if t.date { v.push(t!("Дата").into()) }
        if t.boolean { v.push(t!("Булево").into()) }
        v.extend(t.refs.iter().take(2).map(|r| { let o = &self.cfg.objects[*r]; format!("{} {}", tr(o.kind.ru()), o.name) }));
        if t.refs.len() > 2 { v.push(t!("ещё {n}", n = t.refs.len() - 2)) }
        if t.any { v.push(t!("другой тип").into()) }
        v.join(", ")
    }
    /// Names the module of an object sees without a dot.
    pub fn context(&self, file: usize) -> HashSet<registr::text::Text> {
        let mut c: HashSet<registr::text::Text> = HashSet::new();
        let f = &self.files[file];
        if let Some(twin) = f.twin { return self.context(twin) }
        if f.of_form() { return f.attributes().into_iter().collect() }
        if let Some(o) = f.object {
            c.extend(["этотобъект", "движения", "дополнительныесвойства", "обменданными", "отбор", "thisobject"].map(registr::text::Text::from));
            let o = &self.cfg.objects[o];
            if !f.name.ends_with("ManagerModule") && !o.kind.register() { c.extend(o.fields.iter().map(|f| registr::text::Text::from(&*f.low)).chain(o.tabs.iter().map(|t| registr::text::Text::from(&*t.low)))) }
        }
        c
    }
    /// Files that name an object, as a person knows them. The file of a form or of a template shows its object.
    pub fn uses(&self, files: impl Iterator<Item = (PathBuf, usize)>) -> Vec<Use> {
        let mut out: Vec<Use> = vec![];
        for (path, n) in files {
            let note = t!("{n} {n|место|места|мест}", n);
            if let Some(i) = self.files.iter().position(|f| f.dump.as_ref().unwrap_or(&f.path) == &path) { out.push(Use { icon: icons::BRACES, label: self.files[i].shown(), note, what: Some(What::Module(i)) }); continue }
            let inner = path.strip_prefix(&self.source.xml).unwrap_or(&path);
            let mut c = inner.components().map(|c| c.as_os_str().to_string_lossy().into_owned());
            let (folder, name) = (c.next().unwrap_or_default(), c.next().unwrap_or_default());
            let name = name.strip_suffix(".xml").unwrap_or(&name).to_string();
            let object = Kind::ALL.iter().find(|k| k.folder() == folder).and_then(|k| self.cfg.find(*k, &name.to_lowercase()));
            let rest: Vec<String> = c.collect();
            let part = match rest.as_slice() { [w, n, ..] if w == "Forms" => t!(": форма {name}", name = n.trim_end_matches(".xml")), [w, n, ..] if w == "Templates" => t!(": макет {name}", name = n.trim_end_matches(".xml")), _ => String::new() };
            out.push(match object {
                Some(o) => Use { icon: icon(self.cfg.objects[o].kind), label: format!("{name}{part}"), note, what: Some(What::Object(o)) },
                None => { let w = tr(words!(match folder.as_str() { "Roles" => "Роль", "Subsystems" => "Подсистема", "CommonForms" => "Общая форма", "CommonTemplates" => "Общий макет", "FunctionalOptions" => "Функциональная опция", "DefinedTypes" => "Определяемый тип", "EventSubscriptions" => "Подписка на событие", "SessionParameters" => "Параметр сеанса", _ => "" })); Use { icon: icons::SHAPES, label: if w.is_empty() { inner.display().to_string() } else { format!("{w} {name}{part}") }, note, what: None } }
            });
        }
        out
    }
    /// What common modules give to others, from the methods of all files.
    pub fn exports(&self, m: &[Vec<Method>]) -> Exports {
        let mut all = Exports::new();
        // a module taken into an extension gives its methods beside those of the configuration
        for (file, methods) in self.files.iter().zip(m).filter(|(file, _)| file.common()) { all.entry(file.title.to_lowercase()).or_default().extend(methods.iter().filter(|method| method.export).map(|method| method.name.to_lowercase())) }
        all
    }

    /// `texts` gives the text of a module: an open one or that of the disk.
    /// Lines with `what`, in any case of letters.
    pub fn search(&self, what: &str, texts: &dyn Fn(usize) -> String) -> Vec<Hit> {
        let low = what.to_lowercase();
        if low.trim().is_empty() { return vec![] }
        self.lines(texts, |_, l| l.find(&low))
    }
    /// Places of a whole name outside comments. `module`: a common module it belongs to; others call it `Модуль.Имя`.
    pub fn usages(&self, name: &str, module: Option<usize>, texts: &dyn Fn(usize) -> String) -> Vec<Hit> {
        let low = name.to_lowercase();
        if low.is_empty() { return vec![] }
        let owner = module.map(|m| format!("{}.", self.files[m].title.to_lowercase()));
        self.lines(texts, |f, l| {
            bsl::cut_comment(l).match_indices(&low).map(|x| x.0).find(|&i| {
                let left = &l[..i];
                if left.ends_with(is_word) || l[i + low.len()..].starts_with(is_word) { return false }
                match &owner {
                    None => true,
                    Some(o) => left.strip_suffix(o.as_str()).is_some_and(|r| !r.ends_with(is_word)) || (Some(f) == module && !left.ends_with('.')),
                }
            })
        })
    }
    /// Lines in lower case where `at` finds a place.
    fn lines(&self, texts: &dyn Fn(usize) -> String, at: impl Fn(usize, &str) -> Option<usize>) -> Vec<Hit> {
        let mut out = vec![];
        for f in 0..self.files.len() {
            for (n, l) in texts(f).split('\n').enumerate() {
                let low = l.to_lowercase();
                let Some(i) = at(f, &low) else { continue };
                out.push(Hit { file: f, line: n + 1, col: low[..i].chars().count() + 1, text: l.trim().into() });
                if out.len() == LIMIT { return out }
            }
        }
        out
    }
}
pub const LIMIT: usize = 500;
#[derive(Clone, Debug, PartialEq)]
pub struct Hit { pub file: usize, pub line: usize, pub col: usize, pub text: String }

pub fn icon(k: Kind) -> &'static str {
    match k {
        Kind::Catalog => icons::BOOK_OPEN, Kind::Document => icons::FILE_TEXT, Kind::Enum => icons::LIST, Kind::Accum => icons::LAYERS, Kind::Info => icons::TABLE_2, Kind::Constant => icons::VARIABLE, Kind::Chart => icons::TAGS,
        Kind::Exchange => icons::ARROW_LEFT_RIGHT, Kind::Process => icons::WORKFLOW, Kind::Task => icons::SQUARE_CHECK, Kind::Report => icons::CHART_COLUMN, Kind::Processor => icons::COG, Kind::Journal => icons::NOTEBOOK_TEXT,
        Kind::Accounts => icons::LANDMARK, Kind::Ledger => icons::SCALE, Kind::CalcTypes => icons::CALCULATOR, Kind::Calc | Kind::Recalc => icons::CALENDAR_CLOCK, Kind::Sequence => icons::LIST_ORDERED, Kind::Points => icons::MAP_PIN,
    }
}
pub fn type_icon(t: &Ty) -> &'static str {
    if t.any || t.count() > 1 && t.refs.len() != t.count() { icons::SHAPES } else if !t.refs.is_empty() { icons::LINK } else if t.num.is_some() { icons::HASH } else if t.date { icons::CALENDAR } else if t.boolean { icons::TOGGLE_LEFT } else { icons::TYPE }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project() -> Project { Project::load(Source::find(Path::new("../tests/cfg")).unwrap()).unwrap() }
    #[test]
    fn tree_opens_by_nodes() {
        let p = project();
        let names = |open: &[&str]| p.tree(&open.iter().map(|s| s.to_string()).collect()).into_iter().map(|n| (n.depth, n.label)).collect::<Vec<_>>();
        assert_eq!(names(&[]).iter().map(|n| n.1.as_str()).collect::<Vec<_>>(), ["Общие модули", "Справочники", "Документы", "Перечисления", "Регистры накопления", "Регистры сведений", "Константы"]);
        let t = names(&["Документы", "Документ.Продажа"]);
        for x in [(1, "Продажа"), (2, "Модуль объекта")] { assert!(t.contains(&(x.0, x.1.to_string())), "{x:?} {t:?}"); }
        let f = p.file("Документ.Продажа.ObjectModule").unwrap();
        assert_eq!(p.above(f), ["Документы", "Документ.Продажа"]);
        assert!(p.context(f).contains("товары"));
    }
    #[test]
    fn search_finds_words() {
        let p = project();
        let read = |i: usize| Text::read(&p.files[i].path).unwrap().text;
        let all = p.search("движения", &read);
        assert!(all.len() > 3);
        assert_eq!(p.usages("Движени", None, &read), []);
        assert!(p.usages("Движения", None, &read).iter().any(|h| p.files[h.file].name.starts_with("Документ.")));
        let sells = p.usages("Продать", p.files.iter().position(|f| f.title == "Тест"), &read);
        assert!(sells.len() >= 3 && sells.iter().all(|h| h.text.contains("Продать(")), "{sells:?}");
        let m: Vec<_> = (0..p.files.len()).map(|f| bsl::methods(&read(f))).collect();
        assert!(!p.exports(&m)["тест"].is_empty());
    }
    #[test]
    fn a_file_keeps_its_form() {
        let d = std::env::temp_dir().join(format!("registr-studio-{}", std::process::id()));
        let p = d.join("Ext/Module.bsl");
        let mut t = Text::read(&p).unwrap();
        t.text = "а\nб\n".into();
        t.write(&p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), "\u{feff}а\r\nб\r\n".as_bytes());
        assert_eq!(Text::read(&p).unwrap(), t);
        std::fs::write(&p, "а\nб").unwrap();
        let t = Text::read(&p).unwrap();
        t.write(&p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), "а\nб".as_bytes());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
