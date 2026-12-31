//! `registr fill`: made-up data for tests of any configuration. Everything goes the usual way, with modules, checks and postings,
//! so balances are true. The same seed gives the same data.
use crate::db;
use crate::interp::Interp;
use crate::meta::{Field, Kind, MetaObj, Role};
use crate::objects::{Data, Obj, Record};
use crate::value::{self, DAY, Value};
use rust_decimal::Decimal;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

type Id = [u8; 16];
type Outcome<Item> = Result<Item, String>;

/// Objects written in one transaction.
const BATCH: usize = 200;
/// Of every five things one is an item of a catalog, the others are documents.
const CATALOG_SHARE: usize = 5;
/// Documents others may take goods from, and how many times each of them.
const SOURCES: usize = 512;
const USES: u32 = 3;
/// A kind of documents that is refused so many times in a row is only written from then on.
const PATIENCE: u32 = 20;
/// Days the documents are spread over.
const DAYS: i64 = 365;

/// What is asked for.
#[derive(Clone, Debug)]
pub struct Order {
    /// Items of catalogs and documents together.
    pub rows: usize,
    pub seed: u64,
    /// The day of the last documents; `None`: today.
    pub until: Option<i64>,
    /// Write into a base that has data already.
    pub add: bool,
}
impl Default for Order {
    fn default() -> Order { Order { rows: 10_000, seed: 1, until: None, add: false } }
}
impl Order {
    /// Reads `--rows 100000 --seed 1 --until 31.12.2026 --add`.
    pub fn by_words(words: &[&str]) -> Outcome<Order> {
        let mut order = Order::default();
        let mut rest = words.iter();
        while let Some(word) = rest.next() {
            if *word == "--add" { order.add = true; continue }
            let given = rest.next().ok_or_else(|| format!("{word}: нужно значение"))?;
            let number = || given.replace(['_', ' '], "").parse::<u64>().map_err(|_| format!("{word}: нужно число, а не «{given}»"));
            match *word {
                "--rows" => order.rows = usize::try_from(number()?).map_err(|error| error.to_string())?,
                "--seed" => order.seed = number()?,
                "--until" => order.until = Some(day_of(given).ok_or_else(|| format!("{word}: нужна дата вида 31.12.2026"))?),
                _ => return Err(format!("Неизвестный ключ «{word}»: есть --rows, --seed, --until, --add")),
            }
        }
        if order.rows == 0 { return Err("--rows: нужно число больше нуля".into()) }
        Ok(order)
    }
}
fn day_of(text: &str) -> Option<i64> {
    let parts: Vec<i64> = text.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    match parts[..] {
        [day @ 1..=31, month @ 1..=12, year @ 1..=3999] => Some(value::make_date(year, month, day, 0, 0, 0)),
        _ => None,
    }
}

/// What was done with one object of the configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub name: String,
    pub written: usize,
    pub posted: usize,
    /// Rows of tabular sections.
    pub rows: usize,
    /// Why the first one was refused.
    pub refusal: Option<String>,
    pub milliseconds: u128,
}
/// The whole report.
#[derive(Clone, Debug, Default)]
pub struct Filled { pub lines: Vec<Line>, pub milliseconds: u128 }
impl Filled {
    /// The table for a person.
    #[must_use]
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut text = String::new();
        let wide = self.lines.iter().map(|line| line.name.chars().count()).max().unwrap_or(0).max(10);
        let _ = writeln!(text, "{:wide$}  {:>9} {:>9} {:>9} {:>10}", "Объект", "Записано", "Проведено", "Строк", "В секунду");
        for line in &self.lines {
            let speed = line.written as u128 * 1000 / line.milliseconds.max(1);
            let posted = if line.name.starts_with("Документ.") { line.posted.to_string() } else { String::new() };
            let _ = writeln!(text, "{:wide$}  {:>9} {posted:>9} {:>9} {speed:>10}", line.name, line.written, line.rows);
            if let Some(refusal) = &line.refusal { let _ = writeln!(text, "    отказ: {}", refusal.replace('\n', " ")); }
        }
        let _ = write!(text, "Всего {} за {:.1} с", self.lines.iter().map(|line| line.written).sum::<usize>(), self.milliseconds as f64 / 1000.0);
        text
    }
}

