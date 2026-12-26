//! `ФорматированныйДокумент`: paragraphs of texts, pictures and breaks. It reads and writes HTML, a plain text and a formatted string.
//! A bookmark is a place inside of an element, so it stays where it was when texts before it change.
use crate::dom::{Kind, Tree};
use crate::extra::{made, of, of_obj, value, Extra, List};
use crate::interp::{struct_put, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::picture::Image;
use crate::sheet::{color, color_value, font_value, Font};
use crate::value::Value;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How a text looks; what is not set is as the window has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look { pub bold: bool, pub italic: bool, pub under: bool, pub strike: bool, pub fore: Option<[u8; 3]>, pub back: Option<[u8; 3]>, /** In points, 0: the usual one. */ pub size: f32, pub face: String, pub link: String }
#[derive(Clone, Copy, PartialEq)]
enum What { Text, Picture, Break }
struct Piece { what: What, text: RefCell<String>, look: RefCell<Look>, image: RefCell<Option<Rc<Image>>>, /** What HTML calls the picture. */ name: RefCell<String> }
#[derive(Default)]
struct Para { pieces: RefCell<Vec<Rc<Obj>>>, /** 0 usual, 1 with marks, 2 with numbers. */ list: Cell<u8>, /** 0 left, 1 in the middle, 2 right, 3 by the width. */ side: Cell<u8>, /** How deep the list is. */ deep: Cell<u8> }
#[derive(Default)]
struct Doc { paras: RefCell<Vec<Rc<Obj>>> }
/// `None`: the end of the document.
struct Mark(RefCell<Option<(Rc<Obj>, usize)>>);
const DEEP: usize = 100;
const ALIGN: [&str; 4] = ["Лево", "Центр", "Право", "ПоШирине"];
const LISTS: [&str; 3] = ["Обычный", "МаркированныйСписок", "НумерованныйСписок"];

fn new_piece(what: What, text: &str, look: &Look) -> Rc<Obj> { made(Piece { what, text: RefCell::new(text.into()), look: RefCell::new(look.clone()), image: RefCell::default(), name: RefCell::default() }) }
fn piece(o: &Rc<Obj>) -> &Piece { of_obj(o).expect("a piece") }
fn para(o: &Rc<Obj>) -> &Para { of_obj(o).expect("a paragraph") }
impl Piece {
    /// How many places it takes.
    fn len(&self) -> usize { if self.what == What::Text { self.text.borrow().chars().count() } else { 1 } }
    fn plain(&self) -> String { match self.what { What::Text => self.text.borrow().clone(), What::Break => "\n".into(), What::Picture => String::new() } }
}
impl Extra for Piece {
    fn kind(&self) -> &'static str { match self.what { What::Text => "ТекстФорматированногоДокумента", What::Picture => "КартинкаФорматированногоДокумента", What::Break => "ПереводСтрокиФорматированногоДокумента" } }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let l = self.look.borrow();
        let color = |c: Option<[u8; 3]>| c.map_or(Value::Sys("Цвет".into(), "".into()), color_value);
        Ok(Some(match low {
            "текст" | "text" => Value::str(&self.plain()),
            "шрифт" | "font" => font_value(&Font { name: if l.face.is_empty() { "Arial".into() } else { l.face.clone() }, size: if l.size > 0.0 { l.size } else { 10.0 }, bold: l.bold, italic: l.italic, under: l.under, strike: l.strike }),
            "цветтекста" | "textcolor" => color(l.fore), "цветфона" | "backcolor" => color(l.back), "навигационнаяссылка" | "url" => Value::str(&l.link),
            "картинка" | "picture" if self.what == What::Picture => Value::obj(Obj::Picture(self.image.borrow().clone())),
            _ => return Ok(None),
        }))
    }
    fn set(&self, i: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        let mut l = self.look.borrow_mut();
        let paint = |v: &Value| if let Value::Sys(_, c) = v { color(&i.cfg, c) } else { None };
        match low {
            "текст" | "text" if self.what == What::Text => *self.text.borrow_mut() = i.text(v)?,
            "шрифт" | "font" => if let Some(f) = if let Value::Sys(_, f) = v { crate::sheet::font_of(f) } else { None } { *l = Look { bold: f.bold, italic: f.italic, under: f.under, strike: f.strike, size: f.size, face: f.name, ..l.clone() } },
            "цветтекста" | "textcolor" => l.fore = paint(v), "цветфона" | "backcolor" => l.back = paint(v),
            "навигационнаяссылка" | "url" => l.link = i.text(v)?,
            "картинка" | "picture" if self.what == What::Picture => *self.image.borrow_mut() = picture(v),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
fn picture(v: &Value) -> Option<Rc<Image>> { match v { Value::Obj(o) => match &**o { Obj::Picture(p) => p.clone(), Obj::Bytes(b) => Image::new(b.to_vec()).ok().map(Rc::new), _ => None }, _ => None } }
impl Extra for Para {
    fn kind(&self) -> &'static str { "ПараграфФорматированногоДокумента" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "элементы" | "items" => value(List("ЭлементыФорматированногоДокумента", self.pieces.borrow().iter().map(|p| Value::Obj(p.clone())).collect())),
            "текст" | "text" => Value::str(&self.pieces.borrow().iter().map(|p| piece(p).plain()).collect::<String>()),
            "типпараграфа" | "paragraphtype" => Value::Sys("ТипПараграфа".into(), LISTS[self.list.get() as usize].into()),
            "горизонтальноеположение" | "horizontalalign" => Value::Sys("ГоризонтальноеПоложение".into(), ALIGN[self.side.get() as usize].into()),
            _ => return Ok(None),
        }))
    }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> {
        let at = |all: &[&str]| if let Value::Sys(_, n) = v { all.iter().position(|x| *x == &**n).unwrap_or(0) as u8 } else { 0 };
        match low { "типпараграфа" | "paragraphtype" => self.list.set(at(&LISTS)), "горизонтальноеположение" | "horizontalalign" => self.side.set(at(&ALIGN)), _ => return Ok(false) }
        Ok(true)
    }
}
impl Extra for Mark { fn kind(&self) -> &'static str { "ЗакладкаФорматированногоДокумента" } fn any(&self) -> &dyn Any { self } }
impl Doc {
    /// Every piece: its paragraph, its number there, where it begins.
    fn flat(&self) -> Vec<(usize, usize, Rc<Obj>, usize)> {
        let (mut out, mut at) = (vec![], 0);
        for (p, o) in self.paras.borrow().iter().enumerate() { if p > 0 { at += 1 } for (k, x) in para(o).pieces.borrow().iter().enumerate() { out.push((p, k, x.clone(), at)); at += piece(x).len() } }
        out
    }
    fn size(&self) -> usize { self.paras.borrow().iter().enumerate().map(|(k, p)| usize::from(k > 0) + para(p).pieces.borrow().iter().map(|x| piece(x).len()).sum::<usize>()).sum() }
    /// One sign for each place: what is found in it is found in the document.
    fn signs(&self) -> Vec<char> {
        let mut out = vec![];
        for (k, p) in self.paras.borrow().iter().enumerate() { if k > 0 { out.push('\n') } for x in para(p).pieces.borrow().iter() { match piece(x).what { What::Text => out.extend(piece(x).text.borrow().chars()), What::Break => out.push('\n'), What::Picture => out.push('\u{fffc}') } } }
        out
    }
    fn plain(&self, from: usize, to: usize) -> String { self.signs().into_iter().take(to).skip(from).filter(|c| *c != '\u{fffc}').collect() }
    fn place(&self, v: Option<&Value>, other: usize) -> usize {
        let Some(m) = v.and_then(of::<Mark>) else { return other };
        match &*m.0.borrow() { None => self.size(), Some((o, n)) => self.flat().iter().find(|f| Rc::ptr_eq(&f.2, o)).map_or(self.size(), |f| f.3 + (*n).min(piece(o).len())) }
    }
    /// The bookmark of a place; between two pieces it belongs to the one after, `back`: to the one before.
    fn spot(&self, at: usize, back: bool) -> Option<(Rc<Obj>, usize)> {
        let f = self.flat();
        let mut inside = f.iter().filter(|f| f.3 <= at && at <= f.3 + piece(&f.2).len());
        (if back { inside.next() } else { inside.next_back() }).map(|f| (f.2.clone(), at - f.3))
    }
    /// Makes a border between pieces at a place.
    fn split(&self, at: usize) {
        for (p, k, x, from) in self.flat() {
            let n = piece(&x).len();
            if piece(&x).what != What::Text || at <= from || at >= from + n { continue }
            let t = piece(&x).text.borrow().clone();
            let cut = t.char_indices().nth(at - from).map_or(t.len(), |c| c.0);
            *piece(&x).text.borrow_mut() = t[..cut].into();
            para(&self.paras.borrow()[p]).pieces.borrow_mut().insert(k + 1, new_piece(What::Text, &t[cut..], &piece(&x).look.borrow()));
            return;
        }
    }
    fn between(&self, from: usize, to: usize) -> Vec<Rc<Obj>> { self.flat().into_iter().filter(|f| f.3 >= from && f.3 + piece(&f.2).len() <= to && piece(&f.2).len() > 0).map(|f| f.2).collect() }
    fn cut(&self, from: usize, to: usize) {
        if from >= to { return }
        self.split(from);
        self.split(to);
        let gone = self.between(from, to);
        // paragraphs whose ends are cut become one
        let (mut at, mut first, mut last) = (0, None, 0);
        for (k, p) in self.paras.borrow().iter().enumerate() {
            let n = para(p).pieces.borrow().iter().map(|x| piece(x).len()).sum::<usize>();
            if from >= at && from <= at + n && first.is_none() { first = Some(k) }
            if to >= at && to <= at + n { last = k }
            at += n + 1;
        }
        let mut all = self.paras.borrow_mut();
        for p in all.iter() { para(p).pieces.borrow_mut().retain(|x| !gone.iter().any(|g| Rc::ptr_eq(g, x))) }
        let Some(first) = first.filter(|f| *f < last) else { return };
        let rest: Vec<Rc<Obj>> = all.drain(first + 1..=last).collect();
        for p in rest { let more = para(&p).pieces.take(); para(&all[first]).pieces.borrow_mut().extend(more) }
    }
    /// Puts a piece at a place; `None`: at the end.
    fn put(&self, at: Option<usize>, x: Rc<Obj>) {
        if self.paras.borrow().is_empty() { self.paras.borrow_mut().push(made(Para::default())) }
        let at = at.filter(|a| *a < self.size());
        let Some(at) = at else { if let Some(p) = self.paras.borrow().last() { para(p).pieces.borrow_mut().push(x) } return };
        self.split(at);
        let mut from = 0;
        for p in self.paras.borrow().iter() {
            let mut v = para(p).pieces.borrow_mut();
            for k in 0..=v.len() { if from == at { v.insert(k, x); return } if let Some(y) = v.get(k) { from += piece(y).len() } }
            from += 1;
        }
    }
    fn lines(&self, t: &str) { self.paras.replace(vec![]); for l in t.split('\n') { let p = Para::default(); if !l.is_empty() { p.pieces.borrow_mut().push(new_piece(What::Text, l, &Look::default())) } self.paras.borrow_mut().push(made(p)) } }

