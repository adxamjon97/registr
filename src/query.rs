//! The query language -> SQL. What is not supported yet is an error, never a silent difference.
use std::cell::RefCell;
use crate::db::{from_sql, mix, to_sql, Db, Sql, R};
use crate::lexer::{lex, Sym, Tok, Token};
use crate::meta::{Config, Kind, MetaObj, Role, Ty};
use crate::objects::{Key, Node, Obj, RowKind, Rows};
use crate::value::Value;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use crate::interp::Interp;
#[path = "access.rs"]
pub(crate) mod access;
use access::Fence;
#[path = "sift.rs"]
mod sift;
#[path = "scalar.rs"]
pub(crate) mod scalar;
#[path = "grouping.rs"]
mod grouping;
#[path = "walks.rs"]
mod walks;
#[path = "summing.rs"]
mod summing;
use summing::{summary, E};
#[path = "trace.rs"]
mod trace;
#[path = "performer.rs"]
mod performer;
#[path = "beside.rs"]
mod beside;
#[path = "late.rs"]
mod late;
use late::{by_names, fill, first_of, gather, of_first, Nest, Nests};
#[path = "query_check.rs"]
pub mod check;
pub(crate) use trace::DOC;

#[derive(Debug, Clone)]
pub(crate) enum Q {
    Path(Vec<Sym>), Param(Sym), Const(Value), Star(Option<Sym>), Not(Box<Q>), Neg(Box<Q>),
    Bin(&'static str, Box<Q>, Box<Q>), Case(Vec<(Q, Q)>, Option<Box<Q>>), Func(String, Vec<Q>, bool),
    Cast(Box<Q>, Vec<Sym>, Vec<u32>), In(Vec<Q>, Vec<Q>, Option<Box<Union>>), InTree(Box<Q>, Vec<Q>, Option<Box<Union>>), Between(Box<Q>, Box<Q>, Box<Q>),
    Like(Box<Q>, Box<Q>), IsNull(Box<Q>, bool), RefIs(Box<Q>, Vec<Sym>), Val(Vec<Sym>),
    /// `Т.Товары.(Товар, Количество)`: the reference of the owner, the tabular section, its fields.
    Nested(Vec<Sym>, Sym, Vec<(Q, Option<Sym>)>),
    /// `ВЫРАЗИТЬ(…).Статус`: attributes of what an expression gives.
    Dot(Box<Q>, Vec<Sym>),
}
#[derive(Debug, Clone)]
pub(crate) enum Tbl { Named(Vec<Sym>, Vec<Option<Q>>), Sub(Box<Union>) }
#[derive(Debug, Clone)]
pub(crate) struct Src { t: Tbl, alias: Sym, join: Option<(&'static str, Option<Q>)>, /** How many of the next sources are joined to this one before it is joined itself. */ inner: usize }
#[derive(Debug, Clone, Default)]
pub(crate) struct Sel { /** `РАЗРЕШЕННЫЕ` */ allowed: bool, distinct: bool, top: Option<u64>, /** Rows left out before `top`, see `window`. */ skip: u64, fields: Vec<(Q, Option<Sym>)>, into: Option<Sym>, from: Vec<Src>, filter: Option<Q>, group: Vec<Q>, having: Option<Q> }
#[derive(Debug, Clone, Default)]
pub(crate) struct Union { parts: Vec<(bool, Sel)>, order: Vec<Order>, totals: Option<Totals>, /** `ИНДЕКСИРОВАТЬ ПО`: the fields, and whether `УНИКАЛЬНО`. */ index: Vec<(Vec<Q>, bool)>, /** `ДЛЯ ИЗМЕНЕНИЯ`: the tables; none are all of the query. */ update: Option<Vec<Vec<Sym>>> }
#[derive(Debug, Clone)]
pub(crate) struct Totals { sums: Vec<(Q, Option<Sym>)>, overall: bool, by: Vec<By> }
/// `УПОРЯДОЧИТЬ ПО q [ИЕРАРХИЯ] [УБЫВ]`
#[derive(Debug, Clone)]
pub(crate) struct Order { q: Q, desc: bool, tree: bool }
/// One field of `ИТОГИ ПО`. `tree`: `ИЕРАРХИЯ`, and whether only it. `periods`: `ПЕРИОДАМИ(…)`, the kind of a period and its two ends.
#[derive(Debug, Clone)]
pub(crate) struct By { q: Q, name: Option<Sym>, tree: Option<bool>, periods: Option<(String, [Option<Q>; 2])> }
#[derive(Debug)]
enum Item { Select(Union), Drop(Sym) }

const KW: &[(&str, &str)] = &[
    ("select", "выбрать"), ("allowed", "разрешенные"), ("разрешённые", "разрешенные"), ("distinct", "различные"), ("top", "первые"), ("as", "как"),
    ("into", "поместить"), ("from", "из"), ("where", "где"), ("group", "сгруппировать"), ("by", "по"), ("on", "по"), ("having", "имеющие"),
    ("order", "упорядочить"), ("union", "объединить"), ("all", "все"), ("totals", "итоги"), ("left", "левое"), ("right", "правое"),
    ("full", "полное"), ("inner", "внутреннее"), ("outer", "внешнее"), ("join", "соединение"), ("and", "и"), ("or", "или"), ("not", "не"),
    ("in", "в"), ("between", "между"), ("like", "подобно"), ("is", "есть"), ("refs", "ссылка"), ("case", "выбор"), ("when", "когда"),
    ("then", "тогда"), ("else", "иначе"), ("end", "конец"), ("desc", "убыв"), ("asc", "возр"), ("drop", "уничтожить"), ("true", "истина"),
    ("false", "ложь"), ("undefined", "неопределено"), ("null", "null"), ("index", "индексировать"), ("cast", "выразить"), ("value", "значение"),
    ("for", "для"), ("update", "изменения"), ("only", "только"), ("periods", "периодами"), ("overall", "общие"), ("escape", "спецсимвол"), ("autoorder", "автоупорядочивание"), ("hierarchy", "иерархии"),
    ("isnull", "естьnull"), ("sum", "сумма"), ("count", "количество"), ("min", "минимум"), ("max", "максимум"), ("avg", "среднее"),
    ("substring", "подстрока"), ("upper", "врег"), ("lower", "нрег"), ("stringlength", "длинастроки"), ("trimall", "сокрлп"), ("strfind", "стрнайти"), ("strreplace", "стрзаменить"), ("datetime", "датавремя"), ("beginofperiod", "началопериода"), ("endofperiod", "конецпериода"),
    ("dateadd", "добавитькдате"), ("datediff", "разностьдат"), ("year", "год"), ("month", "месяц"), ("day", "день"), ("hour", "час"),
    ("presentation", "представление"), ("refpresentation", "представлениессылки"), ("recordautonumber", "автономерзаписи"),
    ("catalog", "справочник"), ("document", "документ"), ("enum", "перечисление"), ("accumulationregister", "регистрнакопления"),
    ("informationregister", "регистрсведений"), ("balance", "остатки"), ("turnovers", "обороты"), ("balanceandturnovers", "остаткииобороты"),
    ("slicelast", "срезпоследних"), ("slicefirst", "срезпервых"), ("emptyref", "пустаяссылка"), ("ref", "ссылка"), ("changes", "изменения"),
    ("constant", "константа"), ("constants", "константы"), ("chartofcharacteristictypes", "планвидовхарактеристик"), ("exchangeplan", "планобмена"), ("businessprocess", "бизнеспроцесс"),
    ("task", "задача"), ("documentjournal", "журналдокументов"), ("chartofaccounts", "плансчетов"), ("chartofcalculationtypes", "планвидоврасчета"), ("calculationregister", "регистррасчета"), ("sequence", "последовательность"), ("boundaries", "границы"), ("actualactionperiod", "фактическийпериоддействия"), ("scheduledata", "данныеграфика"), ("accountingregister", "регистрбухгалтерии"),
    ("drcrturnovers", "оборотыдткт"), ("tasksbyperformer", "задачипоисполнителю"), ("recordswithextdimensions", "движенияссубконто"),
];
pub(crate) fn ru(s: &str) -> &str { KW.iter().find(|k| k.0 == s).map_or(s, |k| k.1) }

/// A column by its Russian or English name: `Description`, `QuantityBalance`.
fn column<'a>(c: &'a [Col], low: &str) -> Option<&'a Col> {
    let at = |n: &str| c.iter().find(|c| c.low == n);
    at(low).or_else(|| at(ru(low))).or_else(|| at(crate::meta::std_ru(low)?)).or_else(|| c.iter().find(|c| shortly(&c.low, &c.ty, low))).or_else(|| {
        const TAIL: [(&str, &str); 14] = [("openingbalancedr", "начальныйостатокдт"), ("openingbalancecr", "начальныйостатоккт"), ("closingbalancedr", "конечныйостатокдт"), ("closingbalancecr", "конечныйостатоккт"), ("openingbalance", "начальныйостаток"), ("closingbalance", "конечныйостаток"),
            ("balancedr", "остатокдт"), ("balancecr", "остатоккт"), ("turnoverdr", "оборотдт"), ("turnovercr", "обороткт"), ("balance", "остаток"), ("turnover", "оборот"), ("receipt", "приход"), ("expense", "расход")];
        TAIL.iter().find_map(|(e, r)| at(&format!("{}{r}", low.strip_suffix(e)?)))
    })
}
/// Whether `Имя` is the column `СсылкаИмя` of an unnamed `Т.Ссылка.Имя`: working modules call it so.
pub(crate) fn shortly(col: &str, ty: &Ty, low: &str) -> bool { ty.short && ["ссылка", "ref"].iter().any(|r| col.strip_prefix(r) == Some(low)) }
/// The place of a column by its name.
fn place_of(cols: &[Col], low: &str) -> Option<usize> { cols.iter().position(|c| c.low == low).or_else(|| cols.iter().position(|c| shortly(&c.low, &c.ty, low))) }
/// The words of a path that name its column: all but the table. `source`: whether a table is called so.
fn own_words<'p>(p: &'p [Sym], source: &dyn Fn(&str) -> bool) -> &'p [Sym] {
    if p.len() > 1 && source(&p[0].low) { return &p[1..] }
    // `РегистрСведений.Курсы.Валюта`: the table by its whole name
    if p.len() > 2 && Kind::by_word(ru(&p[0].low)).is_some() && source(&p[1].low) { &p[2..] } else { p }
}
/// Whether an unnamed column is `Ссылка.Имя`.
fn through_ref(own: &[Sym]) -> bool { own.len() == 2 && ru(&own[0].low) == "ссылка" }
struct P { t: Vec<Token>, i: usize }
impl P {
    fn peek(&self) -> &Tok { &self.t[self.i].tok }
    fn at(&self, n: usize) -> &str { match self.t.get(self.i + n).map(|t| &t.tok) { Some(Tok::Ident(s)) => ru(&s.low), Some(Tok::P(p)) => p, _ => "" } }
    fn next(&mut self) { if self.i + 1 < self.t.len() { self.i += 1; } }
    fn eat(&mut self, w: &str) -> bool { let y = self.at(0) == w; if y { self.next(); } y }
    fn need(&mut self, w: &str) -> R<()> { if self.eat(w) { Ok(()) } else { self.err(w) } }
    fn err<T>(&self, w: &str) -> R<T> { Err(format!("Запрос, строка {}: ожидается {w}, а здесь {:?}", self.t[self.i].line, self.peek())) }
    fn ident(&mut self) -> R<Sym> { if let Tok::Ident(s) = self.peek().clone() { self.next(); Ok(s) } else { self.err("имя") } }
    fn path(&mut self) -> R<Vec<Sym>> { let mut v = vec![self.ident()?]; while self.at(0) == "." && self.at(1) != "(" { self.next(); v.push(self.ident()?); } Ok(v) }
    fn int(&mut self) -> R<u64> { if let Tok::Num(n) = self.peek().clone() { self.next(); n.to_string().parse().map_err(|_| format!("Запрос, строка {}: нужно целое число", self.t[self.i].line)) } else { self.err("число") } }

    fn batch(&mut self) -> R<Vec<Item>> {
        let mut out = vec![];
        loop {
            while self.eat(";") {}
            if matches!(self.peek(), Tok::Eof) { return if out.is_empty() { self.err("ВЫБРАТЬ") } else { Ok(out) }; }
            out.push(if self.eat("уничтожить") { Item::Drop(self.ident()?) } else { Item::Select(self.union()?) });
            if !matches!(self.peek(), Tok::Eof) && self.at(0) != ";" { return self.err("; или конец запроса"); }
        }
    }
    fn union(&mut self) -> R<Union> {
        let (mut parts, mut update, mut index) = (self.select()?, None, vec![]);
        self.for_update(&mut update)?;
        while self.eat("объединить") {
            let all = self.eat("все");
            let mut more = self.select()?;
            // one of the sets, and the queries before them, stay without repeats
            if more.len() > 1 && !all { let u = Union { parts: more, ..Default::default() }; more = vec![(false, Sel { fields: vec![(Q::Star(None), None)], from: vec![Src { t: Tbl::Sub(Box::new(u)), alias: Sym::new("Наборы"), join: None, inner: 0 }], ..Default::default() })] }
            more[0].0 = all;
            parts.extend(more);
            self.for_update(&mut update)?;
        }
        let (mut order, mut totals) = (vec![], None);
        loop {
            if self.eat("упорядочить") {
                self.need("по")?;
                loop {
                    let q = self.expr()?;
                    let mut tree = self.hierarchy();
                    let desc = self.eat("убыв");
                    if !desc { self.eat("возр"); }
                    tree |= self.hierarchy();
                    order.push(Order { q, desc, tree });
                    if !self.eat(",") { break; }
                }
            } else if self.eat("индексировать") {
                self.need("по")?;
                index = self.index()?;
            } else if self.eat("автоупорядочивание") {
            } else if self.eat("итоги") {
                let mut t = Totals { sums: vec![], overall: false, by: vec![] };
                while !self.eat("по") {
                    let q = self.expr()?;
                    let named = self.eat("как") || matches!(self.peek(), Tok::Ident(_)) && self.at(0) != "по";
                    t.sums.push((q, if named { Some(self.ident()?) } else { None }));
                    if !self.eat(",") && self.at(0) != "по" { return self.err("ПО"); }
                }
                loop {
                    if self.eat("общие") { t.overall = true; } else { let b = self.total_by()?; t.by.push(b); }
                    if !self.eat(",") { break; }
                }
                totals = Some(t);
            } else if self.at(0) == "для" { self.for_update(&mut update)?;
            } else {
                if parts.iter().any(|p| grouping::split(&p.1)) || matches!(&parts[0].1.from[..], [Src { alias, .. }] if &*alias.name == "Наборы") { grouping::order(&parts, &mut order) }
                return Ok(Union { parts, order, totals, index, update });
            }
        }
    }
    fn hierarchy(&mut self) -> bool { self.eat("иерархии") || self.eat("иерархия") }
    /// `<поля> [УНИКАЛЬНО] | НАБОРАМ ((<поля>) [УНИКАЛЬНО], …)`
    fn index(&mut self) -> R<Vec<(Vec<Q>, bool)>> {
        let mut out = vec![];
        if matches!(self.at(0), "наборам" | "sets") && self.at(1) == "(" {
            self.next();
            self.next();
            loop {
                let f = match self.expr()? { Q::Func(n, a, _) if n == "(" => a, q => vec![q] };
                out.push((f, self.eat("уникально") || self.eat("unique")));
                if !self.eat(",") { break }
            }
            self.need(")")?;
            return Ok(out);
        }
        let mut f = vec![];
        loop { f.push(self.expr()?); if !self.eat(",") { break; } }
        out.push((f, self.eat("уникально") || self.eat("unique")));
        Ok(out)
    }
    /// `ДЛЯ ИЗМЕНЕНИЯ [таблицы]` belongs to automatic locks; under managed ones it changes nothing.
    fn for_update(&mut self, to: &mut Option<Vec<Vec<Sym>>>) -> R<()> {
        if !self.eat("для") { return Ok(()); }
        self.need("изменения")?;
        self.eat("of");
        let mut t = vec![];
        if matches!(self.peek(), Tok::Ident(_)) && !self.clause() { loop { t.push(self.path()?); if !self.eat(",") { break; } } }
        // without names: every table
        match to { Some(l) if !l.is_empty() && !t.is_empty() => l.extend(t), Some(l) => l.clear(), None => *to = Some(t) }
        Ok(())
    }
    /// A word that begins the next part of a query.
    fn clause(&self) -> bool { matches!(self.at(0), "объединить" | "упорядочить" | "итоги" | "индексировать" | "автоупорядочивание" | "для") }
    /// `<поле> [[ТОЛЬКО] ИЕРАРХИЯ | ПЕРИОДАМИ(<период>[, начало[, конец]])] [[КАК] <имя>]`
    fn total_by(&mut self) -> R<By> {
        let mut b = By { q: self.sum()?, name: None, tree: None, periods: None };
        loop {
            if self.eat("только") { if !self.hierarchy() { return self.err("ИЕРАРХИЯ"); } b.tree = Some(true); }
            else if self.hierarchy() { b.tree = Some(false); }
            else if self.at(0) == "периодами" && self.at(1) == "(" {
                self.next();
                self.next();
                let p = self.ident()?;
                let p = ru(&p.low).to_string();
                if crate::value::next_period(0, &p).is_none() { return Err(format!("Запрос: ПЕРИОДАМИ: нет вида периода «{p}»")); }
                let mut ends = [None, None];
                for e in &mut ends { if self.eat(",") && !matches!(self.at(0), "," | ")") { *e = Some(self.expr()?); } }
                self.need(")")?;
                b.periods = Some((p, ends));
            }
            else if self.eat("как") || matches!(self.peek(), Tok::Ident(_)) && !self.clause() && b.name.is_none() { b.name = Some(self.ident()?); }
            else { break }
        }
        if b.tree.is_some() && b.periods.is_some() { return Err("Запрос: ИЕРАРХИЯ и ПЕРИОДАМИ для одного поля вместе нельзя".into()); }
        Ok(b)
    }
    /// `ГРУППИРУЮЩИМ НАБОРАМ ((<поля>), …)`; `()` is a set of all rows.
    fn sets(&mut self) -> R<Option<Vec<Vec<Q>>>> {
        if !(matches!(self.at(0), "группирующим" | "grouping") && matches!(self.at(1), "наборам" | "sets")) { return Ok(None) }
        self.next();
        self.next();
        self.need("(")?;
        let mut out = vec![];
        loop {
            if self.at(0) == "(" && self.at(1) == ")" { self.next(); self.next(); out.push(vec![]) }
            else { out.push(match self.expr()? { Q::Func(n, a, _) if n == "(" => a, q => vec![q] }) }
            if !self.eat(",") { break }
        }
        self.need(")")?;
        Ok(Some(out))
    }
    /// A query; with grouping sets there are several.
    fn select(&mut self) -> R<Vec<(bool, Sel)>> {
        self.need("выбрать")?;
        let (mut s, mut sets) = (Sel::default(), None);
        loop {
            if self.eat("разрешенные") { s.allowed = true } else if self.eat("различные") { s.distinct = true } else if self.at(0) == "первые" { self.next(); s.top = Some(self.int()?) } else { break }
        }
        s.fields = self.fields()?;
        if self.eat("поместить") { s.into = Some(self.ident()?); }
        if self.eat("из") {
            loop {
                self.source(&mut s.from, None)?;
                if !self.eat(",") { break; }
            }
        }
        if self.eat("где") { s.filter = Some(self.expr()?); }
        if self.eat("сгруппировать") { self.need("по")?; if let Some(v) = self.sets()? { sets = Some(v) } else { loop { s.group.push(self.expr()?); if !self.eat(",") { break; } } } }
        if self.eat("имеющие") { s.having = Some(self.expr()?); }
        if let Some(v) = sets { return grouping::sets(s, v) }
        grouping::plain(&mut s);
        Ok(vec![(true, s)])
    }
    fn fields(&mut self) -> R<Vec<(Q, Option<Sym>)>> {
        let mut out = vec![];
        loop {
            let q = if self.eat("*") { Q::Star(None) } else if self.at(1) == "." && self.at(2) == "*" { let a = self.ident()?; self.next(); self.next(); Q::Star(Some(a)) } else { self.expr()? };
            let named = self.eat("как") || matches!(self.peek(), Tok::Ident(_)) && !matches!(self.at(0), "из" | "поместить" | "где" | "объединить" | "упорядочить" | "сгруппировать" | "имеющие" | "итоги" | "индексировать" | "для" | "автоупорядочивание");
            out.push((q, if named { Some(self.ident()?) } else { None }));
            if !self.eat(",") { return Ok(out); }
        }
    }
    fn source(&mut self, out: &mut Vec<Src>, join: Option<&'static str>) -> R<()> {
        let t = if self.eat("(") { let u = self.union()?; self.need(")")?; Tbl::Sub(Box::new(u)) } else if self.eat("&") {
            // a table of values: it is in the database under this name before the query runs
            let n = self.ident()?;
            Tbl::Named(vec![Sym { name: format!("&{}", n.name).into(), low: format!("&{}", n.low).into() }], vec![])
        } else {
            let p = self.path()?;
            let mut a = vec![];
            if self.eat("(") && !self.eat(")") {
                loop {
                    a.push(if matches!(self.at(0), "," | ")") { None } else { Some(self.expr()?) });
                    if self.eat(")") { break; }
                    self.need(",")?;
                }
            }
            Tbl::Named(p, a)
        };
        let named = self.eat("как") || matches!(self.peek(), Tok::Ident(_)) && !matches!(self.at(0), "левое" | "правое" | "полное" | "внутреннее" | "соединение" | "по" | "где" | "сгруппировать" | "имеющие" | "упорядочить" | "объединить" | "итоги" | "индексировать" | "для" | "автоупорядочивание");
        let alias = if named { self.ident()? } else {
            // without an alias: the last word of the name (`РегистрНакопления.Х.Остатки` -> `ХОстатки`)
            match &t { Tbl::Sub(_) => return self.err("псевдоним вложенного запроса"), Tbl::Named(p, _) => Sym::new(p[if p.len() > 1 { 1 } else { 0 }..].iter().map(|s| &*s.name).collect::<String>().trim_start_matches('&')) }
        };
        out.push(Src { t, alias, join: join.map(|j| (j, None)), inner: 0 });
        loop {
            // a comma before a join is let through, as the platform does
            if self.at(0) == "," && matches!(self.at(1), "левое" | "правое" | "полное" | "внутреннее" | "соединение") { self.next() }
            let k = match self.at(0) {
                "левое" => "LEFT JOIN", "правое" => "RIGHT JOIN", "полное" => "FULL JOIN", "внутреннее" | "соединение" => "JOIN", _ => break,
            };
            if !self.eat("соединение") { self.next(); self.eat("внешнее"); self.need("соединение")?; }
            let j = out.len();
            self.source_one(out, k)?;
            out[j].inner = out.len() - j - 1;
            self.need("по")?;
            let on = self.expr()?;
            if let Some(x) = &mut out[j].join { x.1 = Some(on); }
        }
        Ok(())
    }
    /// The right side of a join: a source, and what is joined to it before `ПО`.
    fn source_one(&mut self, out: &mut Vec<Src>, k: &'static str) -> R<()> { self.source(out, Some(k)) }

    fn expr(&mut self) -> R<Q> { let mut l = self.and()?; while self.eat("или") { l = Q::Bin("OR", l.into(), self.and()?.into()); } Ok(l) }
    fn and(&mut self) -> R<Q> { let mut l = self.not()?; while self.eat("и") { l = Q::Bin("AND", l.into(), self.not()?.into()); } Ok(l) }
    fn not(&mut self) -> R<Q> { if self.eat("не") { Ok(Q::Not(self.not()?.into())) } else { self.cmp() } }
    fn cmp(&mut self) -> R<Q> {
        let l = self.sum()?;
        let op = match self.at(0) { "=" => "=", "<>" => "<>", "<" => "<", "<=" => "<=", ">" => ">", ">=" => ">=", _ => "" };
        // `А <> ИСТИНА В (…)`: the right side is a condition itself
        if !op.is_empty() { self.next(); let r = self.sum()?; let r = if self.at(0) == "в" { self.within(r)? } else { r }; return Ok(Q::Bin(op, l.into(), r.into())); }
        self.within(l)
    }
    /// What may follow an expression to make a condition of it, a comparison aside.
    fn within(&mut self, l: Q) -> R<Q> {
        let not = self.at(0) == "не" && matches!(self.at(1), "в" | "между" | "подобно");
        if not { self.next(); }
        let q = if self.eat("в") {
            let tree = self.eat("иерархии");
            self.need("(")?;
            let left = match l { Q::Func(n, a, _) if n == "(" => a, l => vec![l] };
            if self.at(0) == "выбрать" { let u = self.union()?; self.need(")")?; if tree { Q::InTree(several(left), vec![], Some(Box::new(u))) } else { Q::In(left, vec![], Some(Box::new(u))) } } else {
                let mut v = vec![];
                loop { v.push(self.expr()?); if !self.eat(",") { break; } }
                self.need(")")?;
                if tree { Q::InTree(several(left), v, None) } else { Q::In(left, v, None) }
            }
        } else if self.eat("между") { let a = self.sum()?; self.need("и")?; Q::Between(l.into(), a.into(), self.sum()?.into()) }
        else if self.eat("подобно") {
            let mask = self.sum()?;
            Q::Like(l.into(), if self.eat("спецсимвол") { Q::Func("спецсимвол".into(), vec![mask, self.prim()?], false).into() } else { mask.into() })
        }
        else if self.at(0) == "есть" { self.next(); let n = self.eat("не"); self.need("null")?; Q::IsNull(l.into(), !n) }
        else if self.at(0) == "ссылка" { self.next(); Q::RefIs(l.into(), self.path()?) }
        else { return Ok(l) };
        Ok(if not { Q::Not(q.into()) } else { q })
    }
    fn sum(&mut self) -> R<Q> { let mut l = self.mul()?; loop { let o = if self.eat("+") { "+" } else if self.eat("-") { "-" } else { return Ok(l) }; l = Q::Bin(o, l.into(), self.mul()?.into()); } }
    fn mul(&mut self) -> R<Q> { let mut l = self.prim()?; loop { let o = if self.eat("*") { "*" } else if self.eat("/") { "/" } else { return Ok(l) }; l = Q::Bin(o, l.into(), self.prim()?.into()); } }
    fn prim(&mut self) -> R<Q> {
        if self.eat("-") { return Ok(Q::Neg(self.prim()?.into())); }
        if self.eat("&") {
            let mut n = self.ident()?;
            // `&Период.ДатаНачала`: only in expressions of data composition
            while self.eat(".") { let r = self.ident()?; n = Sym::new(&format!("{}.{}", n.name, r.name)); }
            return Ok(Q::Param(n));
        }
        if self.eat("(") {
            let q = self.expr()?;
            if self.eat(")") { return Ok(q); }
            let mut v = vec![q];
            while self.eat(",") { v.push(self.expr()?); }
            self.need(")")?;
            return Ok(Q::Func("(".into(), v, false));
        }
        match self.peek().clone() {
            Tok::Num(n) => { self.next(); return Ok(Q::Const(Value::Num(n))); }
            Tok::Str(s) => { self.next(); return Ok(Q::Const(Value::Str(s))); }
            Tok::Ident(_) => {}
            _ => return self.err("выражение"),
        }
        let w = self.at(0).to_string();
        match w.as_str() {
            "истина" => { self.next(); return Ok(Q::Const(Value::Bool(true))) }
            "ложь" => { self.next(); return Ok(Q::Const(Value::Bool(false))) }
            "неопределено" => { self.next(); return Ok(Q::Const(Value::Undefined)) }
            "null" => { self.next(); return Ok(Q::Const(Value::Null)) }
            "выбор" => {
                self.next();
                let base = if self.at(0) != "когда" { Some(self.expr()?) } else { None };
                let (mut a, mut o) = (vec![], None);
                while self.eat("когда") {
                    let c = self.expr()?;
                    self.need("тогда")?;
                    let c = match &base { Some(b) => Q::Bin("=", b.clone().into(), c.into()), None => c };
                    a.push((c, self.expr()?));
                }
                if self.eat("иначе") { o = Some(Box::new(self.expr()?)); }
                self.need("конец")?;
                return Ok(Q::Case(a, o));
            }
            _ => {}
        }
        if self.at(1) != "(" {
            let mut p = self.path()?;
            // `Модуль.Функция(…)`: only in expressions of data composition
            if self.eat("(") { let (a, d) = self.args()?; return Ok(Q::Func(p.iter().map(|s| &*s.low).collect::<Vec<_>>().join("."), a, d)); }
            if !self.eat(".") { return Ok(Q::Path(p)); }
            self.need("(")?;
            let mut f = self.fields()?;
            self.need(")")?;
            let tab = p.pop().ok_or("Запрос: нет табличной части")?;
            // `ПУСТАЯТАБЛИЦА.(Номер, Товар)`: the names only, for a part of a union that has no such section
            if p.is_empty() && matches!(&*tab.low, "пустаятаблица" | "emptytable") { return Ok(Q::Nested(p, tab, f)) }
            // inside of `Т.Товары.(…)` the section may be named once more: `Товары.Товар`
            for f in &mut f { grouping::turn(&mut f.0, &mut |q| { if let Q::Path(p) = q { if p.len() > 1 && p[0].low == tab.low { p.remove(0); } } true }) }
            p.push(Sym::new("Ссылка"));
            return Ok(Q::Nested(p, tab, f));
        }
        self.next();
        self.next();
        if w == "значение" { let p = self.path()?; self.need(")")?; return Ok(Q::Val(p)); }
        if w == "выразить" {
            let q = self.expr()?;
            // `Выразить(…, "Число(15, 2)")` in data composition
            let quoted = if self.eat(",") { let Tok::Str(s) = self.peek().clone() else { return self.err("тип в кавычках") }; self.next(); Some(s) } else { self.need("как")?; None };
            let (t, n) = match quoted { Some(s) => P { t: lex(&s, true)?, i: 0 }.a_type()?, None => self.a_type()? };
            self.need(")")?;
            let q = Q::Cast(q.into(), t, n);
            let mut rest = vec![];
            while self.eat(".") { rest.push(self.ident()?); }
            return Ok(if rest.is_empty() { q } else { Q::Dot(q.into(), rest) });
        }
        let (a, d) = self.args()?;
        Ok(Q::Func(w, a, d))
    }
    fn a_type(&mut self) -> R<(Vec<Sym>, Vec<u32>)> {
        let t = self.path()?;
        let mut n = vec![];
        if self.eat("(") { loop { n.push(self.int()? as u32); if !self.eat(",") { break; } } self.need(")")?; }
        Ok((t, n))
    }
    /// Parameters of a function after the bracket, and whether `РАЗЛИЧНЫЕ` stands before them.
    fn args(&mut self) -> R<(Vec<Q>, bool)> {
        let d = self.eat("различные");
        let mut a = vec![];
        if !self.eat(")") {
            loop { a.push(if self.eat("*") { Q::Star(None) } else if matches!(self.at(0), "," | ")") { Q::Const(Value::Undefined) } else { self.expr()? }); if !self.eat(",") { break; } }
            self.need(")")?;
        }
        Ok((a, d))
    }
}

/// `(А, Б)`
fn several(mut v: Vec<Q>) -> Box<Q> { if v.len() == 1 { v.remove(0).into() } else { Q::Func("(".into(), v, false).into() } }

#[derive(Clone)]
struct Col { name: String, low: String, ty: Ty, /** A tabular section of the reference this column holds, with its fields: its rows are read when the outermost query has its own. */ tab: Option<Nests> }
struct Scope { alias: String, low: String, cols: Vec<Col> }
type Scopes<'s> = Vec<&'s [Scope]>;
/// Temporary tables: name -> (SQL name, columns).
#[derive(Default)]
struct Temps { map: HashMap<String, (String, Vec<Col>)>, n: usize, /** They outlive the query: their names are not used again. */ kept: bool, sink: Option<Sink> }
/// Takes so many rows at a time of the last query of a text; what is left of them comes as the result. A query with totals or tabular sections gives all its rows at once.
#[derive(Clone)]
pub(crate) struct Sink { pub every: usize, pub to: Rc<dyn Fn(&Interp, Rows) -> crate::interp::Res<()>> }
/// `МенеджерВременныхТаблиц`: tables that live between queries. `gone`: where their names go when nobody holds the manager.
#[derive(Default)]
pub struct TempSet { map: RefCell<Vec<Kept>>, gone: Gone }
/// Name as it was written, name in the database, columns.
#[derive(Clone)]
struct Kept { name: String, sql: String, cols: Vec<Col> }
/// Tables nobody needs any more; they are dropped before the next query that has a manager.
pub(crate) type Gone = Rc<RefCell<Vec<String>>>;
impl Drop for TempSet { fn drop(&mut self) { self.gone.borrow_mut().extend(self.map.borrow_mut().drain(..).map(|t| t.sql)) } }
impl TempSet {
    pub(crate) fn new(gone: &Gone) -> TempSet { TempSet { map: RefCell::default(), gone: gone.clone() } }
    pub(crate) fn names(&self) -> Vec<String> { self.map.borrow().iter().map(|t| t.name.clone()).collect() }
    /// `Закрыть`
    pub(crate) fn close(&self) { self.gone.borrow_mut().extend(self.map.borrow_mut().drain(..).map(|t| t.sql)) }
    /// `ПолучитьДанные`
    pub(crate) fn rows(&self, who: &Interp, low: &str) -> R<Rows> {
        let t = self.map.borrow().iter().find(|t| t.name.to_lowercase() == low).cloned().ok_or(format!("Временная таблица «{low}» не найдена"))?;
        let rows = kept_rows(who, &t.sql, &t.cols)?;
        Ok(Rows { cols: t.cols.into_iter().map(|c| (c.name, c.ty)).collect(), rows, ..Default::default() })
    }
}
fn kept_rows(who: &Interp, name: &str, cols: &[Col]) -> R<Vec<Vec<Value>>> {
    let mut out = vec![];
    who.db.each(&format!("SELECT {} FROM {name}", cols.iter().map(|c| format!("\"{}\"", c.name)).collect::<Vec<_>>().join(", ")), &[], &mut |r| { out.push(crate::db::values(&who.cfg, r, cols.iter().map(|c| &c.ty))?); Ok(()) })?;
    Ok(out)
}

struct Tr<'a> { /** Whose rights hide rows; `None`: not known here. */ reader: Option<&'a Interp>, cfg: &'a Config, params: &'a HashMap<String, Value>, binds: Vec<Sql>, temps: &'a Temps, n: usize, lists: &'a HashMap<String, Vec<Value>>, pg: bool, /** Registers are read without totals. */ plain: bool, /** Tells whether the copy by columns is worth it. */ db: Option<&'a crate::db::Db>,
    /// Fields read through a reference: the same path gives the same text, PostgreSQL needs it in GROUP BY.
    memo: HashMap<String, String>,
    /// Tabular sections among the fields of the query, by the number of the column.
    nested: Vec<(usize, Nests)>,
    /// Journals of documents: the database has no tables of theirs, but they have rights of their own.
    journals: Vec<usize>,
    /// The next query is only added up: turnovers of periods nobody reads need not be kept apart.
    coarse: bool,
    /// What the query reads by name when it also counts rows with `КОЛИЧЕСТВО(*)`: resources beside these need not be added up.
    counted: Option<BTreeSet<String>>,
    /// The next table of turnovers is asked only whether it has a row for an item: records are not put into groups.
    lone: bool }

