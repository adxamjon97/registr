//! Our own standards of code that a program can see by itself: `registr check <configuration> --standards`.
//! What each of them says stands in `docs/standards.txt` of `src`. A false alarm is worse than none, so a doubtful place is passed over.
use crate::aliases::{is_short, short_names};
use crate::lexer::{lex, Sym, Tok, Token};
use crate::parser::{Args, Expr, Method, Op, St, Stmt};
use crate::sides::Side;
use crate::value::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

/// A place where a standard is not kept.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding { pub line: u32, pub rule: &'static str }

/// The standards that are looked for here.
pub const CHECKED: [&str; 12] = ["S-1", "S-2", "S-3", "S-4", "S-6", "K-1", "K-2", "K-3", "M-1", "O-1", "X-1", "X-2"];

/// Places of a module where a standard is not kept, in the order of its lines. Nothing for a module that cannot be read.
///
/// A remark with the number of the standard on the same line or right above it says that the place is so on purpose.
#[must_use]
pub fn find(text: &str) -> Vec<Finding> {
    let Ok(module) = crate::parser::parse_module("", text, &HashSet::default()) else { return vec![] };
    let lines: Vec<&str> = text.lines().collect();
    let methods: Vec<_> = module.all().cloned().collect();
    let servers: HashSet<&str> = methods.iter().filter(|method| method.side == Side::Server).map(|method| &*method.name.low).collect();
    let mut look = Look { found: BTreeSet::new(), servers: &servers, lines: &lines };

    methods.iter().for_each(|method| look.method(method));
    look.body(&module.body);
    look.queries(text);
    look.found.into_iter().filter(|(anchor, finding)| !is_on_purpose(&lines, *anchor, finding)).map(|(_, finding)| finding).collect::<BTreeSet<_>>().into_iter().collect()
}

/// `anchor`: the line where the statement or the text of the query begins.
fn is_on_purpose(lines: &[&str], anchor: u32, finding: &Finding) -> bool {
    let says = |line: u32| {
        let remark = (line as usize).checked_sub(1).and_then(|index| lines.get(index)).and_then(|line| line.split_once("//"));
        // the mark that people who came from EDT have in their code already
        remark.is_some_and(|(_, remark)| finding.rule == "S-1" && remark.contains("@skip-check query-in-loop") || remark.split(|letter: char| !letter.is_alphanumeric() && letter != '-').any(|word| word == finding.rule))
    };
    [finding.line, finding.line.saturating_sub(1), anchor, anchor.saturating_sub(1)].into_iter().any(says)
}

/// What is known of the variables of a method.
#[derive(Default)]
struct Known { queries: HashSet<String>, names: Vec<Sym>, is_client: bool }

impl Known {
    /// The name of a variable: of a method by its place, of the code after all methods by itself.
    fn variable<'a>(&'a self, part: &'a Expr) -> Option<&'a str> {
        match part { Expr::Local(slot) => self.names.get(*slot).map(|name| &*name.low), Expr::Name(name) => Some(&name.low), _ => None }
    }

    /// Notes variables that hold a query.
    fn note(&mut self, statement: &Stmt) {
        let St::Assign(target, Expr::New(class, _)) = &statement.kind else { return };
        if !matches!(&*class.low, "запрос" | "query") { return }
        let name = self.variable(target).map(str::to_string);
        self.queries.extend(name);
    }
}

