//! `Задача.Имя.ЗадачиПоИсполнителю([Исполнитель], [Условие])`: tasks that are addressed to somebody. It becomes a nested query before the text is translated.
//! A task is his when it names him, or when it names nobody and its other addressing attributes are those of one of his records in the register of addressing.
use super::{ru, Item, Q, R, Src, Tbl, Union, P};
use crate::interp::Interp;
use crate::lexer::lex;
use crate::meta::{child, Kind, MetaObj};

const WHO: &str = "ИсполнительЗадач__";
pub(super) fn add(who: &Interp, items: &mut [Item]) -> R<()> { for i in items { if let Item::Select(u) = i { union(who, u)? } } Ok(()) }
fn union(who: &Interp, u: &mut Union) -> R<()> { for f in u.parts.iter_mut().flat_map(|p| &mut p.1.from) { source(who, f)? } Ok(()) }
fn source(who: &Interp, f: &mut Src) -> R<()> {
    let (p, a) = match &mut f.t { Tbl::Sub(u) => return union(who, u), Tbl::Named(p, a) => (p, a) };
    if p.len() != 3 || ru(&p[2].low) != "задачипоисполнителю" || Kind::by_word(ru(&p[0].low)) != Some(Kind::Task) { return Ok(()) }
    let m = &who.cfg.objects[who.cfg.find(Kind::Task, &p[1].low).ok_or_else(|| format!("Запрос: таблица «Задача.{}» не найдена", p[1].name))?];
    let (text, param) = text(who, m)?;
    let him = match a.first_mut().and_then(Option::take) {
        Some(q) => q,
        None => Q::Const(who.freely(|| who.session_get(&param.ok_or_else(|| format!("Запрос: у задачи «{}» не задан текущий исполнитель", m.name))?.to_lowercase())).map_err(|x| x.to_string())?),
    };
    let mut u = P { t: lex(&text, true)?, i: 0 }.union()?;
    if let Some(q) = &mut u.parts[0].1.filter { put(q, &him) }
    if let Some(q) = a.get_mut(1).and_then(Option::take) { let s = &mut u.parts[0].1; s.filter = Some(match s.filter.take() { Some(w) => Q::Bin("AND", w.into(), q.into()), None => q }) }
    f.t = Tbl::Sub(Box::new(u));
    Ok(())
}
/// Puts the performer in place of the parameter.
fn put(q: &mut Q, him: &Q) {
    match q {
        Q::Param(p) if &*p.name == WHO => *q = him.clone(),
        Q::Bin(_, a, b) => { put(a, him); put(b, him) }
        Q::In(_, _, Some(u)) => if let Some(q) = &mut u.parts[0].1.filter { put(q, him) },
        _ => {}
    }
}
/// The query, and the session parameter that holds the current performer.
fn text(who: &Interp, m: &MetaObj) -> R<(String, Option<String>)> {
    let t = crate::meta::read(&m.dir.with_extension("xml"))?;
    let d = roxmltree::Document::parse(&t).map_err(|x| format!("{}: {x}", m.name))?;
    let o = d.root_element().children().find(|n| n.is_element()).ok_or("нет описания задачи")?;
    let prop = |n: roxmltree::Node, name: &str| child(n, "Properties").and_then(|p| child(p, name)).and_then(|c| c.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let last = |t: String| t.rsplit('.').next().unwrap_or("").to_string();
    let main = prop(o, "MainAddressingAttribute").map(last).ok_or_else(|| format!("Запрос: у задачи «{}» нет основного реквизита адресации", m.name))?;
    let mut w = format!("Т.{main} = &{WHO}");
    // the attributes of addressing and the dimensions they go with
    let all: Vec<(String, String)> = child(o, "ChildObjects").iter().flat_map(|c| c.children()).filter(|n| n.has_tag_name((n.tag_name().namespace().unwrap_or(""), "AddressingAttribute"))).filter_map(|n| Some((prop(n, "Name")?, last(prop(n, "AddressingDimension")?)))).collect();
    if let (Some(reg), Some((_, him))) = (prop(o, "Addressing").map(last), all.iter().find(|a| a.0 == main)) {
        let rest: Vec<_> = all.iter().filter(|a| a.0 != main).collect();
        let ty = m.fields.iter().find(|f| f.name == main).map(|f| f.ty.clone()).unwrap_or_default();
        let mut none: Vec<String> = ty.refs.iter().map(|r| { let r = &who.cfg.objects[*r]; format!("Т.{main} = ЗНАЧЕНИЕ({}.{}.ПустаяСсылка)", r.kind.ru(), r.name) }).collect();
        if ty.count() != 1 { none.push(format!("Т.{main} = НЕОПРЕДЕЛЕНО")) }
        if !rest.is_empty() {
            let (a, b): (Vec<String>, Vec<String>) = rest.iter().map(|x| (format!("Т.{}", x.0), format!("А.{}", x.1))).unzip();
            w += &format!(" ИЛИ ({}) И ({}) В (ВЫБРАТЬ {} ИЗ РегистрСведений.{reg} КАК А ГДЕ А.{him} = &{WHO})", none.join(" ИЛИ "), a.join(", "), b.join(", "));
        }
    }
    Ok((format!("ВЫБРАТЬ Т.* ИЗ Задача.{} КАК Т ГДЕ ({w})", m.name), prop(o, "CurrentPerformer").map(last)))
}
