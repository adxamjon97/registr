//! HTTP services of a configuration as a table and as OpenAPI 3.0: `registr openapi`. Addresses and methods come from `HTTPServices/*.xml`; parameters, codes and kinds of answers are read
//! in the function that answers and in the functions of the same module it calls. `check` asks a server that works.
use crate::fast::low;
use crate::http::{self, Head, Size};
use crate::jwt::J;
use crate::lexer::{lex, Tok, Token};
use crate::meta::{child, parse, txt, Config, N};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::{BufReader, Write};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place { Path, Query, Header }
/// What a request brings in its body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Brings { Json, Text, Bytes, /** A call of Connect or gRPC. */ Call }
/// One method of one address: a line of the table.
#[derive(Clone, Debug)]
pub struct Row {
    pub service: String, pub template: String, pub name: String,
    /// `GET`, `POST`…; `ANY` answers to all of them.
    pub http: String,
    /// `/hs/stock/goods/{id}`
    pub path: String,
    pub handler: String, /** Where the function begins in the module; 0: there is none. */ pub line: u32, /** The comment over it. */ pub text: String,
    pub params: Vec<(Place, String)>, pub body: Option<Brings>, pub codes: Vec<u16>, pub kinds: Vec<String>,
    /// What will not work.
    pub wrong: Vec<String>,
}
/// What a server has said of a line.
#[derive(Clone, Debug, PartialEq)]
pub enum Said { /** It was called and has answered. */ Answer { code: u16, ms: u128 }, /** The address and the method are known; the module was not started. */ Known, /** Not asked, and why. */ Left(String), Bad(String) }
impl Said {
    pub fn is_bad(&self) -> bool { match self { Said::Answer { code, .. } => *code >= 500, Said::Bad(_) => true, _ => false } }
    pub fn text(&self) -> String {
        match self {
            Said::Answer { code, ms } => if self.is_bad() { t!("ошибка {code}, {ms} мс", code, ms) } else { t!("ответил {code}, {ms} мс", code, ms) },
            Said::Known => t!("адрес есть, не вызывался").into(),
            Said::Left(why) => t!("не проверен: {why}", why),
            Said::Bad(why) => t!("ошибка: {why}", why),
        }
    }
}

/// A function of a module by its tokens.
struct Func { name: String, answers: bool, params: Vec<String>, line: u32, from: usize, to: usize }
const FUNC: [&str; 2] = ["функция", "function"];
const PROC: [&str; 2] = ["процедура", "procedure"];
const END: [&str; 4] = ["конецфункции", "endfunction", "конецпроцедуры", "endprocedure"];
fn word(t: &Token) -> &str { if let Tok::Ident(s) = &t.tok { &s.low } else { "" } }
fn mark(t: &Token, p: &str) -> bool { matches!(&t.tok, Tok::P(x) if *x == p) }
fn string(t: &Token) -> Option<&str> { if let Tok::Str(s) = &t.tok { Some(s) } else { None } }

