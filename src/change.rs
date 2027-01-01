//! Changing a configuration: objects, their fields and properties in the XML files. What is not changed stays as it is to the last byte, so git shows only the change.
use crate::meta::{Kind, N, child, parse, txt, uuid};
use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// A part of an object by tags and names: `[("TabularSection", "Товары"), ("Attribute", "Цена")]`. Empty: the object itself.
pub type Way<'a> = &'a [(&'a str, &'a str)];

/// One of the types a field may have.
#[derive(Clone, PartialEq, Debug)]
pub enum Part {
    /// `len` 0: without a limit
    Text { len: u32, fixed: bool },
    Num { digits: u32, frac: u32, plus: bool },
    /// `Date`, `Time` or `DateTime`
    Date(String),
    Bool,
    /// The tag of a kind and the name of an object: `Catalog`, `Товары`
    Ref(String, String),
    /// What is not taken apart: a name as the file has it, and whether it is a set of types
    Other(String, bool),
}

/// The file of an object, read to be changed. Files are written by [`Draft::save`] only.
#[derive(Clone)]
pub struct Draft { pub path: PathBuf, text: String, /** What the disk has: another program may write it, too. */ was: Option<String> }

/// Orders of the platform. A property that is not here goes to the end.
const FIELD: &str = "Name Synonym Comment Type PasswordMode Format EditFormat ToolTip MarkNegatives Mask MultiLine ExtendedEdit MinValue MaxValue FillFromFillingValue FillValue FillChecking ChoiceFoldersAndItems ChoiceParameterLinks ChoiceParameters QuickChoice CreateOnInput ChoiceForm LinkByType ChoiceHistoryOnInput Use Master MainFilter DenyIncompleteValues Balance AccountingFlag ExtDimensionAccountingFlag Indexing FullTextSearch DataHistory";
const CATALOG: &str = "Name Synonym Comment Hierarchical HierarchyType LimitLevelCount LevelCount FoldersOnTop UseStandardCommands Owners SubordinationUse CodeLength DescriptionLength CodeType CodeAllowedLength CodeSeries CheckUnique Autonumbering DefaultPresentation";
const DOCUMENT: &str = "Name Synonym Comment UseStandardCommands Numerator NumberType NumberLength NumberAllowedLength NumberPeriodicity CheckUnique Autonumbering StandardAttributes Characteristics BasedOn InputByString CreateOnInput SearchStringModeOnInputByString FullTextSearchOnInputByString ChoiceDataGetModeOnInputByString DefaultObjectForm DefaultListForm DefaultChoiceForm AuxiliaryObjectForm AuxiliaryListForm AuxiliaryChoiceForm Posting RealTimePosting RegisterRecordsDeletion RegisterRecordsWritingOnPosting SequenceFilling RegisterRecords PostInPrivilegedMode UnpostInPrivilegedMode IncludeHelpInContents DataLockFields DataLockControlMode FullTextSearch ObjectPresentation";
const REGISTER: &str = "Name Synonym Comment UseStandardCommands DefaultListForm AuxiliaryListForm RegisterType IncludeHelpInContents StandardAttributes DataLockControlMode FullTextSearch EnableTotalsSplitting";
const INFO: &str = "Name Synonym Comment UseStandardCommands EditType DefaultRecordForm DefaultListForm AuxiliaryRecordForm AuxiliaryListForm StandardAttributes InformationRegisterPeriodicity WriteMode MainFilterOnPeriod IncludeHelpInContents DataLockControlMode FullTextSearch EnableTotalsSliceFirst EnableTotalsSliceLast";
pub(crate) const PARTS: &str = "Resource Dimension Attribute AccountingFlag ExtDimensionAccountingFlag EnumValue TabularSection Form Template Command Recalculation";
pub(crate) const OBJECTS: &str = "Language Subsystem StyleItem Style CommonPicture SessionParameter Role CommonTemplate FilterCriterion CommonModule CommonAttribute ExchangePlan XDTOPackage WebService HTTPService WSReference EventSubscription ScheduledJob SettingsStorage FunctionalOption FunctionalOptionsParameter DefinedType CommonCommand CommandGroup Constant CommonForm Catalog Document DocumentNumerator Sequence DocumentJournal Enum Report DataProcessor InformationRegister AccumulationRegister ChartOfCharacteristicTypes ChartOfAccounts AccountingRegister ChartOfCalculationTypes CalculationRegister BusinessProcess Task ExternalDataSource IntegrationService";
pub(crate) const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xr=\"http://v8.1c.ru/8.3/xcf/readable\" xmlns:cfg=\"http://v8.1c.ru/8.1/data/enterprise/current-config\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" version=\"2.18\">\n";
/// With its mark, if it has one.
pub(crate) fn read_raw(p: &Path) -> R<String> { fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display())) }
fn rank(order: &str, t: &str) -> usize { order.split(' ').position(|x| x == t).unwrap_or(usize::MAX) }

