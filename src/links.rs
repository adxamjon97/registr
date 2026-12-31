//! Navigation links: `e1cib/data/Справочник.Товары?ref=…`, `e1cib/list/Документ.Заказ`, `e1cib/app/Отчет.Продажи`, alone or after the name of a base, and links of the world outside.
use crate::form::{form, Ask};
use crate::interp::{Interp, Res};
use crate::meta::Kind;
use crate::objects::{Named, Obj};
use crate::value::Value;
use std::rc::Rc;

/// Where a link leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Goal { Thing(usize, [u8; 16]), /** A list, a report, a processor. */ Section(usize), /** A common form. */ Form(String), /** Something for the browser or the mail of the system. */ Web(String) }

/// The number in a link has its parts in the order of 1C: `11112222-3333-4444-5555-666677778888` is `55556666777788884444333311112222` there.
pub fn ref_text(id: &[u8; 16]) -> String { crate::value::hex(&[&id[8..], &id[6..8], &id[4..6], &id[..4]].concat()) }
fn ref_of(t: &str) -> Option<[u8; 16]> {
    if t.len() != 32 || !t.is_ascii() { return None }
    let mut r = [0; 16];
    for (k, x) in r.iter_mut().enumerate() { *x = u8::from_str_radix(&t[2 * k..2 * k + 2], 16).ok()? }
    Some(r)
}
fn turned(r: [u8; 16]) -> [u8; 16] { let mut id = [0; 16]; id[8..].copy_from_slice(&r[..8]); id[6..8].copy_from_slice(&r[8..10]); id[4..6].copy_from_slice(&r[10..12]); id[..4].copy_from_slice(&r[12..]); id }
/// A part of a title: its text and where it leads. `<link адрес>текст</>` of a formatted string; other marks are left out.
pub fn parts(t: &str) -> Vec<(String, Option<String>)> {
    let (mut out, mut url, mut rest): (Vec<(String, Option<String>)>, Vec<Option<String>>, &str) = (vec![], vec![], t);
    let put = |out: &mut Vec<(String, Option<String>)>, s: &str, u: Option<&Option<String>>| if !s.is_empty() { let u = u.cloned().flatten(); match out.last_mut() { Some(x) if x.1 == u => x.0.push_str(s), _ => out.push((s.into(), u)) } };
    while let Some(a) = rest.find('<') {
        let now = url.last().cloned();
        put(&mut out, &rest[..a], now.as_ref());
        let Some(b) = rest[a..].find('>').map(|b| a + b) else { put(&mut out, &rest[a..], now.as_ref()); return out };
        let mark = rest[a + 1..b].trim();
        match mark { "/" | "/>" => { url.pop(); } m if m.starts_with("link ") => url.push(Some(m[5..].trim().trim_matches('"').into())), m if ["b", "i", "u", "s", "color ", "bgcolor ", "font", "colorstyle ", "bgcolorstyle ", "fontsize ", "img "].iter().any(|x| m == x.trim() || x.len() > 1 && m.starts_with(x)) => if !m.starts_with("img") { url.push(now.flatten()) }, _ => put(&mut out, &rest[a..=b], now.as_ref()) }
        rest = &rest[b + 1..];
    }
    put(&mut out, rest, url.last());
    out
}