fn null_ty() -> Ty { Ty::default() }
fn number(t: &Ty) -> bool { t.num.is_some() && !t.mixed() }
fn is_text(ty: &Ty) -> bool { ty.str.is_some() && !ty.mixed() }
fn collation(ty: &Ty) -> &'static str { if number(ty) { " COLLATE DEC" } else if is_text(ty) { " COLLATE WORDS" } else { "" } }
/// A text that is counted, not read from a column, has no order of its own: it is told.
fn collated(sql: String, ty: &Ty) -> String {
    let is_column = sql.ends_with('"') && !sql.contains(['(', ' ']);
    if is_text(ty) && !is_column { sql + collation(ty) } else { sql }
}
/// Plain values and `Неопределено` together are values of a composite type: PostgreSQL does not put a text beside the bytes of nothing.
fn with_nothing(mut t: Ty) -> Ty { t.any |= t.refs.is_empty() && t.count() == 1 && t.fine.0.as_ref().is_some_and(|f| f.nothing); t }
/// Several expressions as values of one type.
fn alike(mut v: Vec<(String, Ty)>) -> (Vec<String>, Ty) {
    let t = with_nothing(v.iter().fold(null_ty(), |t, x| t.merge(x.1.clone())));
    if t.mixed() { for x in &mut v { x.0 = mix(std::mem::take(&mut x.0), &x.1) } }
    (v.into_iter().map(|x| x.0).collect(), t)
}
fn ty_of(v: &Value) -> Ty {
    match v { Value::Num(_) => Ty::num(10), Value::Str(_) => Ty::text(0), Value::Date(_) => Ty::date(), Value::Bool(_) => Ty::boolean(), Value::Ref(m, _) => Ty::refs(vec![*m]), Value::Sys(t, _) if &**t == "УникальныйИдентификатор" => Ty { any: true, fine: crate::typing::Exact::of(crate::typing::Fine { others: vec!["уникальныйидентификатор".into()], ..Default::default() }), ..Ty::default() }, Value::Sys(t, _) => crate::builtins::kept(&t.to_lowercase()).map_or(Ty::num(0), Ty::sys), Value::Type(_) => Ty { any: true, ..Ty::default() }, Value::Obj(o) if matches!(**o, Obj::Store(_) | Obj::Types(_)) => Ty { any: true, ..Ty::default() },
        Value::Undefined => Ty { fine: crate::typing::Exact::of(crate::typing::Fine { nothing: true, ..Default::default() }), ..Ty::default() }, _ => null_ty() }
}
/// Whether an expression counts rows: `КОЛИЧЕСТВО(*)`, not inside nested queries.
fn counts_rows(q: &Q) -> bool {
    match q {
        Q::Func(_, v, _) => v.iter().any(|part| matches!(part, Q::Star(_)) || counts_rows(part)),
        Q::Not(a) | Q::Neg(a) | Q::Cast(a, ..) | Q::IsNull(a, _) | Q::RefIs(a, _) | Q::Dot(a, _) => counts_rows(a),
        Q::Bin(_, a, b) | Q::Like(a, b) => counts_rows(a) || counts_rows(b),
        Q::Between(a, b, c) => [a, b, c].into_iter().any(|part| counts_rows(part)),
        Q::Case(v, o) => v.iter().any(|(a, b)| counts_rows(a) || counts_rows(b)) || o.as_ref().is_some_and(|part| counts_rows(part)),
        Q::InTree(a, ..) => counts_rows(a),
        Q::In(a, ..) => a.iter().any(counts_rows),
        _ => false,
    }
}
/// Paths used in an expression (not inside nested queries).
fn paths<'q>(q: &'q Q, out: &mut Vec<&'q [Sym]>, star: &mut bool) {
    match q {
        Q::Nested(p, ..) if p.is_empty() => {}
        Q::Path(p) | Q::Nested(p, ..) => out.push(p),
        Q::Star(_) => *star = true,
        Q::Not(a) | Q::Neg(a) | Q::Cast(a, ..) | Q::IsNull(a, _) | Q::RefIs(a, _) | Q::Dot(a, _) => paths(a, out, star),
        Q::Bin(_, a, b) | Q::Like(a, b) => { paths(a, out, star); paths(b, out, star) }
        Q::Between(a, b, c) => { paths(a, out, star); paths(b, out, star); paths(c, out, star) }
        Q::Case(v, o) => { for (a, b) in v { paths(a, out, star); paths(b, out, star) } if let Some(o) = o { paths(o, out, star) } }
        // COUNT(*) does not read columns, but it counts rows of the full table
        Q::Func(_, v, _) => for a in v { if !matches!(a, Q::Star(_)) { paths(a, out, star) } },
        // a nested query may read columns of this one: take them all
        Q::InTree(a, v, u) => { for x in std::iter::once(&**a).chain(v) { paths(x, out, star) } if u.is_some() { *star = true } }
        Q::In(a, v, u) => { for x in a.iter().chain(v) { paths(x, out, star) } if u.is_some() { *star = true } }
        _ => {}
    }
}

const PERIODS: [&str; 10] = ["Год", "Полугодие", "Квартал", "Месяц", "Декада", "Неделя", "День", "Час", "Минута", "Секунда"];
/// Fields that `Периодичность` adds to a virtual table: expression and column. `used`: which columns the query reads.
fn periods(q: Option<&Q>, alias: &str, m: &MetaObj, used: &dyn Fn(&str) -> bool) -> R<Vec<(String, Col)>> {
    let col = |n: &str, ty: Ty| (format!("{alias}.\"{n}\""), Col { name: n.into(), low: n.to_lowercase(), ty, tab: None });
    let Some(q) = q else { return Ok(vec![]) };
    if let Some(q) = trace::inner(q) {
        let mut v = periods(q, alias, m, used)?;
        if !v.iter().any(|x| x.1.low == "регистратор") { v.push(col("Регистратор", m.field("регистратор").map(|i| m.fields[i].ty.clone()).unwrap_or_default())) }
        return Ok(v);
    }
    let Q::Path(p) = q else { return Err("Запрос: периодичность задаётся словом".into()) };
    if p.len() != 1 { return Err("Запрос: периодичность задаётся словом".into()); }
    let of = |n: &str| m.field(&n.to_lowercase()).map(|i| m.fields[i].ty.clone()).unwrap_or_default();
    let trunc = |per: &str| format!("date_trunc({alias}.\"Период\", '{per}')");
    Ok(match ru(&p[0].low) {
        "период" | "period" => vec![],
        "регистратор" | "recorder" => vec![col("Период", Ty::date()), col("Регистратор", of("Регистратор"))],
        "запись" | "record" => vec![col("Период", Ty::date()), col("Регистратор", of("Регистратор")), col("НомерСтроки", Ty::num(0))],
        // the coarse ones first: the rows are put in order by them
        "авто" | "auto" => {
            let mut v: Vec<(String, Col)> = PERIODS.iter().map(|n| (trunc(&n.to_lowercase()), col(&format!("Период{n}"), Ty::date()).1)).filter(|x| used(&x.1.name)).collect();
            for (n, ty) in [("Период", Ty::date()), ("Регистратор", of("Регистратор")), ("НомерСтроки", Ty::num(0))] { if used(n) { v.push(col(n, ty)) } }
            v
        }
        per if crate::value::trunc(0, per).is_some() => vec![(trunc(per), col("Период", Ty::date()).1)],
        _ => return Err(format!("Запрос: периодичность «{}» пока не поддерживается", p[0].name)),
    })
}
/// `ОстаткиИОбороты` with recorders: their place in time is needed, or a running balance would go in the order of references.
fn ordered<'a>(used: &'a dyn Fn(&str) -> bool) -> impl Fn(&str) -> bool + 'a { move |n| used(n) || n == "Регистратор" && used("НомерСтроки") || n == "Период" && (used("Регистратор") || used("НомерСтроки")) }
/// `МетодДополнения`: whether the balance at the beginning of the period is shown without movements, too.
fn borders(q: Option<&Q>) -> R<bool> {
    match q {
        None => Ok(true),
        Some(Q::Path(p)) if p.len() == 1 && matches!(&*p[0].low, "движения" | "movements" | "records") => Ok(false),
        Some(Q::Path(p)) if p.len() == 1 && matches!(&*p[0].low, "движенияиграницыпериода" | "recordsandperiodboundaries") => Ok(true),
        _ => Err("Запрос: метод дополнения: Движения или ДвиженияИГраницыПериода".into()),
    }
}
fn keys_of(x: &[String]) -> impl Iterator<Item = &str> { x.iter().map(|x| x.as_str()) }
/// How far apart, in seconds, records of one row may be, by the expressions of its periods; `None` outside: each record is needed.
fn grain<'a>(x: impl Iterator<Item = &'a str>) -> Option<Option<i64>> {
    let mut all: Option<i64> = None;
    for x in x {
        let (_, unit) = x.contains("date_trunc(r.\"Период\", '").then(|| x.split_once("date_trunc(r.\"Период\", '")).flatten()?;
        let unit = match unit.split('\'').next()? { "месяц" | "квартал" | "полугодие" | "год" => crate::columns::MONTHLY, "день" | "неделя" | "декада" => 86_400, "час" => 3600, "минута" => 60, _ => return None };
        all = Some(match all { Some(a) if a != 0 && (unit == 0 || a < unit) => a, _ => unit });
    }
    Some(all)
}
/// Whether a period of a virtual table is made of whole months.
fn monthly(x: &str) -> bool { ["месяц", "квартал", "полугодие", "год"].iter().any(|p| x.ends_with(&format!(", '{p}')"))) }
/// The alias of a nested query that data composition wraps around the one of a data set: fields nobody reads are left out together with their groups, as it is done there.
pub(crate) const COMPOSED: &str = "НаборДанныхКомпоновки";
fn prune(u: &mut Union, want: &BTreeSet<String>) {
    let names: Vec<Option<String>> = u.parts[0].1.fields.iter().map(|(q, n)| n.as_ref().map(|n| n.low.to_string()).or_else(|| if let Q::Path(p) = q { Some(p[if p.len() > 1 { 1 } else { 0 }..].iter().map(|s| &*s.low).collect()) } else { None })).collect();
    if u.parts.iter().any(|p| p.1.fields.len() != names.len() || p.1.top.is_some() || grouping::split(&p.1) || p.1.fields.iter().any(|f| matches!(f.0, Q::Star(_) | Q::Nested(..)))) || names.iter().any(|n| n.is_none()) { return }
    let mut keep: Vec<bool> = names.iter().map(|n| n.as_ref().is_some_and(|n| want.contains(n))).collect();
    if !keep.contains(&true) { keep[0] = true }
    if keep.iter().all(|k| *k) { return }
    u.order.clear();
    let print = |q: &Q| format!("{q:?}").to_lowercase();
    for (_, s) in &mut u.parts {
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut s.fields).into_iter().zip(&keep).enumerate().map(|(i, ((q, n), k))| ((q, n.or_else(|| names[i].as_ref().map(|n| Sym::new(n)))), *k)).partition(|x| x.1);
        s.fields = kept.into_iter().map(|x| x.0).collect();
        let before = s.group.len();
        let gone: Vec<String> = gone.iter().map(|x| print(&x.0 .0)).collect();
        let left: Vec<String> = s.fields.iter().map(|f| print(&f.0)).collect();
        s.group.retain(|g| { let g = print(g); !gone.contains(&g) || left.iter().any(|l| l.contains(&g)) });
        if before > 0 && s.group.is_empty() {
            // no groups are left: still no row when there is no data
            let mut sums = false;
            for f in &s.fields { walk(&f.0, &mut |q| sums |= matches!(q, Q::Func(n, ..) if matches!(n.as_str(), "сумма" | "количество" | "минимум" | "максимум" | "среднее"))); }
            if sums { let some = Q::Bin(">", Q::Func("количество".into(), vec![Q::Star(None)], false).into(), Q::Const(Value::int(0)).into()); s.having = Some(match s.having.take() { Some(h) => Q::Bin("AND", h.into(), some.into()), None => some }) } else { s.distinct = true }
        }
    }
}

