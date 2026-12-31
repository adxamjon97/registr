//! Pages that people put together themselves: blocks on a grid of 12 columns with numbers, charts, lists, buttons. The mockup is `docs/sahifa.html`.
//! A page is a small JSON. An administrator keeps it in the base; a configuration brings it as a common template with a text whose name begins with `Registr_Страница_`: for 1C it is an ordinary template.
//! Data of a block come from a query or from a variant of a report, with the rights of the user: nothing is written, rows and time have limits.
use crate::chart::{Chart, Series};
use crate::db::Sql;
use crate::interp::{Interp, Res};
use crate::mcp::{obj, J};
use crate::meta::Kind;
use crate::objects::{Named, Obj, Rows};
use crate::query::Window;
use crate::report::{Key, Plain, Report, Span, Unit};
use crate::users::Login;
use crate::value::{Value, DAY};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type R<T> = Result<T, String>;
/// Widths of a block, in columns of 12.
pub const WIDTHS: [u8; 5] = [3, 4, 6, 8, 12];
/// The most a page may have: blocks, letters of a query, bytes of the whole JSON and of a picture in it.
const BLOCKS: usize = 60;
const QUERY: usize = 20_000;
const PAGE: usize = 4 << 20;
pub const PICTURE: usize = 512 << 10;
/// Rows that are read for a block; the points of a chart and the lines of a ranking are fewer.
pub const ROWS: usize = 1000;
/// How long the data of a block may be looked for.
pub const TIME: Duration = Duration::from_secs(20);
/// Templates of a configuration with such names are pages.
pub const PREFIX: &str = "Registr_Страница_";
const MARK: &str = "Страница";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum What { Number, Chart, Rank, List, Buttons, Map, Text, Picture }
const KINDS: [(What, &str); 8] = [(What::Number, "number"), (What::Chart, "chart"), (What::Rank, "rank"), (What::List, "list"), (What::Buttons, "buttons"), (What::Map, "map"), (What::Text, "text"), (What::Picture, "picture")];
impl What {
    pub const ALL: [What; 8] = [What::Number, What::Chart, What::Rank, What::List, What::Buttons, What::Map, What::Text, What::Picture];
    pub fn name(self) -> &'static str { [t!("Число"), t!("Диаграмма"), t!("Рейтинг"), t!("Список"), t!("Кнопки"), t!("Карта"), t!("Текст"), t!("Картинка")][self as usize] }
    /// It shows data of the base.
    pub fn asks(self) -> bool { matches!(self, What::Number | What::Chart | What::Rank | What::List | What::Map) }
    fn word(self) -> &'static str { KINDS[self as usize].1 }
}
/// Where the data come from. A query may use `&НачалоПериода`, `&КонецПериода` (of the page), `&Сегодня`; of its columns the names stand first, numbers after them.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum From { #[default] None, Query(String), /** Names of a report and of its variant, empty: the first one. */ Report(String, String) }
/// What a press does. Names are those of queries: `Документ.Реализация`.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Press { #[default] None, Report(String, String), /** The list of an object. */ List(String), /** A new object. */ New(String), /** The object of the row or of the point. */ Row }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Button { pub title: String, pub press: Press }
/// Titles may be in several languages, as `НСтр` has them: see `Interp::said`.
#[derive(Clone, PartialEq, Debug)]
pub struct Block { pub what: What, pub width: u8, pub title: String, pub from: From, /** A number is compared with the period before. */ pub compare: bool, pub press: Press, /** Who sees it; empty: everybody. */ pub roles: Vec<String>, /** A value of `ТипДиаграммы`; empty: columns. */ pub look: String, pub text: String, /** A common picture by its name, or `data:image/…;base64,…`. */ pub picture: String, pub buttons: Vec<Button> }
impl Block { pub fn new(what: What) -> Block { Block { what, width: match what { What::Number => 3, What::Buttons => 12, _ => 6 }, title: String::new(), from: From::None, compare: what == What::Number, press: Press::None, roles: vec![], look: String::new(), text: String::new(), picture: String::new(), buttons: vec![] } } }
#[derive(Clone, PartialEq, Debug)]
pub struct Page { pub name: String, /** Who sees it; empty: everybody. */ pub roles: Vec<String>, /** The period it opens with. */ pub unit: Unit, pub blocks: Vec<Block> }
impl Default for Page { fn default() -> Page { Page { name: String::new(), roles: vec![], unit: Unit::Day, blocks: vec![] } } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Origin { Base, /** Brought by the configuration. */ Config, /** Brought by the configuration and changed in the base. */ Changed }
/// A page of the user. `page`: what is wrong with its text, when it does not read.
#[derive(Clone, Debug)]
pub struct Kept { pub key: String, pub origin: Origin, pub page: R<Page> }

// ---- JSON

const UNITS: [(Unit, &str); 5] = [(Unit::Day, "day"), (Unit::Week, "week"), (Unit::Month, "month"), (Unit::Quarter, "quarter"), (Unit::Year, "year")];
fn text(j: &J, k: &str) -> R<String> { match j.get(k) { None | Some(J::Null) => Ok(String::new()), Some(J::Str(t)) => Ok(t.clone()), _ => Err(t!("«{k}»: нужен текст", k)) } }
fn texts(j: &J, k: &str) -> R<Vec<String>> { match j.get(k) { None | Some(J::Null) => Ok(vec![]), Some(J::Arr(v)) => v.iter().map(|x| x.str().map(String::from).ok_or_else(|| t!("«{k}»: нужен текст", k))).collect(), _ => Err(t!("«{k}»: нужен список", k)) } }
fn press(j: Option<&J>) -> R<Press> {
    let Some(j) = j.filter(|j| **j != J::Null) else { return Ok(Press::None) };
    let one = |k: &str| text(j, k).map(|t| Some(t).filter(|t| !t.trim().is_empty()));
    if let Some(t) = one("report")? { return Ok(Press::Report(t, text(j, "variant")?)) }
    if let Some(t) = one("list")? { return Ok(Press::List(t)) }
    if let Some(t) = one("new")? { return Ok(Press::New(t)) }
    if j.get("row") == Some(&J::Bool(true)) { return Ok(Press::Row) }
    Err(t!("«press»: нужно report, list, new или row").into())
}
fn pressed(p: &Press) -> J {
    match p { Press::None => J::Null, Press::Report(n, v) if v.is_empty() => obj([("report", n.as_str().into())]), Press::Report(n, v) => obj([("report", n.as_str().into()), ("variant", v.as_str().into())]), Press::List(n) => obj([("list", n.as_str().into())]), Press::New(n) => obj([("new", n.as_str().into())]), Press::Row => obj([("row", true.into())]) }
}
impl Block {
    fn read(j: &J) -> R<Block> {
        let kind = text(j, "kind")?;
        let what = KINDS.iter().find(|k| k.1 == kind).ok_or_else(|| t!("неизвестный вид «{kind}»", kind))?.0;
        let mut b = Block::new(what);
        match j.get("width") { None | Some(J::Null) => {} Some(J::Num(n)) if n.to_u8().is_some_and(|n| WIDTHS.contains(&n)) => b.width = n.to_u8().unwrap_or(12), _ => return Err(t!("ширина бывает 3, 4, 6, 8 или 12").into()) }
        (b.title, b.look, b.text, b.picture, b.roles) = (text(j, "title")?, text(j, "look")?, text(j, "text")?, text(j, "picture")?, texts(j, "roles")?);
        let (q, r) = (text(j, "query")?, text(j, "report")?);
        if q.chars().count() > QUERY { return Err(t!("текст запроса слишком длинный").into()) }
        b.from = if !q.trim().is_empty() { From::Query(q) } else if !r.trim().is_empty() { From::Report(r, text(j, "variant")?) } else { From::None };
        b.compare = match j.get("compare") { None | Some(J::Null) => false, Some(J::Bool(y)) => *y, _ => return Err(t!("«{k}»: нужно true или false", k = "compare")) };
        b.press = press(j.get("press"))?;
        match j.get("buttons") { None | Some(J::Null) => {} Some(J::Arr(v)) => for x in v.iter().take(24) { b.buttons.push(Button { title: text(x, "title")?, press: press(x.get("press"))? }) }, _ => return Err(t!("«{k}»: нужен список", k = "buttons")) }
        if b.picture.len() > PICTURE * 4 / 3 + 64 { return Err(t!("картинка больше 512 КБ").into()) }
        Ok(b)
    }
    fn write(&self) -> J {
        let mut o: Vec<(String, J)> = vec![("kind".into(), self.what.word().into()), ("width".into(), (self.width as usize).into())];
        let mut put = |k: &str, v: J| if !matches!(&v, J::Null) && !matches!(&v, J::Str(t) if t.is_empty()) && !matches!(&v, J::Arr(a) if a.is_empty()) { o.push((k.into(), v)) };
        put("title", self.title.as_str().into());
        match &self.from { From::None => {} From::Query(q) => put("query", q.as_str().into()), From::Report(n, v) => { put("report", n.as_str().into()); put("variant", v.as_str().into()) } }
        if self.compare { put("compare", true.into()) }
        put("press", pressed(&self.press));
        put("roles", list(&self.roles));
        for (k, v) in [("look", &self.look), ("text", &self.text), ("picture", &self.picture)] { put(k, v.as_str().into()) }
        put("buttons", J::Arr(self.buttons.iter().map(|b| obj([("title", b.title.as_str().into()), ("press", pressed(&b.press))])).collect()));
        J::Obj(o)
    }
}
fn list(v: &[String]) -> J { J::Arr(v.iter().map(|r| r.as_str().into()).collect()) }
impl Page {
    /// What is wrong is said with the number of the block.
    pub fn read(t: &str) -> R<Page> {
        if t.len() > PAGE { return Err(t!("Страница больше 4 МБ").into()) }
        let j = J::read(t.trim_start_matches('\u{feff}')).map_err(|x| t!("Страница не читается: {x}", x))?;
        if j.get("registr").and_then(J::str) != Some("page") { return Err(t!("Это не страница Registr").into()) }
        match j.get("version") { Some(J::Num(n)) if *n == Decimal::ONE => {} _ => return Err(t!("Страница сделана в другой версии программы").into()) }
        let wrong = |x: String| t!("Страница не читается: {x}", x);
        let unit = text(&j, "period").map_err(wrong)?;
        let mut p = Page { name: text(&j, "name").map_err(wrong)?, roles: texts(&j, "roles").map_err(wrong)?, unit: UNITS.iter().find(|u| u.1 == unit).map_or(Unit::Day, |u| u.0), blocks: vec![] };
        let Some(J::Arr(v)) = j.get("blocks") else { return Err(wrong(t!("«{k}»: нужен список", k = "blocks"))) };
        if v.len() > BLOCKS { return Err(wrong(t!("блоков больше {n}", n = BLOCKS))) }
        for (n, x) in v.iter().enumerate() { p.blocks.push(Block::read(x).map_err(|x| t!("Страница не читается, блок {n}: {x}", n = n + 1, x))?) }
        Ok(p)
    }
    /// A block has a line of its own: git shows what has changed.
    pub fn write(&self) -> String {
        let unit = UNITS.iter().find(|u| u.0 == self.unit).map_or("day", |u| u.1);
        let mut o = format!("{{\"registr\":\"page\",\"version\":1,\"name\":{},\"period\":\"{unit}\",\"roles\":{},\"blocks\":[", J::from(self.name.as_str()).write(), list(&self.roles).write());
        for (n, b) in self.blocks.iter().enumerate() { o += if n > 0 { ",\n" } else { "\n" }; o += &b.write().write() }
        o + "\n]}\n"
    }
    /// The name a configuration gives to it.
    pub fn plain_name(&self) -> String { let n = crate::change::name_of(&if self.name.contains("='") { crate::form::nstr(&self.name, "ru", "ru") } else { self.name.clone() }); if crate::change::good_name(&n).is_ok() { n } else { "Новая".into() } }
}

// ---- where pages are kept

impl Interp {
    /// A title in the language of the window.
    pub fn said(&self, t: &str) -> String { if t.contains('=') { crate::form::nstr(t, crate::tr::code(), &self.cfg.lang) } else { t.into() } }
    /// `t` with new words for the language of the window; words of other languages stay.
    pub fn say_so(&self, t: &str, words: &str) -> String {
        let (mut rest, mut v): (&str, Vec<(String, String)>) = (t, vec![]);
        while let Some((l, r)) = rest.split_once("='") {
            let l = l.trim_matches([' ', ';', '\n', '\r', '\t']);
            if l.is_empty() || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { break }
            let (mut w, mut end, mut c) = (String::new(), r.len(), r.char_indices().peekable());
            while let Some((i, x)) = c.next() { if x == '\'' { if c.peek().is_some_and(|n| n.1 == '\'') { c.next(); } else { end = i + 1; break } } w.push(x) }
            v.push((l.to_string(), w));
            rest = &r[end..];
        }
        if v.is_empty() { return words.into() }
        let own = crate::tr::code();
        match v.iter_mut().find(|x| x.0.eq_ignore_ascii_case(own)) { Some(x) => x.1 = words.into(), None => v.push((own.into(), words.into())) }
        v.iter().map(|(l, w)| format!("{l}='{}'", w.replace('\'', "''"))).collect::<Vec<_>>().join(";")
    }
    /// Whether something with these roles is for the user.
    pub fn is_for(&self, roles: &[String]) -> bool { let own = self.user_roles(); roles.is_empty() || own.is_empty() || own.iter().any(|r| roles.iter().any(|x| x.to_lowercase() == r.to_lowercase())) }
    /// Pages the user sees: those of the configuration, those of the base over them. An administrator sees all; for others blocks that are not theirs are not in a page.
    pub fn boards(&self) -> Res<Vec<Kept>> {
        let mut v: Vec<Kept> = crate::metadata::names(&self.cfg.root.join("CommonTemplates")).into_iter().filter(|n| n.to_lowercase().starts_with(&PREFIX.to_lowercase())).map(|n| {
            let page = match self.template(None, &n) { Ok(Value::Obj(o)) => match &*o { Obj::Text(t) => Page::read(&t.borrow()), _ => Err(t!("Макет «{n}»: нужен текстовый документ", n)) }, Ok(_) => Err(t!("Макет «{n}»: нужен текстовый документ", n)), Err(x) => Err(x.to_string()) };
            Kept { key: n, origin: Origin::Config, page }
        }).collect();
        for r in self.db.rows(&format!("SELECT \"Ключ\", \"Значение\" FROM \"_Настройки\" WHERE \"Вид\" = '{MARK}' AND \"Кто\" = '' ORDER BY \"Представление\", \"Ключ\""), &[])? {
            let [Sql::Text(key), Sql::Blob(b)] = &r[..] else { continue };
            let page = std::str::from_utf8(b).map_err(|x| t!("Страница не читается: {x}", x)).and_then(Page::read);
            match v.iter_mut().find(|k| k.key == *key) { Some(k) => { k.page = page; k.origin = Origin::Changed } None => v.push(Kept { key: key.clone(), origin: Origin::Base, page }) }
        }
        if !self.administers() {
            // what is broken is for the one who can mend it
            v.retain(|k| k.page.as_ref().is_ok_and(|p| self.is_for(&p.roles)));
            for p in v.iter_mut().filter_map(|k| k.page.as_mut().ok()) { p.blocks.retain(|b| self.is_for(&b.roles)) }
        }
        Ok(v)
    }
    /// Keeps a page in the base; an empty key makes a new one. Gives the key.
    pub fn keep_board(&self, key: &str, p: &Page) -> Res<String> {
        self.admin()?;
        if p.name.trim().is_empty() { return Err(t!("Введите название страницы").into()) }
        let t = p.write();
        // what is kept can be read again
        Page::read(&t)?;
        let key = if key.is_empty() { crate::release::random_hex(8)? } else { key.to_string() };
        self.db.run(&format!("INSERT INTO \"_Настройки\"(\"Вид\", \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\") VALUES('{MARK}', '', '', ?1, ?2, ?3, ?4) ON CONFLICT(\"Вид\", \"Кто\", \"Объект\", \"Ключ\") DO UPDATE SET \"Представление\" = excluded.\"Представление\", \"Значение\" = excluded.\"Значение\""), &[Sql::Text(key.clone()), Sql::Text(self.said(&p.name)), Sql::Blob(vec![]), Sql::Blob(t.into_bytes())])?;
        Ok(key)
    }
    /// Takes a page out of the base; one of the configuration is again as it came.
    pub fn drop_board(&self, key: &str) -> Res<()> { self.admin()?; self.db.run(&format!("DELETE FROM \"_Настройки\" WHERE \"Вид\" = '{MARK}' AND \"Ключ\" = ?1"), &[Sql::Text(key.into())])?; Ok(()) }
    /// Writes a page into the files of the configuration as a common template; gives its name.
    pub fn board_to_config(&self, key: &str, p: &Page) -> Res<String> {
        self.admin()?;
        let name = if key.to_lowercase().starts_with(&PREFIX.to_lowercase()) { key.to_string() } else { format!("{PREFIX}{}", p.plain_name()) };
        crate::change::put_text(&self.cfg.origin, &name, &self.said(&p.name), &self.cfg.lang, &p.write())?;
        Ok(name)
    }
}

// ---- data

/// A line of a list or of a ranking. `link`: the object behind it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line { pub cells: Vec<String>, pub value: Option<Decimal>, pub link: Option<(usize, [u8; 16])> }
/// `right`: columns of numbers. `more`: there are rows that were not read.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Lines { pub heads: Vec<String>, pub right: Vec<bool>, pub rows: Vec<Line>, pub more: bool }
#[derive(Clone, PartialEq, Debug)]
pub enum Data { None, /** The number and that of the period before. */ Number(Option<Decimal>, Option<Decimal>), Chart(Box<Chart>), Lines(Lines), /** Areas of the map and their numbers. */ Map(Vec<(u32, f64)>) }
impl Data { pub fn is_empty(&self) -> bool { match self { Data::None => true, Data::Number(..) => false, Data::Chart(c) => c.points.is_empty() || c.series.is_empty(), Data::Lines(l) => l.rows.is_empty(), Data::Map(v) => v.is_empty() } } }

impl Interp {
    /// An object by its full name: `Документ.Реализация`, `Document.Sale`.
    pub fn thing(&self, name: &str) -> Option<usize> { let low = name.trim().to_lowercase(); let (k, n) = low.split_once('.')?; self.cfg.find(Kind::by_word(crate::query::ru(k))?, n) }
    /// The user may look at it.
    pub fn is_seen(&self, m: usize) -> bool { crate::mcp_tools::seen(self, m) && self.optional_object(m) }
    /// The object that a press leads to, when the user may go there.
    pub fn goes(&self, p: &Press) -> Option<usize> {
        let (n, new) = match p { Press::None | Press::Row => return None, Press::Report(n, _) => (if n.contains('.') { n.clone() } else { format!("Отчет.{n}") }, false), Press::List(n) => (n.clone(), false), Press::New(n) => (n.clone(), true) };
        let m = self.thing(&n)?;
        (self.is_seen(m) && (!new || self.can("insert", m))).then_some(m)
    }
    /// The data of a block for a period, not longer than `most`.
    pub fn block_data(&self, b: &Block, s: Span, most: Duration) -> Res<Data> {
        if !b.what.asks() || b.from == From::None { return Ok(Data::None) }
        let over = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel::<()>();
        let (o, stop) = (over.clone(), self.db.stopper());
        // a stop between two statements stops nothing: it is said again until the work ends
        let watch = std::thread::spawn(move || { let mut w = most; while rx.recv_timeout(w) == Err(RecvTimeoutError::Timeout) { o.store(true, Ordering::SeqCst); stop.stop(); w = Duration::from_millis(50) } });
        let r = crate::mcp_tools::only_read(self, || self.found(b, s));
        drop(tx);
        let _ = watch.join();
        r.map_err(|x| if over.load(Ordering::SeqCst) { t!("Данные не успели прийти за {n} с. Сузьте отбор или период", n = most.as_secs()).into() } else { x })
    }
    fn found(&self, b: &Block, s: Span) -> Res<Data> {
        match b.what {
            What::Number => { let (now, was) = (self.one(b, s)?, if b.compare { self.one(b, s.step(-1))? } else { None }); Ok(Data::Number(now, was)) }
            What::Chart => { let mut c = match &b.from { From::Report(n, v) => self.report_chart(n, v, s)?, _ => { let (r, _) = self.block_rows(b, s)?; self.chart_of(&r, &b.look)? } }; if !b.look.is_empty() { let n = Chart::new(&b.look, String::new(), vec![], vec![]); (c.kind, c.form, c.stacked, c.share) = (n.kind, n.form, n.stacked, n.share) } c.title.clear(); Ok(Data::Chart(c.into())) }
            What::Map => {
                let l = self.lines(b, s)?;
                let w = crate::map::world();
                Ok(Data::Map(l.rows.iter().filter_map(|r| Some((r.cells.iter().find_map(|c| w.by_code(c.trim()))?, r.value?.to_f64()?))).collect()))
            }
            What::Rank => { let mut l = self.lines(b, s)?; l.rows.sort_by_key(|r| std::cmp::Reverse(r.value)); l.more |= l.rows.len() > 10; l.rows.truncate(10); Ok(Data::Lines(l)) }
            _ => self.lines(b, s).map(Data::Lines),
        }
    }
    fn block_rows(&self, b: &Block, s: Span) -> Res<(Rows, bool)> {
        let From::Query(q) = &b.from else { return Err(t!("У блока нет запроса").into()) };
        crate::mcp_tools::touches(self, q)?;
        let now = crate::value::now();
        let p = [("НачалоПериода", s.from), ("КонецПериода", s.to), ("Сегодня", now - now.rem_euclid(DAY))].into_iter().map(|(n, d)| { let n = crate::lexer::Sym::new(n); Named { name: n.name, low: n.low, value: Value::Date(d) } }).collect();
        let (mut r, _) = crate::mcp_tools::eyed(self, || self.piece(q, &Rc::new(Obj::Struct(std::cell::RefCell::new(p))), Window::Rows(0, ROWS as u64 + 1)))?;
        let more = r.rows.len() > ROWS;
        r.rows.truncate(ROWS);
        Ok((r, more))
    }
    fn one(&self, b: &Block, s: Span) -> Res<Option<Decimal>> {
        if let From::Report(n, v) = &b.from { let c = self.report_chart(n, v, s)?; return Ok(c.series.iter().filter(|s| s.sum == 0).flat_map(|s| s.values.iter().flatten()).copied().reduce(|a, b| a + b)) }
        let (r, _) = self.block_rows(b, s)?;
        if !r.cols.iter().any(|c| c.1.num.is_some()) && !r.rows.iter().flatten().any(|v| matches!(v, Value::Num(_))) && !r.rows.is_empty() && r.rows[0].iter().any(|v| !matches!(v, Value::Null | Value::Undefined)) { return Err(t!("В ответе запроса нет числа").into()) }
        Ok(r.rows.first().and_then(|r| r.iter().find_map(|v| if let Value::Num(n) = v { Some(*n) } else { None })))
    }
    fn lines(&self, b: &Block, s: Span) -> Res<Lines> {
        if let From::Report(n, v) = &b.from {
            let c = self.report_chart(n, v, s)?;
            let link = |p: usize| c.keys.get(p).and_then(|k| k.iter().rev().find_map(|x| if let Plain::Ref(m, id) = x.1 { Some((m, id)).filter(|x| x.1 != [0; 16] && self.meta(x.0).kind.stored()) } else { None }));
            let rows = c.points.iter().enumerate().map(|(p, t)| { let v: Vec<Option<Decimal>> = c.series.iter().map(|s| s.values.get(p).copied().flatten()).collect(); Line { cells: std::iter::once(t.clone()).chain(v.iter().map(|v| v.map_or(String::new(), crate::chart::exact))).collect(), value: v.first().copied().flatten(), link: link(p) } }).collect();
            return Ok(Lines { heads: std::iter::once(String::new()).chain(c.series.iter().map(|s| s.name.clone())).collect(), right: std::iter::once(false).chain(c.series.iter().map(|_| true)).collect(), rows, more: false })
        }
        let (r, more) = self.block_rows(b, s)?;
        let known = self.texts_of(r.rows.iter().flatten())?;
        let show = |v: &Value| match v { Value::Num(n) => crate::chart::exact(*n), Value::Null | Value::Undefined => String::new(), Value::Date(d) if d.rem_euclid(DAY) == 0 && *d != 0 => crate::tr::lang().day(*d), v => crate::ui::show_among(self, v, &Default::default(), &known).trim().to_string() };
        let right = (0..r.cols.len()).map(|k| r.cols[k].1.num.is_some() || r.rows.iter().any(|x| matches!(x[k], Value::Num(_)))).collect();
        let rows = r.rows.iter().map(|x| Line { cells: x.iter().map(show).collect(), value: x.iter().find_map(|v| if let Value::Num(n) = v { Some(*n) } else { None }), link: x.iter().find_map(|v| if let Value::Ref(m, id) = v { Some((*m, *id)).filter(|x| x.1 != [0; 16] && self.meta(x.0).kind.stored()) } else { None }) }).collect();
        Ok(Lines { heads: r.cols.iter().map(|c| crate::ui::label(&c.0)).collect(), right, rows, more })
    }
    /// The first column names the points, each column of numbers is a series.
    fn chart_of(&self, r: &Rows, look: &str) -> Res<Chart> {
        let nums: Vec<usize> = (0..r.cols.len()).filter(|k| r.cols[*k].1.num.is_some() || r.rows.iter().any(|x| matches!(x[*k], Value::Num(_)))).collect();
        let Some(name) = (0..r.cols.len()).find(|k| !nums.contains(k)).filter(|_| !nums.is_empty()) else { return Err(t!("Диаграмме нужны столбец с названиями и столбец с числами").into()) };
        let rows = &r.rows[..r.rows.len().min(200)];
        let known = self.texts_of(rows.iter().map(|x| &x[name]))?;
        let days: Vec<i64> = rows.iter().filter_map(|x| if let Value::Date(d) = x[name] { Some(d) } else { None }).collect();
        // a week is known by the names of its days
        let week = days.len() == rows.len() && days.len() <= 7 && days.windows(2).all(|w| w[1] - w[0] == DAY);
        let l = crate::tr::lang();
        let show = |v: &Value| match v { Value::Date(d) if week => l.short_days[(crate::value::date_part(*d, "деньнедели") - 1).clamp(0, 6) as usize].to_string(), Value::Date(d) if d.rem_euclid(DAY) == 0 => crate::value::date_text(*d, "dd.MM"), v => crate::ui::show_among(self, v, &Default::default(), &known).trim().to_string() };
        let points = rows.iter().map(|x| show(&x[name])).collect();
        let series = nums.iter().map(|k| Series { name: crate::ui::label(&r.cols[*k].0), values: rows.iter().map(|x| if let Value::Num(n) = x[*k] { Some(n) } else { None }).collect(), sum: 0, own: String::new(), key: vec![] }).collect();
        let mut c = Chart::new(look, String::new(), points, series);
        c.time = !days.is_empty() && days.len() == rows.len();
        (c.keys, c.still) = (rows.iter().map(|x| vec![(r.cols[name].0.to_string(), Plain::of(&x[name]))] as Key).collect(), true);
        Ok(c)
    }
    /// The chart of a report, else its groups as one.
    fn report_chart(&self, name: &str, variant: &str, s: Span) -> Res<Chart> {
        let m = self.thing(&if name.contains('.') { name.to_string() } else { format!("Отчет.{name}") }).filter(|m| self.meta(*m).kind == Kind::Report).ok_or_else(|| t!("Отчёта «{name}» нет в конфигурации", name))?;
        if !crate::mcp_tools::seen(self, m) { return Err(format!("{} {}", crate::rights::DENIED, crate::ui::title(self, m)).into()) }
        let r = Report::open(self, m)?.ok_or(t!("У отчёта нет схемы компоновки данных"))?;
        if !variant.is_empty() && !r.variants.iter().any(|v| v.0 == variant) { return Err(t!("У отчёта «{name}» нет варианта «{variant}»", name = r.title, variant).into()) }
        let mut set = r.setup(self, variant)?;
        if set.span.is_some() { set.span = Some(s) }
        let mut p = r.compose(self, &set)?;
        self.messages.borrow_mut().clear();
        if let Some(c) = p.auto.take() { return Ok(c) }
        if let Some(c) = p.data().rows.iter().find_map(|r| r.chart.clone()) { return Ok((*c).clone()) }
        Err(t!("В отчёте «{name}» нет групп с числами: показать нечего", name = r.title).into())
    }
}

// ---- beside the window

struct Order { n: u64, turn: u64, block: Block, span: Span }
/// Finds the data of blocks one after another in a thread with a session of its own, which is that of the user of the window.
pub struct Loader { orders: Sender<Order>, found: Receiver<(u64, R<Data>)>, turn: Arc<AtomicU64>, n: u64, stop: Arc<Mutex<Option<crate::db::Stopper>>> }
impl Loader {
    /// `ready` is called after each block.
    pub fn start(root: &std::path::Path, base: &str, who: Login, ready: impl Fn() + Send + 'static) -> Loader {
        let ((orders, inbox), (out, found)) = (channel::<Order>(), channel());
        let (turn, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(Mutex::new(None)));
        let (root, base, t, s) = (root.to_path_buf(), base.to_string(), turn.clone(), stop.clone());
        // modules of reports may go deep
        let _ = std::thread::Builder::new().name("page".into()).stack_size(64 << 20).spawn(move || {
            let mut i: Option<Interp> = None;
            while let Ok(o) = inbox.recv() {
                let live = || t.load(Ordering::SeqCst) == o.turn;
                if !live() { continue }
                let mut fell = true;
                let r = crate::jobs::unbroken(|| {
                    let go = |i: &mut Option<Interp>| -> R<Data> {
                        if i.is_none() { let x = Interp::open_as(&root, &base, who.clone())?; x.journal_hush(); if let Ok(mut s) = s.lock() { *s = Some(x.db.stopper()) } *i = Some(x) }
                        let i = i.as_ref().ok_or("")?;
                        i.db.until(Some((t.clone(), o.turn)));
                        let r = i.block_data(&o.block, o.span, TIME);
                        // the stop was for the one before
                        let r = if r.is_err() && i.db.interrupted() && live() { i.block_data(&o.block, o.span, TIME) } else { r };
                        r.map_err(|x| x.text.to_string())
                    };
                    let r = go(&mut i);
                    fell = false;
                    r
                });
                if fell { i = None }
                if live() { if out.send((o.n, r)).is_err() { return } ready() }
            }
        });
        Loader { orders, found, turn, n: 0, stop }
    }
    /// Gives the number of the answer.
    pub fn ask(&mut self, block: Block, span: Span) -> u64 { self.n += 1; let _ = self.orders.send(Order { n: self.n, turn: self.turn.load(Ordering::SeqCst), block, span }); self.n }
    /// What was asked for is not wanted any more.
    pub fn forget(&mut self) { self.turn.fetch_add(1, Ordering::SeqCst); if let Ok(s) = self.stop.lock() { if let Some(s) = &*s { s.stop() } } }
    pub fn take(&mut self) -> Option<(u64, R<Data>)> { self.found.try_recv().ok() }
}
impl Drop for Loader { fn drop(&mut self) { self.forget() } }
impl Interp {
    /// The picture of a block.
    pub fn board_picture(&self, t: &str) -> R<Rc<crate::picture::Image>> {
        if let Some(d) = t.strip_prefix("data:") { let b = d.split_once(";base64,").ok_or(t!("Картинка не читается"))?.1; return crate::picture::Image::new(crate::picture::unbase64(b)?).map(Rc::new) }
        crate::sheet::picture_of(self, &Value::Sys("Картинка".into(), t.into())).map_err(|x| x.to_string())?.ok_or_else(|| t!("Картинка не читается").into())
    }
}
/// The numbers of areas as the map wants them.
pub fn areas(v: &[(u32, f64)]) -> HashMap<u32, f64> { let mut m = HashMap::new(); for (k, n) in v { *m.entry(*k).or_insert(0.0) += n } m }