impl Interp {
    pub fn link_to(&self, m: usize, id: &[u8; 16], field: &str) -> String { let o = &self.cfg.objects[m]; format!("e1cib/data/{}.{}{}{field}?ref={}", o.kind.ru(), o.name, if field.is_empty() { "" } else { "." }, ref_text(id)) }
    pub fn link_to_list(&self, m: usize) -> String { let o = &self.cfg.objects[m]; format!("e1cib/{}/{}.{}", if matches!(o.kind, Kind::Report | Kind::Processor) { "app" } else { "list" }, o.word(), o.name) }
    /// The link of what a form shows: its object, else its list, else the form itself.
    pub fn form_link(&self, o: &Rc<Obj>) -> Option<String> {
        if let Ok(Value::Obj(v)) = self.main_value(o) { if let Obj::Data(d) = &*v { let k = self.cfg.objects[d.meta].kind; return if k.stored() { (!d.is_new.get()).then(|| self.link_to(d.meta, &d.id.get(), "")) } else { matches!(k, Kind::Report | Kind::Processor).then(|| self.link_to_list(d.meta)) } } }
        let f = form(o);
        match f.def.meta { Some(m) if self.main_list(o).is_some() => Some(self.link_to_list(m)), Some(_) => None, None => Some(format!("e1cib/app/{}", f.def.name)) }
    }
    /// `ПолучитьНавигационнуюСсылку`.
    pub(crate) fn link_of(&self, v: &Value, field: &str) -> Res<String> {
        Ok(match v {
            Value::Ref(m, id) => self.link_to(*m, id, field),
            Value::Obj(o) if matches!(&**o, Obj::Own(crate::own::Own::RecordKey(..))) => {
                let Obj::Own(crate::own::Own::RecordKey(m, k)) = &**o else { return Ok(String::new()) };
                let mut q = vec![];
                let k = Value::Obj(k.0.clone());
                for n in 0.. { let Some(x) = self.nth(&k, n)? else { break }; let v = self.get(&x, "значение")?; q.push(format!("{}={}", self.text(&self.get(&x, "ключ")?)?, match &v { Value::Ref(_, id) => ref_text(id), Value::Date(d) => crate::value::date_text(*d, "yyyyMMddHHmmss"), v => crate::http::percent(&self.text(v)?, "-_.~") })) }
                format!("e1cib/data/{}.{}?{}", self.cfg.objects[*m].kind.ru(), self.cfg.objects[*m].name, q.join("&"))
            }
            Value::Obj(o) => match &**o { Obj::Data(d) if self.cfg.objects[d.meta].kind.stored() => self.link_to(d.meta, &d.id.get(), field), Obj::Form(_) => self.form_link(o).unwrap_or_default(), _ => return Err(t!("У этого значения нет навигационной ссылки").into()) },
            v => { let t = self.text(v)?; match self.named_meta(&t) { Some(m) => self.link_to_list(m), None => t } }
        })
    }
    fn named_meta(&self, t: &str) -> Option<usize> { let t = t.to_lowercase(); let mut p = t.split('.'); let m = self.object_by(p.next()?.trim(), p.next()?.trim())?; p.next().is_none().then_some(m) }
    /// What a link means here, or why it means nothing.
    pub fn goal(&self, link: &str) -> Result<Goal, String> {
        let t = link.trim();
        // the base may stand before the link
        let (base, own) = match t.find("e1cib/") { Some(0) => ("", t), Some(k) if t[..k].ends_with('#') => (&t[..k - 1], &t[k..]), _ => ("", "") };
        if own.is_empty() {
            let low = t.to_lowercase();
            if t.is_empty() { return Err(t!("Ссылка пустая").into()) }
            if ["http://", "https://", "mailto:"].iter().any(|x| low.starts_with(x)) && !t.chars().any(char::is_control) { return Ok(Goal::Web(t.into())) }
            return Err(t!("Ссылка не понята: {t}", t))
        }
        let alien = |t: String| if base.is_empty() { t } else { t!("{t}. Ссылка может быть из другой базы: {base}", t, base) };
        let (path, query) = own.split_once('?').unwrap_or((own, ""));
        let mut p = path.splitn(3, '/').skip(1);
        let (what, name) = (p.next().unwrap_or(""), p.next().unwrap_or(""));
        let word: Vec<&str> = name.split('.').collect();
        let meta = || self.named_meta(&word.iter().take(2).copied().collect::<Vec<_>>().join(".")).ok_or_else(|| alien(t!("«{name}» нет в этой конфигурации", name)));
        match what {
            "data" => {
                let m = meta()?;
                // a record of a register has no window of its own: its list
                if self.cfg.objects[m].kind.register() { return if self.can("view", m) { Ok(Goal::Section(m)) } else { Err(t!("Нет права на просмотр: «{name}»", name = crate::ui::title(self, m))) } }
                let r = query.split('&').find_map(|x| x.strip_prefix("ref=")).and_then(ref_of).ok_or_else(|| t!("В ссылке нет номера объекта: {t}", t))?;
                if !self.can("view", m) { return Err(t!("Нет права на просмотр: «{name}»", name = crate::ui::title(self, m))) }
                // links of an earlier version have the plain order
                for id in [turned(r), r] { if self.is_there(m, id)? { return Ok(Goal::Thing(m, id)) } }
                Err(alien(t!("{name}: по этой ссылке ничего нет, объект удалён или недоступен", name = crate::ui::title(self, m))))
            }
            "list" => { let m = meta()?; if self.can("view", m) { Ok(Goal::Section(m)) } else { Err(t!("Нет права на просмотр: «{name}»", name = crate::ui::title(self, m))) } }
            "app" if matches!(word[0].to_lowercase().as_str(), "общаяформа" | "commonform") => Ok(Goal::Form(name.into())),
            "app" => { let m = meta()?; if self.can("use", m) { Ok(Goal::Section(m)) } else { Err(t!("Нет права на использование: «{name}»", name = crate::ui::title(self, m))) } }
            _ => Err(t!("Такие ссылки пока не открываются: {t}", t)),
        }
    }
    /// Whether an object is in the base still.
    pub fn is_there(&self, m: usize, id: [u8; 16]) -> Result<bool, String> {
        let o = &self.cfg.objects[m];
        if !o.kind.stored() { return Ok(false) }
        crate::ui::asked(self, &format!("ВЫБРАТЬ ПЕРВЫЕ 1 Т.Ссылка ИЗ {}.{} КАК Т ГДЕ Т.Ссылка = &Она", o.kind.ru(), o.name), vec![Named { name: "Она".into(), low: "она".into(), value: Value::Ref(m, id) }]).map(|r| !r.rows.is_empty())
    }
    /// A link in the title of an element is pressed: `ОбработкаНавигационнойСсылки` first, then the usual thing.
    pub fn follow(&self, o: &Rc<Obj>, item: usize, link: &str) -> Res<()> {
        form(o).current.set(Some(item));
        for k in [item, 0] {
            let a = self.fire(o, k, "urlprocessing", vec![Self::item_value(o, k), Value::str(link), Value::Bool(true)])?;
            if !matches!(a[2], Value::Bool(true)) { return Ok(()) }
        }
        self.asks.borrow_mut().push(Ask::Link(link.into()));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_number_in_a_link_is_turned() {
        let id = crate::meta::uuid("11112222-3333-4444-5555-666677778888").unwrap();
        assert_eq!(ref_text(&id), "55556666777788884444333311112222");
        assert_eq!(turned(ref_of(&ref_text(&id)).unwrap()), id);
        assert_eq!(ref_of("5555"), None);
    }
    #[test]
    fn parts_of_a_formatted_title() {
        let p = |t: &str| parts(t).into_iter().map(|x| format!("{}|{}", x.0, x.1.unwrap_or_default())).collect::<Vec<_>>();
        assert_eq!(p("См. <link e1cib/list/Документ.Заказ>заказы</> и <b>всё</>"), ["См. |", "заказы|e1cib/list/Документ.Заказ", " и всё|"]);
        assert_eq!(p("a < b"), ["a < b|"]);
        assert_eq!(p("x <y> z"), ["x <y> z|"]);
    }
}