fn functions(t: &[Token]) -> Vec<Func> {
    let mut all = vec![];
    let mut k = 0;
    while k + 1 < t.len() {
        let answers = FUNC.contains(&word(&t[k]));
        if !answers && !PROC.contains(&word(&t[k])) { k += 1; continue }
        let from = k;
        let name = word(&t[k + 1]).to_string();
        k += 2;
        let mut params = vec![];
        let mut deep = 0;
        // a default value may hold commas and brackets of its own
        while k < t.len() {
            if mark(&t[k], "(") { deep += 1 } else if mark(&t[k], ")") { deep -= 1 }
            let first = mark(&t[k - 1], "(") || mark(&t[k - 1], ",") || matches!(word(&t[k - 1]), "знач" | "val");
            if deep == 1 && first && !matches!(word(&t[k]), "" | "знач" | "val") { params.push(word(&t[k]).to_string()) }
            k += 1;
            if deep == 0 { break }
        }
        while k < t.len() && !END.contains(&word(&t[k])) { k += 1 }
        all.push(Func { name, answers, params, line: t[from].line, from, to: k.min(t.len()) });
    }
    all
}
/// The function and those it calls, each once.
fn reached<'a>(all: &'a [Func], t: &[Token], first: &'a Func) -> Vec<&'a Func> {
    let mut out = vec![first];
    let mut at = 0;
    while let Some(f) = out.get(at).copied() {
        at += 1;
        for k in f.from + 2..f.to.saturating_sub(1) {
            if !mark(&t[k + 1], "(") || mark(&t[k - 1], ".") { continue }
            let called = all.iter().find(|x| x.name == word(&t[k]));
            if let Some(x) = called.filter(|x| !out.iter().any(|o| o.name == x.name)) { out.push(x) }
        }
    }
    out
}
/// Names asked of a collection: `Х["а"]`, `Х.Получить("а")`, `Х.а`. `k`: the token after the collection.
fn asked(t: &[Token], k: usize) -> Option<String> {
    const OWN: [&str; 6] = ["количество", "count", "вставить", "insert", "удалить", "delete"];
    let next = t.get(k + 1)?;
    if mark(t.get(k)?, "[") { return string(next).map(Into::into) }
    if !mark(&t[k], ".") { return None }
    let called = t.get(k + 2).is_some_and(|x| mark(x, "("));
    match &next.tok {
        Tok::Ident(s) if called && matches!(&*s.low, "получить" | "get") => string(t.get(k + 3)?).map(Into::into),
        Tok::Ident(s) if !called && !OWN.contains(&&*s.low) => Some(s.name.to_string()),
        _ => None,
    }
}
fn read_code(row: &mut Row, t: &[Token], all: &[Func], handler: &Func) {
    let mut found: BTreeSet<(Place, String)> = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let (mut json, mut call) = (false, false);
    for f in reached(all, t, handler) {
        let request = f.params.first().cloned().unwrap_or_default();
        let mut names: Vec<(String, Place)> = vec![];
        for k in f.from..f.to {
            let w = word(&t[k]);
            let place = match w {
                "параметрызапроса" | "queryoptions" => Some(Place::Query),
                // an answer has fields, too: only those of the request count
                "заголовки" | "headers" if k > 1 && f.from == handler.from && word(&t[k - 2]) == request => Some(Place::Header),
                _ => None,
            };
            if let Some(p) = place.filter(|_| mark(&t[k - 1], ".")) {
                if let Some(n) = asked(t, k + 1) { found.insert((p, n)); }
                // `П = Запрос.ПараметрыЗапроса;`
                if k > f.from + 3 && mark(&t[k - 3], "=") && t.get(k + 1).is_some_and(|x| mark(x, ";")) { names.push((word(&t[k - 4]).into(), p)) }
            } else if let Some((_, p)) = names.iter().find(|n| n.0 == w && !mark(&t[k - 1], ".")) {
                if let Some(n) = asked(t, k + 1) { found.insert((*p, n)); }
            }
            let number = |k: usize| match t.get(k).map(|x| &x.tok) { Some(Tok::Num(n)) => n.to_string().parse::<u16>().ok(), _ => None };
            match w {
                "httpсервисответ" | "httpserviceresponse" => { codes.insert(number(k + 2).unwrap_or(200)); }
                "кодсостояния" | "statuscode" if t.get(k + 1).is_some_and(|x| mark(x, "=")) => codes.extend(number(k + 2)),
                "получитьтелокакстроку" | "getbodyasstring" => { row.body.get_or_insert(Brings::Text); }
                "получитьтелокакдвоичныеданные" | "getbodyasbinarydata" | "получитьтелокакпоток" | "getbodyasstream" => { row.body.get_or_insert(Brings::Bytes); }
                "прочитатьjson" | "readjson" => json = true,
                "вызовconnect" => call = true,
                _ => {}
            }
            // `Вставить("Content-Type", "…")` and `["Content-Type"] = "…"`
            if string(&t[k]).is_some_and(|s| s.eq_ignore_ascii_case("content-type")) {
                let kind = t.get(k + 1..k + 4).and_then(|n| if mark(&n[0], ",") { string(&n[1]) } else if mark(&n[0], "]") && mark(&n[1], "=") { string(&n[2]) } else { None });
                if let Some(x) = kind.map(|x| x.split(';').next().unwrap_or("").trim().to_lowercase()).filter(|x| x.contains('/') && !row.kinds.contains(x)) { row.kinds.push(x) }
            }
        }
    }
    if json && row.body == Some(Brings::Text) { row.body = Some(Brings::Json) }
    if call { (row.body, row.kinds) = (Some(Brings::Call), vec!["application/json".into()]) }
    row.params.extend(found);
    row.codes = codes.into_iter().filter(|c| (100..600).contains(c)).collect();
}
/// The comment right over a line; the address some put at its start is left out.
fn comment(text: &str, line: u32) -> String {
    let lines: Vec<&str> = text.lines().take(line.saturating_sub(1) as usize).collect();
    let mut over: Vec<&str> = lines.iter().rev().map(|l| l.trim()).skip_while(|l| l.starts_with('&')).take_while(|l| l.starts_with("//")).map(|l| l.trim_start_matches('/').trim()).collect();
    over.reverse();
    let t = over.join("\n").trim().to_string();
    let addressed = t.split_whitespace().nth(1).is_some_and(|w| w.starts_with('/')) && t.split(' ').next().is_some_and(|w| w.bytes().all(|b| b.is_ascii_uppercase()));
    if !addressed { return t }
    t.split_once(": ").map_or(String::new(), |x| x.1.trim().to_string())
}