impl Q { fn sums(&self) -> bool { let mut y = false; walk(self, &mut |q| y |= matches!(q, Q::Func(n, ..) if matches!(n.as_str(), "сумма" | "количество" | "минимум" | "максимум" | "среднее"))); y } }
impl Tr<'_> {
    /// NULL is less than any value, as in SQLite; PostgreSQL thinks otherwise and is told.
    fn turn(&self, desc: bool, nulls: bool) -> &'static str { match (desc, self.pg && nulls) { (false, false) => "", (true, false) => " DESC", (false, true) => " NULLS FIRST", (true, true) => " DESC NULLS LAST" } }
    fn bind(&mut self, v: &Value) -> R<String> {
        let v = to_sql(self.cfg, v)?;
        let i = self.binds.iter().position(|b| *b == v).unwrap_or_else(|| { self.binds.push(v); self.binds.len() - 1 });
        Ok(format!("?{}", i + 1))
    }
    fn union(&mut self, u: &Union, outer: &Scopes) -> R<(String, Vec<Col>)> {
        if u.totals.is_some() { return Err("Запрос: ИТОГИ здесь нельзя".into()); }
        let single = u.parts.len() == 1;
        // rows that look the same are thrown away by `ОБЪЕДИНИТЬ`
        let coarse = std::mem::take(&mut self.coarse) && u.parts.iter().skip(1).all(|p| p.0);
        let before = self.nested.len();
        let mut parts = u.parts.iter().map(|(_, s)| { self.coarse = coarse; self.select(s, outer, if single { &u.order } else { &[] }) }).collect::<R<Vec<_>>>()?;
        if single { return Ok(parts.remove(0)); }
        let mut cols = parts[0].1.clone();
        if parts.iter().any(|p| p.1.len() != cols.len()) { return Err("Запрос: разное количество полей в объединении".into()); }
        self.nested.truncate(before);
        for (i, c) in cols.iter_mut().enumerate() { c.tab = gather(&parts, i)?; if let Some(t) = &c.tab { self.nested.push((i, t.clone())) } let short = c.ty.short; c.ty = with_nothing(parts.iter().fold(null_ty(), |t, p| t.merge(p.1[i].ty.clone()))); c.ty.short = short; }
        let mut sql = String::new();
        for (i, (mut q, c)) in parts.into_iter().enumerate() {
            // the databases take LIMIT only at the end of a union
            if u.parts[i].1.top.is_some() && outer.is_empty() { q = format!("SELECT * FROM ({q}) AS q"); }
            if i > 0 { sql += if u.parts[i].0 { " UNION ALL " } else { " UNION " } }
            let list: Vec<(String, bool)> = c.iter().zip(&cols).map(|(c, t)| { let n = format!("\"{}\"", c.name); if self.pg && c.ty.count() == 0 && !c.ty.any && c.ty.fine.0.is_none() { (self.no_value(&t.ty), true) } else if t.ty.mixed() { let m = mix(n.clone(), &c.ty); let y = m != n; (m, y) } else { (n, false) } }).collect();
            if list.iter().any(|l| l.1) { sql += &format!("SELECT {} FROM ({q}) AS q", list.iter().zip(&cols).map(|(l, c)| format!("{} AS \"{}\"", l.0, c.name)).collect::<Vec<_>>().join(", ")) } else { sql += &q }
        }
        if !u.order.is_empty() {
            let mut o = vec![];
            let mut join = String::new();
            for x in &u.order {
                let q = of_first(&u.parts[0].1, &cols, &x.q);
                let scope = [Scope { alias: "q".into(), low: String::new(), cols: cols.clone() }];
                let (key, ty) = self.expr(&q, &vec![&scope[..]]).map_err(|x| format!("{x} (порядок объединения задают поля его первой части)"))?;
                if x.tree { let trees = self.trees(&ty); if !trees.is_empty() { o.push(self.branch(&trees, None, &key, x.desc, &mut join)?) } }
                o.push(format!("{key}{}{}", collation(&ty), self.turn(x.desc, true)));
            }
            sql = format!("SELECT q.* FROM ({sql}) AS q{join} ORDER BY {}", o.join(", "));
        }
        Ok((sql, cols))
    }
    fn select(&mut self, s: &Sel, outer: &Scopes, order: &[Order]) -> R<(String, Vec<Col>)> {
        if let Some(s) = grouping::over_tabs(self.cfg, s) { return self.select(&s, outer, order) }
        if let Some((s, order)) = beside::sections(self.cfg, s, order) { return self.select(&s, outer, &order) }
        let sums = s.fields.iter().any(|f| f.0.sums());
        let coarse = std::mem::take(&mut self.coarse) && !s.distinct && s.top.is_none() && s.group.is_empty() && s.having.is_none() && !sums;
        // which columns of the sources the query reads: virtual tables group by the used dimensions only
        let (mut used, mut star, mut is_counted) = (vec![], false, false);
        for q in s.fields.iter().map(|f| &f.0).chain(&s.filter).chain(&s.group).chain(&s.having).chain(order.iter().map(|o| &o.q)).chain(s.from.iter().filter_map(|f| f.join.as_ref()?.1.as_ref())) { paths(q, &mut used, &mut star); is_counted |= counts_rows(q); }
        let (mut from, mut scopes) = (String::new(), Vec::<Scope>::new());
        // sources that must have no row: the number of the condition, the table, its name
        let mut absent = Vec::<(usize, String, String)>::new();
        // `ends`: after which source a join is over, its condition, whether it has a bracket
        let (mut ons, mut ends) = (vec![], Vec::<(usize, usize, bool)>::new());
        for (i, f) in s.from.iter().enumerate() {
            self.n += 1;
            let alias = format!("t{}", self.n);
            let read: Option<BTreeSet<String>> = if star { None } else {
                Some(used.iter().filter_map(|p| if p.len() > 1 && p[0].low == f.alias.low { Some(p[1].low.to_string()) } else { Some(p[0].low.to_string()) }).collect())
            };
            // rows are counted in the whole table, with all its dimensions
            let (want, counted) = if is_counted { (None, read) } else { (read, None) };
            self.lone = self.asks_absence(s, f, want.as_ref().or(counted.as_ref()));
            let is_lone = self.lone;
            self.counted = counted;
            let slim = match (&f.t, &want) { (Tbl::Sub(u), Some(w)) if &*f.alias.name == COMPOSED => { let mut u = u.clone(); prune(&mut u, w); Some(Tbl::Sub(u)) } _ => None };
            self.coarse = coarse || sums && slim.is_some();
            let t = self.table(slim.as_ref().unwrap_or(&f.t), want.as_ref(), outer);
            self.coarse = false;
            self.counted = None;
            let is_lone = is_lone && !std::mem::take(&mut self.lone);
            let (t, cols) = t?;
            let j = match &f.join { None if i == 0 => "", None => " CROSS JOIN ", Some((k, _)) => k };
            from += &format!(" {j} {}{t} AS {alias}", if f.inner > 0 { "(" } else { "" });
            if is_lone { absent.push((ons.len(), t.clone(), alias.clone())) }
            if f.join.is_some() { ends.push((i + f.inner, ons.len(), f.inner > 0)); ons.push(f.join.as_ref().and_then(|j| j.1.clone())); }
            while let Some((e, k, b)) = ends.pop() { if e > i { ends.push((e, k, b)); break } from += &format!("{} ON \u{1}{k}\u{1}", if b { ")" } else { "" }); }
            scopes.push(Scope { alias, low: f.alias.low.to_string(), cols });
        }
        let mut all: Scopes = vec![&scopes];
        all.extend(outer);
        let mut without = String::new();
        for (i, on) in ons.iter().enumerate() {
            let q = match on { Some(q) => self.bool(q, &all)?, None => "1=1".into() };
            from = from.replace(&format!("\u{1}{i}\u{1}"), &q);
            // the first record found is enough to leave the item out, while a join would go through all of them
            if let Some((_, table, alias)) = absent.iter().find(|one| one.0 == i) {
                from = from.replacen(&format!("{table} AS {alias}"), &format!("(SELECT * FROM {table} AS e WHERE 1 = 0) AS {alias}"), 1);
                without += &format!(" AND NOT EXISTS (SELECT 1 FROM {table} AS {alias} WHERE {q})");
            }
        }
        let (mut out, mut cols) = (vec![], Vec::<Col>::new());
        for (q, name) in &s.fields {
            if let Q::Star(a) = q {
                for sc in scopes.iter().filter(|x| a.as_ref().is_none_or(|a| x.low == *a.low)) {
                    for c in &sc.cols { if let Some(t) = &c.tab { self.nested.push((cols.len(), t.clone())) } out.push(format!("{}.\"{}\"", sc.alias, c.name)); cols.push(c.clone()); }
                }
                continue;
            }
            let whole = self.whole_tab(q, &all);
            if let Q::Nested(p, tab, f) = whole.as_ref().unwrap_or(q) {
                if !outer.is_empty() || s.distinct || !s.group.is_empty() || s.into.is_some() { return Err(format!("Запрос: табличная часть «{}» здесь нельзя", tab.name)); }
                let (x, ty, of) = if p.is_empty() { ("NULL".into(), null_ty(), None) } else {
                    let (x, ty) = self.path(p, &all)?;
                    let [m] = ty.refs[..] else { return Err(format!("Запрос: поле «{}» не табличная часть одного объекта", tab.name)) };
                    if !self.cfg.objects[m].tabs.iter().any(|t| *t.low == *tab.low) { return Err(format!("Запрос: поле «{}» не найдено", tab.name)) }
                    (x, ty, Some(m))
                };
                let nests = Nests::new(vec![Nest { of, tab: tab.clone(), fields: f.clone() }]);
                self.nested.push((cols.len(), nests.clone()));
                let name = name.as_ref().unwrap_or(tab).name.to_string();
                out.push(x);
                cols.push(Col { low: name.to_lowercase(), name, ty, tab: Some(nests) });
                continue;
            }
            let (x, mut ty) = self.expr(q, &all)?;
            let own = if let (Q::Path(p), None) = (q, name) { own_words(p, &|n| all.iter().any(|l| l.iter().any(|s| s.low == n))) } else { &[] };
            ty.short = through_ref(own);
            let name = match name { Some(n) => n.name.to_string(), None if own.is_empty() => format!("Поле{}", cols.len() + 1), None => own.iter().map(|s| &*s.name).collect() };
            // the rows of a tabular section that a nested query has among its fields
            let tab = if let Q::Path(p) = q { let (of, n) = match &p[..] { [n] => (None, n), [a, n] => (Some(&a.low), n), _ => (None, &p[0]) }; if p.len() > 2 { None } else { scopes.iter().filter(|s| of.is_none_or(|a| *s.low == **a)).flat_map(|s| &s.cols).find(|c| *c.low == *n.low).and_then(|c| c.tab.clone()) } } else { None };
            if let Some(t) = &tab { self.nested.push((cols.len(), t.clone())) }
            out.push(x);
            cols.push(Col { low: name.to_lowercase(), name, ty, tab });
        }
        let mut order = order.to_vec();
        for o in &mut order {
            if matches!(&o.q, Q::Path(p) if p.len() == 1 && place_of(&cols, &p[0].low).is_some()) { continue }
            let Some(q) = by_names(s, &o.q) else { continue };
            // a field of a table comes before a name of the same kind
            let n = self.binds.len();
            if self.expr(&o.q, &all).is_err() { o.q = q }
            self.binds.truncate(n);
        }
        let order = &order[..];
        let mut groups: Vec<String> = s.group.iter().map(|q| Ok(self.expr(q, &all)?.0)).collect::<R<_>>()?;
        if !groups.is_empty() || sums || s.having.is_some() {
            for q in s.fields.iter().map(|f| &f.0).chain(&s.having) { self.grouped(q, &mut groups, &all)? }
            for q in order.iter().map(|o| &o.q) { if !matches!(q, Q::Path(p) if p.len() == 1 && place_of(&cols, &p[0].low).is_some()) { self.grouped(q, &mut groups, &all)? } }
        }
        let mut seen = BTreeSet::new();
        for c in &mut cols { let (own, mut k) = (c.name.clone(), 0); while !seen.insert(c.low.clone()) { k += 1; c.name = format!("{own}{k}"); c.low = c.name.to_lowercase(); } }
        let mut list: Vec<String> = out.iter().zip(&cols).map(|(x, c)| format!("{} AS \"{}\"", collated(x.clone(), &c.ty), c.name)).collect();
        // the order by a hierarchy needs the tree beside the rows: they are sorted from outside, by hidden columns
        let mut around = None;
        let chosen = |q: &Q| matches!(q, Q::Path(p) if p.len() == 1 && place_of(&cols, &p[0].low).is_some());
        let mut unseen = false;
        if order.iter().any(|o| o.tree || s.distinct && !chosen(&o.q)) {
            let (mut join, mut by) = (String::new(), vec![]);
            let grouped = &groups;
            for (n, o) in order.iter().enumerate() {
                let hit = match &o.q { Q::Path(p) if p.len() == 1 => place_of(&cols, &p[0].low), _ => None };
                let (x, ty) = match hit { Some(i) => (out[i].clone(), cols[i].ty.clone()), None => self.expr(&o.q, &all)? };
                let mut hidden = |x: String, name: String| -> R<String> {
                    if let Some(i) = out.iter().position(|o| *o == x) { return Ok(format!("q.\"{}\"", cols[i].name)); }
                    if !grouped.is_empty() && !grouped.contains(&x) && !o.q.sums() { return Err("Запрос: поле порядка по иерархии должно быть среди полей выборки или группировки".into()); }
                    unseen = true;
                    list.push(format!("{x} AS \"{name}\""));
                    Ok(format!("q.\"{name}\""))
                };
                let key = match hit { Some(i) => format!("q.\"{}\"", cols[i].name), None => hidden(x, format!("#{n}"))? };
                if o.tree {
                    // of an attribute: the tree of its owner, every level in the order of the attribute
                    let path = match hit { Some(i) if !s.fields.iter().any(|f| matches!(f.0, Q::Star(_))) => Some(&s.fields[i].0), Some(_) => None, None => Some(&o.q) };
                    let mut trees = self.trees(&ty);
                    let mut of = None;
                    if let (true, Some(Q::Path(p))) = (trees.is_empty(), path) { if let Some((x, t, a)) = self.owner(p, &all) { trees = t; of = Some((hidden(x, format!("#r{n}"))?, a)); } }
                    if !trees.is_empty() { let (k, a) = of.unwrap_or((key.clone(), String::new())); by.push(self.branch(&trees, Some(&*a).filter(|a| !a.is_empty()), &k, o.desc, &mut join)?); }
                }
                by.push(format!("{key}{}{}", collation(&ty), self.turn(o.desc, true)));
            }
            around = Some((join, by));
        }
        let mut sql = format!("SELECT {}{}", if s.distinct { "DISTINCT " } else { "" }, list.join(", "));
        if !from.is_empty() { sql += &format!(" FROM{from}"); }
        if let Some(q) = &s.filter { sql += &format!(" WHERE {}{without}", self.bool(q, &all)?); sql += &self.sifted(&s.from, &scopes, q)?; }
        if !s.group.is_empty() {
            let told = |group: &String| out.iter().position(|field| field == group).map_or(group.clone(), |at| collated(group.clone(), &cols[at].ty));
            sql += &format!(" GROUP BY {}", groups.iter().map(told).collect::<Vec<_>>().join(", "));
        }
        if let Some(q) = &s.having {
            sql += &format!(" HAVING {}", self.bool(q, &all)?);
            // one group of all rows, and no field that would say so
            if groups.is_empty() && !sums && around.is_none() { sql = format!("SELECT {} FROM ({}) AS q", cols.iter().map(|c| format!("q.\"{0}\" AS \"{0}\"", c.name)).collect::<Vec<_>>().join(", "), sql.replacen("SELECT ", "SELECT COUNT(*) AS \"#n\", ", 1)); }
        }
        if let Some((join, by)) = around {
            sql = if s.distinct && unseen { first_of(&sql, &join, &cols, &by) } else { format!("SELECT {} FROM ({sql}) AS q{join} ORDER BY {}", cols.iter().map(|c| format!("q.\"{0}\" AS \"{0}\"", c.name)).collect::<Vec<_>>().join(", "), by.join(", ")) };
        } else if !order.is_empty() {
            let mut o = vec![];
            for Order { q, desc: d, .. } in order {
                // an alias of a field wins over a column of a table
                let hit = match q { Q::Path(p) if p.len() == 1 => place_of(&cols, &p[0].low), _ => None };
                let (x, ty) = match hit { Some(i) => (format!("{}", i + 1), cols[i].ty.clone()), None => self.expr(q, &all)? };
                // a column of the only table has a value in every row, and its index must be of use
                let what = match hit { Some(i) if !s.fields.iter().any(|f| matches!(f.0, Q::Star(_))) => &s.fields[i].0, _ => q };
                let own = matches!((&s.from[..], what), ([Src { t: Tbl::Named(t, _), alias, .. }], Q::Path(p)) if t.len() > 1 && (p.len() == 1 || p.len() == 2 && p[0].low == alias.low));
                // a place in the list is a number for PostgreSQL, and the column keeps its order
                let order = if self.pg && hit.is_some() { "" } else { collation(&ty) };
                o.push(format!("{x}{order}{}", self.turn(*d, !own)));
            }
            sql += &format!(" ORDER BY {}", o.join(", "));
        }
        if let Some(n) = s.top { sql += &format!(" LIMIT {n}"); if s.skip > 0 { sql += &format!(" OFFSET {}", s.skip); } }
        if (s.top.is_some() || !order.is_empty()) && !outer.is_empty() { sql = format!("SELECT * FROM ({sql}) AS q"); }
        Ok((sql, cols))
    }
    /// Types of a field that are trees.
    fn trees(&self, ty: &Ty) -> Vec<usize> { ty.refs.iter().copied().filter(|r| self.cfg.objects[*r].field("родитель").is_some()).collect() }
    /// The item of a tree an attribute belongs to: `Т.Товар.Наименование`, or `Т.Наименование` of the catalog itself.
    fn owner(&mut self, p: &[Sym], sc: &Scopes) -> Option<(String, Vec<usize>, String)> {
        let (last, up) = p.split_last()?;
        for up in [up.to_vec(), [up, &[Sym::new("Ссылка")]].concat()] {
            if up.is_empty() { continue }
            let Ok((x, ty)) = self.path(&up, sc) else { continue };
            let t = self.trees(&ty);
            if t.iter().any(|t| self.cfg.objects[*t].field(&last.low).is_some()) { return Some((x, t, last.low.to_string())); }
        }
        None
    }
    /// Joins the trees to the rows and gives what to sort by: numbers of the item among its neighbours on every level, so parents stand before children.
    fn branch(&mut self, trees: &[usize], by: Option<&str>, key: &str, desc: bool, join: &mut String) -> R<String> {
        self.n += 1;
        let h = format!("h{}", self.n);
        let fields: Vec<(String, Ty)> = trees.iter().map(|t| { let m = &self.cfg.objects[*t]; match by.and_then(|b| m.field(b)) { Some(i) => (format!("c.\"{}\"", m.fields[i].name), m.fields[i].ty.clone()), None => ("NULL".into(), null_ty()) } }).collect();
        let (x, ty) = alike(fields);
        let parts: Vec<String> = trees.iter().zip(&x).map(|(t, x)| { let t = self.cfg.objects[*t].table(); format!("SELECT c.\"Ссылка\" AS r, c.\"Родитель\" AS p, {x} AS o, NOT EXISTS (SELECT 1 FROM \"{t}\" u WHERE u.\"Ссылка\" = c.\"Родитель\") AS top FROM \"{t}\" c") }).collect();
        let d = if desc { " DESC" } else { "" };
        let order = if by.is_some() { format!("x.o{}{d}, x.r{d}", collation(&ty)) } else { format!("x.r{d}") };
        // ten digits each: the text of a parent begins the texts of all that is under it
        join.push_str(&format!(" LEFT JOIN (WITH RECURSIVE i(r, p, top, n) AS (SELECT x.r, x.p, x.top, CAST(1000000000 + ROW_NUMBER() OVER (ORDER BY {order}) AS TEXT) FROM ({}) AS x), w(r, k) AS (SELECT i.r, i.n FROM i WHERE i.top UNION ALL SELECT i.r, w.k || i.n FROM w JOIN i ON i.p = w.r) SELECT r, k FROM w) AS {h} ON {h}.r = {key}", parts.join(" UNION ALL ")));
        Ok(format!("COALESCE({h}.k, '')"))
    }
    fn table(&mut self, t: &Tbl, want: Option<&BTreeSet<String>>, outer: &Scopes) -> R<(String, Vec<Col>)> {
        let (p, args) = match t {
            Tbl::Sub(u) => { let n = self.nested.len(); let (q, c) = self.union(u, outer)?; self.nested.truncate(n); return Ok((format!("({q})"), c)); }
            Tbl::Named(p, a) => (p, a),
        };
        let full = || p.iter().map(|s| &*s.name).collect::<Vec<_>>().join(".");
        if p.len() == 1 {
            if !self.temps.map.contains_key(&*p[0].low) && ru(&p[0].low) == "константы" { return self.constants(want); }
            if let (Some(n), false) = (p[0].name.strip_prefix('&'), self.temps.map.contains_key(&*p[0].low)) { return Err(if self.params.contains_key(&p[0].low[1..]) || self.lists.contains_key(&p[0].low[1..]) { format!("Запрос: параметр «{n}» должен быть таблицей значений") } else { format!("Запрос: не задан параметр «{n}»") }) }
            let (n, c) = self.temps.map.get(&*p[0].low).ok_or(format!("Запрос: таблица «{}» не найдена", full()))?;
            return Ok((n.clone(), c.clone()));
        }
        let kind = Kind::by_word(ru(&p[0].low)).filter(|k| !matches!(k, Kind::Report | Kind::Processor)).ok_or(format!("Запрос: таблица «{}» пока не поддерживается", full()))?;
        let at = self.cfg.find(kind, &p[1].low).ok_or(format!("Запрос: таблица «{}» не найдена", full()))?;
        let m = &self.cfg.objects[at];
        let cols = |f: &[crate::meta::Field]| f.iter().map(|f| Col { name: f.name.clone(), low: f.low.clone(), ty: f.ty.clone(), tab: None }).collect::<Vec<_>>();
        if p.len() == 2 {
            if kind == Kind::Enum { return Ok(self.enumeration(m)); }
            if kind == Kind::Journal { self.journals.push(at); return self.journal(m, want); }
            let mut c = cols(&m.fields);
            c.truncate(m.fields.iter().position(|f| f.role == Role::Sub).unwrap_or(c.len()));
            return Ok((format!("\"{}\"", m.table()), c));
        }
        let v = ru(&p[2].low).to_string();
        if let Some(s) = m.tabs.iter().find(|t| *t.low == *p[2].low) {
            let mut c = vec![Col { name: "Ссылка".into(), low: "ссылка".into(), ty: m.fields[0].ty.clone(), tab: None }];
            c.extend(cols(&s.fields));
            return Ok((format!("\"{}_{}\"", m.table(), s.name), c));
        }
        if let Some(r) = self.cfg.find(Kind::Recalc, &format!("{}.{}", p[1].low, p[2].low)).filter(|_| kind == Kind::Calc && p.len() == 3) { let r = &self.cfg.objects[r]; return Ok((format!("\"{}\"", r.table()), cols(&r.fields))); }
        // `Справочник.Товары.Изменения`: registered changes of the object for the nodes of exchange plans
        if v == "изменения" && p.len() == 3 { if let Some(f) = crate::exchange::changes_fields(&self.cfg, at) { return Ok((format!("\"{}\"", crate::exchange::changes_table(m)), cols(&f))); } }
        self.virt(m, &v, args, want, outer).map_err(|x| format!("{x} ({})", full()))
    }
    /// `Константы`: one row, a field for each constant.
    fn constants(&self, want: Option<&BTreeSet<String>>) -> R<(String, Vec<Col>)> {
        let c: Vec<&MetaObj> = self.cfg.objects.iter().filter(|o| o.kind == Kind::Constant && want.is_none_or(|w| w.contains(&o.low))).collect();
        let sql: Vec<String> = c.iter().map(|o| format!("(SELECT \"Значение\" FROM \"{}\") AS \"{}\"", o.table(), o.name)).collect();
        Ok((format!("(SELECT {})", if sql.is_empty() { "1".into() } else { sql.join(", ") }), c.iter().map(|o| Col { name: o.name.clone(), low: o.low.clone(), ty: o.fields[0].ty.clone(), tab: None }).collect()))
    }
    fn enumeration(&self, m: &MetaObj) -> (String, Vec<Col>) {
        let rows: Vec<String> = m.values.iter().enumerate().map(|(i, v)| format!("SELECT x'{}{}' AS \"Ссылка\", dec_add('{i}', '0') AS \"Порядок\"", crate::value::hex(&m.uuid), crate::value::hex(&v.2))).collect();
        let sql = if rows.is_empty() { "SELECT x'' AS \"Ссылка\", dec_add('0', '0') AS \"Порядок\" WHERE 1 = 0".into() } else { rows.join(" UNION ALL ") };
        (format!("({sql})"), vec![Col { name: "Ссылка".into(), low: "ссылка".into(), ty: m.fields[0].ty.clone(), tab: None }, Col { name: "Порядок".into(), low: "порядок".into(), ty: Ty::num(0), tab: None }])
    }
    /// `ЖурналДокументов`: its documents one under another.
    fn journal(&self, m: &MetaObj, want: Option<&BTreeSet<String>>) -> R<(String, Vec<Col>)> {
        let mut names: Vec<(String, Vec<(usize, String)>)> = ["Ссылка", "Дата", "Номер", "ПометкаУдаления", "Проведен"].iter().map(|n| (n.to_string(), m.documents.iter().map(|d| (*d, n.to_string())).collect())).collect();
        names.extend(m.columns.iter().cloned());
        // the field of a document for a column: none gives NULL
        let at = |d: usize, c: &[(usize, String)]| c.iter().find(|x| x.0 == d).and_then(|x| { let o = &self.cfg.objects[d]; o.field(&x.1.to_lowercase()).map(|i| &o.fields[i]) });
        let kind = want.is_none_or(|w| w.contains("тип") || w.contains("type")) && !names.iter().any(|n| n.0.to_lowercase() == "тип");
        let mut cols: Vec<Col> = names.iter().map(|(n, c)| Col { name: n.clone(), low: n.to_lowercase(), ty: m.documents.iter().filter_map(|d| at(*d, c)).fold(null_ty(), |t, f| t.merge(f.ty.clone())), tab: None }).collect();
        let parts: Vec<String> = m.documents.iter().map(|d| {
            let mut list: Vec<String> = names.iter().zip(&cols).map(|((_, src), c)| {
                let x = at(*d, src).map_or_else(|| self.no_value(&c.ty), |f| { let x = format!("d.\"{}\"", f.name); if c.ty.mixed() { mix(x, &f.ty) } else { x } });
                format!("{x} AS \"{}\"", c.name)
            }).collect();
            if kind { let o = &self.cfg.objects[*d]; list.push(format!("type_code({}) AS \"Тип\"", mix("d.\"Ссылка\"".into(), &o.fields[0].ty))) }
            format!("SELECT {} FROM \"{}\" d", list.join(", "), self.cfg.objects[*d].table())
        }).collect();
        if kind { cols.push(Col { name: "Тип".into(), low: "тип".into(), ty: Ty { any: true, ..Ty::default() }, tab: None }) }
        if parts.is_empty() { return Err(format!("Запрос: в журнале «{}» нет документов", m.name)); }
        Ok((format!("({})", parts.join(" UNION ALL ")), cols))
    }
    /// `В ИЕРАРХИИ`: the given items and all that is under them.
    fn tree(&mut self, a: &Q, v: &[Q], u: Option<&Union>, sc: &Scopes) -> R<String> {
        if let Q::Func(n, a, _) = a { if n == "(" { return self.trees_of(a, v, u, sc) } }
        let (x, ty) = self.expr(a, sc)?;
        let seed = match u { Some(u) => { let (s, c) = self.union(u, sc)?; format!("SELECT q.\"{}\" FROM ({s}) AS q", c.first().ok_or("Запрос: нет поля")?.name) } None => self.items(v, sc)?.into_iter().map(|x| format!("SELECT {}", x.0)).collect::<Vec<_>>().join(" UNION ") };
        if seed.is_empty() { return Ok("1 = 0".into()); }
        let steps: Vec<String> = ty.refs.iter().filter_map(|r| { let o = &self.cfg.objects[*r]; o.field("родитель").map(|_| format!("SELECT c.\"Ссылка\", c.\"Родитель\" FROM \"{}\" c", o.table())) }).collect();
        if steps.is_empty() { return Ok(format!("{x} IN ({seed})")); }
        self.n += 1;
        let h = format!("h{}", self.n);
        Ok(format!("{x} IN (WITH RECURSIVE {h}(r) AS (SELECT * FROM ({seed}) AS s UNION SELECT c.\"Ссылка\" FROM ({}) AS c JOIN {h} ON c.\"Родитель\" = {h}.r) SELECT r FROM {h})", steps.join(" UNION ALL ")))
    }
    /// `(А, Б) В ИЕРАРХИИ (…)`: one row of the list has a parent for each field, or the field itself.
    fn trees_of(&mut self, a: &[Q], v: &[Q], u: Option<&Union>, sc: &Scopes) -> R<String> {
        let x = a.iter().map(|q| self.expr(q, sc)).collect::<R<Vec<_>>>()?;
        let count = || String::from("Запрос: в условии В разное количество полей");
        let (seed, cols) = match u {
            Some(u) => { let (s, c) = self.union(u, sc)?; (s, c.into_iter().map(|c| (c.name, c.ty)).collect::<Vec<_>>()) }
            None => {
                let mut rows = vec![];
                let mut t = vec![null_ty(); a.len()];
                for q in v {
                    let Q::Func(n, r, _) = q else { return Err(count()) };
                    if n != "(" || r.len() != a.len() { return Err(count()) }
                    let r = r.iter().map(|q| self.expr(q, sc)).collect::<R<Vec<_>>>()?;
                    for (t, r) in t.iter_mut().zip(&r) { *t = std::mem::take(t).merge(r.1.clone()) }
                    rows.push(format!("SELECT {}", r.iter().enumerate().map(|(i, r)| format!("{} AS \"п{i}\"", r.0)).collect::<Vec<_>>().join(", ")));
                }
                (rows.join(" UNION "), t.into_iter().enumerate().map(|(i, t)| (format!("п{i}"), t)).collect())
            }
        };
        if cols.len() != a.len() { return Err(count()) }
        if x.iter().zip(&cols).any(|(x, c)| x.1.mixed() != c.1.mixed()) { return Err("Запрос: В ИЕРАРХИИ: поля составного типа, нужно ВЫРАЗИТЬ".into()) }
        let (mut with, mut from, mut give) = (vec![], format!("({seed}) AS q"), vec![]);
        for (x, (name, _)) in x.iter().zip(&cols) {
            let steps: Vec<String> = x.1.refs.iter().filter_map(|r| { let o = &self.cfg.objects[*r]; o.field("родитель").map(|_| format!("SELECT c.\"Ссылка\", c.\"Родитель\" FROM \"{}\" c", o.table())) }).collect();
            if steps.is_empty() { give.push(format!("q.\"{name}\"")); continue }
            self.n += 1;
            let h = format!("h{}", self.n);
            with.push(format!("{h}(t, r) AS (SELECT q.\"{name}\", q.\"{name}\" FROM ({seed}) AS q UNION SELECT {h}.t, c.\"Ссылка\" FROM ({}) AS c JOIN {h} ON c.\"Родитель\" = {h}.r)", steps.join(" UNION ALL ")));
            from += &format!(" JOIN {h} ON {h}.t = q.\"{name}\"");
            give.push(format!("{h}.r"));
        }
        let left = x.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(", ");
        Ok(format!("({left}) IN ({}SELECT {} FROM {from})", if with.is_empty() { String::new() } else { format!("WITH RECURSIVE {} ", with.join(", ")) }, give.join(", ")))
    }
    /// The values of a list: a parameter may be an array.
    fn items(&mut self, v: &[Q], sc: &Scopes) -> R<Vec<(String, Ty)>> {
        let mut out = vec![];
        for q in v {
            if let Q::Param(p) = q { if let Some(list) = self.lists.get(&*p.low) { for x in list { out.push((self.bind(x)?, ty_of(x))); } continue; }
                // `В (&Таблица)`: the values of its first column
                if let Some(Value::Obj(o)) = self.params.get(&*p.low) { if let Obj::Table(t) = &**o {
                    let vals: Vec<Value> = t.rows.borrow().iter().filter_map(|r| match &**r { Obj::Row(_, v) => v.borrow().first().cloned(), _ => None }).collect();
                    for x in &vals { out.push((self.bind(x)?, ty_of(x))) }
                    continue;
                } }
            }
            out.push(self.expr(q, sc)?);
        }
        Ok(out)
    }
    /// Whether no record of a register is hidden from the reader: a restriction puts a query in the place of the table, and that has no index.
    fn reads_all(&self, register: &MetaObj) -> bool {
        let place = self.cfg.objects.iter().position(|object| std::ptr::eq(object, register));
        self.reader.zip(place).is_some_and(|(who, place)| !who.limited() || matches!(&*who.grant("read", place), crate::rights::Grant::All))
    }
    /// `ЛЕВОЕ СОЕДИНЕНИЕ РегистрНакопления.Р.Обороты КАК О ПО … = О.Товар ГДЕ О.Товар ЕСТЬ NULL`: only items without records are wanted.
    /// Only for the first dimension, which leads the index of the register, and for the whole time: a period would go through the records of all years.
    fn asks_absence(&self, query: &Sel, source: &Src, read: Option<&BTreeSet<String>>) -> bool {
        if self.plain { return false }
        let (Tbl::Named(path, args), Some(("LEFT JOIN", Some(on))), Some(read)) = (&source.t, &source.join, read) else { return false };
        if path.len() != 3 || ru(&path[2].low) != "обороты" || Kind::by_word(ru(&path[0].low)) != Some(Kind::Accum) || args.iter().take(3).any(Option::is_some) { return false }
        if query.from.iter().any(|other| other.inner > 0 || other.join.as_ref().is_some_and(|join| matches!(join.0, "RIGHT JOIN" | "FULL JOIN"))) { return false }
        let Some(register) = self.cfg.find(Kind::Accum, &path[1].low).map(|at| &self.cfg.objects[at]) else { return false };
        let Some(first) = register.fields.iter().find(|field| field.role == Role::Dim).filter(|field| !field.ty.mixed()) else { return false };
        if register.fields.iter().any(|field| field.role == Role::Res && read.iter().any(|name| name.starts_with(&*field.low))) { return false }
        let is_first = |part: &Q| matches!(part, Q::Path(way) if matches!(&way[..], [table, name] if table.low == source.alias.low && *name.low == *first.low));
        let is_simple = |part: &Q| matches!(part, Q::Path(way) if way.len() == 2 && way[0].low != source.alias.low);
        let all = |condition: Option<&Q>, wanted: &dyn Fn(&Q) -> bool| {
            let mut left: Vec<&Q> = condition.into_iter().collect();
            while let Some(part) = left.pop() {
                match part { Q::Bin("AND", one, other) => left.extend([&**one, &**other]), _ if wanted(part) => return true, _ => {} }
            }
            false
        };
        all(Some(on), &|part| matches!(part, Q::Bin("=", one, other) if is_first(one) && is_simple(other) || is_first(other) && is_simple(one)))
            && all(query.filter.as_ref(), &|part| matches!(part, Q::IsNull(field, true) if is_first(field)))
    }
    fn virt(&mut self, m: &MetaObj, v: &str, args: &[Option<Q>], want: Option<&BTreeSet<String>>, outer: &Scopes) -> R<(String, Vec<Col>)> {
        let arg = |i: usize| args.get(i).and_then(|a| a.as_ref());
        let src = [Scope { alias: "r".into(), low: "".into(), cols: m.fields.iter().map(|f| Col { name: f.name.clone(), low: f.low.clone(), ty: f.ty.clone(), tab: None }).collect() }];
        let mut sc: Scopes = vec![&src];
        sc.extend(outer);
        if m.kind == Kind::Ledger { return self.ledger(m, v, args, want, outer); }
        if m.kind == Kind::Sequence && v == "границы" { let [s] = src; return Ok((format!("\"{}_Границы\"", m.table()), s.cols)); }
        if m.kind == Kind::Calc { return self.calculation(m, v, args, outer); }
        let coarse = std::mem::take(&mut self.coarse);
        let is_lone = std::mem::take(&mut self.lone) && v == "обороты";
        let whole: Option<BTreeSet<String>> = self.counted.take().filter(|_| v == "обороты" && want.is_none()).map(|mut read| {
            read.extend(m.fields.iter().filter(|f| f.role != Role::Res).map(|f| f.low.to_string()));
            read.extend(PERIODS.iter().flat_map(|name| [name.to_lowercase(), format!("период{}", name.to_lowercase())]));
            read
        });
        let want = want.or(whole.as_ref());
        let used = |n: &str| want.is_none_or(|w| w.contains(&n.to_lowercase()));
        let col = |n: String, ty: Ty| Col { low: n.to_lowercase(), name: n, ty, tab: None };
        let table = m.table();
        let dims: Vec<_> = m.fields.iter().filter(|f| f.role == Role::Dim).collect();
        if matches!(v, "срезпоследних" | "срезпервых") && m.kind == Kind::Info && m.periodic {
            let last = v == "срезпоследних";
            let mut w = String::from("1=1");
            if let Some(q) = arg(0) { w += &format!(" AND {}", self.time(q, &sc, "r", if last { "<=" } else { ">=" })?); }
            if let Some(q) = arg(1) { w += &format!(" AND {}", self.bool(q, &sc)?); }
            if m.subordinate { w += " AND r.\"Активность\" = TRUE"; }
            if crate::slice::has_index(m) && self.reads_all(m) && arg(1).is_none_or(|filter| crate::slice::is_walk_better(m, filter)) {
                let keys = [Scope { alias: "k".into(), low: "".into(), cols: src[0].cols.clone() }];
                let filter = match arg(1) { Some(q) => Some(self.bool(q, &vec![&keys[..]])?), None => None };
                let sql = crate::slice::walk(m, self.pg, last, &w, filter.as_deref());
                let [s] = src;
                return Ok((sql, s.cols));
            }
            let part: Vec<String> = dims.iter().map(|d| format!("r.\"{}\"", d.name)).collect();
            let part = if part.is_empty() { "1".into() } else { part.join(", ") };
            let list: Vec<String> = m.fields.iter().map(|f| format!("\"{}\"", f.name)).collect();
            let sql = format!("(SELECT {} FROM (SELECT r.*, ROW_NUMBER() OVER (PARTITION BY {part} ORDER BY r.\"Период\" {}) AS n FROM \"{table}\" r WHERE {w}) AS q WHERE n = 1)", list.join(", "), if last { "DESC" } else { "ASC" });
            let [s] = src;
            return Ok((sql, s.cols));
        }
        if m.kind != Kind::Accum { return Err("Запрос: такой виртуальной таблицы нет или она пока не поддерживается".into()); }
        let mut out: Vec<Col> = vec![];
        let (mut sel, mut group) = (vec![], vec![]);
        for d in dims.iter().filter(|d| used(&d.name)) {
            sel.push(format!("r.\"{0}\" AS \"{0}\"", d.name));
            group.push(format!("r.\"{}\"", d.name));
            out.push(col(d.name.clone(), d.ty.clone()));
        }
        let own = sel.len();
        let (mut w, mut cond) = (String::from("r.\"Активность\" = TRUE"), String::new());
        // the edges of the period, for the totals; an edge that is not known before the query runs leaves only the records
        let (mut low, mut high, mut sure, mut fine, mut open) = (None, None, true, false, false);
        let mut edge = |t: &Self, q: &Q, at_end: bool, with: bool| match t.edge(q, with) { Some(e) => if at_end { high = e } else { low = e }, None => sure = false };
        let kind_of = "r.\"ВидДвижения\"";
        let pg = self.pg;
        let signed = |n: &str| if pg { format!("dec_sum(CASE {kind_of} WHEN '0' THEN r.\"{n}\" ELSE dec_sub('0', r.\"{n}\") END)") } else { format!("dec_net({kind_of}, r.\"{n}\")") };
        let one = |n: &str, k: &str| format!("dec_sum(CASE {kind_of} WHEN '{k}' THEN r.\"{n}\" ELSE '0' END)");
        let mut nonzero = vec![];
        // balances by documents: each one has what it brought, all of them together are the balance
        let flat = match arg(2).and_then(trace::inner) { Some(_) if v == "остатки" => true, Some(q) => v == "остаткииобороты" && periods(q, "r", m, &|n| n != "Регистратор" && used(n))?.is_empty(), None => false };
        if flat { let c = col("Регистратор".into(), m.field("регистратор").map(|i| m.fields[i].ty.clone()).unwrap_or_default()); sel.push("r.\"Регистратор\" AS \"Регистратор\"".into()); group.push("r.\"Регистратор\"".into()); out.push(c); }
        match v {
            "остатки" if m.balance => {
                if let Some(q) = arg(0) { w += &format!(" AND {}", self.time(q, &sc, "r", "<")?); edge(self, q, true, false) }
                if let Some(q) = arg(1) { cond += &format!(" AND {}", self.bool(q, &sc)?); }
                for f in m.fields.iter().filter(|f| f.role == Role::Res) {
                    sel.push(format!("{} AS \"{}Остаток\"", signed(&f.name), f.name));
                    if used(&format!("{}Остаток", f.name)) { nonzero.push(format!("{} <> '0'", signed(&f.name))); }
                    out.push(col(format!("{}Остаток", f.name), f.ty.clone()));
                }
            }
            "обороты" => {
                if let Some(q) = arg(0) { w += &format!(" AND {}", self.time(q, &sc, "r", ">=")?); edge(self, q, false, true) }
                if let Some(q) = arg(1) { w += &format!(" AND {}", self.time(q, &sc, "r", "<=")?); edge(self, q, true, true) }
                let by = periods(arg(2), "r", m, &used)?;
                for (x, c) in by.into_iter().filter(|(_, c)| !coarse || used(&c.name)) { fine |= !monthly(&x); sel.push(format!("{x} AS \"{}\"", c.name)); group.push(x); out.push(c); }
                if let Some(q) = arg(3) { cond += &format!(" AND {}", self.bool(q, &sc)?); }
                for f in m.fields.iter().filter(|f| f.role == Role::Res) {
                    let n = &f.name;
                    let mut add = |x: String, s: &str| if whole.is_none() || used(&format!("{n}{s}")) { sel.push(format!("{x} AS \"{n}{s}\"")); out.push(col(format!("{n}{s}"), f.ty.clone())); };
                    if m.balance { add(signed(n), "Оборот"); add(one(n, "0"), "Приход"); add(one(n, "1"), "Расход"); } else { add(format!("dec_sum(r.\"{n}\")"), "Оборот"); }
                }
            }
            "остаткииобороты" if m.balance => {
                let buckets = if flat { vec![] } else { periods(arg(2), "r", m, &ordered(&used))? };
                (fine, open) = (buckets.iter().any(|b| !monthly(&b.0)), true);
                let from = match arg(0) { Some(q) => { edge(self, q, false, true); self.time(q, &sc, "r", ">=")? } None => "1=1".into() };
                if let Some(q) = arg(1) { w += &format!(" AND {}", self.time(q, &sc, "r", "<=")?); edge(self, q, true, true) }
                if let Some(q) = arg(4) { cond += &format!(" AND {}", self.bool(q, &sc)?); }
                if !buckets.is_empty() {
                    let borders = borders(arg(3))?;
                    let keys = self.started(buckets, &from, arg(0), "r", &sc)?;
                    let names: Vec<String> = keys.iter().map(|k| format!("\"{}\"", k.1.name)).collect();
                    let mut inner: Vec<String> = sel.clone();
                    inner.extend(keys.iter().map(|(x, c)| format!("{x} AS \"{}\"", c.name)));
                    inner.push(format!("COUNT(CASE WHEN {from} THEN 1 END) AS \"#\""));
                    let mut by = group.clone();
                    by.extend(keys.iter().map(|k| k.0.clone()));
                    let over = format!("OVER ({}ORDER BY {} ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)", if out.is_empty() { String::new() } else { format!("PARTITION BY {} ", out.iter().map(|c| format!("\"{}\"", c.name)).collect::<Vec<_>>().join(", ")) }, names.iter().map(|n| format!("{n} NULLS FIRST")).collect::<Vec<_>>().join(", "));
                    let mut outer: Vec<String> = out.iter().map(|c| format!("\"{}\"", c.name)).chain(names.iter().cloned()).collect();
                    let (mut run, mut some) = (vec!["g.*".to_string()], vec!["\"#\" > 0".to_string()]);
                    out.extend(keys.into_iter().map(|k| k.1));
                    for f in m.fields.iter().filter(|f| f.role == Role::Res) {
                        let n = &f.name;
                        inner.push(format!("{} AS \"{n}±\"", signed(n)));
                        inner.push(format!("dec_sum(CASE WHEN {from} THEN CASE {kind_of} WHEN '0' THEN r.\"{n}\" ELSE dec_sub('0', r.\"{n}\") END ELSE '0' END) AS \"{n}Оборот\""));
                        for (k, s) in [("0", "Приход"), ("1", "Расход")] { inner.push(format!("dec_sum(CASE WHEN {from} AND {kind_of} = '{k}' THEN r.\"{n}\" ELSE '0' END) AS \"{n}{s}\"")) }
                        run.push(format!("dec_sum(\"{n}±\") {over} AS \"{n}КонечныйОстаток\""));
                        outer.push(format!("dec_sub(\"{n}КонечныйОстаток\", \"{n}Оборот\") AS \"{n}НачальныйОстаток\""));
                        outer.extend(["Оборот", "Приход", "Расход", "КонечныйОстаток"].iter().map(|s| format!("\"{n}{s}\"")));
                        if borders { some.push(format!("\"{n}КонечныйОстаток\" <> '0'")) }
                        out.extend(["НачальныйОстаток", "Оборот", "Приход", "Расход", "КонечныйОстаток"].iter().map(|s| col(format!("{n}{s}"), f.ty.clone())));
                    }
                    let grain = grain(keys_of(&by[group.len()..]));
                    let source = if let Some(x) = self.columnar(m, arg(4), (&w, &cond), sure.then_some((low, high, true)), grain, &dims, want) { x } else { self.source(m, &w, &cond, if sure { crate::totals::split(low, high, open, fine) } else { None }, fine) };
                    return Ok((format!("(SELECT {} FROM (SELECT {} FROM (SELECT {} FROM {source} GROUP BY {}) AS g) AS w WHERE {})", outer.join(", "), run.join(", "), inner.join(", "), by.join(", "), some.join(" OR ")), out));
                }
                for f in m.fields.iter().filter(|f| f.role == Role::Res) {
                    let n = &f.name;
                    let sg = format!("CASE {kind_of} WHEN '0' THEN r.\"{n}\" ELSE dec_sub('0', r.\"{n}\") END");
                    let part = |c: &str, x: &str| format!("dec_sum(CASE WHEN {c} THEN {x} ELSE '0' END)");
                    for (x, s) in [
                        (part(&format!("NOT ({from})"), &sg), "НачальныйОстаток"),
                        (part(&from, &sg), "Оборот"),
                        (part(&format!("{from} AND {kind_of} = '0'"), &format!("r.\"{n}\"")), "Приход"),
                        (part(&format!("{from} AND {kind_of} = '1'"), &format!("r.\"{n}\"")), "Расход"),
                        (format!("dec_sum({sg})"), "КонечныйОстаток"),
                    ] {
                        nonzero.push(format!("{x} <> '0'"));
                        sel.push(format!("{x} AS \"{n}{s}\""));
                        out.push(col(format!("{n}{s}"), f.ty.clone()));
                    }
                }
            }
            _ => return Err("Запрос: такой виртуальной таблицы нет или она пока не поддерживается".into()),
        }
        if is_lone {
            sel.truncate(own);
            out.truncate(own);
            return Ok((format!("(SELECT {} FROM {})", sel.join(", "), self.source(m, &w, &cond, None, fine)), out));
        }
        let at = match v { "остатки" => 1, "обороты" => 3, _ => 4 };
        let grain = if flat { None } else { grain(keys_of(&group[dims.iter().filter(|d| used(&d.name)).count()..])) };
        let source = if let Some(x) = self.columnar(m, arg(at), (&w, &cond), sure.then_some((low, high, open)), grain, &dims, want) { x } else { self.source(m, &w, &cond, if sure && !flat { crate::totals::split(low, high, open, fine) } else { None }, fine) };
        let mut sql = format!("(SELECT {} FROM {source}", sel.join(", "));
        if !group.is_empty() { sql += &format!(" GROUP BY {}", group.join(", ")); }
        sql += " HAVING COUNT(*) > 0";
        if !nonzero.is_empty() { sql += &format!(" AND ({})", nonzero.join(" OR ")); }
        Ok((sql + ")", out))
    }
    /// Fields of the periods of `ОстаткиИОбороты`: movements before the period (those `from` does not take) go to a row at its beginning.
    fn started(&mut self, buckets: Vec<(String, Col)>, from: &str, start: Option<&Q>, t: &str, sc: &Scopes) -> R<Vec<(String, Col)>> {
        let start = match start { Some(q) if from != "1=1" && buckets.iter().any(|b| b.1.ty.date) => self.date_of(q, sc)?, _ => "NULL".into() };
        Ok(buckets.into_iter().map(|(x, c)| (if from == "1=1" { x } else { format!("CASE WHEN {from} THEN {x} ELSE {} END", if c.ty.date && c.low.starts_with("период") { x.replace(&format!("{t}.\"Период\""), &start) } else { "NULL".into() }) }, c)).collect())
    }
    /// An end of a period when it is known before the query runs; `None` inside: there is no such end.
    fn edge(&self, q: &Q, with: bool) -> Option<Option<crate::totals::Edge>> {
        use crate::objects::Obj;
        let made;
        let v = match q {
            Q::Param(p) => self.params.get(&*p.low)?, Q::Const(v) => v,
            Q::Func(f, a, _) if f == "датавремя" => {
                let n = a.iter().map(|x| if let Q::Const(Value::Num(n)) = x { rust_decimal::prelude::ToPrimitive::to_i64(n) } else { None }).collect::<Option<Vec<_>>>()?;
                let g = |k: usize| n.get(k).copied().unwrap_or(0);
                made = Value::Date(crate::value::make_date(g(0), g(1), g(2), g(3), g(4), g(5)));
                &made
            }
            Q::Func(f, a, _) if matches!(f.as_str(), "началопериода" | "конецпериода") => {
                let ([_, Q::Path(p)], Some(e)) = (&a[..], self.edge(a.first()?, with)?) else { return None };
                let per = ru(&p.first()?.low);
                let from = crate::value::trunc(e.at, per)?;
                made = Value::Date(if f == "началопериода" { from } else { crate::value::next_period(from, per)? - 1 });
                &made
            }
            _ => return None,
        };
        let (v, with) = match v { Value::Obj(o) => match &**o { Obj::Bound(x, with) => (x, *with), _ => (v, with) }, _ => (v, with) };
        let of = |at: i64, moment: bool| Some(Some(crate::totals::Edge { at, with, moment }));
        match v { Value::Date(d) => of(*d, false), Value::Undefined => Some(None), Value::Obj(o) => match &**o { Obj::Moment(d, r) => of(*d, matches!(r, Value::Ref(..))), _ => None }, _ => None }
    }
    /// The rows of a virtual table from the copy by columns: groups of records take the place of the records. `edges`: the ends of the period and whether the records before it are needed.
    #[allow(clippy::type_complexity)]
    fn columnar(&mut self, m: &MetaObj, cond: Option<&Q>, (w, text): (&str, &str), edges: Option<(Option<crate::totals::Edge>, Option<crate::totals::Edge>, bool)>, grain: Option<Option<i64>>, dims: &[&crate::meta::Field], want: Option<&BTreeSet<String>>) -> Option<String> {
        let ((low, high, open), grain) = (edges?, grain?);
        let c = self.db.filter(|_| !self.pg && !self.plain)?;
        if low.is_some_and(|x| x.moment) || high.is_some_and(|x| x.moment) || m.fields.iter().any(|f| f.role != Role::Dim && text.contains(&format!("r.\"{}\"", f.name))) { return None }
        // a sum of many digits is not kept there
        if m.fields.iter().any(|f| f.role == Role::Res && f.ty.num.is_none_or(|d| d as usize > crate::db::KEPT)) { return None }
        let (from, to) = (low.map(|x| x.at + !x.with as i64), high.map(|x| x.at + x.with as i64));
        // a few days are found by the index of periods
        let long = open || match (from, to) { (Some(a), Some(b)) => b - a > 7 * 86_400, _ => true };
        let fine = grain.is_some_and(|g| g != crate::columns::MONTHLY) || crate::totals::split(low, high, open, false).is_none();
        if c.columns.get().is_none() && !long || !crate::columns::worth(c, m, fine) { return None }
        let used = |n: &str| want.is_none_or(|w| w.contains(&n.to_lowercase())) || text.contains(&format!("r.\"{n}\""));
        let names: Vec<&str> = dims.iter().map(|d| d.name.as_str()).filter(|n| used(n)).collect();
        let mut only = vec![];
        if let Some(q) = cond { self.picked(q, dims, &names, &mut only); }
        // an index leads right to the records of a few items
        if c.columns.get().is_none() && only.iter().any(|(d, v)| dims.first().is_some_and(|f| f.name == names[*d]) && v.len() < 20) { return None }
        let (sums, rest) = m.fields.iter().filter(|f| f.role == Role::Res).map(|f| f.name.as_str()).partition(|n| { let n = n.to_lowercase(); open || want.is_none_or(|w| w.iter().any(|x| x.starts_with(&n))) });
        let sql = crate::columns::Ask { m, from: if open { None } else { from }, to, cut: from.filter(|_| open), grain, dims: names, sums, rest, only }.sql()?;
        Some(format!("({sql}) AS r WHERE {w}{text}"))
    }
    /// Values a condition leaves to dimensions: `Склад = &Склад И Товар В (&Товары)`. What is not understood stays to the condition itself.
    fn picked(&self, q: &Q, dims: &[&crate::meta::Field], names: &[&str], out: &mut Vec<(usize, Vec<Sql>)>) {
        let dim = |q: &Q| if let Q::Path(p) = q { let [n] = &p[..] else { return None }; let f = dims.iter().find(|d| d.low == *n.low && !d.ty.mixed())?; names.iter().position(|x| *x == f.name) } else { None };
        let of = |q: &Q| -> Option<Vec<Sql>> {
            let one = |v: &Value| if matches!(v, Value::Ref(..) | Value::Str(_) | Value::Num(_) | Value::Date(_) | Value::Bool(_)) { to_sql(self.cfg, v).ok() } else { None };
            match q { Q::Const(v) => Some(vec![one(v)?]), Q::Param(p) => match self.lists.get(&*p.low) { Some(l) => l.iter().map(one).collect(), None => Some(vec![one(self.params.get(&*p.low)?)?]) }, _ => None }
        };
        match q {
            Q::Bin("AND", a, b) => { self.picked(a, dims, names, out); self.picked(b, dims, names, out) }
            Q::Func(n, a, _) if n == "(" && a.len() == 1 => self.picked(&a[0], dims, names, out),
            Q::Bin("=", a, b) => if let (Some(d), Some(v)) = (dim(a), of(b)) { if v.len() == 1 { out.push((d, v)) } }
            Q::In(a, v, None) if a.len() == 1 => if let (Some(d), Some(v)) = (dim(&a[0]), v.iter().map(of).collect::<Option<Vec<_>>>()) { out.push((d, v.concat())) },
            _ => {}
        }
    }
    /// Where a virtual table takes its rows: the records, or the totals of whole months with the records of the edges.
    fn source(&self, m: &MetaObj, w: &str, cond: &str, split: Option<crate::totals::Split>, fine: bool) -> String {
        let t = m.table();
        // the totals have only the dimensions
        let other = |f: &crate::meta::Field| f.role != Role::Dim && cond.contains(&format!("r.\"{}\"", f.name));
        let Some(s) = split.filter(|_| !self.plain && crate::totals::has(m) && !m.fields.iter().any(other)) else { return format!("\"{t}\" r WHERE {w}{cond}") };
        let cols = |total: bool| m.fields.iter().filter_map(|f| {
            let n = format!("r.\"{}\"", f.name);
            match f.role { Role::Dim | Role::Res => Some(n), _ if f.low == "период" || f.low == "виддвижения" && m.balance => Some(n), _ if fine && matches!(f.low.as_str(), "регистратор" | "номерстроки") => Some(if total { format!("NULL AS \"{}\"", f.name) } else { n }), _ => None }
        }).collect::<Vec<_>>().join(", ");
        let mut parts: Vec<String> = s.records.iter().map(|x| format!("SELECT {} FROM \"{t}\" r WHERE {w}{cond} AND {x}", cols(false))).collect();
        parts.push(format!("SELECT {} FROM \"{}\" r WHERE {}{cond}", cols(true), crate::totals::table(m), s.months));
        format!("({}) AS r", parts.join(" UNION ALL "))
    }
    /// Names of fields in a parameter: an array of strings or one string.
    fn names(&self, q: Option<&Q>) -> R<Vec<String>> {
        let Some(q) = q else { return Ok(vec![]) };
        let v = match q { Q::Param(p) => self.lists.get(&*p.low).cloned().or_else(|| Some(vec![self.params.get(&*p.low)?.clone()])), Q::Const(v) => Some(vec![v.clone()]), _ => None };
        v.unwrap_or_default().iter().map(|v| if let Value::Str(s) = v { Ok(s.to_lowercase()) } else { Err("Запрос: нужны имена полей".into()) }).collect()
    }
    /// Virtual tables of a calculation register.
    fn calculation(&mut self, m: &MetaObj, v: &str, args: &[Option<Q>], outer: &Scopes) -> R<(String, Vec<Col>)> {
        let cfg = self.cfg;
        let arg = |i: usize| args.get(i).and_then(|a| a.as_ref());
        let col = |n: String, ty: Ty| Col { low: n.to_lowercase(), name: n, ty, tab: None };
        let mut out: Vec<Col> = m.fields.iter().map(|f| col(f.name.clone(), f.ty.clone())).collect();
        let s = [Scope { alias: "r".into(), low: String::new(), cols: out.clone() }];
        let mut sc: Scopes = vec![&s];
        sc.extend(outer);
        let base = v.strip_prefix("база").filter(|b| !b.is_empty());
        let mut w = String::from("r.\"Активность\" = TRUE");
        if let Some(q) = arg(if base.is_some() { 3 } else { 0 }) { w += &format!(" AND {}", self.bool(q, &sc)?); }
        let action = |m: &MetaObj| m.field("периоддействия").is_some();
        let no = || Err("Запрос: такой виртуальной таблицы нет или она пока не поддерживается".to_string());
        let mut sel: Vec<String> = m.fields.iter().map(|f| format!("r.\"{}\"", f.name)).collect();
        // the sum of the schedule for a record `a` of a register between two dates; `f`: only within the actual action period
        let schedule = |m: &MetaObj, a: &str, from: &str, to: &str, actual: bool| -> R<String> {
            let g = m.schedule.as_ref().ok_or(format!("Запрос: у регистра «{}» нет графика", m.name))?;
            let links: String = g.links.iter().map(|(d, f)| format!(" AND s.\"{d}\" = {a}.\"{f}\"")).collect();
            let (t, d) = (cfg.objects[g.register].table(), format!("s.\"{}\"", g.date));
            let join = if actual { format!(" JOIN \"{}_ФПД\" p ON p.\"Регистратор\" = {a}.\"Регистратор\" AND p.\"НомерСтроки\" = {a}.\"НомерСтроки\" AND {d} BETWEEN p.\"ПериодДействияНачало\" AND p.\"ПериодДействияКонец\"", m.table()) } else { String::new() };
            Ok(format!("COALESCE((SELECT dec_sum(s.\"{}\") FROM \"{t}\" s{join} WHERE {d} BETWEEN {from} AND {to}{links}), '0')", g.value))
        };
        if v == "фактическийпериоддействия" && action(m) {
            for x in &mut sel { if x == "r.\"ПериодДействияНачало\"" || x == "r.\"ПериодДействияКонец\"" { x.replace_range(..1, "f"); } }
            return Ok((format!("(SELECT {} FROM \"{t}\" r JOIN \"{t}_ФПД\" f ON f.\"Регистратор\" = r.\"Регистратор\" AND f.\"НомерСтроки\" = r.\"НомерСтроки\" WHERE {w})", sel.join(", "), t = m.table()), out));
        }
        let end = |n: &str| format!("(date_next(r.\"{n}\", '{}') - 1)", m.period);
        if v == "данныеграфика" {
            let g = m.schedule.as_ref().ok_or(format!("Запрос: у регистра «{}» нет графика", m.name))?;
            let mut add = |x: String, n: &str| { sel.push(format!("{x} AS \"{}{n}\"", g.value)); out.push(col(format!("{}{n}", g.value), Ty::num(10))) };
            add(schedule(m, "r", "r.\"ПериодРегистрации\"", &end("ПериодРегистрации"), false)?, "ПериодРегистрации");
            if action(m) {
                add(schedule(m, "r", "r.\"ПериодДействия\"", &end("ПериодДействия"), false)?, "ПериодДействия");
                add(schedule(m, "r", "0", &i64::MAX.to_string(), true)?, "ФактическийПериодДействия");
            }
            if m.field("базовыйпериодначало").is_some() { add(schedule(m, "r", "r.\"БазовыйПериодНачало\"", "r.\"БазовыйПериодКонец\"", false)?, "БазовыйПериод"); }
            return Ok((format!("(SELECT {} FROM \"{}\" r WHERE {w})", sel.join(", "), m.table()), out));
        }
        let Some(b) = base.and_then(|b| cfg.find(Kind::Calc, b)).map(|b| &cfg.objects[b]) else { return no() };
        if m.field("базовыйпериодначало").is_none() { return Err(format!("Запрос: у регистра «{}» нет базового периода", m.name)); }
        let (x, y) = (self.names(arg(0))?, self.names(arg(1))?);
        if x.len() != y.len() { return Err("Запрос: разное количество измерений основного и базового регистров".into()); }
        let types = m.chart.map(|c| &cfg.objects[c]).ok_or("Запрос: у регистра нет плана видов расчёта")?;
        let mut on = format!("b.\"Активность\" = TRUE AND b.\"ВидРасчета\" IN (SELECT v.\"ВидРасчета\" FROM \"{}_БазовыеВидыРасчета\" v WHERE v.\"Ссылка\" = r.\"ВидРасчета\")", types.table());
        for (x, y) in x.iter().zip(&y) {
            let f = |m: &MetaObj, n: &str| m.field(n).map(|i| (m.fields[i].name.clone(), m.fields[i].ty.clone())).ok_or(format!("Запрос: у регистра «{}» нет поля «{n}»", m.name));
            let (x, y) = (f(m, x)?, f(b, y)?);
            let (v, _) = alike(vec![(format!("r.\"{}\"", x.0), x.1), (format!("b.\"{}\"", y.0), y.1)]);
            on += &format!(" AND {} = {}", v[0], v[1]);
        }
        // sections: a row for each value of these fields among the base records
        let mut cuts = vec![];
        for (i, n) in self.names(arg(2))?.iter().enumerate() {
            let f = &b.fields[b.field(n).ok_or(format!("Запрос: у регистра «{}» нет поля «{n}»", b.name))?];
            if f.role == Role::Res { return Err(format!("Запрос: разрезом базы может быть измерение или реквизит, а «{}» ресурс", f.name)); }
            if y.iter().any(|y| b.field(y) == b.field(n)) { return Err(format!("Запрос: заданный разрез {i} совпадает с измерением базового регистра")); }
            cuts.push(f);
        }
        if !types.by_action { on += " AND b.\"ПериодРегистрации\" BETWEEN r.\"БазовыйПериодНачало\" AND r.\"БазовыйПериодКонец\""; }
        else if !cuts.is_empty() { on += &format!(" AND EXISTS (SELECT 1 FROM \"{}_ФПД\" p WHERE p.\"Регистратор\" = b.\"Регистратор\" AND p.\"НомерСтроки\" = b.\"НомерСтроки\" AND p.\"ПериодДействияНачало\" <= r.\"БазовыйПериодКонец\" AND p.\"ПериодДействияКонец\" >= r.\"БазовыйПериодНачало\")", b.table()); }
        let mut by = sel.join(", ");
        for f in &cuts {
            let n = format!("{}Разрез", f.name);
            by += &format!(", b.\"{}\"", f.name);
            sel.push(format!("b.\"{}\" AS \"{n}\"", f.name));
            out.push(col(n, f.ty.clone()));
        }
        for f in b.fields.iter().filter(|f| f.role == Role::Res && f.ty.num.is_some()) {
            let mut x = format!("b.\"{}\"", f.name);
            if types.by_action {
                // the part of the result that the actual period has within the base period
                let all = schedule(b, "b", "0", &i64::MAX.to_string(), true)?;
                x = format!("CASE WHEN dec_cmp({all}, '0') = 0 THEN '0' ELSE dec_div(dec_mul({x}, {}), {all}) END", schedule(b, "b", "r.\"БазовыйПериодНачало\"", "r.\"БазовыйПериодКонец\"", true)?);
            }
            let n = format!("{}База", f.name);
            let sum = if cuts.is_empty() { format!("(SELECT dec_sum({x}) FROM \"{}\" b WHERE {on})", b.table()) } else { format!("dec_sum({x})") };
            sel.push(format!("dec_round(COALESCE({sum}, '0'), {}) AS \"{n}\"", f.ty.num.unwrap_or(0)));
            out.push(col(n, f.ty.clone()));
        }
        if !cuts.is_empty() { return Ok((format!("(SELECT {} FROM \"{}\" r LEFT JOIN \"{}\" b ON {on} WHERE {w} GROUP BY {by})", sel.join(", "), m.table(), b.table()), out)); }
        Ok((format!("(SELECT {} FROM \"{}\" r WHERE {w})", sel.join(", "), m.table()), out))
    }
    /// Virtual tables of an accounting register.
    fn ledger(&mut self, m: &MetaObj, v: &str, args: &[Option<Q>], want: Option<&BTreeSet<String>>, outer: &Scopes) -> R<(String, Vec<Col>)> {
        let arg = |i: usize| args.get(i).and_then(|a| a.as_ref());
        let used = |n: &str| want.is_none_or(|w| w.contains(&n.to_lowercase()));
        let col = |n: String, ty: Ty| Col { low: n.to_lowercase(), name: n, ty, tab: None };
        let own = |c: Vec<Col>| [Scope { alias: "b".into(), low: String::new(), cols: c }];
        let chart = m.chart.ok_or(format!("Запрос: у регистра «{}» нет плана счетов", m.name))?;
        let (table, accounts) = (m.table(), self.cfg.objects[chart].table());
        let mut w = String::from("r.\"Активность\" = TRUE");
        let dates = own(vec![]);
        let mut sc: Scopes = vec![&dates];
        sc.extend(outer);
        // the time: `from` divides the records of ОстаткиИОбороты
        let mut from = "1=1".to_string();
        match v {
            "остатки" => if let Some(q) = arg(0) { w += &format!(" AND {}", self.time(q, &sc, "r", "<")?) },
            _ => {
                if let Some(q) = arg(0) { let x = self.time(q, &sc, if v == "остаткииобороты" { "b" } else { "r" }, ">=")?; if v == "остаткииобороты" { from = x } else { w += &format!(" AND {x}") } }
                if let Some(q) = arg(1) { w += &format!(" AND {}", self.time(q, &sc, "r", "<=")?); }
            }
        }
        // the ends of the period, for the totals
        let end = |me: &Self, i: usize, with: bool| arg(i).map_or(Some(None), |q| me.edge(q, with));
        let edges = if v == "остатки" { end(self, 0, false).map(|h| (None, h)) } else { end(self, 0, true).zip(end(self, 1, true)) };
        if v == "движенияссубконто" {
            if args.len() > 3 { return Err("Запрос: порядок и число записей ДвиженийССубконто пока не поддерживаются".into()); }
            let cols: Vec<Col> = m.fields.iter().map(|f| col(f.name.clone(), f.ty.clone())).collect();
            let list = cols.iter().map(|c| format!("b.\"{}\"", c.name)).collect::<Vec<_>>().join(", ");
            let s = own(cols);
            let mut sc: Scopes = vec![&s];
            sc.extend(outer);
            // records that are switched off are shown here, too
            let mut w = w.replace("r.\"Активность\" = TRUE", "1=1").replace("r.\"", "b.\"");
            if let Some(q) = arg(2) { w += &format!(" AND {}", self.bool(q, &sc)?); }
            let [s] = s;
            return Ok((format!("(SELECT {list} FROM \"{table}\" b WHERE {w})"), s.cols));
        }
        let subs = self.cfg.objects[chart].subs;
        let sub_ty = m.fields.iter().filter(|f| f.role == Role::Sub).nth(1).map(|f| f.ty.clone()).unwrap_or_default();
        // `Субконто` of a virtual table: kinds in their order, and accounts that have them all
        let mut kinds = |i: usize| -> R<Option<Vec<String>>> { arg(i).map(|q| Ok(self.items(std::slice::from_ref(q), &sc)?.into_iter().map(|x| x.0).collect())).transpose() };
        let balances = matches!(v, "остатки" | "остаткииобороты");
        // a side of a record as columns: subcontos by the given kinds, and the condition that all kinds are there
        let side_subs = |side: &str, to: &str, k: &Option<Vec<String>>, turns: bool| -> (Vec<String>, String) {
            let (kind, val) = (|n: usize| format!("r.\"ВидСубконто{side}{n}\""), |n: usize| {
                let x = format!("r.\"Субконто{side}{n}\"");
                if turns { x } else { format!("CASE WHEN EXISTS (SELECT 1 FROM \"{accounts}_ВидыСубконто\" v WHERE v.\"Ссылка\" = r.\"Счет{side}\" AND v.\"ВидСубконто\" = r.\"ВидСубконто{side}{n}\" AND v.\"ТолькоОбороты\" = TRUE) THEN NULL ELSE {x} END") }
            });
            match k {
                None => ((1..=subs).map(|n| format!("{} AS \"{to}{n}\"", val(n))).collect(), String::new()),
                Some(k) => (k.iter().enumerate().map(|(i, k)| if subs == 0 { format!("NULL AS \"{to}{}\"", i + 1) } else { format!("CASE{} END AS \"{to}{}\"", (1..=subs).map(|n| format!(" WHEN {} = {k} THEN {}", kind(n), val(n))).collect::<String>(), i + 1) }).collect(),
                    k.iter().map(|k| if subs == 0 { " AND 1 = 0".into() } else { format!(" AND ({})", (1..=subs).map(|n| format!("{} = {k}", kind(n))).collect::<Vec<_>>().join(" OR ")) }).collect()),
            }
        };
        let measures: Vec<&crate::meta::Field> = m.fields.iter().filter(|f| f.role == Role::Res).collect();
        let dims: Vec<&crate::meta::Field> = m.fields.iter().filter(|f| f.role == Role::Dim).collect();
        // what totals between accounts lack: subcontos and all that belongs to one record
        let gone: Vec<&str> = m.fields.iter().filter(|f| f.role == Role::Attr || f.role == Role::Std && !matches!(f.low.as_str(), "период" | "счетдт" | "счеткт")).map(|f| f.name.as_str()).collect();
        let lacks = |cond: &str| cond.contains("b.\"Субконто") || cond.contains("b.\"КорСубконто") || gone.iter().any(|n| cond.contains(&format!("b.\"{n}\"")));
        let paired = |x: &str| {
            let name = x.rsplit(" AS ").next().unwrap_or(x).trim_start_matches("r.");
            if x.contains("r.\"Субконто") || gone.iter().any(|n| x.starts_with(&format!("r.\"{n}\""))) { format!("NULL AS {name}") } else { x.to_string() }
        };
        if v == "оборотыдткт" && m.double {
            let (kd, kk) = (kinds(4)?, kinds(6)?);
            let mut list: Vec<String> = m.fields.iter().filter(|f| f.role != Role::Sub).map(|f| format!("r.\"{}\"", f.name)).collect();
            let mut all: Vec<Col> = m.fields.iter().filter(|f| f.role != Role::Sub).map(|f| col(f.name.clone(), f.ty.clone())).collect();
            let mut keys = vec!["СчетДт".to_string(), "СчетКт".into()];
            for (side, k) in [("Дт", &kd), ("Кт", &kk)] {
                let (s, c) = side_subs(side, &format!("Субконто{side}"), k, true);
                w += &c;
                for n in 1..=s.len() { let n = format!("Субконто{side}{n}"); all.push(col(n.clone(), sub_ty.clone())); keys.push(n) }
                list.extend(s);
            }
            keys.extend(dims.iter().map(|d| d.name.clone()));
            let s = own(all);
            let mut sc: Scopes = vec![&s];
            sc.extend(outer);
            let mut cond = String::from("1=1");
            for i in [3, 5, 7] { if let Some(q) = arg(i) { cond += &format!(" AND {}", self.bool(q, &sc)?); } }
            let (mut sel, mut group, mut out) = (vec![], vec![], vec![]);
            for (x, c) in periods(arg(2), "b", m, &used)? { sel.push(format!("{x} AS \"{}\"", c.name)); group.push(x); out.push(c); }
            for k in keys.iter().filter(|k| used(k)) { let c = s[0].cols.iter().find(|c| c.name == **k).ok_or("Запрос: нет поля")?; sel.push(format!("b.\"{k}\"")); group.push(format!("b.\"{k}\"")); out.push(c.clone()); }
            for f in &measures { let n = format!("{}Оборот{}", f.base(), f.side); sel.push(format!("dec_sum(b.\"{}\") AS \"{n}\"", f.name)); out.push(col(n, f.ty.clone())); }
            if sel.is_empty() { return Err(format!("Запрос: у регистра «{}» нет ресурсов", m.name)); }
            let g = if group.is_empty() { String::new() } else { format!(" GROUP BY {}", group.join(", ")) };
            // turnovers between accounts are in the totals, subcontos are not
            let subs = kd.is_some() || kk.is_some() || keys.iter().any(|k| k.starts_with("Субконто") && used(k)) || want.is_none();
            let fine = periods(arg(2), "b", m, &used)?.iter().any(|p| !monthly(&p.0));
            let whole = edges.filter(|_| !self.plain && crate::totals::has(m) && !subs && !lacks(&cond)).and_then(|(low, high)| crate::totals::split(low, high, false, fine));
            let rows = match &whole {
                None => vec![format!("SELECT {} FROM \"{table}\" r WHERE {w}", list.join(", "))],
                Some(x) => x.records.iter().map(|x| format!("SELECT {} FROM \"{table}\" r WHERE {w} AND {x}", list.join(", ")))
                    .chain([format!("SELECT {} FROM \"{}\" r WHERE {}", list.iter().map(|x| paired(x)).collect::<Vec<_>>().join(", "), crate::totals::pairs(m), x.months)]).collect(),
            };
            return Ok((format!("(SELECT {} FROM ({}) AS b WHERE {cond}{g} HAVING COUNT(*) > 0)", sel.join(", "), rows.join(" UNION ALL ")), out));
        }
        let (k, kc) = match v { "остатки" => (kinds(2)?, None), "обороты" => (kinds(4)?, kinds(7)?), "остаткииобороты" => (kinds(5)?, None), _ => return Err("Запрос: такой виртуальной таблицы нет или она пока не поддерживается".into()) };
        let turns = v == "обороты";
        let other = turns && m.double;
        if turns && !m.double && (arg(6).is_some() || arg(7).is_some()) { return Err("Запрос: у регистра без корреспонденции нет корреспондирующих счетов".into()); }
        // each side of a record is a row: its account, its subcontos, and those of the other side
        let sided = |f: &&&crate::meta::Field| f.side == "Дт";
        let both = |f: &&&crate::meta::Field| f.side.is_empty();
        let mut all: Vec<Col> = m.fields.iter().filter(|f| f.role == Role::Std && f.side.is_empty() && !matches!(f.low.as_str(), "счет" | "виддвижения")).map(|f| col(f.name.clone(), f.ty.clone())).collect();
        let std: Vec<String> = all.iter().map(|c| format!("r.\"{0}\" AS \"{0}\"", c.name)).collect();
        let account = Ty::refs(vec![chart]);
        let mut keys = vec!["Счет".to_string()];
        all.push(col("Счет".into(), account.clone()));
        if other { keys.push("КорСчет".into()); all.push(col("КорСчет".into(), account)); }
        for n in 1..=k.as_ref().map_or(subs, Vec::len) { let n = format!("Субконто{n}"); all.push(col(n.clone(), sub_ty.clone())); keys.push(n) }
        if other { for n in 1..=kc.as_ref().map_or(subs, Vec::len) { let n = format!("КорСубконто{n}"); all.push(col(n.clone(), sub_ty.clone())); keys.push(n) } }
        for f in dims.iter().filter(both) { all.push(col(f.name.clone(), f.ty.clone())); keys.push(f.name.clone()) }
        for f in dims.iter().filter(sided) { for p in if other { &["", "Кор"][..] } else { &[""] } { let n = format!("{p}{}", f.base()); all.push(col(n.clone(), f.ty.clone())); keys.push(n) } }
        // whole months come from the totals when nothing they do not have is asked for: an account of the other side, a record
        let flows = v == "остаткииобороты";
        let buckets = if flows { borders(arg(3))?; periods(arg(2), "b", m, &ordered(&used))? } else if turns { periods(arg(2), "b", m, &used)? } else { vec![] };
        let fine = buckets.iter().any(|p| !monthly(&p.0));
        let split = if !self.plain && crate::totals::has(m) { edges.and_then(|(low, high)| crate::totals::split(low, high, flows, fine)) } else { None };
        let across = other && (kc.is_some() || want.is_none_or(|w| w.iter().any(|w| w.contains("кор"))));
        let mut arms = vec![];
        for (n, (a, z)) in if m.double { vec![("Дт", "Кт"), ("Кт", "Дт")] } else { vec![("", "")] }.into_iter().enumerate() {
            let mut s = std.clone();
            s.push(if m.double { format!("{n} AS side") } else { "CASE r.\"ВидДвижения\" WHEN '0' THEN 0 ELSE 1 END AS side".into() });
            s.push(format!("r.\"Счет{a}\" AS \"Счет\""));
            let (x, mut c) = side_subs(a, "Субконто", &k, !balances);
            s.extend(x);
            if other {
                s.push(format!("r.\"Счет{z}\" AS \"КорСчет\""));
                let (x, y) = side_subs(z, "КорСубконто", &kc, true);
                s.extend(x);
                c += &y;
            }
            for f in dims.iter().chain(&measures) {
                if f.side.is_empty() { s.push(format!("r.\"{0}\" AS \"{0}\"", f.name)) } else if f.side == "Дт" { let b = f.base(); s.push(format!("r.\"{b}{a}\" AS \"{b}\"")); s.push(format!("r.\"{b}{z}\" AS \"Кор{b}\"")) }
            }
            arms.push((s, c));
        }
        let s = own(all);
        let mut sc: Scopes = vec![&s];
        sc.extend(outer);
        let mut cond = String::from("1=1");
        for i in match v { "остатки" => &[1, 3][..], "обороты" => &[3, 5, 6], _ => &[4, 6] } { if let Some(q) = arg(*i) { cond += &format!(" AND {}", self.bool(q, &sc)?); } }
        // two accounts together are in the totals of pairs, subcontos of one of them in the others
        let across = across || other && cond.contains("b.\"Кор");
        let subs_used = k.is_some() || kc.is_some() || want.is_none_or(|w| w.iter().any(|w| w.contains("субконто")));
        let whole = split.filter(|_| if across { !subs_used && !lacks(&cond) } else { !std.iter().any(|x| { let n = x.rsplit(" AS ").next().unwrap_or(""); cond.contains(&format!("b.{n}")) }) });
        let mut rows: Vec<String> = vec![];
        for x in whole.as_ref().map_or(vec![String::new()], |s| s.records.iter().map(|x| format!(" AND {x}")).collect()) { for (s, c) in &arms { rows.push(format!("SELECT {} FROM \"{table}\" r WHERE {w}{c}{x}", s.join(", "))) } }
        if let Some(x) = whole.as_ref().filter(|_| across) {
            for (s, _) in &arms { rows.push(format!("SELECT {} FROM \"{}\" r WHERE {}", s.iter().map(|x| paired(x)).collect::<Vec<_>>().join(", "), crate::totals::pairs(m), x.months)) }
        } else if let Some(x) = &whole {
            // the same columns, already without sides
            let mut s: Vec<String> = std.iter().map(|x| if x.ends_with("\"Период\"") { x.clone() } else { format!("NULL AS {}", x.rsplit(" AS ").next().unwrap_or("")) }).collect();
            s.push(format!("r.\"{}\" AS side", crate::totals::SIDE));
            s.push("r.\"Счет\" AS \"Счет\"".into());
            let (subs, c) = side_subs("", "Субконто", &k, !balances);
            s.extend(subs);
            if other { s.push("CASE WHEN 1 = 0 THEN r.\"Счет\" END AS \"КорСчет\"".into()); s.extend((1..=self.cfg.objects[chart].subs).map(|n| format!("NULL AS \"КорСубконто{n}\""))) }
            for f in dims.iter().chain(&measures) {
                if f.side.is_empty() { s.push(format!("r.\"{0}\" AS \"{0}\"", f.name)) } else if f.side == "Дт" { let b = f.base(); s.push(format!("r.\"{b}\" AS \"{b}\"")); s.push(format!("CASE WHEN 1 = 0 THEN r.\"{b}\" END AS \"Кор{b}\"")) }
            }
            rows.push(format!("SELECT {} FROM \"{}\" r WHERE {}{c}", s.join(", "), crate::totals::table(m), x.months));
        }
        let base = format!("({}) AS b JOIN \"{accounts}\" a ON a.\"Ссылка\" = b.\"Счет\" WHERE {cond}", rows.join(" UNION ALL "));
        let ty = |n: &str| s[0].cols.iter().find(|c| c.name == n).map(|c| c.ty.clone()).unwrap_or_default();
        let shown: Vec<&String> = keys.iter().filter(|k| used(k)).collect();
        let res: Vec<&&crate::meta::Field> = measures.iter().filter(|f| f.side != "Кт").collect();
        let signed = |x: &str| format!("CASE b.side WHEN 0 THEN {x} ELSE dec_sub('0', {x}) END");
        let natural = |kind: &str, x: &str| format!("CASE {kind} WHEN '1' THEN dec_sub('0', {x}) ELSE {x} END");
        let (mut sel, mut group, mut out) = (vec![], vec![], vec![]);
        if turns {
            for (x, c) in buckets { sel.push(format!("{x} AS \"{}\"", c.name)); group.push(x); out.push(c); }
            for k in shown { sel.push(format!("b.\"{k}\"")); group.push(format!("b.\"{k}\"")); out.push(col(k.clone(), ty(k))); }
            for f in res {
                for p in if other && !f.side.is_empty() { &["", "Кор"][..] } else { &[""] } {
                    let n = format!("{p}{}", f.base());
                    let x = format!("b.\"{n}\"");
                    for (x, s) in [(natural("a.\"Вид\"", &format!("({})", signed(&x))), "Оборот"), (format!("CASE b.side WHEN 0 THEN {x} ELSE '0' END"), "ОборотДт"), (format!("CASE b.side WHEN 1 THEN {x} ELSE '0' END"), "ОборотКт")] {
                        let s = format!("{}{p}{s}", f.base());
                        sel.push(format!("dec_sum({x}) AS \"{s}\""));
                        out.push(col(s, f.ty.clone()));
                    }
                }
            }
            if sel.is_empty() { return Err(format!("Запрос: у регистра «{}» нет ресурсов", m.name)); }
            let g = if group.is_empty() { String::new() } else { format!(" GROUP BY {}", group.join(", ")) };
            return Ok((format!("(SELECT {} FROM {base}{g} HAVING COUNT(*) > 0)", sel.join(", ")), out));
        }
        // three steps: sums by every detail (for the balances that are not netted), then by the shown fields and the account, then by the shown fields
        let names: Vec<String> = res.iter().map(|f| f.base().to_string()).collect();
        let parts: &[(&str, &str)] = if v == "остатки" { &[("", "к")] } else { &[("Начальный", "н"), ("Конечный", "к")] };
        let detail = want.is_none_or(|w| w.iter().any(|w| w.contains("развернутый")));
        let inner: Vec<&String> = keys.iter().filter(|k| detail || used(k) || *k == "Счет").collect();
        let debit = |x: &str| format!("CASE kind WHEN '0' THEN {x} WHEN '1' THEN '0' ELSE CASE WHEN dec_cmp({x}, '0') > 0 THEN {x} ELSE '0' END END");
        let credit = |x: &str| format!("CASE kind WHEN '0' THEN '0' WHEN '1' THEN dec_sub('0', {x}) ELSE CASE WHEN dec_cmp({x}, '0') < 0 THEN dec_sub('0', {x}) ELSE '0' END END");
        let quoted = |v: &[&String]| v.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>();
        if !buckets.is_empty() {
            // a balance changes only where its own account (or its own details) moves, and its debit and credit parts are not linear.
            // So the parts are taken where they change, and their changes are added up along the periods of the shown fields.
            let keys = self.started(buckets, &from, arg(0), "b", &sc)?;
            let when: Vec<String> = keys.iter().map(|k| format!("\"{}\"", k.1.name)).collect();
            let run = |by: &[String]| format!("OVER ({}ORDER BY {} ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)", if by.is_empty() { String::new() } else { format!("PARTITION BY {} ", by.join(", ")) }, when.iter().map(|w| format!("{w} NULLS FIRST")).collect::<Vec<_>>().join(", "));
            let list = |v: &[&[String]]| v.concat().join(", ");
            let kind = ["kind".to_string()];
            let inner = quoted(&inner);
            let mut near: Vec<String> = quoted(&shown);
            if !near.contains(&"\"Счет\"".to_string()) { near.push("\"Счет\"".into()) }
            let far = quoted(&shown);
            // how much `f` of the balance `к` changes in a row: with what was before the period, and within the period
            let step = |f: &dyn Fn(&str) -> String, i: usize| {
                let (now, all, own) = (format!("\"к{i}\""), format!("dec_sub(\"к{i}\", \"±{i}\")"), format!("dec_sub(\"к{i}\", dec_sub(\"д{i}\", \"т{i}\"))"));
                [format!("dec_sum(dec_sub({}, {}))", f(&now), f(&all)), format!("dec_sum(dec_sub({}, {}))", f(&now), f(&own))]
            };
            let ways: [(&str, &dyn Fn(&str) -> String); 3] = [("о", &|x| natural("kind", x)), ("од", &debit), ("ок", &credit)];
            let wide = &["рд", "рк"][..if detail { 2 } else { 0 }];
            let all = || (0..names.len()).flat_map(|i| ["±", "д", "т"].map(|k| format!("dec_sum(\"{k}{i}\") AS \"{k}{i}\"")));
            let one: Vec<String> = names.iter().enumerate().flat_map(|(i, n)| {
                let side = |s: u8, k: &str| format!("dec_sum(CASE WHEN {from} AND b.side = {s} THEN b.\"{n}\" ELSE '0' END) AS \"{k}{i}\"");
                [format!("dec_sum({}) AS \"±{i}\"", signed(&format!("b.\"{n}\""))), side(0, "д"), side(1, "т")]
            }).collect();
            let of_b: Vec<String> = inner.iter().map(|k| format!("b.{k}")).collect();
            let made: Vec<String> = keys.iter().map(|(x, c)| format!("{x} AS \"{}\"", c.name)).collect();
            let mut q = format!("SELECT {}, a.\"Вид\" AS kind, COUNT(CASE WHEN {from} THEN 1 END) AS \"#\" FROM {base} GROUP BY {}, a.\"Вид\"", list(&[&of_b, &made, &one]), list(&[&of_b, &keys.iter().map(|k| k.0.clone()).collect::<Vec<_>>()]));
            let balance = |q: String, by: &[String]| { let w = run(&[by, &kind].concat()); format!("SELECT g.*, {} FROM ({q}) AS g", (0..names.len()).map(|i| format!("dec_sum(\"±{i}\") {w} AS \"к{i}\"")).collect::<Vec<_>>().join(", ")) };
            let mut two: Vec<String> = all().collect();
            if detail {
                q = balance(q, &inner);
                for i in 0..names.len() { for (k, f) in wide.iter().zip([&debit as &dyn Fn(&str) -> String, &credit]) { let [a, b] = step(f, i); two.push(format!("{a} AS \"{k}{i}±\"")); two.push(format!("{b} AS \"{k}{i}\"")); } }
            }
            q = format!("SELECT {}, SUM(\"#\") AS \"#\" FROM ({q}) AS g GROUP BY {}", list(&[&near, &when, &kind, &two]), list(&[&near, &when, &kind]));
            q = balance(q, &near);
            let (mut three, mut four) = (vec![], vec!["g.*".to_string()]);
            let w = run(&far);
            for i in 0..names.len() {
                for (k, f) in ways { let [a, b] = step(f, i); three.push(format!("{a} AS \"{k}{i}±\"")); three.push(format!("{b} AS \"{k}{i}\"")); }
                for k in wide { three.push(format!("dec_sum(\"{k}{i}±\") AS \"{k}{i}±\"")); three.push(format!("dec_sum(\"{k}{i}\") AS \"{k}{i}\"")); }
                for k in ["д", "т"] { three.push(format!("dec_sum(\"{k}{i}\") AS \"{k}{i}\"")); }
                for k in ways.iter().map(|w| &w.0).chain(wide) { four.push(format!("dec_sum(\"{k}{i}±\") {w} AS \"{k}{i}к\"")); }
            }
            q = format!("SELECT {}, SUM(\"#\") AS \"#\" FROM ({q}) AS g GROUP BY {}", list(&[&far, &when, &three]), list(&[&far, &when]));
            for k in &shown { out.push(col(k.to_string(), ty(k))); }
            out.extend(keys.into_iter().map(|k| k.1));
            let (mut sel, mut some) = ([&far[..], &when].concat(), vec!["\"#\" > 0".to_string()]);
            for (i, f) in res.iter().enumerate() {
                let mut add = |x: String, s: &str| { let n = format!("{}{s}", f.base()); sel.push(format!("{x} AS \"{n}\"")); out.push(col(n, f.ty.clone())); };
                for (p, last) in [("Начальный", false), ("Конечный", true)] {
                    for (k, s) in [("о", "Остаток"), ("од", "ОстатокДт"), ("ок", "ОстатокКт"), ("рд", "РазвернутыйОстатокДт"), ("рк", "РазвернутыйОстатокКт")] {
                        if k.starts_with('р') && !detail { continue }
                        let x = format!("\"{k}{i}к\"");
                        add(if last { x } else { format!("dec_sub({x}, \"{k}{i}\")") }, &format!("{p}{s}"));
                    }
                }
                // what the natural balance changes by is the turnover
                add(format!("\"о{i}\""), "Оборот");
                add(format!("\"д{i}\""), "ОборотДт");
                add(format!("\"т{i}\""), "ОборотКт");
                if borders(arg(3))? { some.extend(["од", "ок"].iter().chain(wide).map(|k| format!("\"{k}{i}к\" <> '0'"))) }
            }
            if res.is_empty() { return Err(format!("Запрос: у регистра «{}» нет ресурсов", m.name)); }
            return Ok((format!("(SELECT {} FROM (SELECT {} FROM ({q}) AS g) AS w WHERE {})", sel.join(", "), four.join(", "), some.join(" OR ")), out));
        }
        let (mut one, mut two) = (vec![], vec![]);
        for (i, n) in names.iter().enumerate() {
            let x = signed(&format!("b.\"{n}\""));
            let sum = |c: &str, x: &str| format!("dec_sum(CASE WHEN {c} THEN {x} ELSE '0' END)");
            one.push(format!("dec_sum({x}) AS \"к{i}\""));
            two.push(format!("dec_sum(\"к{i}\") AS \"к{i}\""));
            if flows {
                one.push(format!("{} AS \"н{i}\"", sum(&format!("NOT ({from})"), &x)));
                for (side, k) in [(0, "д"), (1, "т")] { one.push(format!("{} AS \"{k}{i}\"", sum(&format!("{from} AND b.side = {side}"), &format!("b.\"{n}\"")))); }
                for k in ["н", "д", "т"] { two.push(format!("dec_sum(\"{k}{i}\") AS \"{k}{i}\"")); }
            }
            for (_, k) in parts { let x = format!("\"{k}{i}\""); two.push(format!("dec_sum({}) AS \"{k}{i}рд\"", debit(&x))); two.push(format!("dec_sum({}) AS \"{k}{i}рк\"", credit(&x))); }
        }
        let full = quoted(&inner);
        let mut near: Vec<&String> = shown.clone();
        if !near.iter().any(|k| *k == "Счет") { near.push(&keys[0]) }
        let near = quoted(&near);
        for k in &shown { sel.push(format!("\"{k}\"")); out.push(col(k.to_string(), ty(k))); }
        group.extend(quoted(&shown));
        let mut nonzero = vec![];
        for (i, f) in res.iter().enumerate() {
            let n = f.base();
            let mut add = |x: String, name: String, check: bool| { let x = format!("dec_sum({x})"); if check { nonzero.push(format!("{x} <> '0'")) } sel.push(format!("{x} AS \"{name}\"")); out.push(col(name, f.ty.clone())); };
            for (p, k) in parts {
                let x = format!("\"{k}{i}\"");
                add(natural("kind", &x), format!("{n}{p}Остаток"), false);
                add(debit(&x), format!("{n}{p}ОстатокДт"), true);
                add(credit(&x), format!("{n}{p}ОстатокКт"), true);
                add(format!("\"{k}{i}рд\""), format!("{n}{p}РазвернутыйОстатокДт"), detail);
                add(format!("\"{k}{i}рк\""), format!("{n}{p}РазвернутыйОстатокКт"), detail);
            }
            if flows {
                add(natural("kind", &format!("dec_sub(\"д{i}\", \"т{i}\")")), format!("{n}Оборот"), false);
                add(format!("\"д{i}\""), format!("{n}ОборотДт"), true);
                add(format!("\"т{i}\""), format!("{n}ОборотКт"), true);
            }
        }
        if nonzero.is_empty() { return Err(format!("Запрос: у регистра «{}» нет ресурсов", m.name)); }
        let g = if group.is_empty() { String::new() } else { format!(" GROUP BY {}", group.join(", ")) };
        let b: Vec<String> = full.iter().map(|k| format!("b.{k}")).collect();
        Ok((format!("(SELECT {} FROM (SELECT {}, kind, {} FROM (SELECT {}, a.\"Вид\" AS kind, {} FROM {base} GROUP BY {}, a.\"Вид\") AS q GROUP BY {}, kind) AS q{g} HAVING {})",
            sel.join(", "), near.join(", "), two.join(", "), b.join(", "), one.join(", "), b.join(", "), near.join(", "), nonzero.join(" OR ")), out))
    }
    /// The date a period begins with: of a moment of time and of `Граница`, too. A date that does not belong to the period gives the next second.
    fn date_of(&mut self, q: &Q, sc: &Scopes) -> R<String> {
        fn date(v: &Value) -> Option<i64> { match v { Value::Date(d) => Some(*d), Value::Obj(o) => match &**o { crate::objects::Obj::Bound(v, with) => date(v).map(|d| d + (!with && matches!(v, Value::Date(_))) as i64), crate::objects::Obj::Moment(d, _) => Some(*d), _ => None }, _ => None } }
        if let Q::Param(p) = q { if let Some(d) = self.params.get(&*p.low).and_then(date) { return self.bind(&Value::Date(d)); } }
        Ok(self.expr(q, sc)?.0)
    }
    /// A bound of time of a virtual table for the rows of `t`: a date, `МоментВремени` or `Граница`.
    fn time(&mut self, q: &Q, sc: &Scopes, t: &str, op: &str) -> R<String> {
        let mut op = op.to_string();
        if let Q::Param(p) = q {
            let params = self.params;
            let mut v = params.get(&*p.low);
            if let Some(Value::Obj(o)) = v { if let crate::objects::Obj::Bound(x, with) = &**o {
                op = format!("{}{}", &op[..1], if *with { "=" } else { "" });
                v = Some(x);
            } }
            let moment = |v: &Value| if let Value::Obj(o) = v { if let crate::objects::Obj::Moment(d, r) = &**o { return Some((*d, r.clone())); } None } else { None };
            match v {
                Some(Value::Date(d)) => { let x = self.bind(&Value::Date(*d))?; return Ok(format!("({t}.\"Период\" {op} {x})")); }
                // no border at all
                Some(Value::Undefined) => return Ok("1=1".into()),
                Some(v) => if let Some((d, r)) = moment(v) {
                    let d = self.bind(&Value::Date(d))?;
                    if !matches!(r, Value::Ref(..)) { return Ok(format!("({t}.\"Период\" {op} {d})")); }
                    let r = self.bind(&r)?;
                    return Ok(format!("({t}.\"Период\" {} {d} OR ({t}.\"Период\" = {d} AND {t}.\"Регистратор\" {op} {r}))", &op[..1]));
                },
                None => {}
            }
        }
        let (x, ty) = self.expr(q, sc)?;
        if !ty.date { return Err("Запрос: период виртуальной таблицы должен быть датой, моментом времени или границей".into()); }
        Ok(format!("({t}.\"Период\" {op} {x})"))
    }
    /// A whole number the database counts itself: SQLite keeps numbers as texts and does not think 2 is equal to '2'.
    fn whole(&self, x: String) -> String { if self.pg { x } else { format!("CAST({x} AS TEXT)") } }
    fn bool(&mut self, q: &Q, sc: &Scopes) -> R<String> {
        // a parameter that nobody has set is no truth; PostgreSQL does not take its bytes for a condition
        if matches!(q, Q::Param(p) if matches!(self.params.get(&*p.low), Some(Value::Undefined))) { return Ok("(1 = 0)".into()) }
        Ok(format!("({})", self.expr(q, sc)?.0))
    }
    /// No value in a column of a union: PostgreSQL takes two of them in a row for texts, whatever comes after.
    fn no_value(&self, ty: &Ty) -> String {
        if !self.pg { return "NULL".into() }
        let t = if ty.mixed() { "bytea" } else { crate::db::pg_type(ty) };
        let (t, order) = t.split_once(' ').unwrap_or((t, ""));
        format!("CAST(NULL AS {t}) {order}")
    }
    /// `ПРЕДСТАВЛЕНИЕ()`: the name of an item of a catalog is taken at once, so that it can be sorted by; other values become texts after the query.
    fn shown(&mut self, x: String, ty: Ty) -> (String, Ty) {
        if ty.str.is_some() && ty.count() == 1 { return (x, ty); }
        if let ([m], 1) = (&ty.refs[..], ty.count()) {
            let m = &self.cfg.objects[*m];
            if let (Some(i), false, false, false) = (m.field("наименование"), m.by_code, m.kind.listed(), m.own_text()) {
                self.n += 1;
                let n = self.n;
                return (format!("COALESCE((SELECT d{n}.\"{}\" FROM \"{}\" d{n} WHERE d{n}.\"Ссылка\" = {x}), '')", m.fields[i].name, m.table()), Ty::text(0));
            }
        }
        (x, Ty { shown: true, ..ty })
    }
    fn path(&mut self, p: &[Sym], sc: &Scopes) -> R<(String, Ty)> {
        let text = || p.iter().map(|s| &*s.name).collect::<Vec<_>>().join(".");
        let (x, ty, rest) = 'f: {
            for level in sc {
                if p.len() > 1 { if let Some(s) = level.iter().find(|s| s.low == *p[0].low) {
                    let c = column(&s.cols, &p[1].low).ok_or(format!("Запрос: поле «{}» не найдено", text()))?;
                    break 'f (format!("{}.\"{}\"", s.alias, c.name), c.ty.clone(), &p[2..]);
                } }
                if let Some((s, c)) = level.iter().find_map(|s| Some((s, column(&s.cols, &p[0].low)?))) { break 'f (format!("{}.\"{}\"", s.alias, c.name), c.ty.clone(), &p[1..]); }
            }
            // `РегистрСведений.Курсы.Валюта`: the table by its whole name
            if p.len() > 2 && Kind::by_word(ru(&p[0].low)).is_some() && sc.iter().any(|l| l.iter().any(|s| s.low == *p[1].low)) { return self.path(&p[1..], sc) }
            return Err(format!("Запрос: поле «{}» не найдено", text()));
        };
        self.attributes(x, ty, rest, &text())
    }
    /// Fields of the object that `x` refers to, one after another. `text`: the whole path, for an error.
    fn attributes(&mut self, mut x: String, mut ty: Ty, mut rest: &[Sym], text: &str) -> R<(String, Ty)> {
        let text = || text;
        while let Some(f) = rest.first() {
            rest = &rest[1..];
            if ty.refs.is_empty() { return Err(format!("Запрос: «{}»: поле не ссылка", text())); }
            if ru(&f.low) == "ссылка" { continue; }
            let mut parts = vec![];
            for r in &ty.refs {
                let m = &self.cfg.objects[*r];
                if m.kind.listed() && matches!(&*f.low, "порядок" | "order") {
                    let when: String = m.values.iter().enumerate().map(|(i, v)| format!(" WHEN x'{}{}' THEN dec_add('{i}', '0')", crate::value::hex(&m.uuid), crate::value::hex(&v.2))).collect();
                    parts.push((if when.is_empty() { "NULL".into() } else { format!("CASE {x}{when} END") }, Ty::num(0)));
                    continue;
                }
                if let Some(i) = m.field(&f.low) {
                    let n = self.n + 1;
                    let key = format!("{r} {i} {x}");
                    let sql = self.memo.entry(key).or_insert_with(|| format!("(SELECT d{n}.\"{}\" FROM \"{}\" d{n} WHERE d{n}.\"Ссылка\" = {x})", m.fields[i].name, m.table()));
                    parts.push((sql.clone(), m.fields[i].ty.clone()));
                    self.n = n;
                }
            }
            if parts.is_empty() && rest.is_empty() && ru(&f.low) == "представление" { return Ok(self.shown(x, ty)); }
            let (mut parts, nt) = alike(parts);
            x = match parts.len() { 0 => return Err(format!("Запрос: поле «{}» не найдено", text())), 1 => parts.remove(0), _ => format!("COALESCE({})", parts.join(", ")) };
            ty = nt;
        }
        Ok((x, ty))
    }
    fn expr(&mut self, q: &Q, sc: &Scopes) -> R<(String, Ty)> {
        let b = Ty::boolean();
        Ok(match q {
            Q::Path(p) => match self.path(p, sc) {
                // not a column: the name in the configuration is there
                Err(x) if p.last().is_some_and(|l| matches!(&*l.low, "предопределенный" | "predefined")) => {
                    let mut p = p.clone();
                    p.pop();
                    p.push(Sym::new("ИмяПредопределенныхДанных"));
                    (format!("(COALESCE({}, '') <> '')", self.path(&p, sc).map_err(|_| x)?.0), b)
                }
                // `Представление`, `Т.Представление` of a table of objects, `Т.Контрагент.Представление`
                Err(x) if p.last().is_some_and(|l| matches!(&*l.low, "представление" | "presentation")) => {
                    let mut p = p.clone();
                    p.pop();
                    if p.len() < 2 { p.push(Sym::new("Ссылка")) }
                    let (v, t) = self.path(&p, sc).map_err(|_| x)?;
                    self.shown(v, t)
                }
                // `Т.ВерсияДанных`, `ВерсияДанных`, the text that the object gives
                Err(x) if p.last().is_some_and(|l| matches!(&*l.low, "версияданных" | "dataversion")) => {
                    let mut p = p.clone();
                    p.pop();
                    if p.last().is_none_or(|l| !matches!(&*l.low, "ссылка" | "ref")) { p.push(Sym::new("Ссылка")) }
                    let c = self.path(&p, sc).ok().and_then(|(c, _)| c.strip_suffix("\"Ссылка\"").map(|c| format!("{c}\"{}\"", crate::db::VERSION))).ok_or(x)?;
                    (if self.pg { format!("lpad(to_hex({c}), 16, '0')") } else { format!("printf('%016x', {c})") }, Ty::text(16))
                }
                x => x?,
            },
            Q::Dot(a, rest) => { let (x, ty) = self.expr(a, sc)?; self.attributes(x, ty, rest, "ВЫРАЗИТЬ")? }
            Q::Param(s) => {
                let v = self.params.get(&*s.low).ok_or(format!("Запрос: не задан параметр «{}»", s.name))?;
                if matches!(v, Value::Obj(o) if matches!(&**o, Obj::Table(_))) { return Err(format!("Запрос: параметр «{}» — таблица, ее можно читать только после ИЗ", s.name)) }
                (self.bind(v)?, ty_of(v))
            }
            Q::Const(v) => (self.bind(v)?, ty_of(v)),
            Q::Star(_) => return Err("Запрос: * здесь нельзя".into()),
            Q::Nested(_, t, _) => return Err(format!("Запрос: табличная часть «{}» здесь нельзя", t.name)),
            Q::Not(a) => (format!("NOT {}", self.bool(a, sc)?), b),
            Q::Neg(a) => { let (x, t) = self.expr(a, sc)?; (format!("dec_sub('0', {x})"), t) }
            Q::Bin(op @ ("AND" | "OR"), l, r) => (format!("{} {op} {}", self.bool(l, sc)?, self.bool(r, sc)?), b),
            Q::Bin(op @ ("+" | "-" | "*" | "/"), l, r) => {
                let ((x, t), (y, u)) = (self.expr(l, sc)?, self.expr(r, sc)?);
                if *op == "+" && t.str.is_some() && u.str.is_some() && !t.mixed() && !u.mixed() { return Ok((format!("({x} || {y})"), Ty::text(0))); }
                if t.date || t.str.is_some() || t.boolean || t.any || !t.refs.is_empty() || u.date || u.str.is_some() || u.boolean || u.any || !u.refs.is_empty() { return Err(format!("Запрос: операция {op} не подходит этим типам")); }
                let f = match *op { "+" => "dec_add", "-" => "dec_sub", "*" => "dec_mul", _ => "dec_div" };
                (format!("{f}({x}, {y})"), Ty::num(t.num.max(u.num).unwrap_or(0).max(10)))
            }
            Q::Bin(op, l, r) => {
                // a side that is a condition itself: PostgreSQL does not take `a > b <> c`
                let mut side = |q: &Q| self.expr(q, sc).map(|(x, t)| if matches!(q, Q::Bin("=" | "<>" | "<" | "<=" | ">" | ">=" | "AND" | "OR", ..) | Q::Not(_) | Q::In(..) | Q::InTree(..) | Q::Between(..) | Q::Like(..) | Q::IsNull(..) | Q::RefIs(..)) { (format!("({x})"), t) } else { (x, t) });
                let (l, r) = (side(l)?, side(r)?);
                // identifiers have an order, whatever else the column could hold
                let ids = [&l.1, &r.1].iter().all(|t| matches!(t.fine.others(), [o] if o == "уникальныйидентификатор"));
                let nothing = l.1.count().min(r.1.count()) == 0 && !l.1.any && !r.1.any;
                let (v, t) = alike(vec![l, r]);
                let (x, y) = (&v[0], &v[1]);
                if !ids && !nothing && t.mixed() && !matches!(*op, "=" | "<>") { return Err(format!("Запрос: {op} не подходит полю составного типа, нужно ВЫРАЗИТЬ")); }
                if !matches!(*op, "=" | "<>") && number(&t) { (format!("dec_cmp({x}, {y}) {op} 0"), b) } else if is_text(&t) {
                    // the side that is a column gives its order to both
                    let is_column = [x, y].iter().any(|side| side.ends_with('"') && !side.contains(['(', ' ']));
                    (format!("{x}{} {op} {y}", if is_column { "" } else { collation(&t) }), b)
                } else { (format!("{x} {op} {y}"), b) }
            }
            Q::Case(v, o) => {
                let (mut when, mut then) = (vec![], vec![]);
                for (c, r) in v { when.push(format!(" WHEN {} THEN ", self.bool(c, sc)?)); then.push(self.expr(r, sc)?); }
                if let Some(o) = o { when.push(" ELSE ".into()); then.push(self.expr(o, sc)?); }
                let (then, t) = alike(then);
                let s = when.iter().zip(&then).fold(String::from("CASE"), |s, (w, t)| s + w + t);
                (s + " END", t)
            }
            Q::In(a, v, u) => {
                let mut l: Vec<(String, Ty)> = a.iter().map(|q| self.expr(q, sc)).collect::<R<_>>()?;
                if let Some(u) = u {
                    let (mut s, c) = self.union(u, sc)?;
                    // nothing on the left: the value of the query itself, see `over_tabs`
                    if l.is_empty() { return Ok((format!("({s})"), c.first().map(|c| c.ty.clone()).unwrap_or_default())) }
                    if c.len() != l.len() { return Err("Запрос: в условии В разное количество полей".into()); }
                    if l.iter().zip(&c).any(|(l, c)| l.1.mixed() != c.ty.mixed() && l.1.clone().merge(c.ty.clone()).mixed()) {
                        let list: Vec<String> = l.iter_mut().zip(&c).map(|(l, c)| { let n = format!("q.\"{}\"", c.name); if l.1.clone().merge(c.ty.clone()).mixed() { l.0 = mix(l.0.clone(), &l.1); mix(n, &c.ty) } else { n } }).collect();
                        s = format!("SELECT {} FROM ({s}) AS q", list.join(", "));
                    }
                    let left = l.iter().map(|x| collated(x.0.clone(), &x.1)).collect::<Vec<_>>().join(", ");
                    return Ok((if l.len() > 1 { format!("({left}) IN ({s})") } else { format!("{left} IN ({s})") }, b));
                }
                if l.len() > 1 {
                    // `(А, Б) В ((1, 2), (3, 4))`
                    let mut any: Option<Q> = None;
                    for q in v {
                        let r = match q { Q::Func(n, r, _) if n == "(" && r.len() == a.len() => r, _ => return Err("Запрос: в условии В разное количество полей".into()) };
                        let mut all = a.iter().zip(r).map(|(a, r)| Q::Bin("=", a.clone().into(), r.clone().into()));
                        let Some(first) = all.next() else { continue };
                        let one = all.fold(first, |l, r| Q::Bin("AND", l.into(), r.into()));
                        any = Some(match any { Some(l) => Q::Bin("OR", l.into(), one.into()), None => one });
                    }
                    return match any { Some(q) => self.expr(&q, sc), None => Ok(("1 = 0".into(), b)) }
                }
                l.extend(self.items(v, sc)?);
                let (l, ty) = alike(l);
                if l.len() == 1 { return Ok(("1 = 0".into(), b)); }
                (format!("{} IN ({})", collated(l[0].clone(), &ty), l[1..].join(", ")), b)
            }
            Q::InTree(a, v, u) => (self.tree(a, v, u.as_deref(), sc)?, b),
            Q::Between(a, x, y) => {
                let q = Q::Bin("AND", Q::Bin(">=", a.clone(), x.clone()).into(), Q::Bin("<=", a.clone(), y.clone()).into());
                self.expr(&q, sc)?
            }
            Q::Like(a, p) => {
                let (p, special) = match &**p { Q::Func(f, a, _) if f == "спецсимвол" => (&a[0], Some(&a[1])), p => (p, None) };
                let mask = match p { Q::Const(v) => Some(v), Q::Param(s) => self.params.get(&*s.low), _ => None };
                // sets of characters, or a mask that is known only in the query
                if special.is_some() || !matches!(mask, Some(Value::Str(s)) if !s.contains('[')) {
                    let e = match special { Some(q) => self.expr(q, sc)?.0, None => "''".into() };
                    let (a, p) = (self.expr(a, sc)?.0, self.expr(p, sc)?.0);
                    let icu = if self.pg { " COLLATE \"und-x-icu\"" } else { "" };
                    return Ok((format!("like_set(lower({p}{icu}), lower({a}{icu}), lower({e}))"), b));
                }
                let (a, p) = (self.expr(a, sc)?.0, self.expr(p, sc)?.0);
                (if self.pg { format!("{a} COLLATE \"und-x-icu\" ILIKE {p} ESCAPE ''") } else { format!("{a} LIKE {p}") }, b)
            }
            Q::IsNull(a, y) => (format!("{} IS {}NULL", self.expr(a, sc)?.0, if *y { "" } else { "NOT " }), b),
            Q::RefIs(a, t) => {
                let m = self.meta(t)?;
                let u = crate::value::hex(&self.cfg.objects[m].uuid);
                (format!("substr({}, 1, 16) = x'{u}'", self.expr(a, sc)?.0), b)
            }
            Q::Val(p) => {
                if let (Some(t), 2) = (crate::builtins::kept(&p[0].low), p.len()) {
                    let n = crate::builtins::enum_value(t, &p[1].low).and_then(|v| crate::builtins::enum_index(t, v)).ok_or(format!("Запрос: нет значения «{}»", p[1].name))?;
                    return Ok((format!("'{n}'"), Ty::sys(t)));
                }
                // `БизнесПроцесс.X.ТочкаМаршрута.Y`
                let point = p.len() == 4 && matches!(&*p[2].low, "точкамаршрута" | "routepoint");
                let m = if point { self.cfg.find(Kind::Points, &p[1].low).ok_or_else(|| format!("Запрос: у бизнес-процесса «{}» нет карты маршрута", p[1].name))? } else { self.meta(&p[..2.min(p.len())])? };
                let o = &self.cfg.objects[m];
                let last = p.get(if point { 3 } else { 2 }).ok_or("Запрос: ЗНАЧЕНИЕ без имени")?;
                let id = if ru(&last.low) == "пустаяссылка" { [0; 16] } else {
                    o.values.iter().find(|v| v.0.to_lowercase() == *last.low).ok_or(format!("Запрос: нет значения «{}»", last.name))?.2
                };
                (self.bind(&Value::Ref(m, id))?, Ty::refs(vec![m]))
            }
            Q::Cast(a, t, n) => {
                let (x, ty) = self.expr(a, sc)?;
                // out of a composite field: another type gives NULL
                let take = |f: &str| if ty.mixed() { format!("unmix_{f}({x})") } else { x.clone() };
                match ru(&t[0].low) {
                    // `НЕОПРЕДЕЛЕНО`, a column of a table without values: there is nothing in it, whatever it is made of
                    k @ ("число" | "number" | "строка" | "string" | "дата" | "date" | "булево" | "boolean") if matches!(**a, Q::Const(Value::Null)) || ty.count() == 0 && !ty.any => {
                        let ty = match k { "число" | "number" => Ty::num(*n.get(1).unwrap_or(&0)), "строка" | "string" => Ty::text(*n.first().unwrap_or(&0)), "дата" | "date" => Ty::date(), _ => Ty::boolean() };
                        (self.no_value(&ty), ty)
                    }
                    "число" | "number" if ty.num.is_some() || ty.any => { let x = take("n"); let d = *n.get(1).unwrap_or(&0); (format!("dec_round({x}, {d})"), Ty::num(d)) }
                    "строка" | "string" if ty.str.is_some() || ty.any => { let x = take("s"); (match n.first() { Some(l) => format!("substr({x}, 1, {l})"), None => x }, Ty::text(*n.first().unwrap_or(&0))) }
                    "дата" | "date" if ty.date || ty.any => (take("d"), Ty::date()),
                    "булево" | "boolean" if ty.boolean || ty.any => (take("b"), Ty::boolean()),
                    "число" | "number" => (format!("dec_round({x}, {})", n.get(1).unwrap_or(&0)), Ty::num(*n.get(1).unwrap_or(&0))),
                    _ if t.len() == 2 => {
                        let m = self.meta(t)?;
                        let u = crate::value::hex(&self.cfg.objects[m].uuid);
                        (format!("CASE WHEN substr({x}, 1, 16) = x'{u}' THEN {x} END"), Ty::refs(vec![m]))
                    }
                    _ => return Err(format!("Запрос: ВЫРАЗИТЬ КАК {} пока не поддерживается", t[0].name)),
                }
            }
            Q::Func(f, a, d) => {
                if f == grouping::ABSENT { return Ok(("NULL".into(), a.first().map_or(Ok(null_ty()), |q| self.expr(q, sc).map(|x| x.1))?)) }
                if f == "количество" {
                    return Ok(match &a[..] {
                        [Q::Star(_)] => (self.whole("COUNT(*)".into()), Ty::num(0)),
                        [q] => { let x = self.expr(q, sc)?.0; (self.whole(format!("COUNT({}{x})", if *d { "DISTINCT " } else { "" })), Ty::num(0)) }
                        _ => return Err("Запрос: КОЛИЧЕСТВО с одним полем".into()),
                    });
                }
                if let ("тип" | "type", [Q::Path(p)]) = (f.as_str(), &a[..]) {
                    let t = p.iter().map(|s| &*s.low).collect::<Vec<_>>().join(".");
                    let v = Value::Type(if p.len() == 2 { let o = &self.cfg.objects[self.meta(p)?]; format!("{}ссылка.{}", o.kind.ru().to_lowercase(), o.low) } else { crate::metadata::type_name(&t) }.into());
                    return Ok((self.bind(&v)?, ty_of(&v)));
                }
                // the name of a period is a word, not a field
                let word = |i: usize| match a.get(i) { Some(Q::Path(p)) if p.len() == 1 && crate::value::trunc(0, ru(&p[0].low)).is_some() => Ok(ru(&p[0].low).to_string()), _ => Err(format!("Запрос: {f}: нужен вид периода")) };
                if matches!(f.as_str(), "началопериода" | "конецпериода") {
                    let (x, p) = (self.expr(a.first().ok_or("Запрос: нет даты")?, sc)?.0, word(1)?);
                    return Ok((if f == "началопериода" { format!("date_trunc({x}, '{p}')") } else { format!("(date_next({x}, '{p}') - 1)") }, Ty::date()));
                }
                if matches!((f.as_str(), a.len()), ("добавитькдате" | "разностьдат", 3)) {
                    let (x, p) = (self.expr(&a[0], sc)?.0, word(if f == "разностьдат" { 2 } else { 1 })?);
                    return Ok(if f == "разностьдат" { (format!("date_diff({x}, {}, '{p}')", self.expr(&a[1], sc)?.0), Ty::num(0)) } else { (format!("date_add({x}, '{p}', {})", self.expr(&a[2], sc)?.0), Ty::date()) });
                }
                let x: Vec<(String, Ty)> = a.iter().map(|q| self.expr(q, sc)).collect::<R<_>>()?;
                let first = || x.first().cloned().ok_or(format!("Запрос: {f}: нет параметра"));
                // a database made with the locale C changes only Latin letters
                let icu = if self.pg { " COLLATE \"und-x-icu\"" } else { "" };
                // the usual way, the databases do it themselves
                let from_start = |q: Option<&Q>| matches!(q, Some(Q::Const(Value::Num(n))) if n.is_integer() && !n.is_zero() && n.is_sign_positive());
                match (f.as_str(), x.len()) {
                    ("подстрока", 3) if x[0].1.str.is_some() && x[0].1.count() == 1 && from_start(a.get(1)) && from_start(a.get(2)) => (format!("substr({}, CAST({} AS INTEGER), CAST({} AS INTEGER))", x[0].0, x[1].0, x[2].0), Ty::text(0)),
                    ("сгруппированопо" | "groupedby", _) => return Err(format!("Запрос: функция «{f}»: ее параметр должен быть среди полей СГРУППИРОВАТЬ ПО")),
                    ("сумма", 1) => { let (s, t) = first()?; if !number(&t) { return Err("Запрос: СУММА не от числа".into()); } (format!("dec_sum({}{s})", if *d { "DISTINCT " } else { "" }), t) }
                    ("среднее", 1) => (format!("dec_avg({})", first()?.0), Ty::num(10)),
                    ("минимум" | "максимум", 1) if self.pg && x[0].1.boolean && !x[0].1.mixed() => { let (s, t) = first()?; (format!("{}({s})", if f == "минимум" { "bool_and" } else { "bool_or" }), t) }
                    // PostgreSQL before 18 has neither for bytes: references and values of composite types
                    ("минимум" | "максимум", 1) if self.pg && (x[0].1.mixed() || !x[0].1.refs.is_empty()) => { let (s, t) = first()?; (format!("(array_agg({s} ORDER BY {s}{}) FILTER (WHERE {s} IS NOT NULL))[1]", if f == "минимум" { "" } else { " DESC" }), t) }
                    ("минимум" | "максимум", 1) => { let (s, t) = first()?; (format!("{}({s}{})", if f == "минимум" { "MIN" } else { "MAX" }, collation(&t)), t) }
                    ("типзначения" | "valuetype", 1) => (format!("type_code({})", mix(x[0].0.clone(), &x[0].1)), Ty { any: true, ..Ty::default() }),
                    ("представление" | "представлениессылки", 1) => { let (s, t) = first()?; self.shown(s, t) }
                    ("автономерзаписи", 0) => (self.whole("ROW_NUMBER() OVER ()".into()), Ty::num(0)),
                    ("естьnull", 2) => { let (v, t) = alike(x); (format!("COALESCE({}, {})", v[0], v[1]), t) }
                    ("окр" | "round", 1 | 2) => { let n = match a.get(1) { None => 0, Some(Q::Const(Value::Num(n))) => n.to_string().parse().map_err(|_| "Запрос: ОКР")?, Some(_) if number(&x[1].1) => return Ok((format!("dec_round({}, CAST(dec_int({}) AS INTEGER))", x[0].0, x[1].0), Ty::num(10))), _ => return Err(format!("Запрос: функция «{f}»: точность не число")) }; if !number(&x[0].1) && x[0].1 != null_ty() { return Err(format!("Запрос: функция «{f}»: параметр 1 не число")) } (format!("dec_round({}, {n})", x[0].0), Ty::num(n.max(0) as u32)) }
                    ("строка" | "string", 1) if x[0].1.str.is_some() && !x[0].1.mixed() || self.pg && number(&x[0].1) => (if number(&x[0].1) { format!("trim_scale({})::text", x[0].0) } else { x[0].0.clone() }, Ty::text(0)),
                    // a number is kept as its text
                    ("строка" | "string", 1) if number(&x[0].1) => (format!("({} || '')", x[0].0), Ty::text(0)),
                    ("год" | "квартал" | "месяц" | "неделя" | "деньгода" | "деньнедели" | "день" | "час" | "минута" | "секунда", 1) => (format!("date_part({}, '{f}')", x[0].0), Ty::num(0)),
                    ("датавремя", 3..=6) if a.iter().all(|q| matches!(q, Q::Const(Value::Num(_)))) => {
                        let mut n = [0i64; 6];
                        for (i, q) in a.iter().enumerate() { if let Q::Const(Value::Num(v)) = q { n[i] = v.to_string().parse().map_err(|_| "Запрос: ДАТАВРЕМЯ")?; } }
                        let s = format!("{:04}{:02}{:02}{:02}{:02}{:02}", n[0], n[1], n[2], n[3], n[4], n[5]);
                        (self.bind(&Value::Date(crate::value::parse_date(&s).ok_or("Запрос: функция «датавремя»: неверная дата")?))?, Ty::date())
                    }
                    _ => match scalar::call(f, &x, icu)? {
                        Some(x) => x,
                        None => return Err(format!("Запрос: функция «{f}» с {} параметрами неизвестна или пока не поддерживается", x.len())),
                    },
                }
            }
        })
    }
    fn meta(&self, p: &[Sym]) -> R<usize> {
        Kind::by_word(ru(&p[0].low)).and_then(|k| self.cfg.find(k, &p.get(1)?.low)).ok_or(format!("Запрос: тип «{}» не найден", p.iter().map(|s| &*s.name).collect::<Vec<_>>().join(".")))
    }
}

