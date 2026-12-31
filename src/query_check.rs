//! Texts of queries in a module, looked at while they are written: tables and fields that the configuration lacks, aliases that nothing has, different numbers of fields in `ОБЪЕДИНИТЬ`, errors of syntax.
//! What cannot be known (a text put together from pieces, a temporary table of another place) is passed over in silence: a false alarm is worse than none.
use super::*;
use std::ops::Range;

/// A place in a module where a query is wrong. Lines and letters are counted from 1, `to` is after the last one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fault { pub line: usize, pub from: usize, pub to: usize, pub text: String, pub warn: bool }

/// Between a name and its place in the text of the query.
const MARK: char = '\u{1}';

/// Faults of all queries of a module.
pub fn faults(cfg: &Config, module_text: &str) -> Vec<Fault> { Checker::new(cfg).module(module_text) }

/// Looks at one module after another and remembers the tables it has met.
pub struct Checker<'a> { cfg: &'a Config, tables: HashMap<String, Table> }

/// Columns of a source; `None`: nobody knows them here.
type Cols = Option<Rc<Vec<Col>>>;
#[derive(Clone)]
enum Table { Known { cols: Cols, object: Option<usize> }, Lacks }
/// A table among the sources of a query.
struct Source { low: String, cols: Cols, object: Option<usize> }

/// A literal of a module: its text and where its pieces stand.
struct Literal { text: String, places: Vec<(usize, usize)> }

impl Literal {
    /// `at`: the place of the quote in the module.
    fn new(module: &str, at: usize) -> Self {
        let (b, mut i) = (module.as_bytes(), at + 1);
        let (mut text, mut places) = (String::new(), vec![(0, i)]);
        while i < b.len() {
            let from = i;
            i += b[i..].iter().position(|x| matches!(x, b'"' | b'\n')).unwrap_or(b.len() - i);
            text += &module[from..i];
            if i >= b.len() { break }
            if b[i] == b'"' {
                if b.get(i + 1) != Some(&b'"') { break }
                text.push('"');
                i += 2;
            } else {
                text.push('\n');
                // up to the next `|`: empty lines and remarks between are no part of the text
                loop {
                    i += 1;
                    let line = &module[i..i + b[i..].iter().position(|x| *x == b'\n').unwrap_or(b.len() - i)];
                    let body = line.trim_start();
                    if body.starts_with('|') { i += line.len() - body.len() + 1; break }
                    i += line.len();
                    if i >= b.len() { break }
                }
            }
            places.push((text.len(), i));
        }
        Self { text, places }
    }
    /// The place in the module of a place in the text.
    fn place(&self, at: usize) -> usize {
        let (from, to) = self.places[self.places.partition_point(|p| p.0 <= at).max(1) - 1];
        to + at - from
    }
}

/// Lines of a module by the places of their first letters.
struct Lines<'a> { text: &'a str, starts: Vec<usize> }
impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self { Self { text, starts: std::iter::once(0).chain(text.match_indices('\n').map(|x| x.0 + 1)).collect() } }
    /// The line of a place and the letter in it, from 1.
    fn at(&self, place: usize) -> (usize, usize) {
        let line = self.starts.partition_point(|s| *s <= place);
        let start = self.starts[line - 1];
        (line, self.text[start..place].trim_start_matches('\u{feff}').chars().count() + 1)
    }
}

fn low(t: Option<&Token>) -> &str { if let Some(Tok::Ident(s)) = t.map(|t| &t.tok) { &s.low } else { "" } }
fn is(t: Option<&Token>, sign: &str) -> bool { matches!(t.map(|t| &t.tok), Some(Tok::P(p)) if *p == sign) }

/// Whether a literal is a query: its first word after remarks is `ВЫБРАТЬ`, and it is not a sentence for people.
pub(crate) fn is_query(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//"));
    let Some(first) = lines.next() else { return false };
    let mut words = first.split(|c: char| !crate::fast::letter_or_digit(c));
    let first = words.next().unwrap_or("").to_lowercase();
    if crate::tongue::is_uzbek_query(text) { return text.contains(['\n', '.']) && crate::tongue::translate_query(text, crate::tongue::Tongue::Russian).is_some_and(|text| is_query(&text)) }
    if !matches!(first.as_str(), "выбрать" | "select") { return false }
    text.split(|c: char| !crate::fast::letter_or_digit(c)).any(|w| matches!(w.to_lowercase().as_str(), "из" | "from" | "поместить" | "into")) && text.contains(['\n', '.'])
}