/// All lines of the table, as services, templates and methods stand in the configuration.
pub fn rows(cfg: &Config) -> R<Vec<Row>> {
    let dir = cfg.root.join("HTTPServices");
    let mut out = vec![];
    let mut roots: BTreeMap<String, String> = BTreeMap::new();
    for service in crate::metadata::names(&dir) {
        let p = dir.join(format!("{service}.xml"));
        let text = crate::meta::read(&p)?;
        let d = parse(&p, &text)?;
        let Some(s) = d.root_element().children().find(|n| n.tag_name().name() == "HTTPService") else { continue };
        let root = child(s, "Properties").map(|p| txt(p, "RootURL")).unwrap_or_default().trim_matches('/').to_string();
        let module = std::fs::read_to_string(dir.join(&service).join("Ext/Module.bsl")).unwrap_or_default();
        let read = lex(&module, false);
        let tokens = read.as_deref().unwrap_or_default();
        let all = functions(tokens);
        let twin = roots.insert(root.to_lowercase(), service.clone());
        for u in kids(s, "URLTemplate") {
            let Some(p) = child(u, "Properties") else { continue };
            let template = txt(p, "Template");
            for m in kids(u, "Method").into_iter().filter_map(|m| child(m, "Properties")) {
                let http = Some(txt(m, "HTTPMethod").to_uppercase()).filter(|x| !x.is_empty()).unwrap_or("GET".into());
                let mut row = Row {
                    service: service.clone(), template: txt(p, "Name"), name: txt(m, "Name"), http: if http == "*" { "ANY".into() } else { http },
                    path: format!("/hs/{root}/{}", template.trim_start_matches('/')), handler: txt(m, "Handler"), line: 0, text: String::new(),
                    params: vec![], body: None, codes: vec![], kinds: vec![], wrong: vec![],
                };
                row.params = template.split('/').filter_map(|p| p.strip_prefix('{')?.strip_suffix('}')).map(|n| (Place::Path, n.to_string())).collect();
                if root.is_empty() { row.wrong.push(t!("у сервиса пустой корневой URL").into()) }
                if let Some(t) = &twin { row.wrong.push(t!("тот же корневой URL у сервиса {name}", name = t)) }
                let found = all.iter().find(|f| f.name == low(&row.handler));
                match (&read, found) {
                    (Err(x), _) => row.wrong.push(t!("модуль не читается: {error}", error = x)),
                    _ if row.handler.is_empty() => row.wrong.push(t!("не указан обработчик").into()),
                    (_, None) => row.wrong.push(t!("в модуле нет функции {name}", name = row.handler)),
                    (_, Some(f)) => {
                        (row.line, row.text) = (f.line, comment(&module, f.line));
                        if !f.answers { row.wrong.push(t!("{name} это процедура, а нужна функция", name = row.handler)) }
                        if f.params.len() != 1 { row.wrong.push(t!("у функции {name} параметров: {count}, а нужен один", name = row.handler, count = f.params.len())) }
                        read_code(&mut row, tokens, &all, f);
                    }
                }
                out.push(row);
            }
        }
    }
    // names of parameters do not tell two addresses apart
    let mut seen = HashSet::new();
    for r in &mut out {
        let shape: String = r.path.split('/').map(|p| if p.starts_with('{') { "/{}".into() } else { format!("/{}", p.to_lowercase()) }).collect();
        if !seen.insert((r.http.clone(), shape)) { r.wrong.push(t!("такой метод у такого адреса уже есть").into()) }
    }
    Ok(out)
}
fn kids<'a, 'b>(n: N<'a, 'b>, tag: &str) -> Vec<N<'a, 'b>> { child(n, "ChildObjects").into_iter().flat_map(|c| c.children().filter(|x| x.tag_name().name() == tag).collect::<Vec<_>>()).collect() }