pub fn esc(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
pub(crate) fn fresh() -> R<String> { let mut b = [0; 16]; crate::db::random(&mut b).map_err(|e| e.to_string())?; b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128; Ok(crate::xml::uuid_text(&b)) }
/// `ЦенаЗакупки` → `Цена закупки`
pub fn title_of(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut o = String::new();
    for (i, x) in c.iter().enumerate() {
        let small = |k: usize| c.get(k).is_some_and(|x| x.is_lowercase());
        // letters of a short name stay: `КодИНН`, `НДСПродажи`
        if i > 0 && x.is_uppercase() && (small(i - 1) || small(i + 1)) { if !o.ends_with(' ') { o.push(' ') } if small(i + 1) { o.extend(x.to_lowercase()) } else { o.push(*x) } } else { o.push(if *x == '_' { ' ' } else { *x }) }
    }
    o
}
pub fn good_name(n: &str) -> R<()> {
    let mut c = n.chars();
    if n.is_empty() { return Err(t!("Введите имя").into()) }
    if !c.next().is_some_and(|c| c.is_alphabetic() || c == '_') || !c.all(|c| c.is_alphanumeric() || c == '_') { return Err(t!("Имя «{n}»: нужны буквы, цифры и «_», без пробелов, первой не цифра", n)) }
    if n.chars().count() > 80 { return Err(t!("Имя длиннее 80 букв").into()) }
    Ok(())
}
/// Names of standard fields: an own one would hide them.
fn taken(tag: &str, low: &str) -> bool {
    let own: &[&str] = match tag {
        "Catalog" => &["код", "наименование", "родитель", "владелец", "этогруппа", "пометкаудаления", "ссылка", "предопределенный"],
        "Document" => &["номер", "дата", "проведен", "пометкаудаления", "ссылка"],
        "AccumulationRegister" | "AccountingRegister" => &["период", "регистратор", "номерстроки", "активность", "виддвижения"],
        "InformationRegister" => &["период", "регистратор", "номерстроки", "активность"],
        "TabularSection" => &["номерстроки", "ссылка"],
        _ => &[],
    };
    own.contains(&low) || own.iter().any(|r| crate::meta::std_en(r) == Some(low))
}
fn walk<'a, 'b>(d: &'a roxmltree::Document<'b>, way: Way) -> Option<N<'a, 'b>> {
    let mut n = d.root_element().children().find(|c| c.is_element())?;
    for (tag, name) in way { n = child(n, "ChildObjects")?.children().find(|c| c.tag_name().name() == *tag && child(*c, "Properties").is_some_and(|p| txt(p, "Name").eq_ignore_ascii_case(name) || txt(p, "Name").to_lowercase() == name.to_lowercase()))? }
    Some(n)
}
fn order_of(tag: &str) -> &'static str { match tag { "Catalog" => CATALOG, "Document" => DOCUMENT, "AccumulationRegister" => REGISTER, "InformationRegister" => INFO, _ => FIELD } }

impl Part {
    fn xml(&self) -> String {
        let t = |n: &str| format!("<v8:Type>{n}</v8:Type>");
        match self {
            Part::Text { len, fixed } => format!("{}<v8:StringQualifiers><v8:Length>{len}</v8:Length><v8:AllowedLength>{}</v8:AllowedLength></v8:StringQualifiers>", t("xs:string"), if *fixed { "Fixed" } else { "Variable" }),
            Part::Num { digits, frac, plus } => format!("{}<v8:NumberQualifiers><v8:Digits>{digits}</v8:Digits><v8:FractionDigits>{frac}</v8:FractionDigits><v8:AllowedSign>{}</v8:AllowedSign></v8:NumberQualifiers>", t("xs:decimal"), if *plus { "Nonnegative" } else { "Any" }),
            Part::Date(p) => format!("{}<v8:DateQualifiers><v8:DateFractions>{}</v8:DateFractions></v8:DateQualifiers>", t("xs:dateTime"), esc(p)),
            Part::Bool => t("xs:boolean"),
            Part::Ref(k, n) => t(&format!("cfg:{k}Ref.{}", esc(n))),
            Part::Other(n, false) => t(&esc(n)),
            Part::Other(n, true) => format!("<v8:TypeSet>{}</v8:TypeSet>", esc(n)),
        }
    }
    pub(crate) fn read(n: N) -> Vec<Part> {
        let q = |a: &str, b: &str| child(n, a).map(|x| txt(x, b)).unwrap_or_default();
        n.children().filter(|x| matches!(x.tag_name().name(), "Type" | "TypeSet")).map(|x| {
            let v = x.text().unwrap_or("").trim();
            let low = v.rsplit(':').next().unwrap_or("");
            if x.tag_name().name() == "TypeSet" { return Part::Other(v.into(), true) }
            match low {
                "string" => Part::Text { len: q("StringQualifiers", "Length").parse().unwrap_or(0), fixed: q("StringQualifiers", "AllowedLength") == "Fixed" },
                "decimal" => Part::Num { digits: q("NumberQualifiers", "Digits").parse().unwrap_or(0), frac: q("NumberQualifiers", "FractionDigits").parse().unwrap_or(0), plus: q("NumberQualifiers", "AllowedSign") == "Nonnegative" },
                "dateTime" => Part::Date(Some(q("DateQualifiers", "DateFractions")).filter(|x| !x.is_empty()).unwrap_or("DateTime".into())),
                "boolean" => Part::Bool,
                _ => match low.split_once("Ref.").filter(|(k, _)| Kind::by_tag(k).is_some()) { Some((k, n)) => Part::Ref(k.into(), n.into()), None => Part::Other(v.into(), false) },
            }
        }).collect()
    }
}

/// A line of the page of an object.
#[derive(Clone, PartialEq, Debug)]
pub struct Item { pub tag: String, pub name: String, pub title: String, pub types: Vec<Part>, pub required: bool, pub index: bool }

impl Draft {
    pub fn open(path: &Path) -> R<Draft> {
        let text = read_raw(path)?;
        let d = Draft { path: path.into(), was: Some(text.clone()), text };
        d.see(&[], |_| ())?;
        Ok(d)
    }
    pub fn text(&self) -> &str { &self.text }
    /// The text on the disk, as it was read or written last.
    pub fn was(&self) -> &str { self.was.as_deref().unwrap_or("") }
    /// An older text of the same file, to undo.
    pub fn put_back(&mut self, text: String) { self.text = text }
    pub fn changed(&self) -> bool { self.was.as_deref() != Some(&self.text) }
    fn see<T>(&self, way: Way, f: impl FnOnce(N) -> T) -> R<T> {
        let body = self.text.trim_start_matches('\u{feff}');
        let d = parse(&self.path, body)?;
        Ok(f(walk(&d, way).ok_or_else(|| way.last().map_or(t!("{path}: нет объекта", path = self.path.display()), |w| t!("Нет «{w}»", w = w.1)))?))
    }
    /// Ranges of a tree are in the text without its mark; a change that breaks the file is not made.
    pub(crate) fn put(&mut self, at: Range<usize>, new: &str) -> R<()> {
        let shift = self.text.len() - self.text.trim_start_matches('\u{feff}').len();
        let mut t = self.text.clone();
        t.replace_range(at.start + shift..at.end + shift, new);
        parse(&self.path, t.trim_start_matches('\u{feff}'))?;
        self.text = t;
        Ok(())
    }
    pub fn tag(&self) -> R<String> { self.see(&[], |n| n.tag_name().name().to_string()) }
    /// The text of a property; empty when the file does not have it.
    pub fn get(&self, way: Way, prop: &str) -> R<String> { self.see(way, |n| child(n, "Properties").map(|p| txt(p, prop)).unwrap_or_default()) }
    /// The heading in a language; without it the first one there is.
    pub fn title(&self, way: Way, lang: &str) -> R<String> { self.words(way, "Synonym", lang) }
    /// A text in several languages: `Synonym`, `ToolTip`, `Format`.
    pub fn words(&self, way: Way, prop: &str, lang: &str) -> R<String> { self.see(way, |n| child(n, "Properties").and_then(|p| child(p, prop)).map(|s| crate::meta::words(s, lang)).unwrap_or_default()) }
    /// References to objects in a property: owners of a catalog, registers of a document.
    pub fn list(&self, way: Way, prop: &str) -> R<Vec<String>> { self.see(way, |n| child(n, "Properties").and_then(|p| child(p, prop)).map(|p| p.children().filter(|x| x.is_element()).filter_map(|x| x.text()).map(|t| t.trim().to_string()).collect()).unwrap_or_default()) }
    pub fn types(&self, way: Way) -> R<Vec<Part>> { self.see(way, |n| child(n, "Properties").and_then(|p| child(p, "Type")).map(Part::read).unwrap_or_default()) }
    /// Fields, values and tables of an object or of a table, in the order of the file.
    pub fn items(&self, way: Way, lang: &str) -> R<Vec<Item>> {
        self.see(way, |n| child(n, "ChildObjects").into_iter().flat_map(|c| c.children()).filter_map(|c| {
            let p = child(c, "Properties")?;
            Some(Item { tag: c.tag_name().name().into(), name: txt(p, "Name"), title: child(p, "Synonym").map(|s| crate::meta::words(s, lang)).unwrap_or_default(), types: child(p, "Type").map(Part::read).unwrap_or_default(), required: txt(p, "FillChecking") == "ShowError", index: matches!(txt(p, "Indexing").as_str(), "Index" | "IndexWithAdditionalOrder") })
        }).collect())
    }
    /// A property as XML; empty: `<Prop/>`.
    fn set_xml(&mut self, way: Way, prop: &str, inner: &str) -> R<()> {
        let new = if inner.is_empty() { format!("<{prop}/>") } else { format!("<{prop}>{inner}</{prop}>") };
        let at = self.see(way, |n| {
            let p = child(n, "Properties")?;
            if let Some(c) = child(p, prop) { return Some((c.range(), new.clone())) }
            // after the last of those that stand before it
            let order = order_of(n.tag_name().name());
            let before = p.children().filter(|x| x.is_element() && rank(order, x.tag_name().name()) <= rank(order, prop)).last()?;
            // on its own line, if the others have their own
            let gap = before.prev_sibling().filter(|s| s.is_text()).and_then(|s| s.text()).filter(|t| t.trim().is_empty()).unwrap_or("");
            Some((before.range().end..before.range().end, format!("{gap}{new}")))
        })?.ok_or("В файле нет раздела Properties")?;
        self.put(at.0, &at.1)
    }
    pub fn set(&mut self, way: Way, prop: &str, value: &str) -> R<()> {
        if prop == "Name" { return self.rename(way, value) }
        self.set_xml(way, prop, &esc(value))
    }
    pub fn set_title(&mut self, way: Way, lang: &str, value: &str) -> R<()> { self.set_words(way, "Synonym", lang, value) }
    /// A text in one language; others stay.
    pub fn set_words(&mut self, way: Way, prop: &str, lang: &str, value: &str) -> R<()> {
        let at = self.see(way, |n| {
            let s = child(child(n, "Properties")?, prop)?;
            let i = s.children().find(|i| i.tag_name().name() == "item" && txt(*i, "lang").eq_ignore_ascii_case(lang))?;
            Some(child(i, "content")?.range())
        })?;
        if let Some(r) = at { return self.put(r, &format!("<v8:content>{}</v8:content>", esc(value))) }
        let old = self.see(way, |n| child(n, "Properties").and_then(|p| child(p, prop)).map(|s| s.children().filter(|x| x.is_element()).map(|x| x.range()).collect::<Vec<_>>()).unwrap_or_default())?;
        let shift = self.text.len() - self.text.trim_start_matches('\u{feff}').len();
        let old: String = old.into_iter().map(|r| self.text[r.start + shift..r.end + shift].to_string()).collect();
        self.set_xml(way, prop, &(old + &synonym(lang, value)))
    }
    pub fn set_types(&mut self, way: Way, t: &[Part]) -> R<()> {
        if t.is_empty() { return Err(t!("Выберите тип").into()) }
        for x in t { match x {
            Part::Num { digits, frac, .. } if *digits == 0 || *digits > 38 || frac > digits => return Err(t!("Число: всего от 1 до 38 цифр, после запятой не больше, чем всего").into()),
            Part::Text { len, .. } if *len > 1024 => return Err(t!("Строка: длина до 1024, 0 без ограничения").into()),
            _ => {}
        } }
        self.set_xml(way, "Type", &kinds(t))
    }
    pub fn set_list(&mut self, way: Way, prop: &str, v: &[String]) -> R<()> { self.set_xml(way, prop, &v.iter().map(|x| format!("<xr:Item xsi:type=\"xr:MDObjectRef\">{}</xr:Item>", esc(x))).collect::<String>()) }
    /// Whether a part of `way` may have this name; `but`: the part that has it now.
    pub fn free(&self, way: Way, name: &str, but: Option<&str>) -> R<()> {
        good_name(name)?;
        let low = name.to_lowercase();
        if taken(&self.see(way, |n| n.tag_name().name().to_string())?, &low) { return Err(t!("«{name}» есть у объекта и так: это стандартный реквизит", name)) }
        if self.items(way, "")?.iter().any(|i| i.name.to_lowercase() == low && but.is_none_or(|b| b.to_lowercase() != i.name.to_lowercase())) { return Err(t!("Имя «{name}» уже есть", name)) }
        Ok(())
    }
    /// A new field, value or table at the end of its kind.
    pub fn add(&mut self, way: Way, tag: &str, name: &str, lang: &str, types: &[Part]) -> R<()> {
        self.free(way, name, None)?;
        let (owner, own) = self.see(&[], |n| (n.tag_name().name().to_string(), child(n, "Properties").map(|p| txt(p, "Name")).unwrap_or_default()))?;
        let mut o = format!("<{tag} uuid=\"{}\">", fresh()?);
        if tag == "TabularSection" { o += &format!("<InternalInfo>{}</InternalInfo>", generated(&[("TabularSection", "TabularSection"), ("TabularSectionRow", "TabularSectionRow")], &owner, &format!("{own}.{name}"))?) }
        o += &format!("<Properties><Name>{name}</Name><Synonym>{}</Synonym>", synonym(lang, &title_of(name)));
        if !types.is_empty() { o += &format!("<Type>{}</Type>", kinds(types)) }
        o += "</Properties>";
        if tag == "TabularSection" { o += "<ChildObjects/>" }
        o += &format!("</{tag}>");
        self.insert(way, tag, &o)
    }
    /// A child on its own line among the children of `way`.
    pub(crate) fn insert(&mut self, way: Way, tag: &str, new: &str) -> R<()> {
        let body = self.text.trim_start_matches('\u{feff}').to_string();
        let (at, new) = self.see(way, |n| {
            // tabs before the line where something begins
            let deep = |at: usize| body[..at].rsplit('\n').next().unwrap_or("").chars().take_while(|c| *c == '\t').collect::<String>();
            let c = match child(n, "ChildObjects") {
                None => { let p = child(n, "Properties")?; let t = deep(p.range().start); return Some((p.range().end..p.range().end, format!("\n{t}<ChildObjects>\n{t}\t{new}\n{t}</ChildObjects>"))) }
                Some(c) => c,
            };
            let order = if n.tag_name().name() == "Configuration" { OBJECTS } else { PARTS };
            let all: Vec<N> = c.children().filter(|x| x.is_element()).collect();
            if let Some(b) = all.iter().rev().find(|x| rank(order, x.tag_name().name()) <= rank(order, tag)) { return Some((b.range().end..b.range().end, format!("\n{}{new}", deep(b.range().start)))) }
            if let Some(f) = all.first() { return Some((f.range().start..f.range().start, format!("{new}\n{}", deep(f.range().start)))) }
            let t = deep(c.range().start);
            Some((c.range(), format!("<ChildObjects>\n{t}\t{new}\n{t}</ChildObjects>")))
        })?.ok_or("В файле нет раздела Properties")?;
        self.put(at, &new)
    }
    /// A part goes with its line.
    fn cut(&mut self, r: Range<usize>) -> R<()> {
        let body = self.text.trim_start_matches('\u{feff}');
        let from = body[..r.start].trim_end_matches(['\t', ' ']).len();
        let from = if body[..from].ends_with("\r\n") { from - 2 } else if body[..from].ends_with('\n') { from - 1 } else { r.start };
        self.put(from..r.end, "")
    }
    pub fn remove(&mut self, way: Way) -> R<()> {
        if way.is_empty() { return Err(t!("Объект удаляется из конфигурации целиком").into()) }
        let r = self.see(way, |n| n.range())?;
        self.cut(r)
    }
    /// Among those of its kind: up by one or down by one. `false`: it is at the edge.
    pub fn shift(&mut self, way: Way, down: bool) -> R<bool> {
        let body = self.text.trim_start_matches('\u{feff}').to_string();
        let two = self.see(way, |n| { let mut m = n; loop { m = if down { m.next_sibling_element() } else { m.prev_sibling_element() }?; if m.tag_name() == n.tag_name() { break } } let (a, b) = if down { (n.range(), m.range()) } else { (m.range(), n.range()) }; Some((a, b)) })?;
        let Some((a, b)) = two else { return Ok(false) };
        self.put(a.start..b.end, &format!("{}{}{}", &body[b.clone()], &body[a.end..b.start], &body[a.clone()]))?;
        Ok(true)
    }
    /// The name of a part. Modules, forms and queries that name it stay: [`mentions`] finds them.
    fn rename(&mut self, way: Way, new: &str) -> R<()> {
        let Some((last, up)) = way.split_last() else { return Err("Имя объекта меняется вместе с его файлом".into()) };
        self.free(up, new, Some(last.1))?;
        // the heading follows the name while it is made of it
        let old = self.get(way, "Name")?;
        let r = self.see(way, |n| child(n, "Properties").and_then(|p| child(p, "Name")).map(|c| c.range()))?.ok_or("Нет имени")?;
        self.put(r, &format!("<Name>{new}</Name>"))?;
        let renamed: Vec<(&str, &str)> = up.iter().copied().chain([(last.0, new)]).collect();
        let heads = self.see(&renamed, |n| child(n, "Properties").and_then(|p| child(p, "Synonym")).into_iter().flat_map(|s| s.children().collect::<Vec<_>>()).filter_map(|i| Some((txt(i, "lang"), child(i, "content")?.text()?.to_string()))).collect::<Vec<_>>())?;
        for (l, t) in heads { if t == title_of(&old) { self.set_title(&renamed, &l, &title_of(new))? } }
        if last.0 == "TabularSection" {
            let (owner, own) = (self.tag()?, self.get(&[], "Name")?);
            for w in ["TabularSection", "TabularSectionRow"] { self.text = self.text.replace(&format!("\"{owner}{w}.{own}.{old}\""), &format!("\"{owner}{w}.{own}.{new}\"")) }
        }
        Ok(())
    }
    /// To the disk, whole or not at all. A file that somebody else has changed meanwhile is not written over.
    pub fn save(&mut self) -> R<()> {
        if !self.changed() { return Ok(()) }
        let fail = |e: std::io::Error| format!("{}: {e}", self.path.display());
        let now = match fs::read_to_string(&self.path) { Ok(t) => Some(t), Err(e) if e.kind() == std::io::ErrorKind::NotFound => None, Err(e) => return Err(fail(e)) };
        if now != self.was { return Err(t!("{path}: файл изменён другой программой. Откройте объект заново", path = self.path.display())) }
        if let Some(d) = self.path.parent() { fs::create_dir_all(d).map_err(fail)? }
        let t = self.path.with_extension("xml.new");
        fs::write(&t, &self.text).and_then(|_| fs::rename(&t, &self.path)).map_err(fail)?;
        self.was = Some(self.text.clone());
        Ok(())
    }
}
pub(crate) fn synonym(lang: &str, t: &str) -> String { if t.is_empty() { String::new() } else { format!("<v8:item><v8:lang>{lang}</v8:lang><v8:content>{}</v8:content></v8:item>", esc(t)) } }
/// Names of types first, then what is said of them: the order of the platform.
pub(crate) fn kinds(t: &[Part]) -> String {
    let (mut names, mut more) = (String::new(), String::new());
    for x in t { let x = x.xml(); let end = ["</v8:Type>", "</v8:TypeSet>"].iter().find_map(|e| x.find(e).map(|i| i + e.len())).unwrap_or(x.len()); names += &x[..end]; more += &x[end..] }
    names + &more
}
/// Types that the platform makes for an object, each with its own numbers.
fn generated(v: &[(&str, &str)], tag: &str, name: &str) -> R<String> {
    v.iter().map(|(word, what)| Ok(format!("<xr:GeneratedType name=\"{tag}{word}.{name}\" category=\"{what}\"><xr:TypeId>{}</xr:TypeId><xr:ValueId>{}</xr:ValueId></xr:GeneratedType>", fresh()?, fresh()?))).collect()
}

/// The file of an object.
pub fn file(root: &Path, k: Kind, name: &str) -> PathBuf { root.join(k.folder()).join(format!("{name}.xml")) }
/// Kinds that can be made here.
pub const NEW: [Kind; 6] = [Kind::Catalog, Kind::Document, Kind::Enum, Kind::Accum, Kind::Info, Kind::Constant];
/// A new object with what the platform takes when nothing is said. Its file and its line in `Configuration.xml` are written at once.
pub fn create(root: &Path, k: Kind, name: &str, title: &str, lang: &str) -> R<PathBuf> {
    good_name(name)?;
    let p = file(root, k, name);
    if exists(root, k, name)? { return Err(t!("{kind} «{name}» уже есть", kind = crate::tr::tr(k.ru()), name)) }
    let five = |w: &'static str| (w, w);
    let (types, props): (&[(&str, &str)], &str) = match k {
        Kind::Catalog => (&[five("Object"), five("Ref"), five("Selection"), five("List"), five("Manager")], "<Hierarchical>false</Hierarchical><HierarchyType>HierarchyFoldersAndItems</HierarchyType><CodeLength>9</CodeLength><DescriptionLength>100</DescriptionLength><CodeType>String</CodeType><CodeAllowedLength>Variable</CodeAllowedLength><CodeSeries>WholeCatalog</CodeSeries><CheckUnique>true</CheckUnique><Autonumbering>true</Autonumbering><DefaultPresentation>AsDescription</DefaultPresentation>"),
        Kind::Document => (&[five("Object"), five("Ref"), five("Selection"), five("List"), five("Manager")], "<NumberType>String</NumberType><NumberLength>9</NumberLength><NumberAllowedLength>Variable</NumberAllowedLength><NumberPeriodicity>Year</NumberPeriodicity><CheckUnique>true</CheckUnique><Autonumbering>true</Autonumbering><Posting>Allow</Posting><RealTimePosting>Deny</RealTimePosting><RegisterRecordsDeletion>AutoDelete</RegisterRecordsDeletion><RegisterRecords/>"),
        Kind::Enum => (&[five("Ref"), five("Manager"), five("List")], ""),
        Kind::Accum => (&[five("Record"), five("Manager"), five("Selection"), five("List"), five("RecordSet"), five("RecordKey")], "<RegisterType>Balance</RegisterType><DataLockControlMode>Managed</DataLockControlMode>"),
        Kind::Info => (&[five("Record"), five("Manager"), five("Selection"), five("List"), five("RecordSet"), five("RecordKey"), five("RecordManager")], "<InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode><DataLockControlMode>Managed</DataLockControlMode>"),
        Kind::Constant => (&[five("Manager"), five("ValueManager"), five("ValueKey")], ""),
        _ => return Err(t!("{kind}: создание пока не поддерживается", kind = crate::tr::tr(k.title()))),
    };
    let tag = k.tag();
    let ty = if k == Kind::Constant { format!("<Type>{}</Type>", kinds(&[Part::Text { len: 100, fixed: false }])) } else { String::new() };
    let parts = if k == Kind::Constant { "" } else { "\t\t<ChildObjects/>\n" };
    let text = format!("{HEAD}\t<{tag} uuid=\"{}\">\n\t\t<InternalInfo>{}</InternalInfo>\n\t\t<Properties><Name>{name}</Name><Synonym>{}</Synonym>{ty}{props}</Properties>\n{parts}\t</{tag}>\n</MetaDataObject>\n", fresh()?, generated(types, tag, name)?, synonym(lang, if title.is_empty() { name } else { title }));
    let mut c = Draft::open(&root.join("Configuration.xml"))?;
    c.insert(&[], tag, &format!("<{tag}>{name}</{tag}>"))?;
    let mut d = Draft { path: p.clone(), text, was: None };
    d.see(&[], |_| ())?;
    d.save()?;
    // the object without its line is not seen, the line without the object breaks the configuration
    if let Err(x) = c.save() { let _ = fs::remove_file(&p); return Err(x) }
    Ok(p)
}
/// A common template with a text: a new one with its line in `Configuration.xml`, else only its text is written.
pub fn put_text(root: &Path, name: &str, title: &str, lang: &str, text: &str) -> R<()> {
    good_name(name)?;
    let p = root.join("CommonTemplates").join(format!("{name}.xml"));
    let body = p.with_extension("").join("Ext/Template.txt");
    let fail = |e: std::io::Error| format!("{}: {e}", body.display());
    if let Some(d) = body.parent() { fs::create_dir_all(d).map_err(fail)? }
    let t = body.with_extension("txt.new");
    fs::write(&t, format!("\u{feff}{text}")).and_then(|_| fs::rename(&t, &body)).map_err(fail)?;
    if p.exists() { return Ok(()) }
    let mut c = Draft::open(&root.join("Configuration.xml"))?;
    c.insert(&[], "CommonTemplate", &format!("<CommonTemplate>{name}</CommonTemplate>"))?;
    let xml = format!("{HEAD}\t<CommonTemplate uuid=\"{}\">\n\t\t<Properties>\n\t\t\t<Name>{name}</Name>\n\t\t\t<Synonym>{}</Synonym>\n\t\t\t<Comment/>\n\t\t\t<TemplateType>TextDocument</TemplateType>\n\t\t</Properties>\n\t</CommonTemplate>\n</MetaDataObject>\n", fresh()?, synonym(lang, title));
    Draft { path: p.clone(), text: xml, was: None }.save()?;
    if let Err(x) = c.save() { let _ = fs::remove_file(&p); return Err(x) }
    Ok(())
}
fn exists(root: &Path, k: Kind, name: &str) -> R<bool> {
    let low = name.to_lowercase();
    let c = Draft::open(&root.join("Configuration.xml"))?;
    let listed = c.see(&[], |n| child(n, "ChildObjects").is_some_and(|c| c.children().any(|x| x.tag_name().name() == k.tag() && x.text().unwrap_or("").trim().to_lowercase() == low)))?;
    Ok(listed || fs::read_dir(root.join(k.folder())).into_iter().flatten().flatten().any(|e| e.path().file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == low)))
}
/// Files of a configuration that name an object, and how many times: XML by `Catalog.Имя`, `CatalogRef.Имя`, modules by `Справочники.Имя` and its like. The files of the object itself are not among them.
pub fn mentions(root: &Path, k: Kind, name: &str) -> R<BTreeMap<PathBuf, usize>> {
    let (own, folder) = (file(root, k, name), root.join(k.folder()).join(name));
    let mut out = BTreeMap::new();
    each(root, &mut |p| {
        if p == own || p.starts_with(&folder) { return Ok(()) }
        let t = read_raw(p)?;
        // queries of reports and of dynamic lists are in XML
        let n = both(p, &t, k, name).len();
        if n > 0 { out.insert(p.to_path_buf(), n); }
        Ok(())
    })?;
    Ok(out)
}
pub(crate) fn each(dir: &Path, f: &mut dyn FnMut(&Path) -> R<()>) -> R<()> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() { if !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { each(&p, f)? } } else if p.extension().is_some_and(|e| e == "xml" || e == "bsl") { f(&p)? }
    }
    Ok(())
}
pub(crate) fn letter(c: char) -> bool { c.is_alphanumeric() || c == '_' }
/// Places of the name in XML: after `Catalog.`, `CatalogRef.`, `CatalogObject.` and other types of the kind.
fn spots(t: &str, k: Kind, name: &str) -> Vec<Range<usize>> {
    let tag = k.tag();
    t.match_indices(name).filter(|(i, _)| {
        if t[i + name.len()..].chars().next().is_some_and(letter) || !t[..*i].ends_with('.') { return false }
        let word: String = t[..i - 1].chars().rev().take_while(|c| letter(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        // a form or a field of the same name is another thing: `Document.Заказ.Form.Товары`
        let start = i - 1 - word.len();
        word.strip_prefix(tag).is_some_and(|r| matches!(r, "" | "Ref" | "Object" | "Selection" | "List" | "Manager" | "Record" | "RecordSet" | "RecordKey" | "RecordManager" | "ValueManager" | "ValueKey" | "TabularSection" | "TabularSectionRow")) && !t[..start].ends_with('.')
    }).map(|(i, _)| i..i + name.len()).collect()
}
/// Places of the name in code and queries: `Справочники.Имя`, `СправочникСсылка.Имя`, `Движения.Имя`.
fn in_code(t: &str, k: Kind, name: &str) -> Vec<Range<usize>> {
    let (l, name) = (t.to_lowercase(), name.to_lowercase());
    // a rare letter has another length in lower case: places would be wrong
    let l = if l.len() == t.len() { l } else { t.to_string() };
    let (ru, en) = (k.ru().to_lowercase(), k.tag().to_lowercase());
    let mut words = vec![ru.clone(), k.plural().to_string(), en.clone(), k.folder().to_lowercase()];
    for (r, e) in [("ссылка", "ref"), ("объект", "object"), ("менеджер", "manager"), ("выборка", "selection"), ("список", "list"), ("наборзаписей", "recordset"), ("запись", "record"), ("менеджерзаписи", "recordmanager"), ("ключзаписи", "recordkey")] { words.push(format!("{ru}{r}")); words.push(format!("{en}{e}")) }
    if k.register() { words.extend(["движения".into(), "registerrecords".into()]) }
    l.match_indices(&name).filter(|(i, _)| !l[i + name.len()..].chars().next().is_some_and(letter) && words.iter().any(|w| l[..*i].strip_suffix('.').and_then(|b| b.strip_suffix(w.as_str())).is_some_and(|b| !b.chars().last().is_some_and(letter)))).map(|(i, _)| i..i + name.len()).collect()
}
fn both(p: &Path, t: &str, k: Kind, name: &str) -> Vec<Range<usize>> {
    let mut v = in_code(t, k, name);
    if p.extension().is_some_and(|e| e == "xml") { v.extend(spots(t, k, name)); v.sort_by_key(|r| r.start); v.dedup() }
    v
}
/// Lists that lose a line without harm: rights of roles, contents of subsystems and their menus.
fn lists(root: &Path, p: &Path) -> bool { p.strip_prefix(root).is_ok_and(|r| r.starts_with("Roles") || r.starts_with("Subsystems")) }
/// Those of [`mentions`] that do not let the object go: fields of its type, records of documents, forms, modules.
pub fn needs(root: &Path, k: Kind, name: &str) -> R<BTreeMap<PathBuf, usize>> { Ok(mentions(root, k, name)?.into_iter().filter(|(p, _)| !lists(root, p)).collect()) }
/// The lines of such a list that name an object.
pub(crate) fn forget(d: &mut Draft, path: &str) -> R<()> {
    let inner = format!("{path}.");
    let here = |t: &str| t == path || t.starts_with(&inner);
    let v: Vec<Range<usize>> = {
        let t = d.text.trim_start_matches('\u{feff}');
        let x = roxmltree::Document::parse(t).map_err(|e| format!("{}: {e}", d.path.display()))?;
        let v = x.descendants().filter(|n| n.is_element()).filter_map(|n| match n.tag_name().name() {
            "object" if child(n, "name").and_then(|c| c.text()).is_some_and(|t| here(t.trim())) => Some(n.range()),
            "Item" if here(n.text().unwrap_or("").trim()) => Some(n.range()),
            "Command" if n.attribute("name").is_some_and(here) => Some(n.range()),
            _ => None,
        }).collect();
        v
    };
    v.into_iter().rev().try_for_each(|r| d.cut(r))
}
/// An object goes out of the configuration with its folder, and out of roles and subsystems. `Err` names the files that need it.
pub fn delete(root: &Path, k: Kind, name: &str) -> R<()> {
    let used = needs(root, k, name)?;
    if !used.is_empty() { return Err(t!("«{name}» используется: {x}", name, x = used.keys().map(|p| p.strip_prefix(root).unwrap_or(p).display().to_string()).collect::<Vec<_>>().join(", "))) }
    let mut c = Draft::open(&root.join("Configuration.xml"))?;
    c.strike(k, name)?;
    let mut free = vec![];
    for p in mentions(root, k, name)?.into_keys() { let mut d = Draft::open(&p)?; forget(&mut d, &format!("{}.{name}", k.tag()))?; free.push(d) }
    c.save()?;
    free.iter_mut().try_for_each(|d| d.save())?;
    let (f, d) = (file(root, k, name), root.join(k.folder()).join(name));
    fs::remove_file(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    if d.is_dir() { fs::remove_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))? }
    Ok(())
}
impl Draft {
    fn line(&self, k: Kind, name: &str) -> R<Range<usize>> { self.see(&[], |n| child(n, "ChildObjects").and_then(|c| c.children().find(|x| x.tag_name().name() == k.tag() && x.text().unwrap_or("").trim() == name)).map(|x| x.range()))?.ok_or_else(|| format!("«{name}» нет в Configuration.xml")) }
    /// A name in the list of an object or of the configuration comes, goes or changes.
    pub(crate) fn enlist(&mut self, tag: &str, name: &str) -> R<()> { self.insert(&[], tag, &format!("<{tag}>{name}</{tag}>")) }
    pub(crate) fn unlist(&mut self, tag: &str, name: &str) -> R<()> { let r = self.listed(tag, name)?; self.cut(r) }
    pub(crate) fn relist(&mut self, tag: &str, name: &str, new: &str) -> R<()> { let r = self.listed(tag, name)?; self.put(r, &format!("<{tag}>{new}</{tag}>")) }
    fn listed(&self, tag: &str, name: &str) -> R<Range<usize>> { self.see(&[], |n| child(n, "ChildObjects").and_then(|c| c.children().find(|x| x.tag_name().name() == tag && x.text().unwrap_or("").trim() == name)).map(|x| x.range()))?.ok_or_else(|| t!("{path}: нет строки «{name}»", path = self.path.display(), name)) }
    /// The name in the file of an object, without what follows from it.
    pub(crate) fn call(&mut self, new: &str) -> R<()> { let r = self.see(&[], |n| child(n, "Properties").and_then(|p| child(p, "Name")).map(|c| c.range()))?.ok_or("Нет имени")?; self.put(r, &format!("<Name>{new}</Name>")) }
    fn strike(&mut self, k: Kind, name: &str) -> R<()> { let r = self.line(k, name)?; self.cut(r) }
}
/// Another name for an object: its file, its folder and what names it in XML, in modules and in queries. The modules that were changed come back.
pub fn rename(root: &Path, k: Kind, old: &str, new: &str) -> R<Vec<PathBuf>> {
    good_name(new)?;
    if old == new { return Ok(vec![]) }
    if old.to_lowercase() != new.to_lowercase() && exists(root, k, new)? { return Err(t!("{kind} «{name}» уже есть", kind = crate::tr::tr(k.ru()), name = new)) }
    // everything is made ready first, so an error leaves the files as they were
    let (mut drafts, mut code) = (vec![], vec![]);
    each(root, &mut |p| {
        let t = read_raw(p)?;
        let v = both(p, &t, k, old);
        if v.is_empty() { return Ok(()) }
        if p.extension().is_some_and(|e| e == "bsl") { code.push(p.to_path_buf()) }
        let mut n = t.clone();
        for r in v.into_iter().rev() { n.replace_range(r, new) }
        drafts.push(Draft { path: p.into(), text: n, was: Some(t) });
        Ok(())
    })?;
    let mut take = |p: PathBuf| -> R<Draft> { Ok(match drafts.iter().position(|d| d.path == p) { Some(i) => drafts.remove(i), None => Draft::open(&p)? }) };
    let (mut own, mut list) = (take(file(root, k, old))?, take(root.join("Configuration.xml"))?);
    let r = own.see(&[], |n| child(n, "Properties").and_then(|p| child(p, "Name")).map(|c| c.range()))?.ok_or("Нет имени")?;
    own.put(r, &format!("<Name>{new}</Name>"))?;
    let r = list.line(k, old)?;
    list.put(r, &format!("<{0}>{new}</{0}>", k.tag()))?;
    own.save()?;
    for d in drafts.iter_mut() { d.save()? }
    let go = |a: PathBuf, b: PathBuf| fs::rename(&a, &b).map_err(|e| format!("{}: {e}", a.display()));
    go(own.path.clone(), file(root, k, new))?;
    let dir = root.join(k.folder());
    if dir.join(old).is_dir() { go(dir.join(old), dir.join(new))? }
    list.save()?;
    let (from, to) = (dir.join(old), dir.join(new));
    Ok(code.into_iter().map(|p| p.strip_prefix(&from).map(|r| to.join(r)).unwrap_or(p)).collect())
}
/// The number of a file by its `uuid`: two objects of one number break a configuration.
pub fn id(d: &Draft) -> R<Option<[u8; 16]>> { d.see(&[], |n| n.attribute("uuid").and_then(uuid)) }
/// The same object under another name, with its modules, forms and templates. Everything in it has new numbers.
pub fn copy(root: &Path, k: Kind, old: &str, new: &str) -> R<()> {
    good_name(new)?;
    if exists(root, k, new)? { return Err(t!("{kind} «{name}» уже есть", kind = crate::tr::tr(k.ru()), name = new)) }
    let other = |p: &Path| -> R<String> {
        let mut t = read_raw(p)?;
        for r in spots(&t, k, old).into_iter().rev() { t.replace_range(r, new) }
        for (a, b) in [("uuid=\"", "\""), ("<xr:TypeId>", "<"), ("<xr:ValueId>", "<")] {
            let mut from = 0;
            while let Some(i) = t[from..].find(a) { let i = from + i + a.len(); let e = i + t[i..].find(b).unwrap_or(0); if e - i == 36 { t.replace_range(i..e, &fresh()?) } from = i }
        }
        Ok(t)
    };
    let mut d = Draft { path: file(root, k, new), text: other(&file(root, k, old))?, was: None };
    let (r, heads) = d.see(&[], |n| child(n, "Properties").and_then(|p| child(p, "Name")).map(|c| c.range())).and_then(|r| Ok((r.ok_or("Нет имени")?, d.title(&[], "")?)))?;
    d.put(r, &format!("<Name>{new}</Name>"))?;
    if heads == title_of(old) || heads == old { let l = d.see(&[], |n| child(n, "Properties").and_then(|p| child(p, "Synonym")).and_then(|s| child(s, "item")).map(|i| txt(i, "lang")).unwrap_or_default())?; d.set_title(&[], &l, &title_of(new))? }
    let mut c = Draft::open(&root.join("Configuration.xml"))?;
    c.insert(&[], k.tag(), &format!("<{0}>{new}</{0}>", k.tag()))?;
    fn go(a: &Path, b: &Path, other: &dyn Fn(&Path) -> R<String>) -> R<()> {
        let bad = |p: &Path| { let p = p.display().to_string(); move |e: std::io::Error| format!("{p}: {e}") };
        fs::create_dir_all(b).map_err(bad(b))?;
        for e in fs::read_dir(a).map_err(bad(a))?.flatten() {
            let (from, to) = (e.path(), b.join(e.file_name()));
            if from.is_dir() { go(&from, &to, other)? } else if from.extension().is_some_and(|x| x == "xml") { fs::write(&to, other(&from)?).map_err(bad(&to))? } else { fs::copy(&from, &to).map_err(bad(&to))?; }
        }
        Ok(())
    }
    let dir = root.join(k.folder());
    if dir.join(old).is_dir() { go(&dir.join(old), &dir.join(new), &other)? }
    d.save()?;
    c.save()
}
/// `Малая торговля` → `МалаяТорговля`.
pub fn name_of(title: &str) -> String { title.split(|c| !letter(c)).filter(|w| !w.is_empty()).map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default() }).collect() }
/// A configuration with nothing in it but its language, in a folder that is empty or not there yet.
pub fn empty(root: &Path, title: &str) -> R<()> {
    let name = name_of(title);
    good_name(&name)?;
    if fs::read_dir(root).is_ok_and(|mut d| d.next().is_some()) { return Err(t!("{path}: папка не пустая", path = root.display())) }
    let mut parts = String::new();
    // parts of the platform a configuration is made of
    for c in ["9cd510cd-abfc-11d4-9434-004095e12fc7", "9fcd25a0-4822-11d4-9414-008048da11f9", "e3687481-0a87-462c-a166-9f34594f9bba", "9de14907-ec23-4a07-96f0-85521cb6b53b", "51f2d5d8-ea4d-4064-8892-82951750031e", "e68182ea-4237-4383-967f-90c1e3370bc7", "fb282519-d103-4dd3-bc12-cb271d631dfc"] {
        parts += &format!("\t\t\t<xr:ContainedObject><xr:ClassId>{c}</xr:ClassId><xr:ObjectId>{}</xr:ObjectId></xr:ContainedObject>\n", fresh()?);
    }
    let head = format!("{HEAD}\t<Configuration uuid=\"{}\">\n\t\t<InternalInfo>\n{parts}\t\t</InternalInfo>\n", fresh()?);
    let text = format!("{head}\t\t<Properties><Name>{name}</Name><Synonym>{}</Synonym><ConfigurationExtensionCompatibilityMode>Version8_3_24</ConfigurationExtensionCompatibilityMode><DefaultRunMode>ManagedApplication</DefaultRunMode><ScriptVariant>Russian</ScriptVariant><Version>0.1</Version><DefaultLanguage>Language.Русский</DefaultLanguage><DataLockControlMode>Managed</DataLockControlMode><ObjectAutonumerationMode>NotAutoFree</ObjectAutonumerationMode><ModalityUseMode>DontUse</ModalityUseMode><InterfaceCompatibilityMode>Taxi</InterfaceCompatibilityMode><CompatibilityMode>Version8_3_24</CompatibilityMode></Properties>\n\t\t<ChildObjects>\n\t\t\t<Language>Русский</Language>\n\t\t</ChildObjects>\n\t</Configuration>\n</MetaDataObject>\n", synonym("ru", title));
    let lang = format!("{HEAD}\t<Language uuid=\"{}\"><Properties><Name>Русский</Name><LanguageCode>ru</LanguageCode></Properties></Language>\n</MetaDataObject>\n", fresh()?);
    // the head of the configuration goes last: before it the folder is not one
    for (p, t) in [("Languages/Русский.xml", lang), ("Configuration.xml", text)] { Draft { path: root.join(p), text: t, was: None }.save()? }
    Ok(())
}