/// SplitMix64: a few lines, the same numbers on every system.
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
    /// From 0 up to `limit`, without it.
    fn below(&mut self, limit: usize) -> usize { (self.next() % limit.max(1) as u64) as usize }
    fn between(&mut self, low: i64, high: i64) -> i64 { low + (self.next() % (high - low + 1).max(1) as u64) as i64 }
    fn chance(&mut self, percent: usize) -> bool { self.below(100) < percent }
    fn pick<'a, Item>(&mut self, list: &'a [Item]) -> Option<&'a Item> { if list.is_empty() { None } else { list.get(self.below(list.len())) } }
}

/// A posted document that brought something: goods for those that take.
struct Source { date: i64, header: Vec<Value>, rows: Vec<(usize, Vec<Value>)>, meta: usize, uses: u32 }
/// How documents of one kind behave.
#[derive(Default)]
struct Habit { takes: bool, refused: u32, done: Line }

const COMPANIES: &[&str] = &["Восток", "Рассвет", "Орион", "Меридиан", "Навруз", "Самоцвет", "Горизонт", "Караван", "Оазис", "Тандем", "Исток", "Маяк"];
const FORMS: &[&str] = &["ООО", "АО", "ЧП"];
const SURNAMES: &[&str] = &["Каримов", "Иванов", "Рахимов", "Петров", "Юсупов", "Ким", "Алиев", "Смирнов", "Назаров", "Орлов"];
const NAMES: &[&str] = &["Анвар", "Дильшод", "Сергей", "Тимур", "Олег", "Рустам", "Максим", "Бахтиёр"];
const GOODS: &[&str] = &["Чай", "Кофе", "Сахар", "Рис", "Мука", "Масло", "Печенье", "Сок", "Тетрадь", "Ручка", "Лампа", "Кабель", "Краска", "Кружка", "Мыло", "Полотенце"];
const SORTS: &[&str] = &["зеленый", "классический", "большой", "малый", "премиум", "домашний", "белый", "синий", "экономный", "особый"];
/// Catalogs a firm has few items of, whatever its size.
const SMALL: &[&str] = &["склад", "магазин", "касс", "организац", "подраздел", "валют", "единиц", "ставк", "вид", "групп", "статус", "warehouse", "store", "unit", "currenc", "department"];

fn has(low: &str, words: &[&str]) -> bool { words.iter().any(|word| low.contains(word)) }
fn is_quantity(low: &str) -> bool { has(low, &["количеств", "quantity"]) }
fn is_price(low: &str) -> bool { has(low, &["цена", "price"]) }
fn is_sum(low: &str) -> bool { has(low, &["сумма", "amount", "total"]) }

struct Filler<'a> {
    host: &'a Interp,
    random: Random,
    /// Written things by their objects; folders are not among them.
    ready: HashMap<usize, Vec<Id>>,
    folders: HashMap<usize, Vec<Id>>,
    /// Items of a catalog by their owners.
    owned: HashMap<(usize, (usize, Id)), Vec<Id>>,
    sources: Vec<Source>,
    until: i64,
}