struct Look<'a> { found: BTreeSet<(u32, Finding)>, servers: &'a HashSet<&'a str>, lines: &'a [&'a str] }

impl Look<'_> {
    fn tell(&mut self, line: u32, rule: &'static str) { self.found.insert((line, Finding { line, rule })); }

    /// The line where a method is declared.
    fn declared(&self, method: &Method) -> u32 {
        let is_here = |line: &&str| {
            let low = crate::fast::low(line);
            let rest = low.trim_start().trim_start_matches("асинх ").trim_start_matches("async ");
            ["процедура ", "функция ", "procedure ", "function "].iter().filter_map(|word| rest.strip_prefix(word)).any(|rest| rest.trim_start().strip_prefix(&*method.name.low).is_some_and(|rest| rest.trim_start().starts_with('(')))
        };
        self.lines.iter().position(|line| is_here(&line)).map_or(1, |index| u32::try_from(index).unwrap_or(0).saturating_add(1))
    }

    fn method(&mut self, method: &Method) {
        let mut known = Known { queries: HashSet::new(), names: method.locals.clone(), is_client: method.side == Side::Client };
        every_statement(&method.body, &mut |statement| known.note(statement));
        if method.func && method.name.low.starts_with("получить") && method.name.low.len() > "получить".len() { let line = self.declared(method); self.tell(line, "K-2") }
        let parameters = &method.locals[..method.params.len().min(method.locals.len())];
        if parameters.iter().any(|name| is_short(&name.low)) { let line = self.declared(method); self.tell(line, "K-1") }
        let told = parameters.iter().map(|name| name.low.to_string()).collect();
        self.code(&method.body, told, &known);
    }

    /// The code after all methods.
    fn body(&mut self, statements: &[Stmt]) {
        let mut known = Known::default();
        every_statement(statements, &mut |statement| known.note(statement));
        self.code(statements, HashSet::new(), &known);
    }

    /// `told`: names that are not looked at any more.
    fn code(&mut self, statements: &[Stmt], mut told: HashSet<String>, known: &Known) {
        let (mut begins, mut has_way_back) = (None, false);
        every_statement(statements, &mut |statement| {
            if let St::For(counter, ..) = &statement.kind { told.extend(known.variable(counter).map(str::to_string)) }
            own_parts(statement).into_iter().for_each(|part| every_part(part, &mut |part| if let Expr::Call(name, _) = part {
                match &*name.low {
                    "начатьтранзакцию" | "begintransaction" => { begins.get_or_insert(statement.line); }
                    "отменитьтранзакцию" | "rollbacktransaction" => has_way_back = true,
                    _ => {}
                }
            }));
        });
        if let Some(line) = begins.filter(|_| !has_way_back) { self.tell(line, "M-1") }
        every_statement(statements, &mut |statement| {
            let (St::Assign(target, _) | St::Each(target, ..)) = &statement.kind else { return };
            let Some(name) = known.variable(target).filter(|name| is_short(name)) else { return };
            if told.insert(name.to_string()) { self.tell(statement.line, "K-1") }
        });
        self.statements(statements, 0, known);
    }

    /// `depth`: how many loops are round these statements.
    fn statements(&mut self, statements: &[Stmt], depth: usize, known: &Known) {
        for statement in statements {
            own_parts(statement).into_iter().for_each(|part| every_part(part, &mut |part| self.part(part, statement.line, depth, known)));
            match &statement.kind {
                St::Assign(target, value) => self.secret(target, value, statement.line, known),
                St::Try(_, after) if after.iter().all(|statement| matches!(statement.kind, St::Nop)) => self.tell(statement.line, "K-3"),
                _ => {}
            }
            // a loop without an end of its own takes portions: its queries are meant
            let is_endless = matches!(&statement.kind, St::While(Expr::Const(Value::Bool(true)), _));
            let inside = depth + usize::from(matches!(statement.kind, St::While(..) | St::For(..) | St::Each(..)) && !is_endless);
            bodies(statement).into_iter().for_each(|body| self.statements(body, inside, known));
        }
    }

    fn part(&mut self, part: &Expr, line: u32, depth: usize, known: &Known) {
        match part {
            Expr::Method(of, name, arguments) if depth > 0 && arguments.is_empty() && matches!(&*name.low, "выполнить" | "execute" | "выполнитьпакет" | "executebatch") => {
                let is_query = match &**of { Expr::New(class, _) => matches!(&*class.low, "запрос" | "query"), of => known.variable(of).is_some_and(|name| known.queries.contains(name)) };
                if is_query { self.tell(line, "S-1") }
            }
            Expr::Call(name, _) if depth > 0 && known.is_client && self.servers.contains(&*name.low) => self.tell(line, "O-1"),
            Expr::Bin(Op::Add, ..) => self.pasted(part, line),
            _ => {}
        }
    }

    /// A value from outside is pasted into the text of a query right after a sign of comparison.
    fn pasted(&mut self, sum: &Expr, line: u32) {
        let mut pieces = vec![];
        pieces_of(sum, &mut pieces);
        let texts: Vec<Option<&str>> = pieces.iter().map(|piece| match piece { Expr::Const(Value::Str(text)) => Some(&**text), _ => None }).collect();
        let is_query = texts.iter().flatten().any(|text| { let low = crate::fast::low(text); let start = low.trim_start(); start.starts_with("выбрать") || start.starts_with("select") || crate::tongue::is_uzbek_query(start) });
        let is_value = |text: &str| { let end = text.trim_end(); end.ends_with(['=', '<', '>', '"']) || crate::fast::low(end).ends_with("подобно") };
        if is_query && texts.windows(2).any(|pair| matches!(pair, [Some(text), None] if is_value(text))) { self.tell(line, "X-2") }
    }

    /// A password written into the code.
    fn secret(&mut self, target: &Expr, value: &Expr, line: u32, known: &Known) {
        let name = match target { Expr::Prop(_, name) => Some(&*name.low), target => known.variable(target) };
        let is_secret = name.is_some_and(|name| ["пароль", "password", "токен", "token", "секретныйключ", "secretkey"].iter().any(|word| name.ends_with(word)));
        if is_secret && matches!(value, Expr::Const(Value::Str(text)) if !text.trim_matches(['*', ' ']).is_empty()) { self.tell(line, "X-1") }
    }

    /// Texts of queries that stand in the module as they are.
    fn queries(&mut self, text: &str) {
        let Ok(tokens) = lex(text, false) else { return };
        for token in &tokens {
            let Tok::Str(query) = &token.tok else { continue };
            if !crate::query_check::is_query(query) { continue }
            let Ok(words) = lex(query, true) else { continue };
            for (inner, rule) in Query::new(&words).faults() {
                let line = token.line.saturating_add(inner).saturating_sub(1);
                self.found.insert((token.line, Finding { line, rule }));
            }
        }
    }
}

/// The words of a query with the depth of brackets round each.
struct Query<'a> { words: &'a [Token], depth: Vec<usize>, cases: Vec<usize> }

