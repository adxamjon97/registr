//! `ИнтернетПочта` reads a box: IMAP4rev1 (RFC 3501, UIDPLUS) and POP3 (RFC 1939, 2449, 2595), over TLS from the start or by STARTTLS. Letters are taken apart in `letter.rs`.
//! Nothing is deleted from a server unless a module asks for it. The server is a stranger: lines, literals, letters and all that comes for one command have limits, and time has too.
//! What a module gives goes into a command only as a number, a quoted string without control signs, or a literal. What the server says is shown without the password in it.
use crate::hash::md5;
use crate::http::{self, Link};
use crate::interp::{map_put, truth, Exc, Interp, Res};
use crate::jobs::need;
use crate::letter::{addresses, date, field_of, words, Inner, Letter};
use crate::mail::{hmac, Door, ALL};
use crate::objects::{MapObj, Obj};
use crate::picture::{base64, unbase64};
use crate::value::{self, Value};
use crate::wire::{as_bag, bag, bytes, choice, list, said, Bag, Body};
use std::cell::RefCell;
use std::io::{BufRead, Read, Write};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// The biggest letter, all letters of one `Выбрать`, all heads of one `ПолучитьЗаголовки`, a line of a server, all it may say to one command besides letters.
const LETTER: u64 = 100 << 20;
const TOGETHER: u64 = 1 << 30;
const HEADS: u64 = 256 << 20;
const LINE: u64 = 8 << 20;
const TALK: u64 = 32 << 20;
/// How many letters one command asks for.
const BY: usize = 100;

/// What an `ИнтернетПочта` has open for reading, and where letters will go when the first one is sent.
#[derive(Default)]
pub struct Held { pub inbox: Option<Inbox>, /** The first door is `POP3ПередSMTP`. */ pub smtp: Option<(Option<Door>, Door)> }
/// `folder`: as a person sees it; `open`: the server has it chosen. `list`: numbers and ids of POP3, they do not change while connected. `gone`: something waits for QUIT to be deleted.
pub struct Inbox { imap: bool, l: Link, n: u32, can: Vec<String>, folder: String, open: bool, dead: bool, list: Option<Vec<(u32, String)>>, gone: bool, room: u64, secrets: Vec<String> }
enum Arg { Raw(String), Lit(Vec<u8>) }
/// One value of an answer of IMAP.
#[derive(Debug, PartialEq)]
enum T { Atom(String), Str(Vec<u8>), List(Vec<T>) }
/// What a server tells of one letter.
#[derive(Default)]
pub(crate) struct Got { id: String, flags: Option<Vec<String>>, came: String, size: u64, body: Option<Vec<u8>> }

/// Whether a password may go as it is. Under TLS or inside of this computer yes, else only when the profile says so.
fn open_way(secure: bool, near: bool, safe: bool) -> bool { secure || near || !safe }
fn clean(b: &[u8]) -> String { String::from_utf8_lossy(b).trim().chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect() }
/// A text of a module as a value of a command.
fn astring(t: &str) -> R<Arg> {
    if t.contains('\0') { return Err("недопустимый символ в параметре команды".into()) }
    Ok(if t.len() < 500 && t.bytes().all(|b| (0x20..0x7F).contains(&b)) { Arg::Raw(format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))) } else { Arg::Lit(t.as_bytes().to_vec()) })
}
/// The name of a folder in the UTF-7 of IMAP: everything that is no printable ASCII is hidden in base64.
fn seven(t: &str) -> String {
    let (mut o, mut w) = (String::new(), vec![]);
    let put = |o: &mut String, w: &mut Vec<u8>| if !w.is_empty() { *o += &format!("&{}-", base64(w).trim_end_matches('=').replace('/', ",")); w.clear() };
    for c in t.chars() { if (' '..='~').contains(&c) { put(&mut o, &mut w); if c == '&' { o += "&-" } else { o.push(c) } } else { for u in c.encode_utf16(&mut [0; 2]) { w.extend(u.to_be_bytes()) } } }
    put(&mut o, &mut w);
    o
}
fn unseven(t: &str) -> String {
    let (mut o, mut r) = (String::new(), t);
    while let Some((a, b)) = r.split_once('&') {
        o += a;
        let Some((x, rest)) = b.split_once('-') else { o.push('&'); r = b; continue };
        match unbase64(&x.replace(',', "/")) { _ if x.is_empty() => o.push('&'), Ok(b) => o += &String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()), Err(_) => { o.push('&'); o += x; o.push('-') } }
        r = rest;
    }
    (o + r).chars().filter(|c| !c.is_control()).collect()
}
/// Numbers in order as `1:3,7`.
fn set(n: &[u32]) -> String {
    let (mut o, mut k) = (vec![], 0);
    while k < n.len() { let from = k; while k + 1 < n.len() && n[k].checked_add(1) == Some(n[k + 1]) { k += 1 } o.push(if from == k { n[k].to_string() } else { format!("{}:{}", n[from], n[k]) }); k += 1 }
    o.join(",")
}
/// Values of a line; a zero stands where a literal was.
fn values(b: &[u8], at: &mut usize, lits: &mut std::vec::IntoIter<Vec<u8>>, deep: usize) -> R<Vec<T>> {
    let mut o = vec![];
    while *at < b.len() {
        match b[*at] {
            b' ' | b'\r' | b'\n' => *at += 1,
            0 => { *at += 1; o.push(T::Str(lits.next().unwrap_or_default())) }
            b'(' => { *at += 1; if deep > 20 { return Err("ответ сервера не разобран".into()) } o.push(T::List(values(b, at, lits, deep + 1)?)) }
            b')' => { *at += 1; if deep > 0 { return Ok(o) } }
            b'"' => { *at += 1; let mut s = vec![]; while *at < b.len() && b[*at] != b'"' { if b[*at] == b'\\' && *at + 1 < b.len() { *at += 1 } s.push(b[*at]); *at += 1 } *at += 1; o.push(T::Str(s)) }
            _ => { let from = *at; while *at < b.len() && !b" ()\"\r\n\0".contains(&b[*at]) { *at += 1 } o.push(T::Atom(String::from_utf8_lossy(&b[from..*at]).into())) }
        }
    }
    if deep > 0 { Err("ответ сервера не разобран".into()) } else { Ok(o) }
}
impl T { fn text(&self) -> String { match self { T::Atom(t) => t.clone(), T::Str(b) => String::from_utf8_lossy(b).into(), T::List(_) => String::new() } } }
/// `* 5 FETCH (…)`; `None`: it is about something else.
fn fetched(line: &[u8], lits: Vec<Vec<u8>>) -> R<Option<Got>> {
    let word = line.split(|c| *c == b' ').nth(2).unwrap_or(b"");
    if !word.eq_ignore_ascii_case(b"FETCH") { return Ok(None) }
    let mut v = values(line, &mut 0, &mut lits.into_iter(), 0)?;
    let Some(T::List(v)) = v.pop() else { return Err("ответ сервера не разобран".into()) };
    let mut g = Got::default();
    let mut v = v.into_iter();
    while let (Some(n), Some(x)) = (v.next(), v.next()) {
        match (&*n.text().to_ascii_uppercase(), x) {
            ("UID", x) => g.id = x.text(), ("RFC822.SIZE", x) => g.size = x.text().parse().unwrap_or(0), ("INTERNALDATE", x) => g.came = x.text(),
            ("FLAGS", T::List(f)) => g.flags = Some(f.iter().map(|f| f.text().to_lowercase()).collect()),
            (n, T::Str(b)) if n.starts_with("BODY[") => g.body = Some(b),
            _ => {}
        }
    }
    Ok(Some(g))
}