/// One step of `Interp::grow_base`: how many rows there were and how long the slowest question took.
#[derive(Clone, Debug)]
pub struct Step { pub rows: usize, pub bytes: u64, pub answers: Vec<crate::measure::Answer>, /** Documents posted in a second. */ pub speed: u128 }
impl Step {
    #[must_use]
    pub fn slowest(&self) -> f64 { self.answers.first().map_or(0.0, |answer| answer.milliseconds) }
}
/// Where the limit lies.
#[derive(Clone, Debug)]
pub struct Border { pub steps: Vec<Step>, pub limit: f64 }
impl Border {
    /// The number of rows at which the slowest question reaches the limit; `None`: it has not been reached.
    #[must_use]
    pub fn rows(&self) -> Option<usize> {
        let (last, before) = (self.steps.last()?, self.steps.iter().rev().nth(1));
        if last.slowest() <= self.limit { return None }
        let Some(before) = before else { return Some(0) };
        let part = (self.limit - before.slowest()) / (last.slowest() - before.slowest());
        Some(before.rows + ((last.rows - before.rows) as f64 * part.clamp(0.0, 1.0)) as usize)
    }
    /// The table for a person.
    #[must_use]
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut text = String::new();
        let _ = writeln!(text, "{:>10} {:>8} {:>10} {:>14}  Самый долгий вопрос", "Записей", "МБ", "мс", "Проведений/с");
        for step in &self.steps {
            let name = step.answers.first().map(|answer| format!("{}, {}", answer.name, answer.what)).unwrap_or_default();
            let _ = writeln!(text, "{:>10} {:>8} {:>10.1} {:>14}  {name}", step.rows, step.bytes / 1_000_000, step.slowest(), step.speed);
        }
        let _ = match self.rows() {
            Some(rows) => write!(text, "Предел {} мс: {rows} записей", self.limit),
            None => write!(text, "Предел {} мс не достигнут", self.limit),
        };
        text
    }
}
/// What `registr grow` is asked for.
#[derive(Clone, Debug)]
pub struct Growth { pub limit: f64, /** No more rows and bytes than that. */ pub most: usize, pub bytes: u64, pub seed: u64 }
impl Default for Growth {
    fn default() -> Growth { Growth { limit: crate::measure::LIMIT, most: 10_000_000, bytes: 5_000_000_000, seed: 1 } }
}
impl Growth {
    /// Reads `--limit 1000 --rows 10000000 --size 5000 --seed 1`; the size is in megabytes.
    pub fn by_words(words: &[&str]) -> Outcome<Growth> {
        let mut growth = Growth::default();
        for pair in words.chunks(2) {
            let [word, given] = pair else { return Err(format!("{}: нужно значение", pair[0])) };
            let number = given.replace('_', "").parse::<u64>().ok().filter(|number| *number > 0).ok_or_else(|| format!("{word}: нужно число больше нуля, а не «{given}»"))?;
            match *word {
                "--limit" => growth.limit = number as f64,
                "--rows" => growth.most = usize::try_from(number).map_err(|error| error.to_string())?,
                "--size" => growth.bytes = number.saturating_mul(1_000_000),
                "--seed" => growth.seed = number,
                _ => return Err(format!("Неизвестный ключ «{word}»: есть --limit, --rows, --size, --seed")),
            }
        }
        Ok(growth)
    }
    /// Ten times more while it is far from the limit, then twice, then as many as are missing to it.
    fn next(&self, step: &Step) -> usize {
        let missing = self.limit / step.slowest().max(0.001);
        let times = if missing > 30.0 { 10.0 } else { (missing * 0.97).clamp(1.05, 2.0) };
        let room = self.bytes as f64 / step.bytes.max(1) as f64;
        ((step.rows as f64 * times.min(room)) as usize).min(self.most)
    }
}

impl Interp {
    /// Makes an empty base larger step by step until everyday questions take longer than the limit.
    /// `size` tells how many bytes the base has, `tell` hears of every step.
    pub fn grow_base(&self, growth: &Growth, size: &dyn Fn() -> u64, tell: &dyn Fn(&Step)) -> Outcome<Border> {
        let mut steps: Vec<Step> = vec![];
        let mut goal = 10_000.min(growth.most);
        loop {
            let rows = steps.last().map_or(0, |step| step.rows);
            let order = Order { rows: goal - rows, seed: growth.seed + steps.len() as u64, add: rows > 0, ..Order::default() };
            let filled = self.fill_base(&order, &|_, _| {})?;
            let documents = filled.lines.iter().filter(|line| line.posted > 0);
            let (posted, spent) = documents.fold((0, 0), |sum, line| (sum.0 + line.posted as u128, sum.1 + line.milliseconds));
            steps.push(Step { rows: rows + filled.lines.iter().map(|line| line.written).sum::<usize>(), bytes: size(), answers: self.measure(growth.limit)?.answers, speed: posted * 1000 / spent.max(1) });
            let Some(step) = steps.last() else { break };
            tell(step);
            goal = growth.next(step);
            // the limit is passed, or there is no room for a step worth making
            if step.slowest() > growth.limit || goal < step.rows + step.rows / 50 { break }
        }
        Ok(Border { steps, limit: growth.limit })
    }
    /// Fills the base with made-up data. `tell` hears how many of how many are done.
    pub fn fill_base(&self, order: &Order, tell: &dyn Fn(usize, usize)) -> Outcome<Filled> {
        if !self.is_admin() { return Err("Заполнять базу может только администратор".into()) }
        if !order.add { self.must_be_empty()? }
        let start = Instant::now();
        let until = order.until.unwrap_or_else(|| value::now() / DAY * DAY);
        let mut filler = Filler { host: self, random: Random(order.seed), ready: HashMap::new(), folders: HashMap::new(), owned: HashMap::new(), sources: vec![], until };
        let documents: Vec<usize> = self.kinds(Kind::Document);
        let catalogs = filler.catalogs();
        let items = if documents.is_empty() { order.rows } else { order.rows / CATALOG_SHARE };
        let shares = filler.shares(&catalogs, items);
        let first: usize = shares.iter().sum();
        let whole = if documents.is_empty() { first } else { order.rows.max(first) };
        let mut lines = vec![];
        let mut done = 0;
        for (meta, share) in catalogs.iter().zip(&shares) {
            lines.push(filler.catalog(*meta, *share, &|count| tell(done + count, whole))?);
            done += share;
        }
        for meta in self.kinds(Kind::Info).into_iter().filter(|meta| !self.meta(*meta).subordinate) {
            lines.push(filler.register(meta, (order.rows / 50).clamp(1, 5000))?);
        }
        if !documents.is_empty() { lines.extend(filler.documents(&documents, whole - done, &|count| tell(done + count, whole))?) }
        self.messages.borrow_mut().clear();
        Ok(Filled { lines, milliseconds: start.elapsed().as_millis() })
    }
    fn kinds(&self, kind: Kind) -> Vec<usize> { (0..self.cfg.objects.len()).filter(|meta| self.meta(*meta).kind == kind).collect() }
    /// Made-up data must not get among the real ones.
    fn must_be_empty(&self) -> Outcome<()> {
        for meta in [self.kinds(Kind::Document), self.kinds(Kind::Catalog)].concat() {
            let object = self.meta(meta);
            let own = if object.field("имяпредопределенныхданных").is_some() { " WHERE \"ИмяПредопределенныхДанных\" = ''" } else { "" };
            if !self.db.rows(&format!("SELECT 1 FROM \"{}\"{own} LIMIT 1", object.table()), &[])?.is_empty() {
                return Err(format!("В базе уже есть данные: {}.{}. Возьмите пустую базу или добавьте --add", object.word(), object.name));
            }
        }
        Ok(())
    }
}