/// Runs a batch. Temporary tables live until its end.
/// An expression on its own, as data composition has them.
pub(crate) fn expression(t: &str) -> R<Q> { let mut p = P { t: lex(t, true)?, i: 0 }; let q = p.expr()?; if matches!(p.peek(), Tok::Eof) { Ok(q) } else { p.err("конец выражения") } }
/// The words of a text; what stands in braces is for a builder of queries and for data composition, a query runs without it.
fn tokens(t: &str) -> R<Vec<crate::lexer::Token>> {
    let (mut all, mut deep) = (lex(t, true)?, 0);
    all.retain(|t| match t.tok { Tok::P("{") => { deep += 1; false } Tok::P("}") if deep > 0 => { deep -= 1; false } Tok::Eof => true, _ => deep == 0 });
    Ok(all)
}
/// Whether a text is a batch of queries.
pub(crate) fn batch_ok(t: &str) -> R<()> { P { t: tokens(t)?, i: 0 }.batch().map(drop).map_err(|x| grouping::place(t, x)) }
/// Goes through an expression and all that is inside.
pub(crate) fn walk(q: &Q, f: &mut dyn FnMut(&Q)) {
    f(q);
    match q {
        Q::Not(a) | Q::Neg(a) | Q::Cast(a, ..) | Q::IsNull(a, _) | Q::RefIs(a, _) | Q::Dot(a, _) => walk(a, f),
        Q::Bin(_, a, b) | Q::Like(a, b) => { walk(a, f); walk(b, f) }
        Q::Between(a, b, c) => { walk(a, f); walk(b, f); walk(c, f) }
        Q::Case(v, o) => { for (a, b) in v { walk(a, f); walk(b, f) } if let Some(o) = o { walk(o, f) } }
        Q::Func(_, v, _) => for a in v { walk(a, f) },
        Q::In(a, v, _) => for x in a.iter().chain(v) { walk(x, f) },
        Q::InTree(a, v, _) => for x in std::iter::once(&**a).chain(v) { walk(x, f) },
        _ => {}
    }
}
/// Names of the fields a query gives, in lower case; `None` when it has `*`.
pub(crate) fn columns(t: &str) -> R<Option<Vec<String>>> {
    let u = P { t: lex(t, true)?, i: 0 }.union()?;
    let from = &u.parts[0].1.from;
    Ok(u.parts[0].1.fields.iter().enumerate().map(|(i, (q, n))| match (q, n) {
        (Q::Star(_), _) => None,
        (_, Some(n)) => Some(n.low.to_string()),
        (Q::Path(p), _) => Some(own_words(p, &|n| from.iter().any(|f| *f.alias.low == *n)).iter().map(|s| &*s.low).collect()),
        _ => Some(format!("поле{}", i + 1)),
    }).collect())
}
/// Columns of the last query of a text that are paths, by their names, and what its main table is called there.
#[derive(Default)]
pub(crate) struct Selected { pub fields: Vec<(String, String)>, pub alias: Option<String> }
/// `None`: there are several queries in one, a field of it says nothing.
pub(crate) fn selected(t: &str, main: Option<(Kind, &str)>) -> Option<Selected> {
    let Some(Item::Select(u)) = P { t: lex(t, true).ok()?, i: 0 }.batch().ok()?.pop() else { return None };
    let [(_, s)] = &u.parts[..] else { return None };
    let is = |f: &&Src| matches!((&f.t, main), (Tbl::Named(p, _), Some((k, n))) if p.len() == 2 && Kind::by_word(ru(&p[0].low)) == Some(k) && *p[1].low == *n);
    let path = |p: &[Sym]| p.iter().map(|s| &*s.name).collect::<Vec<_>>().join(".");
    let named = |p: &[Sym]| own_words(p, &|n| s.from.iter().any(|f| *f.alias.low == *n)).iter().map(|s| &*s.low).collect::<String>();
    let fields = s.fields.iter().filter_map(|(q, n)| match q { Q::Path(p) => Some((n.as_ref().map_or_else(|| named(p), |n| n.low.to_string()), path(p))), _ => None }).collect();
    Some(Selected { fields, alias: s.from.iter().find(is).map(|f| f.alias.name.to_string()) })
}
/// What is wanted of the last query of a text: rows from a place on, or only their number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Window { Rows(u64, u64), Count }
/// Narrows the last query; false: it is of a kind that has to be read whole.
fn window(items: &mut [Item], w: Window) -> R<bool> {
    let Some(Item::Select(u)) = items.last_mut() else { return Ok(false) };
    let [(_, s)] = &mut u.parts[..] else { return Ok(false) };
    if u.totals.is_some() || s.top.is_some() || s.into.is_some() { return Ok(false) }
    match w {
        Window::Rows(from, count) => (s.skip, s.top) = (from, Some(count)),
        Window::Count => {
            if s.distinct || !s.group.is_empty() || s.having.is_some() { return Ok(false) }
            let Some(Item::Select(mut n)) = P { t: lex("ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК К", true)?, i: 0 }.batch()?.pop() else { return Ok(false) };
            s.fields = std::mem::take(&mut n.parts[0].1.fields);
            u.order.clear();
        }
    }
    Ok(true)
}
pub(crate) fn run(who: &Interp, text: &str, params: &HashMap<String, Value>, lists: &HashMap<String, Vec<Value>>, middle: bool, keeper: Option<&TempSet>) -> R<Vec<Rows>> { run_text(who, text, params, lists, middle, keeper).map_err(|x| grouping::place(text, x)) }
fn run_text(who: &Interp, text: &str, params: &HashMap<String, Value>, lists: &HashMap<String, Vec<Value>>, middle: bool, keeper: Option<&TempSet>) -> R<Vec<Rows>> {
    let tokens = tokens(text)?;
    let mut tabs: Vec<Sym> = vec![];
    for w in tokens.windows(2) { if let (Tok::P("&"), Tok::Ident(n)) = (&w[0].tok, &w[1].tok) { if matches!(params.get(&*n.low), Some(Value::Obj(o)) if matches!(&**o, Obj::Table(_))) && !tabs.iter().any(|t| t.low == n.low) { tabs.push(n.clone()) } } }
    let mut items = P { t: tokens, i: 0 }.batch()?;
    performer::add(who, &mut items)?;
    if text.contains(DOC) { trace::add(&who.cfg, &mut items) }
    if let Some(w) = who.window.take() { who.parted.set(window(&mut items, w)?) }
    let sink = who.sink.take();
    if let Some(k) = keeper { return run_kept(who, &items, params, &tabs, lists, middle, k) }
    let c = &who.db;
    // a query of a module that sets session parameters may run inside another one
    let level = who.access.nest.get();
    let mut temps = Temps { n: level * 1000, sink, ..Default::default() };
    who.access.nest.set(level + 1);
    let r = tables(who, &tabs, params, &mut temps).and_then(|_| run_items(who, &items, params, lists, &mut temps, middle));
    who.access.nest.set(level);
    let drop = (level * 1000..temps.n).try_for_each(|i| c.batch(&format!("DROP TABLE IF EXISTS {}.vt{i}", c.temp())));
    let r = r?;
    drop?;
    Ok(r)
}
fn run_kept(who: &Interp, items: &[Item], params: &HashMap<String, Value>, tabs: &[Sym], lists: &HashMap<String, Vec<Value>>, middle: bool, k: &TempSet) -> R<Vec<Rows>> {
    drop_gone(who, k)?;
    let had: Vec<Kept> = k.map.borrow().clone();
    let first = who.temps.next.get();
    let mut temps = Temps { map: had.iter().map(|t| (t.name.to_lowercase(), (t.sql.clone(), t.cols.clone()))).collect(), n: first, kept: true, sink: None };
    let r = tables(who, tabs, params, &mut temps).and_then(|_| run_items(who, items, params, lists, &mut temps, middle));
    temps.map.retain(|k, _| !k.starts_with('&'));
    who.temps.next.set(temps.n);
    // an error leaves the tables that were made before it, as a query that is run in parts would
    let mut now: Vec<Kept> = temps.map.into_iter().map(|(low, (sql, cols))| Kept { name: items.iter().find_map(|i| match i { Item::Select(u) => u.parts[0].1.into.as_ref().filter(|n| *n.low == *low).map(|n| n.name.to_string()), _ => None }).or_else(|| had.iter().find(|t| t.name.to_lowercase() == low).map(|t| t.name.clone())).unwrap_or(low), sql, cols }).collect();
    now.sort_by(|a, b| (a.sql.len(), &a.sql).cmp(&(b.sql.len(), &b.sql)));
    // what `УНИЧТОЖИТЬ` named, and what was not finished
    k.gone.borrow_mut().extend(had.iter().map(|t| t.sql.clone()).chain((first..temps.n).map(|i| format!("{}.vtm{i}", who.db.temp()))).filter(|n| !now.iter().any(|t| t.sql == *n)));
    *k.map.borrow_mut() = now;
    // the error of the query says more than one of cleaning after it
    let r = r?;
    drop_gone(who, k)?;
    Ok(r)
}
fn drop_gone(who: &Interp, k: &TempSet) -> R<()> {
    let names = std::mem::take(&mut *k.gone.borrow_mut());
    names.iter().try_for_each(|n| who.db.batch(&format!("DROP TABLE IF EXISTS {n}")))
}
/// Tables of values among the parameters become temporary tables.
fn tables(who: &Interp, tabs: &[Sym], params: &HashMap<String, Value>, temps: &mut Temps) -> R<()> {
    let (c, cfg) = (&who.db, &who.cfg);
    for n in tabs {
        let Some(Value::Obj(o)) = params.get(&*n.low) else { continue };
        let Obj::Table(t) = &**o else { continue };
        let rows: Vec<Vec<Value>> = t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, v) = &**r { Some(v.borrow().clone()) } else { None }).collect();
        // a column without a type takes the types of its values
        let cols: Vec<Col> = t.cols.borrow().iter().enumerate().map(|(i, col)| {
            let mut ty = Ty { any: false, ..col.ty.clone() };
            for v in rows.iter().map(|r| &r[i]) { ty = ty.merge(ty_of(v)) }
            if rows.iter().any(|r| matches!(r[i], Value::Undefined)) && (ty.num.is_some() || ty.str.is_some() || ty.date || ty.boolean) { ty.any = true }
            Col { name: col.name.to_string(), low: col.low.to_string(), ty, tab: None }
        }).collect();
        // what the database has no place for, a list of values, does not hinder the other columns: a query that asks for it does not find the field
        let (at, cols): (Vec<usize>, Vec<Col>) = cols.into_iter().enumerate().filter(|(i, k)| !rows.iter().any(|r| matches!(r[*i], Value::Obj(_)) && crate::db::store(cfg, &k.ty, &r[*i]).is_err())).unzip();
        if cols.is_empty() { return Err(format!("Запрос: в таблице «{}» нет колонок", n.name)) }
        let name = format!("{}.vt{}{}", c.temp(), if temps.kept { "m" } else { "" }, temps.n);
        temps.n += 1;
        c.batch(&format!("DROP TABLE IF EXISTS {name}"))?;
        c.run(&format!("CREATE {} ({})", if c.is_pg() { format!("TEMP TABLE {}", &name[5..]) } else { format!("TABLE {name}") }, cols.iter().map(|k| crate::db::typed(c.is_pg(), &k.name, &k.ty)).collect::<Vec<_>>().join(",")), &[])?;
        for part in rows.chunks((900 / cols.len()).max(1)) {
            let (mut b, mut q) = (vec![], vec![]);
            for r in part {
                q.push(format!("({})", (1..=cols.len()).map(|i| format!("?{}", b.len() + i)).collect::<Vec<_>>().join(",")));
                for (v, k) in at.iter().map(|i| &r[*i]).zip(&cols) { b.push(crate::db::store(cfg, &k.ty, v).map_err(|x| format!("Запрос: таблица «{}», колонка «{}»: {x}", n.name, k.name))?) }
            }
            c.run(&format!("INSERT INTO {name} VALUES {}", q.join(",")), &b)?;
        }
        temps.map.insert(format!("&{}", n.low), (name, cols));
    }
    Ok(())
}
/// A query as SQL: the text, its columns, parameters, tabular sections among the fields, journals.
type Made = (String, Vec<Col>, Vec<Sql>, Vec<(usize, Nests)>, Vec<usize>);
fn make(t: &mut Tr, u: &Union) -> R<Made> {
    let (sql, cols) = t.union(u, &vec![])?;
    let (mut binds, nested) = (std::mem::take(&mut t.binds), std::mem::take(&mut t.nested));
    // a constant that only says how to count, `ОКР(Х, 2)`, is not in the text
    access::trim(&sql, &mut binds);
    Ok((sql, cols, binds, nested, std::mem::take(&mut t.journals)))
}
/// `РАЗРЕШЕННЫЕ` of a query, or of the one that data composition wrapped.
fn allowed(u: &Union) -> bool { u.parts.iter().any(|(_, s)| s.allowed || s.from.iter().any(|f| matches!(&f.t, Tbl::Sub(u) if &*f.alias.name == COMPOSED && allowed(u)))) }
fn run_items(who: &Interp, items: &[Item], params: &HashMap<String, Value>, lists: &HashMap<String, Vec<Value>>, temps: &mut Temps, middle: bool) -> R<Vec<Rows>> {
    let (c, cfg) = (&who.db, &who.cfg);
    let mut out = vec![];
    for it in items {
        let u = match it {
            Item::Drop(n) => { temps.map.remove(&*n.low).ok_or(format!("Запрос: таблица «{}» не найдена", n.name))?; out.push(Rows::default()); continue; }
            Item::Select(u) => u,
        };
        let mut u = u.clone();
        if let (Some(t), true) = (&u.update, c.in_tx()) { hold(who, &u, t)?; }
        let into = u.parts[0].1.into.is_some();
        let totals = if into { None } else { u.totals.take() };
        let lenient = who.access.lenient.get() || allowed(&u);
        let new = |plain: bool| Tr { reader: Some(who), cfg, params, binds: vec![], temps, n: 0, lists, pg: c.is_pg(), plain: plain || c.plain.get(), db: Some(c), memo: HashMap::new(), nested: vec![], journals: vec![], coarse: false, counted: None, lone: false };
        let mut t = new(false);
        let (mut sql, mut cols, mut binds, mut nested, mut journals) = make(&mut t, &u)?;
        let (mut own, mut plain) = (binds.clone(), false);
        if !c.dry.get() { who.before_read(&sql)?; }
        let mut fence = access::fence(who, &sql, &mut binds, "read", false, &journals)?;
        if matches!(fence, Fence::Totals) {
            // the totals do not know which records are hidden: only the records do
            plain = true;
            (sql, cols, binds, nested, journals) = make(&mut new(true), &u)?;
            own = binds.clone();
            fence = access::fence(who, &sql, &mut binds, "read", false, &journals)?;
        }
        let mut ready = None;
        if let Fence::Shut { sql: shut, lost, rows } = fence {
            if let (Some(x), false) = (lost, lenient) { return Err(x); }
            if rows && !lenient && !c.dry.get() {
                ready = access::untouched(c, &shut, &binds, &sql, &own)?;
                if ready.is_none() {
                    // of rows that are alike in their order `ПЕРВЫЕ` may take these or those
                    let mut all = u.clone();
                    for p in &mut all.parts { p.1.top = None }
                    let mut same = false;
                    if u.parts.iter().any(|p| p.1.top.is_some()) {
                        let (sql, _, mut binds, _, _) = make(&mut new(plain), &all)?;
                        let own = binds.clone();
                        if let Fence::Shut { sql: shut, .. } = access::fence(who, &sql, &mut binds, "read", false, &journals)? { same = access::untouched(c, &shut, &binds, &sql, &own)?.is_some() }
                    }
                    if !same { return Err(access::first(who, &sql, "read")); }
                }
            }
            sql = shut;
        } else if matches!(fence, Fence::Totals) { return Err(crate::rights::DENIED.into()); }
        let ends_at = t;
        if std::env::var_os("REGISTR_SQL").is_some() { eprintln!("{sql}"); }
        let sql = if c.dry.get() { format!("SELECT * FROM ({sql}) AS types_only LIMIT 0") } else { sql };
        if let Some(n) = u.parts.first().and_then(|p| p.1.into.as_ref()) {
            let name = format!("{}.vt{}{}", c.temp(), if temps.kept { "m" } else { "" }, temps.n);
            temps.n += 1;
            if temps.map.contains_key(&*n.low) { return Err(format!("Запрос: таблица «{}» уже есть", n.name)); }
            // an error of the query before could leave it
            c.batch(&format!("DROP TABLE IF EXISTS {name}"))?;
            let k = c.run(&format!("CREATE TABLE {name} AS {sql}"), &binds)?;
            indexes(c, &name, &cols, &u, k).map_err(|x| if x.starts_with("Запрос") { x } else { format!("Запрос: временная таблица «{}»: {x}", n.name) })?;
            // `ВыполнитьПакетСПромежуточнымиДанными` gives the rows of temporary tables, too
            let seen = if middle { Some((kept_rows(who, &name, &cols)?, cols.iter().map(|c| (c.name.clone(), c.ty.clone())).collect())) } else { None };
            temps.map.insert(n.low.to_string(), (name, cols));
            if let Some((rows, cols)) = seen { out.push(Rows { cols, rows, ..Default::default() }); continue; }
            out.push(Rows { cols: vec![("Количество".into(), Ty::num(0))], rows: vec![vec![Value::int(k as i64)]], ..Default::default() });
            continue;
        }
        // the types are known without the database, whatever the parameters are
        let mut rows = vec![];
        let most = who.access.most.get();
        let sink = temps.sink.clone().filter(|_| totals.is_none() && nested.is_empty() && items.last().is_some_and(|x| std::ptr::eq(x, it)));
        let mut take = |r: &mut [Sql]| {
            if let Some(s) = sink.as_ref().filter(|s| rows.len() >= s.every) {
                let mut part = Rows { cols: cols.iter().map(|c| (c.name.clone(), c.ty.clone())).collect(), rows: std::mem::take(&mut rows), ..Default::default() };
                who.shown_texts(&mut part).and_then(|_| (s.to)(who, part)).map_err(|x| x.to_string())?;
            }
            if most > 0 && rows.len() >= most { return Err(format!("Запрос дал больше {most} строк: нужны отбор, группировка или ПЕРВЫЕ")) } rows.push(crate::db::values(cfg, r, cols.iter().map(|c| &c.ty))?); Ok(()) };
        match ready { _ if c.dry.get() || c.catch(&sql, &binds) => {} Some(r) => for mut r in r { take(&mut r)? }, None if sink.is_some() => c.each_by_parts(&sql, &binds, &mut take)?, None => c.each(&sql, &binds, &mut take)? }
        // the ends of ПЕРИОДАМИ are known before the query runs
        let ends = totals.iter().flat_map(|t| &t.by).map(|b| match &b.periods {
            Some((p, [a, z])) => { let at = |q: &Option<Q>| match q { None => Ok(None), Some(q) => ends_at.edge(q, true).map(|e| e.map(|e| e.at).filter(|d| *d > 0)).ok_or("Запрос: ПЕРИОДАМИ: граница должна быть датой или параметром".to_string()) }; Ok(Some((p.clone(), at(a)?, at(z)?))) }
            None => Ok(None),
        }).collect::<R<Vec<_>>>()?;
        let mut rows = rows;
        for (k, nests) in nested { fill(who, lenient, &mut rows, k, &nests, params, lists, temps)?; }
        let mut r = Rows { cols: cols.into_iter().map(|c| (c.name, c.ty)).collect(), rows, ..Default::default() };
        if let Some(t) = totals { r = total(who, r, &t, &u, &|p| params.get(&*p.low).cloned().ok_or(format!("Запрос: не задан параметр «{}»", p.name)), ends)?; }
        out.push(r);
    }
    Ok(out)
}