impl Inbox {
    fn told(&self, b: &[u8]) -> String { let t = clean(b); if self.secrets.iter().any(|s| !s.is_empty() && t.contains(&**s)) { String::new() } else { t } }
    fn begin(&mut self, more: u64) { self.room = TALK + more }
    /// One method of a module, however many commands it takes, has a limit of time too.
    fn clock(&mut self) { self.l.r.get_mut().till = Instant::now() + 4 * ALL }
    fn line(&mut self) -> R<Vec<u8>> {
        let mut b = vec![];
        let max = LINE.min(self.room);
        self.l.r.by_ref().take(max).read_until(b'\n', &mut b).map_err(|x| http::why(&x))?;
        if b.last() != Some(&b'\n') { return Err(if b.len() as u64 >= max { "ответ сервера слишком длинный" } else { "сервер закрыл соединение" }.into()) }
        self.room -= b.len() as u64;
        Ok(b)
    }
    fn say(&mut self, b: &[u8]) -> R<()> { let c = self.l.r.get_mut(); for p in b.chunks(64 << 10) { c.write_all(p).map_err(|x| http::why(&x))? } c.flush().map_err(|x| http::why(&x)) }
    /// What fails here has broken the conversation: nothing more is said over this connection.
    fn or_dead<X>(&mut self, r: R<X>) -> R<X> { if r.is_err() { self.dead = true } r }

    // ---- IMAP
    /// One answer without its literals; a zero stands for each.
    fn heard(&mut self) -> R<(Vec<u8>, Vec<Vec<u8>>)> {
        let (mut all, mut lits) = (vec![], vec![]);
        loop {
            let mut l = self.line()?;
            l.retain(|b| *b != 0);
            while matches!(l.last(), Some(b'\r' | b'\n')) { l.pop(); }
            let word = |k: usize| l.split(|c| *c == b' ').nth(k).unwrap_or(b"").to_ascii_uppercase();
            let speech = all.is_empty() && (l.first() != Some(&b'*') || matches!(&*word(1), b"OK" | b"NO" | b"BAD" | b"BYE" | b"PREAUTH"));
            let size = if speech || l.last() != Some(&b'}') { None } else { l.iter().rposition(|c| *c == b'{').and_then(|k| Some((k, std::str::from_utf8(&l[k + 1..l.len() - 1]).ok()?.parse::<u64>().ok()?))) };
            let Some((k, n)) = size else { all.extend(l); return Ok((all, lits)) };
            if n > LETTER.min(self.room) { return Err("ответ сервера слишком длинный".into()) }
            let mut b = vec![];
            self.l.r.by_ref().take(n).read_to_end(&mut b).map_err(|x| http::why(&x))?;
            if (b.len() as u64) < n { return Err("сервер закрыл соединение".into()) }
            self.room -= n;
            all.extend(&l[..k]); all.push(0);
            lits.push(b);
            if all.len() as u64 > LINE || lits.len() > 1000 { return Err("ответ сервера слишком длинный".into()) }
        }
    }
    /// Says a command and hears everything up to its end. `Ok(Err(…))`: the server refuses, the conversation goes on. `next`: what to answer to `+`.
    fn talk(&mut self, cmd: &[Arg], on: &mut dyn FnMut(&[u8], Vec<Vec<u8>>) -> R<()>, next: &mut dyn FnMut(&str) -> R<String>) -> R<R<()>> {
        self.n += 1;
        let tag = format!("r{}", self.n);
        let mut lits = cmd.iter().filter_map(|a| if let Arg::Lit(b) = a { Some(b) } else { None });
        // pieces between literals: each waits until the server says `+`
        let mut pieces = vec![vec![]];
        for a in cmd { match a { Arg::Raw(t) => { pieces.last_mut().unwrap_or(&mut vec![]).extend(t.as_bytes()) } Arg::Lit(b) => { pieces.last_mut().unwrap_or(&mut vec![]).extend(format!("{{{}}}", b.len()).as_bytes()); pieces.push(vec![]) } } }
        let mut pieces = pieces.into_iter();
        let first = [tag.as_bytes(), b" ", &pieces.next().unwrap_or_default(), b"\r\n"].concat();
        self.say(&first)?;
        loop {
            let (l, got) = self.heard()?;
            if l.first() == Some(&b'+') {
                match (lits.next(), pieces.next()) { (Some(b), Some(p)) => { self.say(b)?; self.say(&[&p[..], b"\r\n"].concat())? } _ => { let a = next(clean(&l[1..]).trim())?; self.say(format!("{a}\r\n").as_bytes())? } }
            } else if l.starts_with(b"* ") {
                if l.len() > 5 && l[2..5].eq_ignore_ascii_case(b"BYE") { return Err(format!("сервер закрыл соединение: {}", self.told(&l[5..]))) }
                on(&l, got)?;
            } else if let Some(r) = l.strip_prefix(tag.as_bytes()).and_then(|r| r.strip_prefix(b" ")) {
                let (w, t) = r.split_at(r.iter().position(|c| *c == b' ').unwrap_or(r.len()));
                return Ok(if w.eq_ignore_ascii_case(b"OK") { Ok(()) } else { Err(self.told(t)) })
            } else { return Err("ответ сервера не похож на IMAP".into()) }
        }
    }
    fn run(&mut self, what: &str, cmd: &[Arg], more: u64, on: &mut dyn FnMut(&[u8], Vec<Vec<u8>>) -> R<()>) -> R<()> {
        self.begin(more);
        let r = self.talk(cmd, on, &mut |_| Err("сервер ждёт неизвестно чего".into()));
        self.or_dead(r)?.map_err(|t| format!("{what}: {t}"))
    }
    fn simple(&mut self, what: &str, t: &str) -> R<()> { self.run(what, &[Arg::Raw(t.into())], 0, &mut |_, _| Ok(())) }
    fn abilities(&mut self) -> R<()> {
        let mut can = vec![];
        self.run("CAPABILITY", &[Arg::Raw("CAPABILITY".into())], 0, &mut |l, _| { let t = String::from_utf8_lossy(l).to_uppercase(); if let Some(t) = t.strip_prefix("* CAPABILITY") { can.extend(t.split_whitespace().take(500).map(String::from)) } Ok(()) })?;
        self.can = can;
        Ok(())
    }
    fn has(&self, w: &str) -> bool { self.can.iter().any(|c| c == w) }
    /// The folder is chosen when something is wanted from it.
    fn choose(&mut self) -> R<()> {
        if self.open { return Ok(()) }
        let f = self.folder.clone();
        self.run(&format!("почтовый ящик «{f}» не открыт"), &[Arg::Raw("SELECT ".into()), astring(&seven(&f))?], 0, &mut |_, _| Ok(()))?;
        self.open = true;
        Ok(())
    }
    pub fn folder(&mut self, name: &str) -> R<()> {
        if !self.imap { return Err(ONLY.into()) }
        let was = std::mem::replace(&mut self.folder, name.into());
        self.open = false;
        // after a refusal nothing is chosen, so the old one will be chosen again
        self.choose().inspect_err(|_| self.folder = was)
    }
    fn folders(&mut self, how: &str) -> R<(Vec<String>, String)> {
        if !self.imap { return Err(ONLY.into()) }
        let (mut out, mut sign) = (vec![], String::new());
        self.run("список почтовых ящиков", &[Arg::Raw(how.into())], 0, &mut |l, lits| {
            let v = values(l, &mut 0, &mut lits.into_iter(), 0)?;
            if let [_, T::Atom(w), T::List(f), d, name] = &v[..] { if w.eq_ignore_ascii_case("LIST") || w.eq_ignore_ascii_case("LSUB") {
                if *d != T::Atom("NIL".into()) { sign = clean(d.text().as_bytes()) }
                let name = unseven(&name.text());
                if !f.iter().any(|f| f.text().eq_ignore_ascii_case("\\Noselect")) && !name.is_empty() && !out.contains(&name) && out.len() < 10_000 { out.push(name) }
            } }
            Ok(())
        })?;
        Ok((out, sign))
    }
    fn search(&mut self, mut what: Vec<Arg>) -> R<Vec<u32>> {
        self.choose()?;
        let wide = what.iter().any(|a| matches!(a, Arg::Lit(_)));
        what.insert(0, Arg::Raw(if wide { "UID SEARCH CHARSET UTF-8" } else { "UID SEARCH" }.into()));
        let mut out: Vec<u32> = vec![];
        self.run("поиск писем", &what, 0, &mut |l, _| { if l.len() >= 8 && l[..8].eq_ignore_ascii_case(b"* SEARCH") { out.extend(l[8..].split(|c| *c == b' ').filter_map(|n| std::str::from_utf8(n).ok()?.parse::<u32>().ok())) } Ok(()) })?;
        out.sort_unstable(); out.dedup();
        Ok(out)
    }
    /// Asks about letters by their numbers; one that is not there any more is passed over, one that nobody has asked for too.
    fn fetch(&mut self, n: &[u32], what: &str, more: u64) -> R<Vec<Got>> {
        self.choose()?;
        let (mut out, mut all): (Vec<Got>, u64) = (vec![], 0);
        for part in n.chunks(BY) {
            let mut got: std::collections::HashMap<u32, Got> = Default::default();
            self.run("чтение писем", &[Arg::Raw(format!("UID FETCH {} ({what})", set(part)))], more, &mut |l, lits| {
                if let Some(g) = fetched(l, lits)? { if let Ok(id) = g.id.parse::<u32>() { if part.binary_search(&id).is_ok() {
                    // flags that change come in a line of their own
                    match got.get_mut(&id) { Some(o) if g.body.is_none() => { if g.flags.is_some() { o.flags = g.flags } } _ => { got.insert(id, g); } }
                } } }
                Ok(())
            })?;
            all += got.values().map(|g| g.body.as_ref().map_or(0, |b| b.len() as u64)).sum::<u64>();
            if all > HEADS { return Err(MUCH.into()) }
            out.extend(part.iter().filter_map(|n| got.remove(n)));
        }
        Ok(out)
    }
    fn flag(&mut self, n: &[u32], how: &str) -> R<()> { self.choose()?; for p in n.chunks(BY) { self.simple("отметки писем", &format!("UID STORE {} {how}", set(p)))? } Ok(()) }