impl<'a> Filler<'a> {
    fn meta(&self, meta: usize) -> &'a MetaObj { self.host.meta(meta) }
    /// Catalogs in such an order that those another one needs come before it.
    fn catalogs(&self) -> Vec<usize> {
        fn visit(filler: &Filler, meta: usize, seen: &mut HashSet<usize>, list: &mut Vec<usize>) {
            if !seen.insert(meta) { return }
            let fields = filler.meta(meta).fields.iter();
            for next in fields.filter(|field| field.required || field.low == "владелец").flat_map(|field| &field.ty.refs) {
                if filler.meta(*next).kind == Kind::Catalog { visit(filler, *next, seen, list) }
            }
            list.push(meta);
        }
        let (mut seen, mut list) = (HashSet::new(), vec![]);
        self.host.kinds(Kind::Catalog).into_iter().for_each(|meta| visit(self, meta, &mut seen, &mut list));
        list
    }
    /// How many items each catalog gets: goods more than partners, warehouses only a few.
    fn shares(&self, catalogs: &[usize], items: usize) -> Vec<usize> {
        let documents = self.host.kinds(Kind::Document);
        let uses = |fields: &[Field], meta: usize| fields.iter().any(|field| field.ty.refs.contains(&meta));
        let weights: Vec<usize> = catalogs.iter().map(|meta| {
            let small = has(&self.meta(*meta).low, SMALL);
            let in_rows = documents.iter().any(|document| self.meta(*document).tabs.iter().any(|tab| uses(&tab.fields, *meta)));
            let in_header = documents.iter().any(|document| uses(&self.meta(*document).fields, *meta));
            match (small, in_rows, in_header) { (true, ..) => 0, (_, true, _) => 8, (_, _, true) => 3, _ => 1 }
        }).collect();
        let sum: usize = weights.iter().sum::<usize>().max(1);
        weights.iter().map(|weight| if *weight == 0 { (items / 100).clamp(2, 20) } else { (items * weight / sum).max(1) }).collect()
    }
    /// One transaction for `BATCH` objects: a refusal takes back only its own.
    fn batches(&mut self, count: usize, tell: &dyn Fn(usize), mut each: impl FnMut(&mut Self, usize) -> Outcome<()>) -> Outcome<()> {
        let mut next = 0;
        while next < count {
            let end = (next + BATCH).min(count);
            self.host.atomic(|| {
                for number in next..end { each(self, number)? }
                Ok(())
            }).map_err(|error| error.to_string())?;
            next = end;
            tell(next);
        }
        Ok(())
    }
    /// Writes an object; a refusal comes back as its text.
    fn write(&self, object: &Rc<Obj>, mode: Option<&str>) -> Result<(), String> {
        let host = self.host;
        host.messages.borrow_mut().clear();
        let mode = mode.map(|mode| Value::Sys("РежимЗаписиДокумента".into(), mode.into()));
        host.write_data(object, mode, None).map_err(|error| {
            // what a module did inside has been taken back: the transaction of the batch goes on
            host.trans.set((1, false));
            host.messages.borrow().first().cloned().unwrap_or_else(|| error.to_string())
        })
    }