/// `ИНДЕКСИРОВАТЬ ПО`: indexes of a new temporary table.
fn indexes(c: &Db, table: &str, cols: &[Col], u: &Union, rows: u64) -> R<()> {
    let s = &u.parts[0].1;
    let from: Vec<Sym> = s.from.iter().map(|f| f.alias.clone()).collect();
    let mut n = 0;
    for (fields, unique) in &u.index {
        let mut at = vec![];
        for q in fields {
            let text = grouping::print(q, &from);
            let own = match q { Q::Path(p) if p.len() == 1 => place_of(cols, &p[0].low), _ => None };
            let Some(k) = own.or_else(|| if s.fields.len() == cols.len() { s.fields.iter().position(|f| grouping::print(&f.0, &from) == text) } else { None }) else {
                let Q::Path(p) = q else { return Err("Запрос: ИНДЕКСИРОВАТЬ ПО: нужны поля выборки".into()) };
                // with `*` the field is known by its last word
                match cols.iter().position(|c| p.last().is_some_and(|l| *l.low == *c.low)) { Some(k) => { at.push(k); continue } None => return Err(format!("Запрос: поле «{}» не найдено среди полей выборки, индекс по нему не построить", p.iter().map(|s| &*s.name).collect::<Vec<_>>().join("."))) }
            };
            if !at.contains(&k) { at.push(k) }
        }
        // a few rows are found without it, and after a new index SQLite reads every prepared statement of the session anew
        if !unique && !c.is_pg() && rows < 200 { continue }
        // PostgreSQL has no room for long values in an index
        if !unique && c.is_pg() && at.iter().any(|k| cols[*k].ty.any || cols[*k].ty.mixed() || cols[*k].ty.str.is_some_and(|l| l == 0 || l > 500)) { continue }
        let (head, own) = if c.is_pg() { (String::new(), table) } else { (format!("{table}_i{n}"), table.split_once('.').map_or(&*table, |x| x.1)) };
        n += 1;
        let list: Vec<String> = at.iter().map(|k| format!("\"{}\"", cols[*k].name)).collect();
        c.batch(&format!("CREATE {}INDEX {head} ON {own} ({})", if *unique { "UNIQUE " } else { "" }, list.join(", "))).map_err(|x| if *unique && x.to_lowercase().contains("uni") { "значения индекса УНИКАЛЬНО повторяются".into() } else { x })?;
    }
    Ok(())
}
/// `ДЛЯ ИЗМЕНЕНИЯ`: nobody else reads these tables for a change or writes them until the end of the transaction. Only with automatic locks: with managed ones modules lock what they need.
fn hold(who: &Interp, u: &Union, named: &[Vec<Sym>]) -> R<()> {
    fn all(u: &Union, out: &mut Vec<Vec<Sym>>) { for f in u.parts.iter().flat_map(|p| &p.1.from) { match &f.t { Tbl::Named(p, _) => out.push(p.clone()), Tbl::Sub(u) => all(u, out) } } }
    let mut t = named.to_vec();
    if t.is_empty() { all(u, &mut t) }
    let mut metas = BTreeSet::new();
    for p in &t {
        let Some(m) = p.get(1).and_then(|n| Kind::by_word(ru(&p[0].low)).and_then(|k| who.cfg.find(k, &n.low))) else { if named.is_empty() || p.len() == 1 { continue } return Err(format!("Запрос: таблица «{}» не найдена", p.iter().map(|s| &*s.name).collect::<Vec<_>>().join("."))) };
        if who.cfg.objects[m].auto_lock { metas.insert(m); }
    }
    who.lock_whole(&metas)
}