    // ---- POP3
    fn ask(&mut self, t: &str) -> R<R<String>> {
        self.begin(0);
        let r = (|| { self.say(format!("{t}\r\n").as_bytes())?; self.answer() })();
        self.or_dead(r)
    }
    fn answer(&mut self) -> R<R<String>> {
        let l = self.line()?;
        if let Some(t) = l.strip_prefix(b"+OK") { Ok(Ok(clean(t))) } else if let Some(t) = l.strip_prefix(b"-ERR") { Ok(Err(self.told(t))) } else if let Some(t) = l.strip_prefix(b"+ ") { Ok(Ok(clean(t))) } else if l.trim_ascii_end() == b"+" { Ok(Ok(String::new())) } else { Err("ответ сервера не похож на POP3".into()) }
    }
    /// An answer of many lines, up to a lonely dot.
    fn many(&mut self, t: &str, max: u64) -> R<R<Vec<u8>>> {
        if let Err(x) = self.ask(t)? { return Ok(Err(x)) }
        self.room = max;
        let r = (|| {
            let mut o = vec![];
            loop {
                let mut b = vec![];
                let max = self.room;
                self.l.r.by_ref().take(max).read_until(b'\n', &mut b).map_err(|x| http::why(&x))?;
                if b.last() != Some(&b'\n') { return Err(if b.len() as u64 >= max { "ответ сервера слишком длинный" } else { "сервер закрыл соединение" }.to_string()) }
                self.room -= b.len() as u64;
                if matches!(&b[..], b".\r\n" | b".\n") { return Ok(o) }
                o.extend(b.strip_prefix(b".").unwrap_or(&b));
            }
        })();
        self.or_dead(r).map(Ok)
    }
    /// Numbers with sizes or ids.
    fn pairs(&mut self, t: &str) -> R<R<Vec<(u32, String)>>> { Ok(self.many(t, TALK)?.map(|b| String::from_utf8_lossy(&b).lines().filter_map(|l| { let mut w = l.split_whitespace(); Some((w.next()?.parse().ok()?, w.next()?.chars().filter(|c| !c.is_control()).take(500).collect())) }).collect())) }
    fn numbers(&mut self) -> R<Vec<(u32, String)>> {
        if self.list.is_none() { self.list = Some(self.pairs("UIDL")?.map_err(|x| format!("сервер не даёт идентификаторы писем (UIDL): {x}"))?) }
        Ok(self.list.clone().unwrap_or_default())
    }
    fn drop_pop(&mut self, n: &[u32]) -> R<()> {
        for n in n { self.ask(&format!("DELE {n}"))?.map_err(|x| format!("письмо не удалено: {x}"))?; self.gone = true; if let Some(l) = &mut self.list { l.retain(|x| x.0 != *n) } }
        Ok(())
    }