fn s(t: &str) -> J { J::Str(t.into()) }
fn map(m: Vec<(&str, J)>) -> J { J::Map(m.into_iter().map(|(n, x)| (n.to_string(), x)).collect()) }
fn kind(t: &str) -> J { map(vec![("type", s(t))]) }
/// What a value looks like, without the value itself.
pub fn shape(j: &J) -> J {
    match j {
        J::Null => map(vec![("nullable", J::Bool(true))]),
        J::Bool(_) => kind("boolean"), J::Str(_) => kind("string"),
        J::Num(n) => kind(if n.fract().is_zero() { "integer" } else { "number" }),
        J::List(l) => map(vec![("type", s("array")), ("items", l.first().map_or(map(vec![]), shape))]),
        J::Map(m) => map(vec![("type", s("object")), ("properties", J::Map(m.iter().map(|(n, x)| (n.clone(), shape(x))).collect()))]),
    }
}
/// OpenAPI 3.0.3. `server`: where the services are, `learned`: shapes of answers a check has seen, by the number of the line.
pub fn document(cfg: &Config, rows: &[Row], server: &str, learned: &BTreeMap<usize, J>) -> R<J> {
    // a folder with a part of a configuration has no file of the whole
    let p = cfg.root.join("Configuration.xml");
    let text = if p.exists() { crate::meta::read(&p)? } else { "<x/>".into() };
    let d = parse(&p, &text)?;
    let own = d.descendants().find(|n| n.tag_name().name() == "Configuration").and_then(|c| child(c, "Properties"));
    let own = |n: &str, other: &str| own.map(|p| txt(p, n)).filter(|v| !v.is_empty()).unwrap_or(other.into());
    let folder = cfg.root.file_name().unwrap_or_default().to_string_lossy();
    let mut paths: Vec<(String, Vec<(String, J)>)> = vec![];
    for (k, r) in rows.iter().enumerate().filter(|r| r.1.wrong.is_empty()) {
        let path = r.path.strip_suffix("/*").map_or(r.path.clone(), |p| format!("{p}/{{rest}}"));
        let methods: Vec<String> = if r.http == "ANY" { ["get", "post", "put", "patch", "delete"].map(String::from).to_vec() } else { vec![r.http.to_lowercase()] };
        for m in methods.into_iter().filter(|m| ["get", "put", "post", "delete", "options", "head", "patch", "trace"].contains(&&**m)) {
            let o = operation(r, &m, &path, learned.get(&k));
            match paths.iter_mut().find(|p| p.0 == path) { Some(p) => p.1.push((m, o)), None => paths.push((path.clone(), vec![(m, o)])) }
        }
    }
    Ok(map(vec![
        ("openapi", s("3.0.3")), ("info", map(vec![("title", s(&own("Name", &folder))), ("version", s(&own("Version", "0")))])),
        ("servers", J::List(vec![map(vec![("url", s(server.trim_end_matches('/')))])])),
        ("security", J::List(vec![map(vec![("basic", J::List(vec![]))]), map(vec![("bearer", J::List(vec![]))])])),
        ("paths", J::Map(paths.into_iter().map(|(p, o)| (p, J::Map(o))).collect())),
        ("components", map(vec![("securitySchemes", map(vec![("basic", map(vec![("type", s("http")), ("scheme", s("basic"))])), ("bearer", map(vec![("type", s("http")), ("scheme", s("bearer"))]))]))])),
    ]))
}
/// The first line of the comment with a capital letter, or the name.
fn headline(r: &Row) -> String {
    let t = r.text.lines().next().filter(|t| !t.is_empty()).unwrap_or(&r.name).trim_end_matches('.');
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn operation(r: &Row, method: &str, path: &str, seen: Option<&J>) -> J {
    let mut params: Vec<J> = r.params.iter().map(|(p, n)| map(vec![("name", s(n)), ("in", s(match p { Place::Path => "path", Place::Query => "query", Place::Header => "header" })), ("required", J::Bool(*p == Place::Path)), ("schema", kind("string"))])).collect();
    if path.ends_with("{rest}") { params.push(map(vec![("name", s("rest")), ("in", s("path")), ("required", J::Bool(true)), ("description", s("Остаток адреса, может содержать /")), ("schema", kind("string"))])) }
    let kinds = if r.kinds.is_empty() { vec!["application/octet-stream".to_string()] } else { r.kinds.clone() };
    let content = |k: &str| map(vec![("schema", match seen { Some(x) if k.contains("json") => x.clone(), _ if k.contains("json") => map(vec![]), _ => kind("string") })]);
    let mut codes = if r.codes.is_empty() { vec![200] } else { r.codes.clone() };
    codes.extend([401, 403].iter().filter(|c| !r.codes.contains(c)));
    let answers = codes.iter().map(|c| {
        let mut a = vec![("description", s(match c { 200 => "Готово", 201 => "Создано", 204 => "Готово, без ответа", 400 => "Неверный запрос", 401 => "Нужны имя и пароль", 403 => "Нет права", 404 => "Не найдено", 500 => "Ошибка сервера", _ => "Ответ" }))];
        if (200..300).contains(c) && *c != 204 { a.push(("content", J::Map(kinds.iter().map(|k| (k.clone(), content(k))).collect()))) }
        (c.to_string(), map(a))
    });
    let id: Vec<String> = path.split('/').skip(2).filter(|p| !p.is_empty()).map(crate::docs::slug).collect();
    let mut o = vec![("tags", J::List(vec![s(&r.service)])), ("operationId", s(&format!("{method}_{}", id.join("_").replace('-', "_")))), ("summary", s(&headline(r)))];
    if r.text.lines().count() > 1 { o.push(("description", s(&r.text))) }
    if !params.is_empty() { o.push(("parameters", J::List(params))) }
    if let Some(b) = r.body.filter(|_| !matches!(method, "get" | "head" | "delete")) {
        let (k, x) = match b { Brings::Json | Brings::Call => ("application/json", map(vec![])), Brings::Text => ("text/plain", kind("string")), Brings::Bytes => ("application/octet-stream", map(vec![("type", s("string")), ("format", s("binary"))])) };
        o.push(("requestBody", map(vec![("content", J::Map(vec![(k.into(), map(vec![("schema", x)]))]))])));
    }
    o.push(("responses", J::Map(answers.collect())));
    o.push(("x-registr-handler", s(&format!("HTTPСервис.{}.{}", r.service, r.handler))));
    map(o)
}

/// Where a server is and who asks it.
pub struct Asker { host: String, port: u16, safe: bool, base: String, who: String, /** Values of parameters of addresses. */ with: Vec<(String, String)> }
impl Asker {
    /// `at`: `http://127.0.0.1:8080`, `https://example.ru/base`.
    pub fn new(at: &str, name: &str, password: &str, with: Vec<(String, String)>) -> R<Asker> {
        let (scheme, rest) = at.split_once("://").unwrap_or(("http", at));
        let safe = match scheme { "http" => false, "https" => true, x => return Err(format!("{at}: нужен http или https, а не {x}")) };
        let (host, base) = rest.split_once('/').map_or((rest, ""), |x| x);
        let (host, port) = match host.rsplit_once(':').filter(|x| !x.1.contains(']')) { Some((h, p)) => (h, p.parse().map_err(|_| format!("{at}: неверный порт"))?), None => (host, if safe { 443 } else { 80 }) };
        if host.is_empty() { return Err(format!("{at}: нет имени сервера")) }
        let base = base.trim_end_matches('/');
        Ok(Asker { host: host.into(), port, safe, base: if base.is_empty() { String::new() } else { format!("/{base}") }, who: crate::picture::base64(format!("{name}:{password}").as_bytes()), with })
    }
    pub(crate) fn ask(&self, method: &str, path: &str) -> R<(Head, u16, Vec<u8>)> { self.send(method, path, &[], b"") }
    fn send(&self, method: &str, path: &str, fields: &[(String, String)], body: &[u8]) -> R<(Head, u16, Vec<u8>)> {
        let mut c = http::connect(&self.host, self.port, Duration::from_secs(10), Duration::from_secs(60))?;
        if self.safe { c = c.secure(&self.host, http::trust(None, None)?)? }
        let q = format!("{method} {}{path} HTTP/1.1\r\nHost: {}:{}\r\nAuthorization: Basic {}\r\nAccept: */*\r\nConnection: close\r\n{}\r\n", self.base, self.host, self.port, self.who, fields.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect::<String>());
        c.write_all(&[q.as_bytes(), body].concat()).map_err(|x| http::why(&x))?;
        let mut r = BufReader::new(c);
        let h = http::read_head(&mut r).map_err(|x| http::why(&x))?.ok_or("соединение закрыто")?;
        let code = h.first.split(' ').nth(1).and_then(|c| c.parse().ok()).ok_or("это не ответ HTTP")?;
        let mut b = vec![];
        let size = http::size(&h).map_err(|x| http::why(&x))?.unwrap_or(Size::Close);
        if !matches!(code, 204 | 304) { http::read_body(&mut r, size, 16 << 20, |x| { b.extend_from_slice(x); Ok(()) }).map_err(|x| http::why(&x))?; }
        Ok((h, code, b))
    }
    /// The address with its values; `Err`: the parameter that has none.
    fn filled(&self, r: &Row) -> Result<String, String> {
        let part = |p: &str| match p.strip_prefix('{').and_then(|p| p.strip_suffix('}')).or((p == "*").then_some("*")) {
            Some(n) => self.with.iter().find(|w| w.0 == n).map(|w| http::percent(&w.1, "-_.~")).ok_or(n.to_string()),
            None => Ok(http::percent(p, "-_.~")),
        };
        Ok(r.path.split('/').map(part).collect::<Result<Vec<_>, _>>()?.join("/"))
    }
}
/// What is said when the server does not know the person.
#[must_use]
pub fn denied() -> &'static str { t!("неверное имя или пароль") }
/// The roles whose people may call a line.
#[must_use]
pub fn roles(root: &std::path::Path, row: &Row) -> Vec<String> {
    let path = format!("HTTPService.{}.URLTemplate.{}.Method.{}", row.service, row.template, row.name);
    crate::role_draft::roles(root).into_iter().filter(|role| crate::role_draft::RoleDraft::open(root, role).is_ok_and(|draft| draft.given(&path, "Use"))).collect()
}
/// Asks a server about each line. Only `GET` runs a module: other methods may change data, so the server is asked which methods the address has.
/// The second: shapes of the answers in JSON.
pub fn check(rows: &[Row], a: &Asker) -> (Vec<Said>, BTreeMap<usize, J>) {
    let mut learned = BTreeMap::new();
    let said = rows.iter().enumerate().map(|(k, r)| one(rows, r, a).map(|(x, j)| { if let Some(j) = j { learned.insert(k, j); } x }).unwrap_or_else(Said::Bad)).collect();
    (said, learned)
}
/// Asks a server about one line of the table.
pub fn one(rows: &[Row], r: &Row, a: &Asker) -> R<(Said, Option<J>)> {
    if let Some(w) = r.wrong.first() { return Err(w.clone()) }
    let path = a.filled(r);
    let entered = |code: u16| match code { 401 => Err(denied().to_string()), _ => Ok(()) };
    if let (true, Ok(p)) = (r.http == "GET", &path) {
        let t = Instant::now();
        let (h, code, body) = a.ask("GET", p)?;
        entered(code)?;
        let json = h.get("Content-Type").is_some_and(|c| c.contains("json")) && code == 200;
        let learned = std::str::from_utf8(&body).ok().filter(|_| json).and_then(|t| J::read(t).ok()).map(|j| shape(&j));
        // our own router says it in these words, a module says 404 in its own
        if code == 404 && body == b"Not found" { return Err(t!("сервер не знает такого адреса: опубликована другая конфигурация?").into()) }
        return Ok((Said::Answer { code, ms: t.elapsed().as_millis() }, learned))
    }
    // a method that takes everything would run at any question
    if rows.iter().any(|x| x.service == r.service && matches!(&*x.http, "ANY" | "OPTIONS")) { return Ok((Said::Left(match &path { Err(n) if r.http == "GET" => t!("нужно значение {name}", name = n), _ => t!("вызов может изменить данные").into() }), None)) }
    let p = path.unwrap_or_else(|_| r.path.split('/').map(|p| if p.starts_with('{') || p == "*" { "1".into() } else { http::percent(p, "-_.~") }).collect::<Vec<String>>().join("/"));
    let (h, code, _) = a.ask("OPTIONS", &p)?;
    entered(code)?;
    match h.get("Allow") {
        Some(l) if code == 405 && l.split(',').any(|m| m.trim() == r.http) => Ok((Said::Known, None)),
        _ => Err(t!("сервер не знает метода {name} у этого адреса", name = r.http)),
    }
}
/// What a person has written to call one line: values in the order of `Row::params`, and the body.
#[derive(Clone, Debug, Default)]
pub struct Call { pub values: Vec<String>, pub body: String }
/// What the module has answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply { pub code: u16, pub millis: u128, pub text: String }
/// Calls a line as a program would, whatever its method does with the data. Empty values of a query and of headers are not sent.
pub fn call(row: &Row, asker: &Asker, call: &Call) -> R<Reply> {
    let given: Vec<(Place, &str, &str)> = row.params.iter().zip(&call.values).map(|((place, name), value)| (*place, name.as_str(), value.trim())).collect();
    let at = |place: Place| given.iter().filter(move |value| value.0 == place && !value.2.is_empty());
    // the rest of an address may be empty
    let with = at(Place::Path).map(|(_, name, value)| (name.to_string(), value.to_string())).chain([("*".to_string(), String::new())]).collect();
    let path = Asker { with, host: asker.host.clone(), base: asker.base.clone(), who: asker.who.clone(), ..*asker }.filled(row).map_err(|name| t!("нужно значение {name}", name))?;
    let query: Vec<String> = at(Place::Query).map(|(_, name, value)| format!("{}={}", http::percent(name, "-_.~"), http::percent(value, "-_.~"))).collect();
    let mut fields: Vec<(String, String)> = at(Place::Header).map(|(_, name, value)| (name.to_string(), value.to_string())).collect();
    if let Some((name, _)) = fields.iter().find(|(name, value)| [name, value].iter().any(|text| text.contains(['\r', '\n']))) { return Err(t!("{name}: заголовок пишется одной строкой", name)) }
    let method = match &*row.http { "ANY" if row.body.is_some() => "POST", "ANY" => "GET", method => method };
    let body = if row.body.is_some() { call.body.as_bytes() } else { b"" };
    if !matches!(method, "GET" | "HEAD") { fields.push(("Content-Length".into(), body.len().to_string())) }
    if !body.is_empty() && !fields.iter().any(|field| field.0.eq_ignore_ascii_case("Content-Type")) {
        fields.push(("Content-Type".into(), if matches!(row.body, Some(Brings::Json | Brings::Call)) { "application/json" } else { "text/plain; charset=utf-8" }.into()));
    }
    let target = if query.is_empty() { path } else { format!("{path}?{}", query.join("&")) };
    let begun = Instant::now();
    let (_, code, bytes) = asker.send(method, &target, &fields, if matches!(method, "GET" | "HEAD") { b"" } else { body })?;
    let text = String::from_utf8(bytes).unwrap_or_else(|other| t!("Двоичные данные, байт: {size}", size = other.as_bytes().len()));
    Ok(Reply { code, millis: begun.elapsed().as_millis(), text: J::read(&text).ok().filter(|json| matches!(json, J::Map(_) | J::List(_))).map_or(text, |json| json.text()) })
}
/// The table for a terminal.
pub fn table(rows: &[Row], said: &[Said]) -> String {
    let places = |r: &Row| r.params.iter().map(|(p, n)| match p { Place::Path => format!("{{{n}}}"), Place::Query => format!("?{n}"), Place::Header => format!("{n}:") }).collect::<Vec<_>>().join(" ");
    let mut lines = vec![["Метод", "Адрес", "Функция", "Параметры", "Ответы", "Проверка"].map(String::from)];
    for (k, r) in rows.iter().enumerate() {
        let state = if !r.wrong.is_empty() { format!("ошибка: {}", r.wrong.join("; ")) } else { said.get(k).map_or("код в порядке".into(), Said::text) };
        lines.push([r.http.clone(), r.path.clone(), format!("{}.{}{}", r.service, r.handler, if r.line > 0 { format!(":{}", r.line) } else { String::new() }), places(r), r.codes.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" "), state]);
    }
    let wide: Vec<usize> = (0..6).map(|c| lines.iter().map(|l| l[c].chars().count()).max().unwrap_or(0)).collect();
    lines.iter().map(|l| l.iter().zip(&wide).map(|(t, w)| format!("{t}{}", " ".repeat(w - t.chars().count()))).collect::<Vec<_>>().join("  ").trim_end().to_string() + "\n").collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_function_says_what_it_takes_and_gives() {
        let text = "// GET /hs/a/b: Товар по коду.\n// Вторая строка\n&НаСервере\nФункция Взять(Знач Запрос, Б = 5) Экспорт\n П = Запрос.ПараметрыЗапроса;\n Если П[\"limit\"] = Неопределено Или П.Получить(\"from\") = 1 Тогда Х = Запрос.ПараметрыЗапроса.page; КонецЕсли;\n К = Запрос.Заголовки[\"X-Key\"];\n // П[\"no\"]\n Возврат Дать(П);\nКонецФункции\nФункция Дать(П)\n О = Новый HTTPСервисОтвет(404); О.КодСостояния = 201; О.Заголовки.Вставить(\"Content-Type\", \"Text/Plain; charset=utf-8\"); О.Заголовки[\"X-No\"] = 1;\n Возврат О;\nКонецФункции\nФункция Чужая() Возврат Новый HTTPСервисОтвет(500); КонецФункции";
        let t = lex(text, false).unwrap();
        let all = functions(&t);
        assert_eq!((all.len(), &all[0].params, all[0].line), (3, &vec!["запрос".to_string(), "б".into()], 4));
        let mut r = Row { service: "А".into(), template: "Б".into(), name: "В".into(), http: "GET".into(), path: "/hs/a/b".into(), handler: "Взять".into(), line: 4, text: comment(text, 4), params: vec![], body: None, codes: vec![], kinds: vec![], wrong: vec![] };
        read_code(&mut r, &t, &all, &all[0]);
        assert_eq!(r.text, "Товар по коду.\nВторая строка");
        assert_eq!(r.params, [(Place::Query, "from".into()), (Place::Query, "limit".into()), (Place::Query, "page".into()), (Place::Header, "X-Key".into())]);
        assert_eq!((&r.codes[..], &r.kinds[..]), (&[201, 404][..], &["text/plain".to_string()][..]));
    }
    #[test]
    fn a_shape_holds_no_values() {
        let j = J::read(r#"[{"goods":"Тайна","quantity":7,"price":1.5,"left":null,"tags":[]}]"#).unwrap();
        assert_eq!(shape(&j).text(), r#"{"type":"array","items":{"type":"object","properties":{"goods":{"type":"string"},"quantity":{"type":"integer"},"price":{"type":"number"},"left":{"nullable":true},"tags":{"type":"array","items":{}}}}}"#);
    }
    #[test]
    fn addresses_of_servers() {
        let a = |t: &str| Asker::new(t, "", "", vec![]).map(|a| (a.host, a.port, a.safe, a.base));
        assert_eq!(a("https://example.ru/base/"), Ok(("example.ru".into(), 443, true, "/base".into())));
        assert_eq!(a("127.0.0.1:8080"), Ok(("127.0.0.1".into(), 8080, false, String::new())));
        assert!(a("ftp://x").is_err() && a("http://").is_err() && a("http://x:y").is_err());
    }
}