impl Tr<'_> {
    /// A tabular section named among fields without a list of its own ones, `Т.Товары`: a table of all its fields.
    fn whole_tab(&self, q: &Q, all: &Scopes) -> Option<Q> {
        let Q::Path(p) = q else { return None };
        let (tab, before) = p.split_last()?;
        let here = all.first()?;
        if before.is_empty() && here.iter().any(|s| s.cols.iter().any(|c| c.low == *tab.low)) { return None }
        let of = |t: &Ty| matches!(t.refs[..], [m] if self.cfg.objects[m].tabs.iter().any(|t| *t.low == *tab.low));
        let link = |s: &Scope| s.cols.iter().find(|c| c.low == "ссылка" && of(&c.ty)).map(|c| vec![Sym::new(&s.low), Sym::new(&c.name)]);
        let at = match before {
            [] => here.iter().find_map(link)?,
            [a] if here.iter().any(|s| s.low == *a.low) => { let s = here.iter().find(|s| s.low == *a.low)?; if s.cols.iter().any(|c| c.low == *tab.low) { return None } link(s)? }
            _ => return None,
        };
        Some(Q::Nested(at, tab.clone(), vec![(Q::Star(None), None)]))
    }
}

/// How the rows of a result are grouped: a selection may ask for a grouping by its name, with all values it has in the whole result.
#[derive(Default, Debug)]
pub struct Plan { sums: Vec<(usize, E)>, points: Vec<Point>, /** The parent of an item, for groupings by a hierarchy. */ up: HashMap<Key, Value> }
/// One grouping. `values`: those of the whole result and, with `ПЕРИОДАМИ`, the periods between its ends.
#[derive(Debug)]
struct Point { col: usize, name: String, tree: Option<bool>, values: Vec<Value> }
impl Plan {
    pub fn name(&self, point: usize) -> &str { point.checked_sub(1).and_then(|p| self.points.get(p)).map_or("", |p| &p.name) }
}
/// Groups of a hierarchy: an item, or a parent with what is under it.
#[derive(Default)]
struct Branch { value: Option<Value>, folder: bool, part: Vec<usize>, own: Vec<usize>, kids: Vec<Branch> }
/// Items with their parents, the nearest first, and their records become a tree. `only`: the items themselves are not in it.
fn forest(groups: Vec<(Vec<Value>, Value, Vec<usize>)>, only: bool) -> Branch {
    let folders: std::collections::HashSet<Key> = groups.iter().flat_map(|g| &g.0).map(Key::of).collect();
    let mut top = Branch::default();
    for (mut up, v, g) in groups {
        // an item that is a parent of others stands under itself, too
        if folders.contains(&Key::of(&v)) { up.insert(0, v.clone()) }
        let mut b = &mut top;
        for f in up.into_iter().rev() {
            let k = match b.kids.iter().position(|x| x.folder && x.value.as_ref().is_some_and(|v| Key::of(v) == Key::of(&f))) { Some(k) => k, None => { b.kids.push(Branch { value: Some(f), folder: true, ..Default::default() }); b.kids.len() - 1 } };
            b = &mut b.kids[k];
            b.part.extend(&g);
        }
        if only { b.own.extend(g) } else { b.kids.push(Branch { value: Some(v), part: g, ..Default::default() }) }
    }
    top
}