    /// The end of work. POP3 deletes only now.
    pub fn quit(mut self) -> R<()> {
        if self.dead { return if self.gone { Err("соединение потеряно, письма на сервере не удалены".into()) } else { Ok(()) } }
        self.l.r.get_mut().idle = if self.gone { self.l.r.get_ref().idle } else { Duration::from_secs(3) };
        self.clock();
        if self.imap { let _ = self.talk(&[Arg::Raw("LOGOUT".into())], &mut |_, _| Ok(()), &mut |_| Err(String::new())); return Ok(()) }
        match self.ask("QUIT") { Ok(Ok(_)) => Ok(()), Ok(Err(x)) | Err(x) if self.gone => Err(format!("письма на сервере не удалены: {x}")), _ => Ok(()) }
    }
    /// Connects and says who we are.
    pub fn enter(d: &Door, imap: bool) -> R<Inbox> {
        if [&d.user, &d.password].iter().any(|t| t.contains(['\r', '\n', '\0'])) { return Err("в имени или пароле недопустимый символ".into()) }
        let tls = || http::trust(None, None);
        crate::allow::net(&d.host, d.port)?;
        let c = http::connect(&d.host, d.port, d.wait, ALL)?;
        // the usual ports begin in the open and turn to TLS after the greeting
        let c = if d.ssl && !matches!(d.port, 143 | 110) { c.secure(&d.host, tls()?)? } else { c };
        let escaped = d.password.replace('\\', "\\\\").replace('"', "\\\"");
        let secrets = vec![d.password.clone(), escaped, base64(d.password.as_bytes()), base64(format!("\0{}\0{}", d.user, d.password).as_bytes()), base64(xoauth(d).as_bytes())];
        let mut s = Inbox { imap, l: Link::new(c, String::new()), n: 0, can: vec![], folder: "INBOX".into(), open: false, dead: false, list: None, gone: false, room: TALK, secrets };
        s.begin(0);
        let first = s.line()?;
        let (ready, known) = if imap { (first.starts_with(b"* OK") || first.starts_with(b"* PREAUTH"), first.starts_with(b"* PREAUTH")) } else { (first.starts_with(b"+OK"), false) };
        if !ready { return Err(format!("сервер не принимает: {}", s.told(&first))) }
        let first = clean(&first);
        s.can_do()?;
        if !s.l.r.get_ref().is_secure() {
            if s.has(if imap { "STARTTLS" } else { "STLS" }) && !known {
                if imap { s.simple("STARTTLS", "STARTTLS")? } else { s.ask("STLS")?.map_err(|x| format!("STLS: {x}"))?; }
                // what came before TLS came from anybody
                if !s.l.r.buffer().is_empty() { return Err("сервер прислал лишнее перед защищённым соединением".into()) }
                s.l = Link::new(s.l.r.into_inner().secure(&d.host, tls()?)?, String::new());
                s.can_do()?;
            } else if d.ssl { return Err("сервер не предлагает защищённое соединение (STARTTLS)".into()) }
        }
        if !known { s.login(d, &first)?; if imap { s.abilities()? } }
        Ok(s)
    }
    fn can_do(&mut self) -> R<()> {
        if self.imap { return self.abilities() }
        self.can.clear();
        // an old server does not know the question
        if let Ok(b) = self.many("CAPA", 1 << 16)? { for l in String::from_utf8_lossy(&b).to_uppercase().lines() { match l.strip_prefix("SASL ") { Some(w) => self.can.extend(w.split_whitespace().map(|w| format!("AUTH={w}"))), None => self.can.push(l.trim().into()) } } }
        Ok(())
    }
    fn login(&mut self, d: &Door, greeting: &str) -> R<()> {
        let (secure, near) = (self.l.r.get_ref().is_secure(), self.l.r.get_ref().near());
        // the sign for APOP
        let stamp = greeting.find('<').and_then(|k| greeting[k..].find('>').map(|n| greeting[k..k + n + 1].to_string()));
        let way = match &*d.how {
            _ if d.token => "XOAUTH2", "CRAMMD5" => "CRAM-MD5", "APOP" => "APOP", "Login" => "LOGIN", "Plain" => "PLAIN",
            _ if !secure && self.has("AUTH=CRAM-MD5") => "CRAM-MD5",
            _ if self.imap && self.has("AUTH=PLAIN") => "PLAIN",
            _ => "LOGIN",
        };
        if match way { "LOGIN" => self.imap && self.has("LOGINDISABLED"), "APOP" => stamp.is_none(), w => !self.has(&format!("AUTH={w}")) } { return Err(format!("сервер не предлагает вход {way}")) }
        if !matches!(way, "CRAM-MD5" | "APOP") && !open_way(secure, near, d.safe || d.token) { return Err(format!("защищённого соединения нет, пароль не отправлен (ИспользоватьSSL{0}, ТолькоЗащищеннаяАутентификация{0})", if self.imap { "IMAP" } else { "POP3" })) }
        let plain = base64(format!("\0{}\0{}", d.user, d.password).as_bytes());
        let mut step = 0;
        let mut next = |q: &str| -> R<String> {
            step += 1;
            Ok(match (way, step) { ("PLAIN", 1) => plain.clone(), ("XOAUTH2", 1) => base64(xoauth(d).as_bytes()), ("CRAM-MD5", 1) => base64(format!("{} {}", d.user, hmac(d.password.as_bytes(), &unbase64(q)?)).as_bytes()), (_, 2) => String::new(), _ => return Err("сервер не принял имя или пароль".into()) })
        };
        let r = if self.imap {
            let cmd = if way == "LOGIN" { vec![Arg::Raw("LOGIN ".into()), astring(&d.user)?, Arg::Raw(" ".into()), astring(&d.password)?] } else { vec![Arg::Raw(format!("AUTHENTICATE {way}"))] };
            self.begin(0);
            self.talk(&cmd, &mut |_, _| Ok(()), &mut next)?
        } else {
            match way {
                "APOP" => self.ask(&format!("APOP {} {}", d.user, md5(format!("{}{}", stamp.unwrap_or_default(), d.password).as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>()))?.map(|_| ()),
                "LOGIN" => match self.ask(&format!("USER {}", d.user))? { Ok(_) => self.ask(&format!("PASS {}", d.password))?.map(|_| ()), Err(x) => Err(x) },
                _ => match self.ask(&format!("AUTH {way}"))? { Ok(q) => match self.ask(&next(&q)?)? {
                    // a refusal of a token comes as a question that wants an empty answer
                    Ok(_) if way == "XOAUTH2" && self.l.r.buffer().is_empty() => { let r = self.ask("NOOP")?; r.map(|_| ()) }
                    r => r.map(|_| ()),
                }, Err(x) => Err(x) },
            }
        };
        r.map_err(|t| format!("сервер не принял имя или пароль{}{t}", if t.is_empty() { "" } else { ": " }))
    }
}
fn xoauth(d: &Door) -> String { format!("user={}\x01auth=Bearer {}\x01\x01", d.user, d.password) }

const ONLY: &str = "это умеет только IMAP";
/// `ФлагиИнтернетПочтовогоСообщения` and what IMAP calls them.
const FLAGS: [(&str, &str); 6] = [("Прочитанное", "\\Seen"), ("Отвеченное", "\\Answered"), ("Удаленное", "\\Deleted"), ("Черновик", "\\Draft"), ("Помеченное", "\\Flagged"), ("Недавнее", "\\Recent")];
/// Fields of `ПараметрыОтбора`: Russian, English, the word of IMAP, of what kind the value is.
#[derive(Clone, Copy, PartialEq)]
enum K { Flag(&'static str), Day, Text }
const SIFT: [(&str, &str, &str, K); 20] = [
    ("прочитанные", "seen", "SEEN", K::Flag("UNSEEN")), ("отвеченные", "answered", "ANSWERED", K::Flag("UNANSWERED")), ("удаленные", "deleted", "DELETED", K::Flag("UNDELETED")), ("черновики", "draft", "DRAFT", K::Flag("UNDRAFT")), ("помеченные", "flagged", "FLAGGED", K::Flag("UNFLAGGED")), ("недавние", "recent", "RECENT", K::Flag("OLD")),
    ("последатыотправления", "afterpostingdate", "SENTSINCE", K::Day), ("додатыотправления", "beforepostingdate", "SENTBEFORE", K::Day), ("вдатуотправления", "onpostingdate", "SENTON", K::Day),
    ("последатыполучения", "afterreceivingdate", "SINCE", K::Day), ("додатыполучения", "beforereceivingdate", "BEFORE", K::Day), ("вдатуполучения", "onreceivingdate", "ON", K::Day),
    ("тема", "subject", "SUBJECT", K::Text), ("отправитель", "from", "FROM", K::Text), ("получатели", "to", "TO", K::Text), ("копии", "cc", "CC", K::Text), ("слепыекопии", "bcc", "BCC", K::Text), ("тело", "body", "BODY", K::Text), ("текст", "text", "TEXT", K::Text), ("идентификаторсообщения", "messageid", "HEADER Message-ID", K::Text),
];
struct Sift { key: &'static str, kind: K, yes: bool, day: i64, text: String }
fn sent(l: &Letter) -> Option<(i64, i64)> { date(l.get("date")) }
fn failed(x: String) -> Exc { Exc::from(format!("Ошибка работы с Интернет: {x}")) }

impl Interp {
    /// The way in to a server of this kind: `IMAP` or `POP3`. `None`: no address is given.
    pub(crate) fn mail_door(&self, p: &Bag, imap: bool) -> Res<Option<Door>> {
        let text = |n: &str| self.text(&p.at(n));
        let k = if imap { "IMAP" } else { "POP3" };
        let host = text(&format!("АдресСервера{k}"))?;
        if host.trim().is_empty() { return Ok(None) }
        let token = truth(&p.at("АутентификацияПоТокену"))?;
        let how = p.at(&format!("Аутентификация{k}"));
        Ok(Some(Door {
            host: http::host(&host)?, port: u16::try_from(crate::interp::secs(&p.at(&format!("Порт{k}")))?).map_err(|_| format!("Неверный порт {k}"))?,
            user: text(if imap { "ПользовательIMAP" } else { "Пользователь" })?, password: text(if token { "ТокенДоступа" } else if imap { "ПарольIMAP" } else { "Пароль" })?, token,
            ssl: truth(&p.at(&format!("ИспользоватьSSL{k}")))?, safe: truth(&p.at(&format!("ТолькоЗащищеннаяАутентификация{k}")))?,
            how: choice(Some(&how).filter(|v| !matches!(v, Value::Undefined)), if imap { "СпособIMAPАутентификации" } else { "СпособPOP3Аутентификации" })?.unwrap_or("").into(), wait: self.mail_wait(p)?,
        }))
    }
    fn mail_sift(&self, v: Option<&Value>) -> Res<Vec<Sift>> {
        let mut out = vec![];
        let Some(v) = v else { return Ok(out) };
        for k in 0.. {
            let Some(x) = self.nth(v, k).map_err(|_| Exc::from("Параметры отбора писем: нужна Структура"))? else { break };
            let (n, v) = (self.text(&self.get(&x, "ключ")?)?, self.get(&x, "значение")?);
            let low = n.to_lowercase();
            let s = SIFT.iter().find(|s| s.0 == low || s.1 == low).ok_or_else(|| format!("Отбор писем: неизвестное поле «{n}». Есть: {}", SIFT.map(|s| s.0).join(", ")))?;
            let mut o = Sift { key: s.2, kind: s.3, yes: true, day: 0, text: String::new() };
            match s.3 { K::Flag(_) => o.yes = truth(&v)?, K::Day => { let Value::Date(d) = v else { return Err(format!("Отбор писем: «{n}» должно быть датой").into()) }; o.day = d - d.rem_euclid(value::DAY) } K::Text => o.text = self.text(&v)? }
            out.push(o);
        }
        Ok(out)
    }
    /// Ids from strings and from letters. `None`: nothing is given.
    fn mail_ids(&self, v: Option<&Value>) -> Res<Option<Vec<String>>> {
        let Some(v) = v else { return Ok(None) };
        let mut out = vec![];
        for k in 0.. { let Some(x) = self.nth(v, k).map_err(|_| Exc::from("Нужен Массив заголовков или идентификаторов писем"))? else { break }; out.push(self.mail_id(&x)?) }
        Ok(Some(out))
    }
    fn mail_id(&self, x: &Value) -> Res<String> {
        let Some(b) = as_bag(x, "ИнтернетПочтовоеСообщение") else { return if matches!(x, Value::Str(_)) { self.text(x) } else { Err("Нужен заголовок или идентификатор письма".into()) } };
        let first = match b.at("Идентификатор") { v @ Value::Obj(_) => self.nth(&v, 0)?, _ => None };
        match first { Some(v) => self.text(&v), None => self.text(&b.at("ИдентификаторСообщения")) }
    }
    /// A letter that was read as a message. `more`: what the server says of it. `head`: only the head is here.
    pub(crate) fn mail_message(&self, l: Letter, more: Option<&Got>, head: bool) -> Res<Value> {
        let v = bag("ИнтернетПочтовоеСообщение", vec![]);
        if let Some(b) = as_bag(&v, "ИнтернетПочтовоеСообщение") { self.mail_fill(b, l, more, head)? }
        Ok(v)
    }
    pub(crate) fn mail_fill(&self, b: &Bag, l: Letter, more: Option<&Got>, head: bool) -> Res<()> {
        let who = |(a, n): &(String, String)| bag("ИнтернетПочтовыйАдрес", vec![("Адрес", Value::str(a)), ("ОтображаемоеИмя", Value::str(n)), ("Кодировка", Value::str("UTF-8"))]);
        let put = |n: &str, t: &str| b.put(n, Value::str(t));
        let group = |kind: &str, v: Vec<Value>| { let c = bag(kind, vec![]); if let Some(c) = as_bag(&c, kind) { *c.items.borrow_mut() = v.into_iter().filter_map(|v| if let Value::Obj(o) = v { Some(o) } else { None }).collect() } c };
        for (n, h) in [("Получатели", "to"), ("Копии", "cc"), ("СлепыеКопии", "bcc"), ("ОбратныйАдрес", "reply-to"), ("АдресаУведомленияОПрочтении", "disposition-notification-to"), ("АдресаУведомленияОДоставке", "return-receipt-to")] { b.put(n, group("ИнтернетПочтовыеАдреса", addresses(l.get(h)).iter().map(who).collect())) }
        let from = addresses(l.get("from")).into_iter().next().unwrap_or_default();
        b.put("Отправитель", who(&from));
        put("ИмяОтправителя", &from.1);
        for (n, h) in [("Тема", "subject"), ("Организация", "organization"), ("Категории", "keywords")] { put(n, words(l.get(h)).trim()) }
        put("ИдентификаторСообщения", l.get("message-id").trim().trim_matches(['<', '>']));
        put("Заголовок", &l.head);
        put("Кодировка", if l.code.is_empty() { "UTF-8" } else { &l.code });
        let rank = |t: &str| t.trim().chars().next();
        let important = match (&*l.get("importance").trim().to_ascii_lowercase(), rank(l.get("x-priority"))) { (_, Some('1')) => "Наивысшая", (_, Some('5')) => "Наименьшая", ("high", _) | (_, Some('2')) => "Высокая", ("low", _) | (_, Some('4')) => "Низкая", _ => "Обычная" };
        b.put("Важность", Value::Sys("ВажностьИнтернетПочтовогоСообщения".into(), important.into()));
        b.put("УведомитьОПрочтении", Value::Bool(!l.get("disposition-notification-to").is_empty()));
        b.put("УведомитьОДоставке", Value::Bool(!l.get("return-receipt-to").is_empty()));
        let (at, off) = sent(&l).unwrap_or((0, 0));
        b.put("ДатаОтправления", Value::Date(at));
        b.put("СмещениеДатыОтправления", Value::int(off));
        // when it came: the server says, or the last computer on its road
        let came = more.and_then(|m| date(&m.came)).or_else(|| date(l.get("received").rsplit(';').next().unwrap_or(""))).or(sent(&l));
        b.put("ДатаПолучения", Value::Date(match came { Some((t, o)) => crate::zones::local(&self.session_zone()?, (t - o).max(0))?, None => 0 }));
        b.put("Идентификатор", list(more.iter().filter(|m| !m.id.is_empty()).map(|m| Value::str(&m.id)).collect()));
        b.put("Размер", Value::int(more.map_or(0, |m| m.size).max(if head { 0 } else { l.raw.len() as u64 }) as i64));
        b.put("Частичное", Value::Bool(head));
        b.put("СтатусРазбора", Value::Sys("СтатусРазбораИнтернетПочтовогоСообщения".into(), if l.broken && !head { "ОбнаруженыОшибки" } else { "ОшибокНеОбнаружено" }.into()));
        b.put("Поля", crate::http_client::new_map());
        if !head { *b.body.borrow_mut() = Body::Bytes(l.raw.clone()) }
        let texts = if head { vec![] } else { l.texts };
        b.put("Тексты", group("ИнтернетТекстыПочтовогоСообщения", texts.into_iter().map(|t| bag("ИнтернетТекстПочтовогоСообщения", vec![("Текст", Value::str(&t.text)), ("ТипТекста", Value::Sys("ТипТекстаПочтовогоСообщения".into(), match &*t.kind { "html" => "HTML", "richtext" => "РазмеченныйТекст", _ => "ПростойТекст" }.into())), ("Кодировка", Value::str(&t.code)), ("Данные", bytes(t.data))])).collect()));
        let mut files = vec![];
        for f in l.files {
            let data = match f.data { Inner::Bytes(b) => bytes(b), Inner::Letter(l) => self.mail_message(*l, None, false)? };
            files.push(bag("ИнтернетПочтовоеВложение", vec![("Имя", Value::str(&f.name)), ("ИмяФайла", Value::str(&f.name)), ("Данные", data), ("Идентификатор", Value::str(&f.cid)), ("ТипСодержимого", Value::str(&f.kind)), ("Кодировка", Value::str(&f.code))]));
        }
        b.put("Вложения", group("ИнтернетПочтовыеВложения", files));
        Ok(())
    }
    /// A field of a letter that has come; `None`: there is no such.
    pub(crate) fn mail_field(&self, b: &Bag, name: &str) -> Res<Option<Value>> { Ok(match b.at("Заголовок") { Value::Str(h) => field_of(&h, name).map(|t| Value::str(&t)), _ => None }) }

    /// Work with the inbox that is open; a connection that was lost is thrown away.
    pub(crate) fn mail_with<X>(&self, b: &Bag, f: impl FnOnce(&mut Inbox) -> R<X>) -> Res<X> {
        let mut held = b.mail.borrow_mut();
        let Some(s) = held.inbox.as_mut() else { return Err(failed("почта не подключена к серверу IMAP или POP3".into())) };
        if s.dead { return Err(failed("соединение с сервером потеряно, подключитесь заново".into())) }
        s.clock();
        f(s).map_err(failed)
    }
    /// Puts a letter into the folder that is chosen.
    pub(crate) fn mail_append(&self, b: &Bag, text: Vec<u8>) -> Res<()> {
        self.mail_with(b, |s| {
            if !s.imap { return Err(ONLY.into()) }
            let f = s.folder.clone();
            s.run(&format!("письмо не помещено в ящик «{f}»"), &[Arg::Raw("APPEND ".into()), astring(&seven(&f))?, Arg::Raw(" ".into()), Arg::Lit(text)], 0, &mut |_, _| Ok(()))
        })
    }
    pub(crate) fn mail_sign(&self, b: &Bag) { let s = self.mail_with(b, |s| if s.imap { s.folders("LIST \"\" \"\"") } else { Ok(Default::default()) }).unwrap_or_default().1; b.put("СимволРазделитель", Value::str(&s)); b.put("ТекущийПочтовыйЯщик", Value::str(if b.mail.borrow().inbox.as_ref().is_some_and(|s| s.imap) { "INBOX" } else { "" })) }
    /// Methods that read a box.
    pub(crate) fn mail_read(&self, b: &Bag, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let names = |v: Vec<String>| list(v.iter().map(|t| Value::str(t)).collect());
        Ok(Some(match low {
            "получитьпочтовыеящики" | "getmailboxes" => names(self.mail_with(b, |s| s.folders("LIST \"\" \"*\""))?.0),
            "получитьпочтовыеящикипоподписке" | "getmailboxesbysubscription" => names(self.mail_with(b, |s| s.folders("LSUB \"\" \"*\""))?.0),
            "получитьколичествосообщений" | "getmessagecount" => Value::int(self.mail_with(b, |s| if s.imap { Ok(s.search(vec![Arg::Raw(" ALL".into())])?.len()) } else {
                let t = s.ask("STAT")??;
                t.split_whitespace().next().and_then(|n| n.parse().ok()).ok_or_else(|| "ответ сервера не похож на POP3".to_string())
            })? as i64),
            "получитьидентификаторы" | "getuidls" | "получитьидентификаторысообщений" => {
                // a list narrows the answer to those that are there still, a structure is a filter
                let mut only = None;
                let mut sift = vec![];
                for k in 0..2 { if let Some(v) = said(a, k) { if matches!(v, Value::Obj(o) if matches!(&**o, Obj::Struct(_))) { sift = self.mail_sift(Some(v))? } else { only = self.mail_ids(Some(v))? } } }
                let v = self.mail_with(b, |s| Ok(if s.imap { s.search(asked(&sift)?)?.iter().map(u32::to_string).collect() } else if sift.is_empty() { s.numbers()?.into_iter().map(|x| x.1).collect::<Vec<_>>() } else { s.heads(&sift)?.into_iter().map(|x| x.0.id).collect() }))?;
                names(match only { Some(o) => { let o: std::collections::HashSet<_> = o.into_iter().collect(); v.into_iter().filter(|x| o.contains(x)).collect() } None => v })
            }
            "получитьзаголовки" | "getheaders" | "выбратьзаголовки" => {
                let sift = self.mail_sift(said(a, 0))?;
                let v = self.mail_with(b, |s| s.heads(&sift))?;
                list(v.into_iter().map(|(g, l)| self.mail_message(l, Some(&g), true)).collect::<Res<_>>()?)
            }
            "выбрать" | "get" => {
                // 1C deletes when nothing is said; here only when it is
                let delete = said(a, 0).map_or(Ok(false), truth)?;
                let ids = self.mail_ids(said(a, 1))?.filter(|v| !v.is_empty());
                let seen = said(a, 2).map_or(Ok(true), truth)?;
                let v = self.mail_with(b, |s| s.letters(ids.as_deref()))?;
                let nums: Vec<u32> = v.iter().map(|x| x.0).collect();
                // a letter is safe with the module before anything happens to it on the server
                let out = v.into_iter().map(|(_, g, l)| self.mail_message(l, Some(&g), false)).collect::<Res<Vec<_>>>()?;
                self.mail_with(b, |s| { let mut nums = nums; nums.sort_unstable(); nums.dedup(); if delete { s.remove(&nums) } else if seen && s.imap && !nums.is_empty() { s.flag(&nums, "+FLAGS.SILENT (\\Seen)") } else { Ok(()) } })?;
                list(out)
            }
            "удалитьсообщения" | "deletemessages" => {
                let ids = self.mail_ids(Some(need(a, 0)?))?.unwrap_or_default();
                self.mail_with(b, |s| { let mut n: Vec<u32> = s.find(&ids)?.into_iter().map(|x| x.1).collect(); n.sort_unstable(); n.dedup(); s.remove(&n) })?;
                Value::Undefined
            }
            "очиститьудаленныесообщения" | "expungemessages" => { self.mail_with(b, |s| if s.imap { s.choose()?; s.simple("удаление писем", "EXPUNGE") } else { Err(ONLY.into()) })?; Value::Undefined }
            "установитьфлагисообщений" | "setmessagesflags" => {
                let v = need(a, 0)?;
                let mut all = vec![];
                for k in 0.. {
                    let Some(x) = self.nth(v, k).map_err(|_| Exc::from("Нужно Соответствие писем и флагов"))? else { break };
                    let f = self.get(&x, "значение")?;
                    let f = as_bag(&f, "ФлагиИнтернетПочтовогоСообщения").ok_or("Нужны ФлагиИнтернетПочтовогоСообщения")?;
                    let mut how = [vec![], vec![]];
                    // a flag of which nothing is said stays as it is; `Недавнее` belongs to the server
                    for (n, w) in &FLAGS[..5] { let v = f.at(n); if !matches!(v, Value::Undefined) { how[truth(&v)? as usize].push(*w) } }
                    all.push((self.mail_id(&self.get(&x, "ключ")?)?, how));
                }
                self.mail_with(b, |s| {
                    if !s.imap { return Err(ONLY.into()) }
                    for (id, [off, on]) in all { let n: Vec<u32> = s.find(&[id])?.into_iter().map(|x| x.1).collect(); if n.is_empty() { continue } if !on.is_empty() { s.flag(&n, &format!("+FLAGS.SILENT ({})", on.join(" ")))? } if !off.is_empty() { s.flag(&n, &format!("-FLAGS.SILENT ({})", off.join(" ")))? } }
                    Ok(())
                })?;
                Value::Undefined
            }
            "получитьфлагисообщений" | "getmessagesflags" => {
                let ids = self.mail_ids(Some(need(a, 0)?))?.unwrap_or_default();
                let v = self.mail_with(b, |s| {
                    if !s.imap { return Err(ONLY.into()) }
                    let found = s.find(&ids)?;
                    let mut n: Vec<u32> = found.iter().map(|x| x.1).collect();
                    n.sort_unstable(); n.dedup();
                    let got = s.fetch(&n, "UID FLAGS", 0)?;
                    Ok(found.into_iter().filter_map(|(id, n)| got.iter().find(|g| g.id == n.to_string()).map(|g| (id, g.flags.clone().unwrap_or_default()))).collect::<Vec<_>>())
                })?;
                let mut out = MapObj::default();
                for (id, f) in v { map_put(&mut out, Value::str(&id), bag("ФлагиИнтернетПочтовогоСообщения", FLAGS.iter().map(|(n, w)| (*n, Value::Bool(f.iter().any(|f| f.eq_ignore_ascii_case(w))))).collect())) }
                Value::obj(Obj::Map(RefCell::new(out)))
            }
            _ => return Ok(None),
        }))
    }
}
/// A filter in the words of IMAP.
fn asked(s: &[Sift]) -> R<Vec<Arg>> {
    if s.is_empty() { return Ok(vec![Arg::Raw(" ALL".into())]) }
    let mut o = vec![];
    for x in s {
        match x.kind {
            K::Flag(no) => o.push(Arg::Raw(format!(" {}", if x.yes { x.key } else { no }))),
            K::Day => { let (y, m, d, ..) = value::split_date(x.day); o.push(Arg::Raw(format!(" {} {d}-{}-{y:04}", x.key, ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m as usize - 1]))) }
            K::Text => { o.push(Arg::Raw(format!(" {} ", x.key))); o.push(astring(&x.text)?) }
        }
    }
    Ok(o)
}
/// The same filter where the server has none: POP3.
fn fits(s: &[Sift], l: &Letter) -> R<bool> {
    for x in s {
        let ok = match (x.kind, x.key) {
            (K::Day, "SENTSINCE" | "SENTBEFORE" | "SENTON") => sent(l).is_some_and(|(t, _)| { let d = t - t.rem_euclid(value::DAY); match x.key { "SENTSINCE" => d >= x.day, "SENTBEFORE" => d < x.day, _ => d == x.day } }),
            (K::Text, "SUBJECT" | "FROM" | "TO" | "CC" | "BCC" | "HEADER Message-ID") => words(l.get(x.key.rsplit(' ').next().unwrap_or(""))).to_lowercase().contains(&x.text.to_lowercase()),
            _ => return Err(format!("отбор писем {}: {ONLY}", x.key)),
        };
        if !ok { return Ok(false) }
    }
    Ok(true)
}
impl Inbox {
    /// Numbers of letters by ids; those that are not there are left out. In IMAP it may be the `Message-ID` too: that is how a letter just put there is known.
    fn find(&mut self, ids: &[String]) -> R<Vec<(String, u32)>> {
        let mut out = vec![];
        if !self.imap { let l = self.numbers()?; let by: std::collections::HashMap<&str, u32> = l.iter().map(|x| (&*x.1, x.0)).collect(); return Ok(ids.iter().filter_map(|i| Some((i.clone(), *by.get(&**i)?))).collect()) }
        for i in ids {
            if i.is_empty() { continue }
            if i.bytes().all(|b| b.is_ascii_digit()) { if let Some(n) = i.parse::<u32>().ok().filter(|n| *n > 0) { out.push((i.clone(), n)) } continue }
            self.choose()?;
            self.simple("NOOP", "NOOP")?;
            let q = vec![Arg::Raw(" HEADER Message-ID ".into()), astring(i)?];
            out.extend(self.search(q)?.into_iter().map(|n| (i.clone(), n)));
        }
        Ok(out)
    }
    fn heads(&mut self, sift: &[Sift]) -> R<Vec<(Got, Letter)>> {
        if self.imap {
            let n = self.search(asked(sift)?)?;
            return Ok(self.fetch(&n, "UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER]", TALK)?.into_iter().filter_map(|mut g| { let l = Letter::new(g.body.take()?); Some((g, l)) }).collect())
        }
        // what cannot be asked is said even of an empty box
        for x in sift { fits(std::slice::from_ref(x), &Letter::default())?; }
        let sizes: std::collections::HashMap<u32, String> = self.pairs("LIST")??.into_iter().collect();
        let (mut out, mut all) = (vec![], 0);
        for (n, id) in self.numbers()? {
            let b = match self.many(&format!("TOP {n} 0"), TALK)? { Ok(b) => b, Err(_) => self.many(&format!("RETR {n}"), LETTER + TALK)?.map_err(|x| format!("чтение писем: {x}"))? };
            all += b.len() as u64;
            if all > HEADS { return Err(MUCH.into()) }
            let l = Letter::new(b);
            if fits(sift, &l)? { out.push((Got { id, size: sizes.get(&n).and_then(|s| s.parse().ok()).unwrap_or(0), ..Default::default() }, l)) }
        }
        Ok(out)
    }
    /// Whole letters with their numbers, in the order they were asked for. `None`: all.
    fn letters(&mut self, ids: Option<&[String]>) -> R<Vec<(u32, Got, Letter)>> {
        let mut out = vec![];
        let mut all = 0;
        let mut add = |n: u32, mut g: Got, b: Vec<u8>| { all += b.len() as u64; if all > TOGETHER { return Err(MUCH.to_string()) } if g.size == 0 { g.size = b.len() as u64 } out.push((n, g, Letter::new(b))); Ok(()) };
        let big = |id: &str, n: u64| if n > LETTER { Err(format!("письмо {id} больше {} МБ", LETTER >> 20)) } else { Ok(()) };
        if self.imap {
            let n: Vec<u32> = match ids { Some(i) => self.find(i)?.into_iter().map(|x| x.1).collect(), None => self.search(asked(&[])?)? };
            let mut line = n.clone();
            line.sort_unstable(); line.dedup();
            let there: std::collections::HashMap<u32, u64> = self.fetch(&line, "UID RFC822.SIZE", 0)?.into_iter().filter_map(|g| Some((g.id.parse().ok()?, g.size))).collect();
            // before anything is read: a letter that is too big would break the connection
            for k in &n { if let Some(s) = there.get(k) { big(&k.to_string(), *s)? } }
            for k in n.into_iter().filter(|k| there.contains_key(k)) { for mut g in self.fetch(&[k], "UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[]", LETTER)? { if let Some(b) = g.body.take() { add(k, g, b)? } } }
        } else {
            let sizes = self.pairs("LIST")??;
            let by: std::collections::HashMap<u32, u64> = sizes.iter().filter_map(|x| Some((x.0, x.1.parse().ok()?))).collect();
            // an old server may have no ids; all letters can be read without them
            let n: Vec<(String, u32)> = match ids { Some(i) => self.find(i)?, None => match self.numbers() { Ok(v) => v.into_iter().map(|x| (x.1, x.0)).collect(), Err(x) if self.dead => return Err(x), Err(_) => sizes.iter().map(|x| (String::new(), x.0)).collect() } };
            for (id, k) in &n { big(if id.is_empty() { "без идентификатора" } else { id }, by.get(k).copied().unwrap_or(0))? }
            for (id, k) in n { let b = self.many(&format!("RETR {k}"), LETTER + (LETTER >> 3))?.map_err(|x| format!("чтение писем: {x}"))?; add(k, Got { id, size: by.get(&k).copied().unwrap_or(0), ..Default::default() }, b)? }
        }
        Ok(out)
    }
    /// Deletes these letters and no others.
    fn remove(&mut self, n: &[u32]) -> R<()> {
        if n.is_empty() { return Ok(()) }
        if !self.imap { return self.drop_pop(n) }
        self.flag(n, "+FLAGS.SILENT (\\Deleted)")?;
        if self.has("UIDPLUS") { for p in n.chunks(BY) { self.simple("удаление писем", &format!("UID EXPUNGE {}", set(p)))? } return Ok(()) }
        // EXPUNGE takes all that are marked: if somebody has marked others, ours stay marked too
        if self.search(vec![Arg::Raw(" DELETED".into())])?.iter().all(|x| n.binary_search(x).is_ok()) { self.simple("удаление писем", "EXPUNGE")? }
        Ok(())
    }
}
const MUCH: &str = "писем слишком много для одного чтения: читайте их частями, по идентификаторам";
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_of_imap() {
        for (t, s) in [("INBOX", "INBOX"), ("Отправленные", "&BB4EQgQ,BEAEMAQyBDsENQQ9BD0ESwQ1-"), ("A&B/Ю", "A&-B/&BC4-"), ("a\r\nx", "a&AA0ACg-x")] { assert_eq!(seven(t), s); if !t.contains('\r') { assert_eq!(unseven(s), t) } }
        for t in ["&", "&-&", "&A", "&!!-", "&BB4EQg"] { unseven(t); }
        assert_eq!(set(&[1, 2, 3, 7, 9, 10, u32::MAX]), "1:3,7,9:10,4294967295");
        assert!(matches!(astring("a\"b\\").unwrap(), Arg::Raw(t) if t == "\"a\\\"b\\\\\"") && matches!(astring("a\r\nb").unwrap(), Arg::Lit(b) if b == b"a\r\nb") && astring("\0").is_err());
        let g = fetched(b"* 5 FETCH (UID 7 FLAGS (\\Seen $x) INTERNALDATE \"17-Jul-1996 02:44:25 -0700\" RFC822.SIZE 3 BODY[] \0)", vec![b"abc".to_vec()]).unwrap().unwrap();
        assert_eq!((&*g.id, g.flags.unwrap(), &*g.came, g.size, g.body.unwrap()), ("7", vec!["\\seen".to_string(), "$x".into()], "17-Jul-1996 02:44:25 -0700", 3, b"abc".to_vec()));
        for t in ["* 5 FETCH", "* 5 FETCH (", "* 5 FETCH (UID", "* 5 FETCH ((((((((((((((((((((((((((((((", "* 5 FETCH (\"", "* 5 FETCH (BODY[] \"\\"] { assert!(!matches!(fetched(t.as_bytes(), vec![]), Ok(Some(_))), "{t}") }
        // without TLS a password leaves this computer only when the profile lets it
        assert_eq!([open_way(true, false, true), open_way(false, true, true), open_way(false, false, true), open_way(false, false, false)], [true, true, false, true]);
    }
}