    fn catalog(&mut self, meta: usize, count: usize, tell: &dyn Fn(usize)) -> Outcome<Line> {
        let start = Instant::now();
        let object = self.meta(meta);
        let mut line = Line { name: format!("{}.{}", object.word(), object.name), ..Line::default() };
        let folder_place = object.field("этогруппа");
        let folders = if folder_place.is_some() { (count / 50).min(200) } else { 0 };
        self.batches(count, tell, |filler, number| {
            let item = filler.host.new_data(meta, None).map_err(|error| error.to_string())?;
            let Obj::Data(data) = &*item else { return Ok(()) };
            let is_folder = number < folders;
            if let (Some(place), true) = (folder_place, is_folder) { data.fields.borrow_mut()[place] = Value::Bool(true) }
            filler.header(data, object, number, is_folder);
            if !is_folder { line.rows += filler.sections(data, object) }
            match filler.write(&item, None) {
                Ok(()) => {
                    line.written += 1;
                    let id = data.id.get();
                    filler.keep(meta, id, data, object, is_folder);
                }
                Err(refusal) => { line.refusal.get_or_insert(refusal); }
            }
            Ok(())
        })?;
        line.milliseconds = start.elapsed().as_millis();
        Ok(line)
    }
    fn keep(&mut self, meta: usize, id: Id, data: &Data, object: &MetaObj, is_folder: bool) {
        if is_folder { self.folders.entry(meta).or_default().push(id); return }
        self.ready.entry(meta).or_default().push(id);
        if let Some(Value::Ref(kind, owner)) = object.field("владелец").map(|place| data.fields.borrow()[place].clone()) { self.owned.entry((meta, (kind, owner))).or_default().push(id) }
    }

    /// Records of an independent register of information.
    fn register(&mut self, meta: usize, count: usize) -> Outcome<Line> {
        let start = Instant::now();
        let object = self.meta(meta);
        let mut line = Line { name: format!("{}.{}", object.word(), object.name), ..Line::default() };
        self.batches(count, &|_| {}, |filler, _| {
            let row = filler.host.new_record(meta, None);
            let mut fields = row.fields.borrow().clone();
            for (place, field) in object.fields.iter().enumerate() {
                if field.low == "период" { fields[place] = Value::Date(filler.until - filler.random.between(0, DAYS) * DAY) }
                else if field.role != Role::Std { if let Some(found) = filler.value(field, &object.fields, &fields, field.role == Role::Dim) { fields[place] = found } }
            }
            *row.fields.borrow_mut() = fields;
            match filler.host.write_record(&row, true) {
                Ok(_) => line.written += 1,
                Err(error) => { filler.host.trans.set((1, false)); line.refusal.get_or_insert(error.to_string()); }
            }
            Ok(())
        })?;
        line.milliseconds = start.elapsed().as_millis();
        Ok(line)
    }