fn total(who: &Interp, mut r: Rows, t: &Totals, u: &Union, param: &dyn Fn(&Sym) -> R<Value>, ends: Vec<Option<(String, Option<i64>, Option<i64>)>>) -> R<Rows> {
    let fields = &u.parts[0].1.fields;
    let from: Vec<Sym> = u.parts[0].1.from.iter().map(|f| f.alias.clone()).collect();
    // positions in `fields` are columns only when there is no `*`
    let exact = !fields.iter().any(|f| matches!(f.0, Q::Star(_)));
    let (names, texts): (Vec<String>, Vec<String>) = (r.cols.iter().map(|c| c.0.to_lowercase()).collect(), if exact { fields.iter().map(|f| match &f.0 { Q::Func(n, a, _) if n == grouping::ABSENT => grouping::print(&a[0], &from), q => grouping::print(q, &from) }).collect() } else { vec![] });
    let kinds: Vec<Ty> = r.cols.iter().map(|c| c.1.clone()).collect();
    let col = |q: &Q| -> R<usize> {
        let text = || { let t = grouping::print(q, &from); texts.iter().position(|x| *x == t) };
        match q {
            Q::Path(p) => (if p.len() == 1 { names.iter().position(|c| *c == *p[0].low).or_else(|| names.iter().zip(&kinds).position(|(n, t)| shortly(n, t, &p[0].low))).or_else(text) } else { text() }).ok_or(format!("Запрос: в ИТОГАХ нет поля «{}»", p.iter().map(|s| &*s.name).collect::<Vec<_>>().join("."))),
            // a constant field is not the constant itself
            Q::Const(_) | Q::Param(_) => Err(String::new()),
            // counted anew for the group
            q if q.sums() => Err(String::new()),
            _ => text().ok_or_else(|| "Запрос: в ИТОГАХ ПО нет такого выражения среди полей выборки".into()),
        }
    };
    let mut plan = Plan::default();
    for (q, name) in &t.sums {
        let e = summing::make(q, &col, param, false)?;
        let to = match (name, &e) {
            (Some(n), _) => names.iter().position(|c| *c == *n.low),
            (None, E::Agg(_, x)) if matches!(**x, E::Col(_)) => if let E::Col(c) = **x { Some(c) } else { None },
            _ => None,
        };
        // a name of its own is a column that only totals have
        let to = match to {
            Some(c) => c,
            None => {
                let n = name.as_ref().map_or_else(|| format!("Поле{}", r.cols.len() + 1), |n| n.name.to_string());
                let ty = e.ty(&r.cols);
                r.cols.push((n, ty));
                for x in &mut r.rows { x.push(Value::Null) }
                r.cols.len() - 1
            }
        };
        plan.sums.push((to, e));
    }
    for (b, ends) in t.by.iter().zip(ends) {
        let k = col(&b.q)?;
        let mut seen = std::collections::HashSet::new();
        let mut values: Vec<Value> = r.rows.iter().map(|r| &r[k]).filter(|v| seen.insert(Key::of(v))).cloned().collect();
        if let Some(e) = ends {
            if !r.cols[k].1.date { return Err(format!("Запрос: ПЕРИОДАМИ: поле «{}» не дата", r.cols[k].0)); }
            let desc = u.order.iter().any(|o| o.desc && col(&o.q).is_ok_and(|c| c == k));
            values = with_periods(values, e, desc)?;
        }
        if b.tree.is_some() && r.cols[k].1.refs.is_empty() { return Err(format!("Запрос: ИТОГИ по иерархии: поле «{}» не ссылка", r.cols[k].0)); }
        // references without a hierarchy are grouped as they are
        let tree = b.tree.filter(|_| r.cols[k].1.refs.iter().any(|r| who.cfg.objects[*r].field("родитель").is_some()));
        if tree.is_some() { parents(who, &values, &mut plan.up)?; }
        plan.points.push(Point { col: k, name: b.name.as_ref().map_or(r.cols[k].0.clone(), |n| n.name.to_string()), tree, values });
    }
    let mut out = Rows { cols: r.cols, ..Default::default() };
    let all: Vec<usize> = (0..r.rows.len()).collect();
    if t.overall && !all.is_empty() {
        out.rows.push(summary(&r.rows, &all, &plan.sums, &[])?);
        out.tree.push(Node { kind: RowKind::Overall, level: 0, end: 0, point: 0 });
        plan.level(&r.rows, all, 0, 1, &mut vec![], &mut out)?;
        out.tree[0].end = out.rows.len();
    } else { plan.level(&r.rows, all, 0, 0, &mut vec![], &mut out)?; }
    out.plan = Rc::new(plan);
    Ok(out)
}
/// Values of a grouping with the periods the result has no rows for, in the order of dates.
fn with_periods(mut values: Vec<Value>, (per, from, to): (String, Option<i64>, Option<i64>), desc: bool) -> R<Vec<Value>> {
    let have: BTreeSet<i64> = values.iter().filter_map(|v| if let Value::Date(d) = v { Some(*d) } else { None }).collect();
    let (Some(from), Some(to)) = (from.or(have.first().copied()), to.or(have.last().copied())) else { return Ok(values) };
    let mut d = crate::value::trunc(from, &per).ok_or("Запрос: вид периода")?;
    let mut n = 0;
    while d <= to {
        if !have.contains(&d) { values.push(Value::Date(d)) }
        d = crate::value::next_period(d, &per).ok_or("Запрос: вид периода")?;
        n += 1;
        if n > 1_000_000 { return Err("Запрос: ПЕРИОДАМИ: слишком много периодов".into()); }
    }
    // NULL and the like stand first
    let at = |v: &Value| if let Value::Date(d) = v { *d } else { i64::MIN };
    values.sort_by_key(at);
    if desc { values.reverse() }
    Ok(values)
}
/// Finds the parents of items, up to the top.
fn parents(who: &Interp, values: &[Value], up: &mut HashMap<Key, Value>) -> R<()> {
    let cfg = &who.cfg;
    let mut next: Vec<Value> = values.to_vec();
    while !next.is_empty() {
        let mut by: HashMap<usize, Vec<Sql>> = HashMap::new();
        for v in std::mem::take(&mut next) { if let Value::Ref(m, id) = &v { if *id != [0; 16] && cfg.objects[*m].field("родитель").is_some() && up.insert(Key::of(&v), Value::Undefined).is_none() { by.entry(*m).or_default().push(to_sql(cfg, &v)?); } } }
        for (m, ids) in by {
            let o = &cfg.objects[m];
            let ty = &o.fields[o.field("родитель").ok_or("Запрос: нет родителя")?].ty;
            for ids in ids.chunks(500) {
                let list: Vec<String> = (1..=ids.len()).map(|n| format!("?{n}")).collect();
                for r in access::read(who, &format!("SELECT \"Ссылка\", \"Родитель\" FROM \"{}\" WHERE \"Ссылка\" IN ({})", o.table(), list.join(",")), ids, true)? {
                    let p = from_sql(cfg, &r[1], ty)?;
                    if !matches!(p, Value::Ref(_, id) if id != [0; 16]) { continue }
                    up.insert(Key::of(&from_sql(cfg, &r[0], &Ty::refs(vec![m]))?), p.clone());
                    next.push(p);
                }
            }
        }
    }
    Ok(())
}
impl Plan {
    /// All parents of an item, the nearest first.
    fn above(&self, v: &Value) -> Vec<Value> {
        let mut out: Vec<Value> = vec![];
        let mut at = Key::of(v);
        let mut seen = std::collections::HashSet::from([at.clone()]);
        while let Some(p @ Value::Ref(..)) = self.up.get(&at) { at = Key::of(p); if !seen.insert(at.clone()) { break } out.push(p.clone()); }
        out
    }
    /// `by` are the values of the groups above; adds groups of the point `n`, or the detail rows.
    fn level(&self, rows: &[Vec<Value>], part: Vec<usize>, n: usize, lvl: usize, by: &mut Vec<(usize, Value)>, out: &mut Rows) -> R<()> {
        let Some(p) = self.points.get(n) else {
            for i in part { out.rows.push(rows[i].clone()); out.tree.push(Node { kind: RowKind::Detail, level: lvl, end: out.rows.len(), point: n + 1 }); }
            return Ok(());
        };
        // groups stay in the order of the query
        let (mut index, mut groups) = (HashMap::new(), Vec::<Vec<usize>>::new());
        for i in part { let k = *index.entry(Key::of(&rows[i][p.col])).or_insert(groups.len()); if k == groups.len() { groups.push(vec![]); } groups[k].push(i); }
        let Some(only) = p.tree else {
            for g in groups { let v = rows[g[0]][p.col].clone(); self.group(rows, g, v, n, lvl, by, out)?; }
            return Ok(());
        };
        let groups = groups.into_iter().map(|g| { let v = rows[g[0]][p.col].clone(); (self.above(&v), v, g) }).collect();
        self.branch(rows, forest(groups, only), n, lvl, by, out)
    }
    /// What is under a parent: other parents and items, or with `ТОЛЬКО ИЕРАРХИЯ` parents and then the rows of its own items.
    fn branch(&self, rows: &[Vec<Value>], b: Branch, n: usize, lvl: usize, by: &mut Vec<(usize, Value)>, out: &mut Rows) -> R<()> {
        let mut b = b;
        // the records of several items go in the order of the query
        b.own.sort_unstable();
        for mut k in b.kids {
            let v = k.value.take().unwrap_or(Value::Undefined);
            if !k.folder { self.group(rows, k.part, v, n, lvl, by, out)?; continue }
            let at = out.rows.len();
            by.push((self.points[n].col, v));
            out.rows.push(self.row(rows, &k.part, by, out.cols.len())?);
            out.tree.push(Node { kind: RowKind::Tree(self.points[n].col), level: lvl, end: 0, point: n + 1 });
            self.branch(rows, k, n, lvl + 1, by, out)?;
            by.pop();
            out.tree[at].end = out.rows.len();
        }
        if b.own.is_empty() { return Ok(()); }
        self.level(rows, b.own, n + 1, lvl, by, out)
    }
    /// The totals of a group; one without records has only the values it stands under.
    fn row(&self, rows: &[Vec<Value>], part: &[usize], by: &[(usize, Value)], width: usize) -> R<Vec<Value>> {
        if !part.is_empty() { return summary(rows, part, &self.sums, by) }
        let mut r = vec![Value::Null; width];
        for (c, x) in by { r[*c] = x.clone() }
        Ok(r)
    }
    fn group(&self, rows: &[Vec<Value>], part: Vec<usize>, v: Value, n: usize, lvl: usize, by: &mut Vec<(usize, Value)>, out: &mut Rows) -> R<()> {
        let (at, c) = (out.rows.len(), self.points[n].col);
        by.push((c, v));
        out.rows.push(self.row(rows, &part, by, out.cols.len())?);
        out.tree.push(Node { kind: RowKind::Group(c), level: lvl, end: 0, point: n + 1 });
        if !part.is_empty() { self.level(rows, part, n + 1, lvl + 1, by, out)?; }
        by.pop();
        out.tree[at].end = out.rows.len();
        Ok(())
    }
}
pub(crate) use walks::pick;