    // ---- HTML
    pub(crate) fn of_html(text: &str, pictures: &dyn Fn(&str) -> Option<Rc<Image>>) -> Result<Doc, String> {
        let t = crate::html::parse(text)?;
        let mut r = Reading { doc: Doc::default(), t: &t, pictures, keep: text.contains("pre-wrap"), open: false };
        if let Some(b) = crate::html::body(&t) { r.inside(b, &Look::default(), &Para::default(), 0) }
        for p in r.doc.paras.borrow().iter() { para(p).tidy(r.keep) }
        Ok(r.doc)
    }
    /// `name`: what a picture is called in the page.
    fn html(&self, name: &mut dyn FnMut(&Piece) -> String) -> String {
        let mut o = String::from("<html>\n<head>\n<meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" />\n<meta name=\"format-detection\" content=\"telephone=no\" />\n<style type=\"text/css\">\nbody{margin:0;padding:8px;}\np{line-height:1.15;margin:0;white-space:pre-wrap;}\nol,ul{margin-top:0;margin-bottom:0;}\nimg{border:none;}\nli>p{display:inline;}\n</style>\n</head>\n<body>\n");
        let mut open: Vec<u8> = vec![];
        let tag = |k: u8| if k == 1 { "ul" } else { "ol" };
        for p in self.paras.borrow().iter() {
            let p = para(p);
            let (kind, deep) = (p.list.get(), if p.list.get() == 0 { 0 } else { p.deep.get().max(1) as usize });
            while open.len() > deep || deep > 0 && open.len() == deep && open.last() != Some(&kind) { if let Some(k) = open.pop() { o += &format!("</{}>\n", tag(k)) } }
            while open.len() < deep { open.push(kind); o += &format!("<{}>\n", tag(kind)) }
            if kind > 0 { o += "<li>" }
            o += &match p.side.get() { 0 => "<p>".to_string(), n => format!("<p style=\"text-align:{};\">", ["left", "center", "right", "justify"][n as usize]) };
            let v = p.pieces.borrow();
            if v.iter().all(|x| piece(x).len() == 0) { o += "<br>" }
            for x in v.iter() {
                let x = piece(x);
                let l = x.look.borrow();
                let body = match x.what { What::Break => "<br>".into(), What::Text => escape(&x.text.borrow()), What::Picture => format!("<img src=\"{}\">", escape(&name(x))) };
                if body.is_empty() { continue }
                let mut s = String::new();
                let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
                if let Some(c) = l.fore { s += &format!("color:{};", hex(c)) }
                if let Some(c) = l.back { s += &format!("background-color:{};", hex(c)) }
                if !l.face.is_empty() { s += &format!("font-family:{};", l.face.replace([';', '"', '<', '>'], "")) }
                if l.size > 0.0 { s += &format!("font-size:{}pt;", l.size) }
                if l.bold { s += "font-weight:bold;" }
                if l.italic { s += "font-style:italic;" }
                if l.under || l.strike { s += &format!("text-decoration:{};", match (l.under, l.strike) { (true, true) => "underline line-through", (true, _) => "underline", _ => "line-through" }) }
                let body = if s.is_empty() || x.what != What::Text { body } else { format!("<span style=\"{}\">{body}</span>", escape(&s)) };
                o += &if l.link.is_empty() { body } else { format!("<a href=\"{}\">{body}</a>", escape(&l.link)) };
            }
            o += if kind > 0 { "</p></li>\n" } else { "</p>\n" };
        }
        while let Some(k) = open.pop() { o += &format!("</{}>\n", tag(k)) }
        o + "</body>\n</html>"
    }
    /// The page with the pictures inside of it: for a storage.
    fn whole(&self) -> String { self.html(&mut |p| p.image.borrow().as_ref().map_or_else(|| p.name.borrow().clone(), |i| i.data_url())) }
}
fn escape(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\u{a0}', "&nbsp;") }
impl Para {
    /// Neighbours that look alike become one; blanks at the ends go, unless they are kept.
    fn tidy(&self, keep: bool) {
        let mut v = self.pieces.borrow_mut();
        let mut out: Vec<Rc<Obj>> = vec![];
        for x in v.drain(..) {
            if let Some(l) = out.last() { let (a, b) = (piece(l), piece(&x)); if a.what == What::Text && b.what == What::Text && *a.look.borrow() == *b.look.borrow() { a.text.borrow_mut().push_str(&b.text.borrow()); continue } }
            out.push(x);
        }
        if !keep { if let Some(l) = out.last().map(piece).filter(|p| p.what == What::Text) { let t = l.text.borrow().trim_end_matches(' ').to_string(); *l.text.borrow_mut() = t } }
        // the break that holds an empty paragraph open, or stands at the end of a full one
        if out.last().is_some_and(|x| piece(x).what == What::Break) { out.pop(); }
        out.retain(|x| piece(x).len() > 0);
        *v = out;
    }
}
struct Reading<'a> { doc: Doc, t: &'a Rc<Tree>, pictures: &'a dyn Fn(&str) -> Option<Rc<Image>>, keep: bool, /** The last paragraph takes more. */ open: bool }
impl Reading<'_> {
    fn begin(&mut self, like: &Para) { self.doc.paras.borrow_mut().push(made(Para { list: like.list.clone(), side: like.side.clone(), deep: like.deep.clone(), ..Para::default() })); self.open = true }
    fn add(&mut self, x: Rc<Obj>, like: &Para) { if !self.open { self.begin(like) } if let Some(p) = self.doc.paras.borrow().last() { para(p).pieces.borrow_mut().push(x) } }
    fn inside(&mut self, k: usize, look: &Look, like: &Para, deep: usize) { if deep < DEEP { for x in self.t.kids(k) { self.one(x, look, like, deep + 1) } } }
    fn one(&mut self, k: usize, look: &Look, like: &Para, deep: usize) {
        let t = self.t;
        if matches!(t.kind(k), Kind::Text | Kind::Data) {
            let mut s = t.nodes.borrow()[k].value.clone();
            if !self.keep {
                let (a, z) = (s.starts_with(|c: char| c.is_ascii_whitespace()), s.ends_with(|c: char| c.is_ascii_whitespace()));
                s = s.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
                let begun = self.open && self.doc.paras.borrow().last().is_some_and(|p| para(p).pieces.borrow().last().is_some_and(|x| { let x = piece(x); match x.what { What::Text => !x.text.borrow().ends_with(' '), What::Picture => true, What::Break => false } }));
                if s.is_empty() { if begun { s = " ".into() } } else { if a && begun { s.insert(0, ' ') } if z { s.push(' ') } }
            } else if !self.open && s.trim().is_empty() { return }
            if s.is_empty() { return }
            for (n, line) in s.split('\n').enumerate() { if n > 0 { self.add(new_piece(What::Break, "", look), like) } if !line.is_empty() { self.add(new_piece(What::Text, line, look), like) } }
            return;
        }
        if t.kind(k) != Kind::Element { return }
        let (name, attr) = (t.local(k).to_lowercase(), |n: &str| t.attr_text(k, n));
        let mut l = look.clone();
        let p = Para { list: like.list.clone(), side: like.side.clone(), deep: like.deep.clone(), ..Para::default() };
        match name.as_str() {
            "script" | "style" | "head" | "title" | "template" => return,
            "br" => return self.add(new_piece(What::Break, "", look), like),
            "img" => {
                let src = attr("src").unwrap_or_default();
                let x = new_piece(What::Picture, "", look);
                *piece(&x).image.borrow_mut() = match src.split_once(";base64,") { Some((h, b)) if h.starts_with("data:") => crate::picture::unbase64(b).ok().and_then(|b| Image::new(b).ok()).map(Rc::new), _ => (self.pictures)(&src) };
                if !src.starts_with("data:") { *piece(&x).name.borrow_mut() = src }
                return self.add(x, like);
            }
            "b" | "strong" | "th" => l.bold = true, "i" | "em" | "cite" => l.italic = true, "u" | "ins" => l.under = true, "s" | "strike" | "del" => l.strike = true,
            "a" => l.link = attr("href").unwrap_or_default(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => { l.bold = true; l.size = [24.0, 18.0, 14.0, 12.0, 10.0, 8.0][(name.as_bytes()[1] - b'1') as usize] }
            "font" => {
                if let Some(c) = attr("color").and_then(|c| paint(&c)) { l.fore = Some(c) }
                if let Some(f) = attr("face") { l.face = f }
                if let Some(n) = attr("size").and_then(|s| s.trim().parse::<usize>().ok()) { l.size = [8.0, 10.0, 12.0, 14.0, 18.0, 24.0, 36.0][n.clamp(1, 7) - 1] }
            }
            "center" => p.side.set(1),
            "ul" | "ol" => { p.list.set(if name == "ul" { 1 } else { 2 }); p.deep.set(like.deep.get().saturating_add(1)) }
            _ => {}
        }
        let side = |s: &str| match s { "center" => 1, "right" | "end" => 2, "justify" => 3, _ => 0 };
        if let Some(a) = attr("align") { p.side.set(side(&a.to_lowercase())) }
        for (n, v) in attr("style").unwrap_or_default().split(';').filter_map(|x| x.split_once(':')) {
            let v = v.trim();
            match n.trim().to_lowercase().as_str() {
                "color" => l.fore = paint(v).or(l.fore), "background-color" | "background" => l.back = paint(v).or(l.back),
                "font-weight" => l.bold = v.eq_ignore_ascii_case("bold") || v.eq_ignore_ascii_case("bolder") || v.parse::<u32>().is_ok_and(|n| n >= 600), "font-style" => l.italic = v.eq_ignore_ascii_case("italic") || v.eq_ignore_ascii_case("oblique"),
                "text-decoration" | "text-decoration-line" => { l.under = v.contains("underline"); l.strike = v.contains("line-through") }
                "font-family" => l.face = v.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']).into(),
                "font-size" => { let (n, u) = v.split_at(v.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(v.len())); if let Ok(n) = n.parse::<f32>() { match u.trim() { "pt" => l.size = n, "px" => l.size = n * 0.75, "em" | "rem" => l.size = (if look.size > 0.0 { look.size } else { 10.0 }) * n, _ => {} } } }
                "text-align" => p.side.set(side(&v.to_lowercase())),
                _ => {}
            }
        }
        let block = matches!(name.as_str(), "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "ul" | "ol" | "tr" | "table" | "tbody" | "thead" | "blockquote" | "pre" | "center" | "hr" | "article" | "section" | "header" | "footer" | "address" | "dl" | "dt" | "dd");
        if matches!(name.as_str(), "td" | "th") && self.open && t.up(k).is_some_and(|u| t.kids(u).into_iter().take_while(|x| *x != k).any(|x| t.kind(x) == Kind::Element)) { self.add(new_piece(What::Text, "\t", look), like) }
        // a paragraph inside of an item of a list is that item
        let full = self.doc.paras.borrow().last().is_some_and(|p| !para(p).pieces.borrow().is_empty());
        if block && (full || !(name == "p" && like.list.get() > 0)) { self.open = false }
        if matches!(name.as_str(), "p" | "li" | "tr") && !self.open { self.begin(&p) }
        self.inside(k, &l, &p, deep);
        if block && name != "li" && !(name == "p" && like.list.get() > 0) || name == "li" { self.open = false }
    }
}
fn paint(t: &str) -> Option<[u8; 3]> {
    let t = t.trim().to_lowercase();
    if let Some(h) = t.strip_prefix('#') {
        let n = u32::from_str_radix(h, 16).ok()?;
        return match h.len() { 6 => Some([(n >> 16) as u8, (n >> 8) as u8, n as u8]), 3 => Some([(n >> 8 & 15) as u8 * 17, (n >> 4 & 15) as u8 * 17, (n & 15) as u8 * 17]), _ => None };
    }
    if let Some(r) = t.strip_prefix("rgb(").or_else(|| t.strip_prefix("rgba(")) { let mut n = r.trim_end_matches(')').split([',', ' ']).filter(|x| !x.is_empty()).map(|x| x.trim().parse::<f32>().ok().map(|x| x.clamp(0.0, 255.0) as u8)); return Some([n.next()??, n.next()??, n.next()??]) }
    Some(match t.as_str() {
        "black" => [0, 0, 0], "white" => [255, 255, 255], "red" => [255, 0, 0], "green" => [0, 128, 0], "blue" => [0, 0, 255], "yellow" => [255, 255, 0], "gray" | "grey" => [128, 128, 128], "silver" => [192, 192, 192], "maroon" => [128, 0, 0], "navy" => [0, 0, 128],
        "purple" => [128, 0, 128], "teal" => [0, 128, 128], "olive" => [128, 128, 0], "lime" => [0, 255, 0], "aqua" | "cyan" => [0, 255, 255], "fuchsia" | "magenta" => [255, 0, 255], "orange" => [255, 165, 0], "brown" => [165, 42, 42], "darkred" => [139, 0, 0], "darkblue" => [0, 0, 139], "darkgreen" => [0, 100, 0],
        _ => return None,
    })
}
impl Extra for Doc {
    fn kind(&self) -> &'static str { "ФорматированныйДокумент" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(matches!(low, "элементы" | "items").then(|| value(List("ЭлементыФорматированногоДокумента", self.paras.borrow().iter().map(|p| Value::Obj(p.clone())).collect())))) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let mark = |x: Option<(Rc<Obj>, usize)>| value(Mark(RefCell::new(x)));
        let array = |v: Vec<Rc<Obj>>| Value::obj(Obj::Array(RefCell::new(v.into_iter().map(Value::Obj).collect())));
        let ends = |a: &[Value], n: usize| (self.place(given(a, n), 0), self.place(given(a, n + 1), self.size()));
        Ok(Some(match low {
            "установитьhtml" | "sethtml" => {
                let t = i.text(need(a, 0)?)?;
                let all = given(a, 1).cloned();
                let find = |n: &str| all.as_ref().and_then(|v| i.get(v, &n.to_lowercase()).ok().or_else(|| i.method(v, &crate::lexer::Sym::new("Получить"), &mut vec![Value::str(n)]).ok())).and_then(|v| picture(&v));
                *self.paras.borrow_mut() = Doc::of_html(&t, &find)?.paras.take();
                Value::Undefined
            }
            // both parameters are given back
            "получитьhtml" | "gethtml" => {
                let all = RefCell::new(vec![]);
                let mut n = 0;
                let mut bad = None;
                let t = self.html(&mut |p| {
                    let Some(img) = p.image.borrow().clone() else { return p.name.borrow().clone() };
                    n += 1;
                    let own = p.name.borrow().clone();
                    let name = if !own.is_empty() && own.chars().all(|c| c.is_alphanumeric() || c == '_') && !own.starts_with(|c: char| c.is_numeric()) { own } else { format!("_{n}") };
                    if let Err(x) = struct_put(&all, &name, Value::obj(Obj::Picture(Some(img)))) { bad = Some(x) }
                    name
                });
                if let Some(x) = bad { return Err(x) }
                if let Some(x) = a.get_mut(0) { *x = Value::str(&t) }
                if let Some(x) = a.get_mut(1) { *x = Value::obj(Obj::Struct(all)) }
                Value::Undefined
            }
            "получитьтекст" | "gettext" => { let (f, t) = ends(a, 0); Value::str(&self.plain(f, t)) }
            "установитьтекст" | "settext" => { self.lines(&i.text(need(a, 0)?)?.replace("\r\n", "\n")); Value::Undefined }
            // our formatted string is a text with marks of links, so only links go there and back
            "получитьформатированнуюстроку" | "getformattedstring" => {
                let mut o = String::new();
                for (k, p) in self.paras.borrow().iter().enumerate() { if k > 0 { o.push('\n') } for x in para(p).pieces.borrow().iter() { let l = &piece(x).look.borrow().link; let t = piece(x).plain(); o += &if l.is_empty() || t.is_empty() { t } else { format!("<link {l}>{t}</>") } } }
                Value::str(&o)
            }
            "установитьформатированнуюстроку" | "setformattedstring" => {
                self.paras.replace(vec![made(Para::default())]);
                for (t, l) in crate::links::parts(&i.text(need(a, 0)?)?) {
                    for (n, line) in t.split('\n').enumerate() { if n > 0 { self.paras.borrow_mut().push(made(Para::default())) } if !line.is_empty() { self.put(None, new_piece(What::Text, line, &Look { link: l.clone().unwrap_or_default(), ..Look::default() })) } }
                }
                Value::Undefined
            }
            "добавить" | "add" | "вставить" | "insert" => {
                let k = usize::from(matches!(low, "вставить" | "insert"));
                let at = (k == 1).then(|| self.place(given(a, 0), 0));
                let kind = match given(a, k + 1) { Some(Value::Sys(_, n)) => n.to_string(), _ => String::new() };
                let what = given(a, k).cloned().unwrap_or(Value::str(""));
                let x = match kind.as_str() {
                    "ПереводСтроки" => new_piece(What::Break, "", &Look::default()),
                    "Картинка" => { let x = new_piece(What::Picture, "", &Look::default()); *piece(&x).image.borrow_mut() = picture(&what); x }
                    _ if picture(&what).is_some() => { let x = new_piece(What::Picture, "", &Look::default()); *piece(&x).image.borrow_mut() = picture(&what); x }
                    _ => {
                        let t = i.text(&what)?.replace("\r\n", "\n");
                        // lines of a text are divided by breaks; the last piece is given back
                        let all: Vec<&str> = t.split('\n').collect();
                        let mut at = at;
                        for l in &all[..all.len() - 1] { for x in [new_piece(What::Text, l, &Look::default()), new_piece(What::Break, "", &Look::default())] { let n = piece(&x).len(); if n > 0 { self.put(at, x); at = at.map(|a| a + n) } } }
                        let x = new_piece(What::Text, all[all.len() - 1], &Look::default());
                        self.put(at, x.clone());
                        return Ok(Some(Value::Obj(x)));
                    }
                };
                self.put(at, x.clone());
                Value::Obj(x)
            }
            "удалить" | "delete" => { let (f, t) = ends(a, 0); if f == 0 && t == self.size() { self.paras.replace(vec![]); } else { self.cut(f, t) } Value::Undefined }
            "получитьзакладкуначала" | "getbeginbookmark" => mark(self.spot(0, false)),
            "получитьзакладкуконца" | "getendbookmark" => mark(None),
            "найтитекст" | "findtext" => {
                let what: Vec<char> = i.text(need(a, 0)?)?.chars().collect();
                let (from, to) = ends(a, 1);
                let s = self.signs();
                let to = to.min(s.len());
                if what.is_empty() || from + what.len() > to { return Ok(Some(Value::Undefined)) }
                match s[from..to].windows(what.len()).position(|w| *w == what[..]) {
                    None => Value::Undefined,
                    Some(n) => crate::builtins::props("ОбластьФорматированногоДокумента", vec![("ЗакладкаНачала", mark(self.spot(from + n, false))), ("ЗакладкаКонца", mark(self.spot(from + n + what.len(), true)))])?,
                }
            }
            // the elements begin and end where the bookmarks are, and the bookmarks go with them
            "сформироватьэлементы" | "generateitems" => {
                let (f, t) = ends(a, 0);
                self.split(f);
                self.split(t);
                for (n, at) in [(0, f), (1, t)] { if let Some(m) = given(a, n).and_then(of::<Mark>) { *m.0.borrow_mut() = self.spot(at, n == 1) } }
                array(self.between(f, t))
            }
            "получитьэлементы" | "getitems" => { let (f, t) = ends(a, 0); array(self.flat().into_iter().filter(|x| x.3 < t && x.3 + piece(&x.2).len() > f).map(|x| x.2).collect()) }
            "получитьпараграфы" | "getparagraphs" => { let (f, t) = ends(a, 0); let ps: std::collections::BTreeSet<usize> = self.flat().into_iter().filter(|x| x.3 <= t && x.3 + piece(&x.2).len() >= f).map(|x| x.0).collect(); array(ps.into_iter().map(|p| self.paras.borrow()[p].clone()).collect()) }
            _ => return Ok(None),
        }))
    }
}
/// `КонструкторФорматнойСтроки`: the window has no such dialog, it says so and nothing is chosen.
struct Maker { text: RefCell<Value>, types: RefCell<Value> }
impl Extra for Maker {
    fn kind(&self) -> &'static str { "КонструкторФорматнойСтроки" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> { Ok(match low { "текст" | "text" => Some(self.text.borrow().clone()), "доступныетипы" | "availabletypes" => Some(self.types.borrow().clone()), _ => None }) }
    fn set(&self, _: &Interp, _: &Rc<Obj>, low: &str, v: &Value) -> Res<bool> { match low { "текст" | "text" => *self.text.borrow_mut() = v.clone(), "доступныетипы" | "availabletypes" => *self.types.borrow_mut() = v.clone(), _ => return Ok(false) } Ok(true) }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let said = || i.say(crate::t!("Конструктор форматной строки пока недоступен: напишите формат словами").into(), None);
        Ok(Some(match low { "показать" | "show" => { said(); i.after(need(a, 0)?.clone(), Value::Undefined); Value::Undefined } "открытьмодально" | "domodal" => { said(); Value::Bool(false) } _ => return Ok(None) }))
    }
}
pub(crate) fn new(_: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(Some(match low {
        "форматированныйдокумент" | "formatteddocument" => value(Doc::default()),
        "конструкторформатнойстроки" | "formatstringwizard" => value(Maker { text: RefCell::new(given(a, 0).cloned().unwrap_or(Value::str(""))), types: RefCell::new(Value::Undefined) }),
        _ => return Ok(None),
    }))
}
/// The document as one text, for a storage and for another session; `None`: it is no such document.
pub(crate) fn pack(o: &Obj) -> Option<String> { of_obj::<Doc>(o).map(Doc::whole) }
pub(crate) fn unpack(t: &str) -> Rc<Obj> { made(Doc::of_html(t, &|_| None).unwrap_or_default()) }

// ---- for a window
/// A part of a line: a text or a picture.
pub struct Part { pub text: String, pub look: Look, pub image: Option<Rc<Image>> }
/// A paragraph: 0 left, 1 in the middle, 2 right, 3 by the width; the mark of a list; how deep it is.
pub struct Line { pub side: u8, pub mark: String, pub deep: u8, pub parts: Vec<Part> }
pub fn lines(v: &Value) -> Option<Vec<Line>> {
    let d = of::<Doc>(v)?;
    let mut n: Vec<u32> = vec![];
    let r = d.paras.borrow().iter().map(|p| {
        let p = para(p);
        n.resize(p.deep.get() as usize, 0);
        let mark = match p.list.get() { 0 => { n.clear(); String::new() } 1 => "•".into(), _ => { if n.is_empty() { n.push(0) } let k = n.len() - 1; n[k] += 1; format!("{}.", n[k]) } };
        Line { side: p.side.get(), mark, deep: p.deep.get(), parts: p.pieces.borrow().iter().map(|x| { let x = piece(x); Part { text: x.plain(), look: x.look.borrow().clone(), image: x.image.borrow().clone() } }).collect() }
    }).collect();
    Some(r)
}
/// The text when nothing in the document has a look of its own: then it may be typed over.
pub fn typed(v: &Value) -> Option<String> {
    let d = of::<Doc>(v)?;
    let usual = d.paras.borrow().iter().all(|p| para(p).list.get() == 0 && para(p).side.get() == 0 && para(p).pieces.borrow().iter().all(|x| piece(x).what != What::Picture && *piece(x).look.borrow() == Look::default()));
    usual.then(|| d.plain(0, usize::MAX))
}
pub fn is(v: &Value) -> bool { of::<Doc>(v).is_some() }
impl Interp {
    /// A person has typed another text into the field of a document.
    pub fn retype(&self, o: &Rc<Obj>, item: usize, t: &str) -> Res<()> {
        let f = crate::form::form(o);
        let p = f.items.borrow()[item].path.clone();
        let v = self.path_value(o, &p)?;
        if matches!(v, Value::Str(_) | Value::Undefined) { return self.enter(o, item, None, Value::str(t)) }
        if let Some(d) = of::<Doc>(&v) { d.lines(t); f.dirty.set(true) }
        if let Value::Obj(d) = &v { if let Obj::Text(d) = &**d { *d.borrow_mut() = t.into(); f.dirty.set(true) } }
        self.fire(o, item, "onchange", vec![Interp::item_value(o, item)]).map(|_| ())
    }
}