/// What other statements of a module do with texts of queries.
struct Habits<'t> { tokens: &'t [Token], /** Where methods end. */ ends: Vec<usize>, /** What `СтрЗаменить` looks for, and where. */ replaced: Vec<(usize, &'t str)> }

impl<'t> Habits<'t> {
    fn new(tokens: &'t [Token]) -> Self {
        let ends = (0..tokens.len()).filter(|&i| matches!(low(tokens.get(i)), "конецпроцедуры" | "конецфункции" | "endprocedure" | "endfunction")).collect();
        let replaced = (0..tokens.len()).filter(|&i| matches!(low(tokens.get(i)), "стрзаменить" | "strreplace") && is(tokens.get(i + 1), "(")).filter_map(|i| {
            let mut deep = 0;
            let comma = (i + 1..tokens.len()).find(|&k| match tokens[k].tok {
                Tok::P("(" | "[") => { deep += 1; false }
                Tok::P(")" | "]") => { deep -= 1; deep == 0 }
                Tok::P(",") => deep == 1,
                _ => false,
            })?;
            match &tokens.get(comma + 1)?.tok { Tok::Str(s) if !s.trim().is_empty() => Some((i, s.trim())), _ => None }
        }).collect();
        Self { tokens, ends, replaced }
    }
    /// The tokens of the method around this one.
    fn method(&self, i: usize) -> Range<usize> {
        let part = self.ends.partition_point(|e| *e < i);
        part.checked_sub(1).map_or(0, |p| self.ends[p])..self.ends.get(part).copied().unwrap_or(self.tokens.len())
    }
    /// Whether something in the text of a query is to be replaced later. A short word of another method is about another text.
    fn filled(&self, i: usize, text: &str) -> bool {
        const LONG: usize = 8;
        let here = self.method(i);
        self.replaced.iter().any(|(at, what)| !what.starts_with('&') && (here.contains(at) || what.chars().count() >= LONG) && text.contains(what))
    }
    /// Whether the literal is only a piece of a text or a pattern of one.
    fn piece(&self, i: usize) -> bool {
        let t = |k: Option<usize>| k.and_then(|k| self.tokens.get(k));
        let (before, after) = (t(i.checked_sub(1)), t(Some(i + 1)));
        if is(before, "+") || is(after, "+") || [before, after].iter().any(|x| matches!(x.map(|x| &x.tok), Some(Tok::Str(_)))) { return true }
        if is(before, "(") && matches!(low(t(i.checked_sub(2))), "стрзаменить" | "strreplace" | "стршаблон" | "strtemplate" | "подставитьпараметрывстроку") { return true }
        if !is(before, "=") { return false }

        // `Текст = "ВЫБРАТЬ …"; … Текст = Текст + "…"`
        let name = low(t(i.checked_sub(2)));
        if name.is_empty() { return false }
        self.method(i).any(|k| low(t(Some(k))) == name && (is(t(Some(k + 1)), "+") || is(t(k.checked_sub(1)), "+")))
    }
}

/// A name without its place.
fn clean(text: &str) -> String {
    if !text.contains(MARK) { return text.into() }
    let mut out = String::with_capacity(text.len());
    let mut parts = text.split(MARK);
    out += parts.next().unwrap_or("");
    parts.for_each(|p| out += p.trim_start_matches(|c: char| c.is_ascii_digit()));
    out
}
/// Where a name stands in the text of the query; one that the parser has made itself stands nowhere.
fn place_of(s: &Sym) -> Option<usize> { s.name.split_once(MARK)?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok() }
fn full(p: &[Sym]) -> String { p.iter().map(|s| clean(&s.name)).collect::<Vec<_>>().join(".") }
fn unknown() -> Ty { Ty { any: true, ..Ty::default() } }
fn columns_of(f: &[crate::meta::Field]) -> Vec<Col> { f.iter().map(|f| Col { name: f.name.clone(), low: f.low.clone(), ty: f.ty.clone(), tab: None }).collect() }

/// Fields that every table has and the metadata do not list.
const ALWAYS: [&str; 18] = ["ссылка", "ref", "представление", "presentation", "версияданных", "dataversion", "моментвремени", "pointintime", "предопределенный", "predefined", "имяпредопределенныхданных", "predefineddataname", "порядок", "order", "тип", "type", "номерстроки", "linenumber"];
/// Names of virtual tables: one of them in a wrong place may be a gap of ours.
const VIRTUAL: [&str; 14] = ["остатки", "обороты", "остаткииобороты", "срезпоследних", "срезпервых", "оборотыдткт", "движенияссубконто", "субконто", "изменения", "границы", "фактическийпериоддействия", "данныеграфика", "задачипоисполнителю", "tasksbyperformer"];

impl<'a> Checker<'a> {
    pub fn new(cfg: &'a Config) -> Self { Self { cfg, tables: HashMap::new() } }

    /// Faults of all queries of a module, in the order of its lines.
    pub fn module(&mut self, text: &str) -> Vec<Fault> {
        let words = ["выбрать", "Выбрать", "ВЫБРАТЬ", "select", "Select", "SELECT", "tanla", "Tanla", "TANLA"];
        if !words.iter().any(|w| text.contains(w)) { return vec![] }
        let Ok(tokens) = lex(text, false) else { return vec![] };
        let queries: Vec<_> = (0..tokens.len()).filter(|&i| matches!(&tokens[i].tok, Tok::Str(s) if is_query(s))).collect();
        if queries.is_empty() { return vec![] }

        let habits = Habits::new(&tokens);
        let lines = Lines::new(text);
        let mut out = vec![];
        for i in queries.into_iter().filter(|&i| !habits.piece(i)) {
            let literal = Literal::new(text, tokens[i].at as usize);
            // `%1`, `#Имя`, `{…}`, `[…]`: patterns that are filled in later
            if literal.text.contains(['%', '#', '{', '[']) || habits.filled(i, &literal.text) { continue }
            for (from, to, text, warn) in self.query(&literal.text) {
                let (line, from) = lines.at(literal.place(from));
                out.push(Fault { line, from, to: from + to, text, warn });
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Faults of a text that stands alone, not in a module.
    pub fn text(&mut self, text: &str) -> Vec<Fault> {
        let lines = Lines::new(text);
        let mut out: Vec<Fault> = self.query(text).into_iter().map(|(at, n, text, warn)| { let (line, from) = lines.at(at); Fault { line, from, to: from + n, text, warn } }).collect();
        out.sort();
        out.dedup();
        out
    }
    /// Fields of a table by its whole name, a virtual one, too; `None`: there is no such table, or nobody knows them.
    pub fn fields(&mut self, table: &str) -> Option<Vec<(String, Ty)>> {
        let path: Vec<Sym> = table.split('.').map(Sym::new).collect();
        if !(2..=3).contains(&path.len()) || path.iter().any(|p| p.name.is_empty()) { return None }
        match self.table(&path, &[]) { Table::Known { cols: Some(cols), .. } => Some(cols.iter().map(|c| (c.name.clone(), c.ty.clone())).collect()), _ => None }
    }

    /// Faults of one text: the place, the number of letters, words, whether it is not sure.
    fn query(&mut self, text: &str) -> Vec<(usize, usize, String, bool)> {
        let Ok(mut tokens) = lex(text, true) else { return vec![] };
        for t in &mut tokens { if let Tok::Ident(s) = &mut t.tok { s.name = format!("{}{MARK}{}", s.name, t.at).as_str().into() } }
        let mut parser = P { t: tokens, i: 0 };
        let batch = match parser.batch() {
            Ok(b) => b,
            Err(x) => return syntax(&parser, &x).into_iter().collect(),
        };

        let mut look = Look { of: self, temps: HashMap::new(), out: vec![] };
        for item in &batch {
            match item {
                Item::Drop(s) => { look.temps.insert(s.low.to_string(), None); }
                Item::Select(u) => {
                    let cols = look.union(u, &[]);
                    if let Some(into) = u.parts.iter().find_map(|p| p.1.into.as_ref()) { look.temps.insert(into.low.to_string(), cols); }
                }
            }
        }
        look.out
    }

    /// A table of the configuration: the same answer that a query gets when it runs.
    fn table(&mut self, p: &[Sym], args: &[Option<Q>]) -> Table {
        let words: Vec<_> = p.iter().map(|s| s.low.to_string()).collect();
        // only the word of the periods changes the columns
        let period = args.get(2).and_then(|a| match a { Some(Q::Path(p)) if p.len() == 1 => Some(p[0].low.to_string()), _ => None });
        let key = format!("{} {}", words.join("."), period.as_deref().unwrap_or(""));
        if let Some(t) = self.tables.get(&key) { return t.clone() }

        let found = self.find(p, &words, args, period);
        self.tables.insert(key, found.clone());
        found
    }
    fn find(&self, p: &[Sym], words: &[String], args: &[Option<Q>], period: Option<String>) -> Table {
        let nobody = Table::Known { cols: None, object: None };
        let kind = match Kind::by_word(ru(&words[0])) { Some(Kind::Report | Kind::Processor) | None => return nobody, Some(k) => k };
        let Some(object) = self.cfg.find(kind, &words[1]) else { return Table::Lacks };
        // a word for periods that is not one of them, or a parameter
        if args.get(2).is_some_and(Option::is_some) && period.is_none() { return nobody }

        let (params, lists, temps) = Default::default();
        let mut tr = Tr { reader: None, cfg: self.cfg, params: &params, binds: vec![], temps: &temps, n: 0, lists: &lists, pg: false, plain: true, db: None, memo: HashMap::new(), nested: vec![], journals: vec![], coarse: false, counted: None, lone: false };
        let args = period.map_or(vec![], |w| vec![None, None, Some(Q::Path(vec![Sym::new(&w)]))]);
        match tr.table(&Tbl::Named(p.to_vec(), args), None, &vec![]) {
            Ok((_, cols)) => Table::Known { cols: Some(Rc::new(cols)), object: (p.len() == 2).then_some(object) },
            Err(_) if p.len() == 3 && matches!(kind, Kind::Catalog | Kind::Document | Kind::Info | Kind::Accum) && !VIRTUAL.contains(&ru(&words[2])) => Table::Lacks,
            Err(_) => nobody,
        }
    }
}

/// An error of the parser at its place; `None`: a parameter stands near, and in its place there may be a piece of the text.
fn syntax(p: &P, error: &str) -> Option<(usize, usize, String, bool)> {
    let near = |i: usize| is(p.t.get(i), "&") || i > 0 && is(p.t.get(i - 1), "&");
    if (p.i.saturating_sub(2)..=p.i).any(near) { return None }

    let token = &p.t[p.i];
    let word = match &token.tok { Tok::Ident(s) => clean(&s.name), Tok::P(p) => p.to_string(), Tok::Num(n) => n.to_string(), Tok::Str(s) => format!("\"{s}\""), _ => String::new() };
    let text = match error.split_once("ожидается ").and_then(|(_, r)| r.split_once(", а здесь")) {
        Some((what, _)) if word.is_empty() => t!("Запрос: ожидается {what}, а текст кончился", what),
        Some((what, _)) => t!("Запрос: ожидается {what}, а здесь «{word}»", what, word),
        None => clean(error),
    };
    // at the end of the text: its last word
    let at = if word.is_empty() { p.t[p.i.saturating_sub(1)].at } else { token.at };
    Some((at as usize, word.chars().count().max(1), text, false))
}

/// One text of a query while it is looked at.
struct Look<'l, 'a> { of: &'l mut Checker<'a>, /** Temporary tables that it makes itself. */ temps: HashMap<String, Cols>, out: Vec<(usize, usize, String, bool)> }
type Seen<'s> = &'s [&'s [Source]];

/// How far a path was followed.
enum Way { Field(Ty), Unknown }

impl Look<'_, '_> {
    fn say(&mut self, at: &Sym, text: String, warn: bool) {
        let Some(place) = place_of(at) else { return };
        self.out.push((place, clean(&at.name).chars().count(), text, warn));
    }

    /// Columns of the result, when all of them are known.
    fn union(&mut self, u: &Union, outer: Seen) -> Cols {
        let single = u.parts.len() == 1;
        let parts: Vec<Cols> = u.parts.iter().map(|(_, s)| self.select(s, outer, if single { Some(u) } else { None })).collect();
        // a text may stand in place of `&Поля`, a star hides how many there are
        let exact = |s: &Sel| !s.fields.iter().any(|f| matches!(f.0, Q::Star(_) | Q::Param(_)));
        let first = u.parts[0].1.fields.len();
        if exact(&u.parts[0].1) {
            for (_, s) in u.parts.iter().skip(1).filter(|p| exact(&p.1) && p.1.fields.len() != first) {
                let mut names = vec![];
                s.fields.iter().for_each(|f| { if let Some(n) = &f.1 { names.push(n.clone()) } walk(&f.0, &mut |q| if let Q::Path(p) = q { names.extend(p.first().cloned()) }) });
                if let Some(at) = names.iter().find(|n| place_of(n).is_some()) { self.say(at, t!("Запрос: полей в частях ОБЪЕДИНИТЬ разное количество: {first} и {n}", first, n = s.fields.len()), false) }
            }
        }
        if single { return parts.into_iter().next().flatten() }

        let mut cols: Vec<Col> = parts[0].as_ref()?.to_vec();
        for (i, c) in cols.iter_mut().enumerate() {
            c.ty = parts.iter().map(|p| p.as_ref().and_then(|p| p.get(i)).map_or_else(unknown, |c| c.ty.clone())).fold(null_ty(), Ty::merge);
        }
        Some(Rc::new(cols))
    }

    fn select(&mut self, s: &Sel, outer: Seen, whole: Option<&Union>) -> Cols {
        let mut sources: Vec<Source> = vec![];
        for f in &s.from {
            let (cols, object) = self.source(&f.t, outer);
            let low = clean(&f.alias.low);
            if sources.iter().any(|x| x.low == low) && place_of(&f.alias).is_some() && !matches!(&f.t, Tbl::Named(p, _) if p.len() > 1 && p[0].name == f.alias.name) {
                self.say(&f.alias, t!("Запрос: псевдоним «{name}» уже есть у другой таблицы", name = clean(&f.alias.name)), false);
            }
            sources.push(Source { low, cols, object });
        }
        let mut seen: Vec<&[Source]> = vec![&sources];
        seen.extend(outer);

        let mut cols: Option<Vec<Col>> = Some(vec![]);
        let mut names = BTreeSet::new();
        for (q, name) in &s.fields {
            let ty = self.expr(q, &seen);
            if let Some(n) = name { if !names.insert(n.low.to_string()) { self.say(n, t!("Запрос: поле «{name}» уже есть среди полей", name = clean(&n.name)), false) } }
            let new = match (q, name) {
                (Q::Star(a), _) => sources.iter()
                    .filter(|x| a.as_ref().is_none_or(|a| x.low == *a.low))
                    .try_fold(vec![], |mut all, x| x.cols.as_ref().map(|c| { all.extend(c.iter().cloned()); all })),
                (_, Some(n)) => Some(vec![Col { name: clean(&n.name), low: n.low.to_string(), ty, tab: None }]),
                (Q::Path(p), None) => {
                    let own = own_words(p, &|n| seen.iter().any(|l| l.iter().any(|s| s.low == n)));
                    let low: String = own.iter().map(|s| &*s.low).collect();
                    Some(vec![Col { name: low.clone(), low, ty: Ty { short: through_ref(own), ..ty }, tab: None }])
                }
                _ => None,
            };
            cols = cols.zip(new).map(|(mut all, new)| { all.extend(new); all });
        }

        for q in s.filter.iter().chain(&s.group).chain(s.from.iter().filter_map(|f| f.join.as_ref()?.1.as_ref())) { self.expr(q, &seen); }
        // names of the fields may stand here, too
        let fields = [Source { low: String::new(), cols: cols.clone().map(Rc::new), object: None }];
        let mut late = seen.clone();
        late.insert(0, &fields);
        let totals = whole.and_then(|u| u.totals.as_ref());
        let rest = s.having.iter().chain(whole.iter().flat_map(|u| u.order.iter().map(|o| &o.q))).chain(totals.iter().flat_map(|t| t.sums.iter().map(|s| &s.0).chain(t.by.iter().map(|b| &b.q))));
        for q in rest { self.expr(q, &late); }

        let mut cols = cols?;
        let mut taken = BTreeSet::new();
        for c in &mut cols {
            let (own, mut k) = (c.low.clone(), 0);
            while !taken.insert(c.low.clone()) { k += 1; c.low = format!("{own}{k}") }
            c.name = c.low.clone();
        }
        Some(Rc::new(cols))
    }

    fn source(&mut self, t: &Tbl, outer: Seen) -> (Cols, Option<usize>) {
        let (p, args) = match t { Tbl::Sub(u) => return (self.union(u, outer), None), Tbl::Named(p, args) => (p, args) };
        if p.len() == 1 { return (self.temps.get(&*p[0].low).cloned().flatten(), None) }

        let found = self.of.table(p, args);
        // conditions of a virtual table speak of the fields of its register
        let register = Kind::by_word(ru(&p[0].low)).filter(|k| matches!(k, Kind::Info | Kind::Accum)).and_then(|k| self.of.cfg.find(k, &p[1].low));
        let own = [Source { low: String::new(), cols: register.map(|r| Rc::new(columns_of(&self.of.cfg.objects[r].fields))), object: register }];
        let mut seen: Vec<&[Source]> = vec![&own];
        seen.extend(outer);
        for (i, q) in args.iter().enumerate() {
            match q { Some(Q::Path(p)) if i > 1 && p.len() == 1 => {} Some(q) => { self.expr(q, &seen); } None => {} }
        }
        match found {
            Table::Known { cols, object } => (cols, object),
            Table::Lacks => {
                let part = if p.len() > 2 && self.of.cfg.find(Kind::by_word(ru(&p[0].low)).unwrap_or(Kind::Catalog), &p[1].low).is_some() { 2 } else { 1 };
                self.say(&p[part], t!("Запрос: таблицы «{name}» нет в конфигурации", name = full(p)), false);
                (None, None)
            }
        }
    }

    /// Looks through an expression; gives its type when it is a field.
    fn expr(&mut self, q: &Q, seen: Seen) -> Ty {
        let each = |me: &mut Self, v: &mut dyn Iterator<Item = &Q>| v.for_each(|q| { me.expr(q, seen); });
        match q {
            Q::Path(p) => return self.path(p, seen),
            Q::Nested(p, tab, fields) => {
                if p.is_empty() { return unknown() }
                // the parser has put `Ссылка` at the end
                let source = seen.iter().flat_map(|l| l.iter()).find(|s| s.low == *p[0].low);
                if p.len() > 2 || source.is_none() { self.path(p, seen); return unknown() }
                let Some(m) = source.and_then(|s| s.object).map(|o| &self.of.cfg.objects[o]) else { return unknown() };
                let Some(section) = m.tabs.iter().find(|t| t.low == *tab.low) else {
                    self.say(tab, t!("Запрос: поля «{field}» нет в таблице «{table}»", field = clean(&tab.name), table = clean(&p[0].name)), false);
                    return unknown();
                };
                let own = [Source { low: section.low.clone(), cols: Some(Rc::new(columns_of(&section.fields))), object: None }];
                let mut inner: Vec<&[Source]> = vec![&own];
                inner.extend(seen);
                for (q, _) in fields { self.expr(q, &inner); }
            }
            Q::Not(a) | Q::Neg(a) | Q::IsNull(a, _) => each(self, &mut std::iter::once(&**a)),
            Q::Cast(a, to, _) => {
                self.expr(a, seen);
                return if to.len() > 1 { self.object(to).map_or_else(unknown, |o| Ty::refs(vec![o])) } else { unknown() };
            }
            Q::RefIs(a, to) => { self.expr(a, seen); self.object(to); }
            Q::Dot(a, rest) => { let ty = self.expr(a, seen); return self.follow(ty, rest, rest) }
            Q::Bin(_, a, b) | Q::Like(a, b) => each(self, &mut [&**a, &**b].into_iter()),
            Q::Between(a, b, c) => each(self, &mut [&**a, &**b, &**c].into_iter()),
            Q::Case(v, o) => each(self, &mut v.iter().flat_map(|(a, b)| [a, b]).chain(o.as_deref())),
            Q::Func(name, v, _) => {
                // a type and a unit of time are words, not fields
                let words = matches!(name.as_str(), "тип" | "type");
                if words { v.iter().for_each(|q| if let Q::Path(p) = q { if p.len() > 1 { self.object(p); } }) }
                each(self, &mut v.iter().filter(|q| !words && !matches!(q, Q::Path(p) if p.len() == 1 && unit(&p[0].low))));
            }
            Q::In(a, v, u) => { each(self, &mut a.iter().chain(v)); if let Some(u) = u { self.union(u, seen); } }
            Q::InTree(a, v, u) => { each(self, &mut std::iter::once(&**a).chain(v)); if let Some(u) = u { self.union(u, seen); } }
            Q::Val(p) => self.value(p),
            Q::Param(_) | Q::Const(_) | Q::Star(_) => {}
        }
        unknown()
    }

    /// `Справочник.Товары` as a type.
    fn object(&mut self, p: &[Sym]) -> Option<usize> {
        let kind = Kind::by_word(ru(&p[0].low)).filter(|k| *k != Kind::Points && p.len() == 2)?;
        let found = self.of.cfg.find(kind, &p[1].low);
        if found.is_none() { self.say(&p[1], t!("Запрос: «{name}» нет в конфигурации", name = full(p)), false) }
        found
    }
    /// `ЗНАЧЕНИЕ(Перечисление.Виды.Опт)`
    fn value(&mut self, p: &[Sym]) {
        if p.len() != 3 { return }
        let Some(m) = self.object(&p[..2]).map(|o| &self.of.cfg.objects[o]) else { return };
        let name = &*p[2].low;
        // a configuration may have no list of its predefined items here
        let known = matches!(name, "пустаяссылка" | "emptyref") || !(m.kind == Kind::Enum || !m.values.is_empty()) || m.values.iter().any(|v| v.0.to_lowercase() == name);
        if !known { self.say(&p[2], t!("Запрос: значения «{name}» нет в конфигурации", name = full(p)), false) }
    }

    fn path(&mut self, p: &[Sym], seen: Seen) -> Ty {
        // `РегистрСведений.Курсы.Валюта`: the table by its whole name
        if p.len() > 2 && Kind::by_word(ru(&p[0].low)).is_some() && !seen.iter().any(|l| l.iter().any(|s| s.low == *p[0].low)) { return unknown() }
        for level in seen {
            if let Some(s) = level.iter().find(|s| p.len() > 1 && s.low == *p[0].low) {
                return match self.field(s, &p[1..]) {
                    Some(Way::Field(ty)) => self.follow(ty, &p[2..], p),
                    Some(Way::Unknown) => unknown(),
                    None => { self.say(&p[1], t!("Запрос: поля «{field}» нет в таблице «{table}»", field = clean(&p[1].name), table = clean(&p[0].name)), false); unknown() }
                };
            }
            for s in level.iter().filter(|s| s.cols.is_some()) {
                match self.field(s, p) { Some(Way::Field(ty)) => return self.follow(ty, &p[1..], p), Some(Way::Unknown) if !ALWAYS.contains(&&*p[0].low) => return unknown(), _ => {} }
            }
        }
        // a field of a table that nobody knows here
        if seen.iter().any(|l| l.is_empty() || l.iter().any(|s| s.cols.is_none())) || ALWAYS.contains(&&*p[0].low) { return unknown() }
        let name = clean(&p[0].name);
        self.say(&p[0], if p.len() > 1 { t!("Запрос: таблицы с псевдонимом «{name}» нет", name) } else { t!("Запрос: поля «{name}» нет ни в одной таблице", name) }, false);
        unknown()
    }
    /// The first word of `p` in a source; `None`: it has no such field.
    fn field(&self, s: &Source, p: &[Sym]) -> Option<Way> {
        let name = &*p[0].low;
        let Some(cols) = &s.cols else { return Some(Way::Unknown) };
        if let Some(c) = column(cols, name) { return Some(Way::Field(c.ty.clone())) }
        if s.object.is_some_and(|o| self.section(o, name)) || ALWAYS.contains(&name) { return Some(Way::Unknown) }
        None
    }
    fn section(&self, object: usize, name: &str) -> bool { self.of.cfg.objects[object].tabs.iter().any(|t| t.low == name) }

    /// Fields of what a field refers to, while it is one object and nothing else.
    fn follow(&mut self, mut ty: Ty, rest: &[Sym], whole: &[Sym]) -> Ty {
        for f in rest {
            let [object] = ty.refs[..] else { return unknown() };
            if ty.any || ty.count() != 1 { return unknown() }
            let m = &self.of.cfg.objects[object];
            ty = match crate::meta::place(&m.fields, &f.low).or_else(|| crate::meta::place(&m.fields, ru(&f.low))) {
                Some(i) => m.fields[i].ty.clone(),
                None if ALWAYS.contains(&&*f.low) || self.section(object, &f.low) => return unknown(),
                None => {
                    let table = format!("{}.{}", m.kind.ru(), m.name);
                    self.say(f, t!("Запрос: «{path}»: поля «{field}» нет в таблице «{table}»", path = full(whole), field = clean(&f.name), table), true);
                    return unknown();
                }
            };
        }
        ty
    }
}

/// A unit of time: the second argument of `НАЧАЛОПЕРИОДА` and the like.
fn unit(low: &str) -> bool { matches!(ru(low), "секунда" | "минута" | "час" | "день" | "неделя" | "декада" | "месяц" | "квартал" | "полугодие" | "год" | "second" | "minute" | "hour" | "day" | "week" | "tendays" | "month" | "quarter" | "halfyear" | "year") }

/// What was found in the modules of a configuration.
pub struct Whole { pub modules: usize, /** The path of the module from the root of the configuration. */ pub faults: Vec<(std::path::PathBuf, Fault)> }

/// Looks at all modules of a configuration on all processors; a module that cannot be read is an error, too.
pub fn whole(cfg: &Config) -> R<Whole> {
    fn look(checker: &mut Checker, text: &str) -> Vec<Fault> {
        let Err(x) = crate::parser::parse_module("", text, &Default::default()) else { return checker.module(text) };
        let (line, text) = x.strip_prefix("строка ").and_then(|r| r.split_once(": ")).and_then(|(n, t)| Some((n.parse().ok()?, t.to_string()))).unwrap_or((1, x));
        vec![Fault { line, from: 0, to: 0, text, warn: false }]
    }
    let (modules, mut faults) = each_module(&cfg.root, || { let mut checker = Checker::new(cfg); move |text: &str| look(&mut checker, text) });
    faults.sort();
    Ok(Whole { modules, faults })
}

/// What `start()` finds in each module under `root`, with the path from there; each processor starts one of its own.
pub(crate) fn each_module<Found: Send, Look: FnMut(&str) -> Vec<Found>>(root: &std::path::Path, start: impl Fn() -> Look + Sync) -> (usize, Vec<(std::path::PathBuf, Found)>) {
    use std::path::{Path, PathBuf};
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|e| e == "bsl") { out.push(p) }
        }
    }
    let mut files = vec![];
    walk(root, &mut files);
    files.sort();

    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let (mut look, mut out) = (start(), vec![]);
        while let Some(p) = files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let Ok(b) = std::fs::read(p) else { continue };
            let path = p.strip_prefix(root).unwrap_or(p);
            out.extend(look(&String::from_utf8_lossy(&b)).into_iter().map(|found| (path.to_path_buf(), found)));
        }
        out
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let found = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    (files.len(), found)
}