    fn documents(&mut self, kinds: &[usize], count: usize, tell: &dyn Fn(usize)) -> Outcome<Vec<Line>> {
        let mut habits: Vec<Habit> = kinds.iter().map(|meta| Habit { done: Line { name: format!("{}.{}", self.meta(*meta).word(), self.meta(*meta).name), ..Line::default() }, ..Habit::default() }).collect();
        let begin = self.until - DAYS * DAY;
        self.batches(count, tell, |filler, number| {
            let start = Instant::now();
            let turn = if number < kinds.len() * 2 { number % kinds.len() } else { filler.random.below(kinds.len()) };
            // working hours of the days one after another
            let moment = begin + (DAYS * DAY) as i64 * number as i64 / count as i64;
            let date = moment / DAY * DAY + 9 * 3600 + (moment % DAY) * 9 / 24;
            filler.document(kinds[turn], date, number, &mut habits[turn])?;
            habits[turn].done.milliseconds += start.elapsed().as_micros();
            Ok(())
        })?;
        Ok(habits.into_iter().map(|habit| Line { milliseconds: habit.done.milliseconds / 1000, ..habit.done }).collect())
    }
    /// A document is tried by itself; one that is refused for want of goods takes them from a document that was posted before.
    fn document(&mut self, meta: usize, date: i64, number: usize, habit: &mut Habit) -> Outcome<()> {
        let object = self.meta(meta);
        let posts = !object.no_posting && habit.refused < PATIENCE;
        let tries: &[bool] = match (posts, habit.takes) { (false, _) => &[false], (_, true) => &[true], _ => &[false, true] };
        for takes in tries {
            let source = if *takes { match self.source() { Some(source) => Some(source), None => break } } else { None };
            let made = self.host.new_data(meta, None).map_err(|error| error.to_string())?;
            let Obj::Data(data) = &*made else { return Ok(()) };
            let date = source.map_or(date, |place| date.max(self.sources[place].date + 1));
            if let Some(place) = object.field("дата") { data.fields.borrow_mut()[place] = Value::Date(date) }
            self.header(data, object, number, false);
            let rows = match source { Some(place) => self.take(data, object, place), None => self.sections(data, object) };
            self.totals(data, object);
            match self.write(&made, Some(if posts { "Проведение" } else { "Запись" })) {
                Ok(()) => {
                    habit.done.written += 1;
                    habit.done.rows += rows;
                    self.ready.entry(meta).or_default().push(data.id.get());
                    if !posts { return Ok(()) }
                    habit.done.posted += 1;
                    habit.refused = 0;
                    if *takes { habit.takes = true } else if rows > 0 { self.offer(data, meta, date) }
                    return Ok(());
                }
                Err(refusal) => { habit.done.refusal.get_or_insert(refusal); }
            }
        }
        if !posts { return Ok(()) }
        habit.refused += 1;
        // it stays as a draft, as it does with people
        let made = self.host.new_data(meta, None).map_err(|error| error.to_string())?;
        let Obj::Data(data) = &*made else { return Ok(()) };
        if let Some(place) = object.field("дата") { data.fields.borrow_mut()[place] = Value::Date(date) }
        self.header(data, object, number, false);
        let rows = self.sections(data, object);
        self.totals(data, object);
        if self.write(&made, Some("Запись")).is_ok() {
            habit.done.written += 1;
            habit.done.rows += rows;
            self.ready.entry(meta).or_default().push(data.id.get());
        }
        Ok(())
    }
    /// A document with something left to take.
    fn source(&mut self) -> Option<usize> {
        if self.sources.is_empty() { return None }
        let place = self.random.below(self.sources.len());
        Some(place)
    }
    fn offer(&mut self, data: &Data, meta: usize, date: i64) {
        let rows = data.tabs.iter().enumerate().flat_map(|(tab, set)| match &**set {
            Obj::RecordSet(set) => set.rows.borrow().iter().filter_map(|row| match &**row { Obj::Record(row) => Some((tab, row.fields.borrow().clone())), _ => None }).collect(),
            _ => vec![],
        }).collect();
        let source = Source { date, header: data.fields.borrow().clone(), rows, meta, uses: 0 };
        if self.sources.len() < SOURCES { self.sources.push(source) } else { let place = self.random.below(SOURCES); self.sources[place] = source }
    }
    /// The same warehouse and the same goods, a quarter of the quantity.
    fn take(&mut self, data: &Data, object: &MetaObj, place: usize) -> usize {
        let from = self.meta(self.sources[place].meta);
        {
            let mut fields = data.fields.borrow_mut();
            for (field, slot) in object.fields.iter().zip(fields.iter_mut()).filter(|(field, _)| field.role != Role::Std && !field.ty.refs.is_empty()) {
                if let Some(same) = from.fields.iter().position(|other| other.low == field.low && other.ty.refs == field.ty.refs) { *slot = self.sources[place].header[same].clone() }
            }
        }
        let mut count = 0;
        for (number, tab) in object.tabs.iter().enumerate() {
            let taken: Vec<Vec<Value>> = self.sources[place].rows.iter()
                .filter(|(other, _)| tab.fields.iter().any(|field| !field.ty.refs.is_empty() && from.tabs[*other].fields.iter().any(|same| same.low == field.low && same.ty.refs == field.ty.refs)))
                .map(|(other, row)| {
                    let mut fields: Vec<Value> = tab.fields.iter().map(|field| match from.tabs[*other].fields.iter().position(|same| same.low == field.low && same.ty == field.ty) {
                        Some(same) if is_quantity(&field.low) => match &row[same] { Value::Num(whole) => Value::Num((*whole / Decimal::from(USES + 1)).floor().max(Decimal::ONE)), other => other.clone() },
                        Some(same) => row[same].clone(),
                        None => db::default(&field.ty),
                    }).collect();
                    products(&tab.fields, &mut fields);
                    fields
                }).collect();
            count += taken.len();
            self.put(data, object, number, taken);
        }
        self.sources[place].uses += 1;
        if self.sources[place].uses >= USES { self.sources.swap_remove(place); }
        count
    }