impl<'a> Query<'a> {
    fn new(words: &'a [Token]) -> Query<'a> {
        let (mut level, mut case, mut depth, mut cases) = (0_usize, 0_usize, vec![], vec![]);
        for word in words {
            match &word.tok {
                Tok::P(")") => level = level.saturating_sub(1),
                Tok::Ident(name) if matches!(&*name.low, "выбор" | "case") => case += 1,
                Tok::Ident(name) if matches!(&*name.low, "конец" | "end") => case = case.saturating_sub(1),
                _ => {}
            }
            depth.push(level);
            cases.push(case);
            if matches!(word.tok, Tok::P("(")) { level += 1 }
        }
        Query { words, depth, cases }
    }

    fn word(&self, index: usize) -> &str { match self.words.get(index).map(|word| &word.tok) { Some(Tok::Ident(name)) => &name.low, _ => "" } }

    fn sign(&self, index: usize) -> &str { match self.words.get(index).map(|word| &word.tok) { Some(Tok::P(sign)) => sign, _ => "" } }

    fn faults(&self) -> Vec<(u32, &'static str)> {
        let mut found = vec![];
        let mut tell = |index: usize, rule| found.push((self.words[index].line, rule));
        (0..self.words.len()).filter(|index| self.is_all_columns(*index)).for_each(|index| tell(index, "S-4"));
        (0..self.words.len()).filter(|index| self.sign(*index) == "/" && self.cases[*index] == 0 && !matches!(self.words.get(index + 1).map(|word| &word.tok), Some(Tok::Num(_))) && self.sign(index + 1) != "&").for_each(|index| tell(index, "S-6"));
        for (index, alias) in self.virtual_tables() { if let Some(place) = self.late_condition(index, alias) { tell(place, "S-2") } }
        self.maybe_empty().into_iter().for_each(|place| tell(place, "S-3"));
        short_names(self.words).into_iter().for_each(|place| tell(place, "K-1"));
        found
    }

    /// `ВЫБРАТЬ *` or `Товары.*`; not `КОЛИЧЕСТВО(*)` and not a product.
    fn is_all_columns(&self, index: usize) -> bool {
        if self.sign(index) != "*" { return false }
        let Some(before) = index.checked_sub(1) else { return false };
        let is_after_number = matches!(self.words[before].tok, Tok::Num(_)) && before.checked_sub(1).is_some_and(|first| matches!(self.word(first), "первые" | "top"));
        self.sign(before) == "." || is_after_number || matches!(self.word(before), "выбрать" | "select" | "различные" | "distinct" | "разрешенные" | "allowed")
    }

    /// The place after the brackets that begin at `index`, or `index` itself.
    fn after_brackets(&self, index: usize) -> usize {
        if self.sign(index) != "(" { return index }
        (index + 1..self.words.len()).find(|place| self.sign(*place) == ")" && self.depth[*place] == self.depth[index]).map_or(self.words.len(), |place| place + 1)
    }

    /// Balances and turnovers among the sources: where they end and how they are called.
    fn virtual_tables(&self) -> Vec<(usize, &str)> {
        (3..self.words.len())
            .filter(|index| matches!(self.word(*index), "остатки" | "обороты" | "остаткииобороты" | "balance" | "turnovers" | "balanceandturnovers") && self.sign(index - 1) == "." && self.sign(index - 3) == "." && index.checked_sub(4).is_some_and(|first| matches!(self.word(first), "регистрнакопления" | "accumulationregister")))
            .filter_map(|index| self.alias(index + 1))
            .collect()
    }

    /// The alias that stands at `index` or after the brackets there.
    fn alias(&self, index: usize) -> Option<(usize, &str)> {
        let place = self.after_brackets(index);
        let place = if matches!(self.word(place), "как" | "as") { place + 1 } else { return None };
        Some((place, self.word(place))).filter(|alias| !alias.1.is_empty())
    }

    /// A condition in `ГДЕ` on a dimension of a virtual table: the table is counted whole first.
    fn late_condition(&self, from: usize, alias: &str) -> Option<usize> {
        let level = self.depth[from];
        let ends = |index: usize| self.depth[index] < level || self.depth[index] == level && (self.sign(index) == ";" || matches!(self.word(index), "сгруппировать" | "group" | "упорядочить" | "order" | "объединить" | "union" | "имеющие" | "having" | "итоги" | "totals"));
        let end = (from..self.words.len()).find(|index| ends(*index)).unwrap_or(self.words.len());
        let start = (from..end).find(|index| self.depth[*index] == level && matches!(self.word(*index), "где" | "where"))?;
        (start..end).find(|index| {
            self.word(*index) == alias && self.sign(index + 1) == "." && self.sign(index - 1) != "."
                && !self.word(index + 2).is_empty() && !is_figure(self.word(index + 2)) && !matches!(self.word(index + 2), "период" | "period" | "регистратор" | "recorder")
                && (self.sign(index + 3) == "=" && self.sign(index + 4) == "&" || matches!(self.word(index + 3), "в" | "in") && self.sign(index + 4) == "(" && self.sign(index + 5) == "&")
        })
    }

    /// Figures of a table after `ЛЕВОЕ СОЕДИНЕНИЕ` that are taken as they are: they are NULL where there is no row.
    fn maybe_empty(&self) -> Vec<usize> {
        let mut found = vec![];
        for join in (1..self.words.len()).filter(|index| matches!(self.word(*index), "соединение" | "join")) {
            if !matches!(self.word(join - 1), "левое" | "left") && !(matches!(self.word(join - 1), "внешнее" | "outer") && join > 1 && matches!(self.word(join - 2), "левое" | "left")) { continue }
            let level = self.depth[join];
            let mut source = join + 1;
            while self.word(source + 1).is_empty() && self.sign(source + 1) == "." { source += 2 }
            let Some((_, alias)) = self.alias(if self.sign(source) == "(" { source } else { source + 1 }) else { continue };
            let Some(start) = (0..join).rev().find(|index| self.depth[*index] == level && matches!(self.word(*index), "выбрать" | "select")) else { continue };
            let end = (start..join).find(|index| self.depth[*index] == level && matches!(self.word(*index), "из" | "from")).unwrap_or(join);
            found.extend((start + 1..end).filter(|index| self.depth[*index] == level && self.cases[*index] == 0 && self.word(*index) == alias && self.sign(index - 1) != "." && self.sign(index + 1) == "." && is_figure(self.word(index + 2)) && !matches!(self.word(index + 3), "есть" | "is")));
        }
        found
    }
}

/// A figure of a virtual table, not a dimension: `КоличествоОстаток`.
fn is_figure(low: &str) -> bool { ["остаток", "оборот", "приход", "расход", "balance", "turnover", "receipt", "expense"].iter().any(|end| low.ends_with(end)) }


fn pieces_of<'a>(part: &'a Expr, to: &mut Vec<&'a Expr>) {
    let Expr::Bin(Op::Add, left, right) = part else { to.push(part); return };
    pieces_of(left, to);
    pieces_of(right, to);
}