    /// Fields of an object itself.
    fn header(&mut self, data: &Data, object: &MetaObj, number: usize, is_folder: bool) {
        let mut fields = data.fields.borrow().clone();
        for (place, field) in object.fields.iter().enumerate() {
            let found = match (field.role, field.low.as_str()) {
                (Role::Std, "наименование") => Some(Value::Str(self.name(object, number, is_folder).into())),
                (Role::Std, "код") if !object.autonumber => Some(if object.code_text { Value::Str(format!("{:0wide$}", number + 1, wide = object.code_len.clamp(1, 9)).into()) } else { Value::int(number as i64 + 1) }),
                (Role::Std, "владелец") => self.reference(field, &object.fields, &fields),
                (Role::Std, "родитель") if !is_folder => {
                    let place = data.meta;
                    let Some(folders) = self.folders.get(&place) else { continue };
                    self.random.pick(folders).map(|id| Value::Ref(place, *id))
                }
                (Role::Std, _) => None,
                _ if is_folder => None,
                // what a module or the configuration has filled stays
                _ if !fields[place].eq(&db::default(&field.ty)) => None,
                _ => self.value(field, &object.fields, &fields, false),
            };
            if let Some(found) = found { fields[place] = db::fit(&field.ty, &found) }
        }
        *data.fields.borrow_mut() = fields;
    }
    /// Rows of all tabular sections; how many there are.
    fn sections(&mut self, data: &Data, object: &MetaObj) -> usize {
        let mut count = 0;
        for (number, tab) in object.tabs.iter().enumerate() {
            let many = if object.kind == Kind::Document { 1 + self.random.below(8) } else { self.random.below(3) };
            let rows = (0..many).map(|_| {
                let mut fields: Vec<Value> = tab.fields.iter().map(|field| db::default(&field.ty)).collect();
                for (place, field) in tab.fields.iter().enumerate().filter(|(_, field)| field.role != Role::Std) {
                    if let Some(found) = self.value(field, &tab.fields, &fields, false) { fields[place] = db::fit(&field.ty, &found) }
                }
                products(&tab.fields, &mut fields);
                fields
            }).collect();
            count += many;
            self.put(data, object, number, rows);
        }
        count
    }
    fn put(&self, data: &Data, object: &MetaObj, tab: usize, rows: Vec<Vec<Value>>) {
        if let Obj::RecordSet(set) = &*data.tabs[tab] {
            debug_assert_eq!(set.meta, data.meta, "a tabular section of {}", object.name);
            *set.rows.borrow_mut() = rows.into_iter().map(|fields| Rc::new(Obj::Record(Record { meta: data.meta, tab: Some(tab), fields: fields.into(), more: Default::default() }))).collect();
        }
    }
    /// The sum of a document is that of its rows, if it has any.
    fn totals(&self, data: &Data, object: &MetaObj) {
        let mut sum = Decimal::ZERO;
        for (tab, set) in object.tabs.iter().zip(&data.tabs) {
            let (Some(place), Obj::RecordSet(set)) = (tab.fields.iter().position(|field| is_sum(&field.low)), &**set) else { continue };
            for row in set.rows.borrow().iter() { if let Obj::Record(row) = &**row { if let Value::Num(number) = &row.fields.borrow()[place] { sum += *number } } }
        }
        if sum.is_zero() { return }
        if let Some(place) = object.fields.iter().position(|field| field.role != Role::Std && field.ty.num.is_some() && is_sum(&field.low)) { data.fields.borrow_mut()[place] = Value::Num(sum) }
    }

    /// A value for a field; `None` leaves it empty.
    fn value(&mut self, field: &Field, fields: &[Field], had: &[Value], must: bool) -> Option<Value> {
        let (low, kind) = (field.low.as_str(), &field.ty);
        if kind.store || kind.sys.is_some() { return None }
        let must = must || field.required;
        if !kind.refs.is_empty() { return if must || self.random.chance(85) { self.reference(field, fields, had) } else { None } }
        if kind.any { return None }
        if let Some(digits) = kind.num { return Some(Value::Num(self.number(field, digits))) }
        if kind.boolean { return Some(Value::Bool(self.random.chance(30))) }
        if kind.date { return Some(Value::Date(self.until - self.random.between(0, DAYS) * DAY)) }
        if kind.str.is_some() && (must || self.random.chance(if has(low, &["коммент", "comment", "описан", "примеч"]) { 10 } else { 60 })) { return Some(Value::Str(self.text(low).into())) }
        None
    }
    fn number(&mut self, field: &Field, digits: u32) -> Decimal {
        let low = field.low.as_str();
        let found = if is_quantity(low) { self.random.between(4, 100) }
            else if is_price(low) { self.random.between(10, 5000) * 100 }
            else if is_sum(low) { self.random.between(10, 50_000) * 100 }
            else if has(low, &["процент", "ставка", "скидка", "percent", "rate"]) { self.random.between(0, 20) }
            else { self.random.between(1, 1000) };
        let found = Decimal::from(found).round_dp(digits);
        let rule = field.rule.as_deref();
        let found = rule.and_then(|rule| rule.max).map_or(found, |most| found.min(most));
        rule.and_then(|rule| rule.min).map_or(found, |least| found.max(least))
    }
    /// Phones, addresses and numbers here belong to nobody.
    fn text(&mut self, low: &str) -> String {
        let number = self.random.between(1, 999_999);
        if has(low, &["телефон", "phone"]) { format!("+998 00 {:03}-{:02}-{:02}", number % 1000, number / 1000 % 100, number / 100_000) }
        else if has(low, &["почта", "email", "mail"]) { format!("test{number}@example.com") }
        else if has(low, &["инн", "tin"]) { format!("000{number:06}") }
        else if has(low, &["штрихкод", "barcode"]) { barcode(number) }
        else if has(low, &["адрес", "address"]) { format!("ул. Примерная, {}", number % 200 + 1) }
        else if has(low, &["артикул", "sku"]) { format!("А-{number:06}") }
        else { format!("Тест {number}") }
    }
    fn name(&mut self, object: &MetaObj, number: usize, is_folder: bool) -> String {
        let low = object.low.as_str();
        let number = number + 1;
        let word = |random: &mut Random, list: &[&'static str]| random.pick(list).copied().unwrap_or_default();
        if is_folder { return format!("Группа {number}") }
        if has(low, &["контрагент", "партнер", "клиент", "поставщик", "customer", "supplier", "partner"]) { return format!("{} «{} {number}»", word(&mut self.random, FORMS), word(&mut self.random, COMPANIES)) }
        if has(low, &["сотрудник", "физическ", "пользовател", "employee", "person"]) { return format!("{} {} {number}", word(&mut self.random, SURNAMES), word(&mut self.random, NAMES)) }
        if has(low, &["товар", "номенклатур", "product", "goods", "item"]) { return format!("{} {} {number}", word(&mut self.random, GOODS), word(&mut self.random, SORTS)) }
        format!("{} {number}", crate::ui::label(&object.name))
    }
    /// A thing of one of the types; one with an owner belongs to what another field has: a contract of that partner.
    fn reference(&mut self, field: &Field, fields: &[Field], had: &[Value]) -> Option<Value> {
        let kinds: Vec<usize> = field.ty.refs.iter().copied().filter(|meta| !self.meta(*meta).values.is_empty() || self.ready.contains_key(meta)).collect();
        let meta = *self.random.pick(&kinds)?;
        let object = self.meta(meta);
        if let Some(owner) = object.field("владелец").map(|place| &object.fields[place].ty.refs) {
            let near = fields.iter().zip(had).filter(|(other, _)| other.ty.refs.iter().any(|kind| owner.contains(kind))).find_map(|(_, value)| match value { Value::Ref(kind, id) if *id != [0; 16] => Some((*kind, *id)), _ => None });
            if let Some(near) = near { let list = self.owned.get(&(meta, near))?; return self.random.pick(list).map(|id| Value::Ref(meta, *id)) }
        }
        match self.ready.get(&meta) {
            Some(list) => self.random.pick(list).map(|id| Value::Ref(meta, *id)),
            None => self.random.pick(&object.values).map(|value| Value::Ref(meta, value.2)),
        }
    }
}
/// The sum of a row is its quantity by its price.
fn products(fields: &[Field], row: &mut [Value]) {
    let place = |test: fn(&str) -> bool| fields.iter().position(|field| field.ty.num.is_some() && test(&field.low));
    let (Some(quantity), Some(price), Some(sum)) = (place(is_quantity), place(is_price), place(is_sum)) else { return };
    if let (Value::Num(many), Value::Num(cost)) = (&row[quantity], &row[price]) { row[sum] = db::fit(&fields[sum].ty, &Value::Num(*many * *cost)) }
}
/// EAN-13 that begins with 20: such codes a shop gives for itself.
fn barcode(number: i64) -> String {
    let body = format!("20{number:010}");
    let sum: u32 = body.bytes().enumerate().map(|(place, digit)| u32::from(digit - b'0') * if place % 2 == 0 { 1 } else { 3 }).sum();
    format!("{body}{}", (10 - sum % 10) % 10)
}