/// The statements inside of a statement.
fn bodies(statement: &Stmt) -> Vec<&[Stmt]> {
    match &statement.kind {
        St::If(branches, other) => branches.iter().map(|branch| &branch.1[..]).chain([&other[..]]).collect(),
        St::While(_, body) | St::For(_, _, _, body) | St::Each(_, _, body) => vec![body],
        St::Try(body, after) => vec![body, after],
        _ => vec![],
    }
}

fn every_statement(statements: &[Stmt], to: &mut dyn FnMut(&Stmt)) {
    for statement in statements {
        to(statement);
        bodies(statement).into_iter().for_each(|body| every_statement(body, to));
    }
}

/// The expressions of a statement itself, not of those inside of it.
fn own_parts(statement: &Stmt) -> Vec<&Expr> {
    match &statement.kind {
        St::Assign(target, value) => vec![target, value],
        St::Expr(part) | St::Execute(part) | St::While(part, _) | St::Return(Some(part)) | St::Each(_, part, _) => vec![part],
        St::If(branches, _) => branches.iter().map(|branch| &branch.0).collect(),
        St::For(_, from, to, _) => vec![from, to],
        St::Raise(arguments) => arguments.iter().flatten().collect(),
        _ => vec![],
    }
}

fn every_part(part: &Expr, to: &mut dyn FnMut(&Expr)) {
    to(part);
    let mut all = |arguments: &Args| arguments.iter().flatten().for_each(|argument| every_part(argument, to));
    match part {
        Expr::Call(_, arguments) | Expr::New(_, arguments) | Expr::NewDyn(arguments) => all(arguments),
        Expr::Method(of, _, arguments) => { all(arguments); every_part(of, to) }
        Expr::Prop(of, _) | Expr::Not(of) | Expr::Neg(of) | Expr::Sum(of) => every_part(of, to),
        Expr::Index(left, right) | Expr::Bin(_, left, right) => { every_part(left, to); every_part(right, to) }
        Expr::Tern(three) => [&three.0, &three.1, &three.2].into_iter().for_each(|part| every_part(part, to)),
        Expr::Const(_) | Expr::Local(_) | Expr::Name(_) => {}
    }
}

/// Places in all modules under `root`, in the order of paths and lines, and how many modules there are.
#[must_use]
pub fn whole(root: &std::path::Path) -> (usize, Vec<(std::path::PathBuf, Finding)>) {
    let (modules, mut findings) = crate::query_check::each_module(root, || find);
    findings.sort();
    (modules, findings)
}

/// How many places each standard has among `findings`.
#[must_use]
pub fn count(findings: impl IntoIterator<Item = Finding>) -> HashMap<&'static str, usize> { findings.into_iter().fold(HashMap::new(), |mut counts, finding| { *counts.entry(finding.rule).or_default() += 1; counts }) }
