//! `ИнформацияОбОшибке`: what is known of an exception besides its text — the line of the module, the calls that led to it, a category, a cause.
//! The categories are those of the public documentation as remembered.
use crate::interp::{truth, Exc, Interp, Res};
use crate::jobs::given;
use crate::objects::Obj;
use crate::value::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct More {
    /// The text of the module and the number of the line in it.
    text: Option<Arc<str>>, line: u32,
    /// Places the call went through, from the inside out; `out`: the method is left and its caller is not in the list yet.
    calls: Vec<String>, out: bool,
    category: String, code: String, extra: String, cause: Option<Exc>,
    /// Raised by a module, not by the program.
    raised: bool,
}
const ALL: &str = "ВсеОшибки";
const ACCESS: &str = "НарушениеПравДоступа";
const LOCKS: &str = "КонфликтБлокировок";
const UNMET: &str = "ПроверкаНеПрошла";
const RAISED: &str = "ИсключениеВызванноеИзВстроенногоЯзыка";
const RUNTIME: &str = "ОшибкаВоВремяВыполненияВстроенногоЯзыка";
/// `category, code, extra, line`, the calls, the cause: what a storage keeps.
pub(crate) type Kept = ([String; 4], u32, bool, Vec<String>, Option<Exc>);

fn info(v: &Value) -> Option<&Exc> { if let Value::Obj(o) = v { if let Obj::Error(x) = &**o { return Some(x) } } None }
impl Exc {
    /// A module said it itself with `ВызватьИсключение`.
    pub fn raised(&self) -> bool { self.more.as_ref().is_some_and(|m| m.raised) }
    fn more(&mut self) -> &mut More { self.more.get_or_insert_default() }
    /// Another server said no: `Код` and `ДополнительнаяИнформация` are its words.
    pub(crate) fn told(text: String, code: &str, extra: String) -> Exc { let mut x = Exc::from(text); let m = x.more(); (m.category, m.code, m.extra) = ("ОшибкаСети".into(), code.into(), extra); x }
    /// What a test has expected is not so.
    pub(crate) fn unmet(text: String) -> Exc { let mut x = Exc::from(text); x.more().category = UNMET.into(); x }
    pub(crate) fn is_unmet(&self) -> bool { self.category() == UNMET }
    /// The statement where it happened, or one that called a method where it happened.
    pub(crate) fn at(&mut self, place: impl FnOnce() -> String, text: &Arc<str>, line: u32) {
        if self.place.is_empty() {
            self.place = crate::ext_code::told(place(), text, line);
            let m = self.more();
            (m.text, m.line) = (Some(text.clone()), line);
        } else if let Some(m) = self.more.as_mut().filter(|m| m.out) { m.out = false; if m.calls.len() < 50 { m.calls.push(crate::ext_code::told(place(), text, line)) } }
    }
    /// The method is over.
    pub(crate) fn leaves(&mut self) { if let Some(m) = &mut self.more { m.out = true } }
    pub fn cause(&self) -> Option<&Exc> { self.more.as_ref()?.cause.as_ref() }
    fn category(&self) -> &str {
        match &self.more {
            Some(m) if !m.category.is_empty() => &m.category,
            _ if self.text.starts_with(crate::rights::DENIED) => ACCESS,
            _ if self.text.starts_with("Конфликт блокировок") => LOCKS,
            _ if self.text.starts_with("Ошибка работы с Интернет") => "ОшибкаСети",
            Some(m) if m.raised => RAISED,
            _ => RUNTIME,
        }
    }
    fn source(&self) -> String { self.more.as_ref().and_then(|m| m.text.as_ref()?.lines().nth(m.line.checked_sub(1)? as usize)).unwrap_or("").trim().to_string() }
    /// For people: without places of modules.
    fn brief(&self) -> String { match self.cause() { Some(c) => format!("{}\nпо причине:\n{}", self.text, c.brief()), None => self.text.clone() } }
    /// For those who look for the reason: places, lines, calls.
    pub(crate) fn full(&self) -> String {
        let mut t = if self.place.is_empty() { self.text.clone() } else { format!("{{{}}}: {}", self.place, self.text) };
        let line = self.source();
        if !line.is_empty() { t += &format!("\n\t{line}") }
        for c in self.more.iter().flat_map(|m| &m.calls) { t += &format!("\n{{{c}}}") }
        if let Some(m) = self.more.as_ref().filter(|m| !m.extra.is_empty()) { t += &format!("\n{}", m.extra) }
        if let Some(c) = self.cause() { t += &format!("\nпо причине:\n{}", c.full()) }
        t
    }
    pub(crate) fn keep(&self) -> Option<Kept> { self.more.as_ref().map(|m| ([m.category.clone(), m.code.clone(), m.extra.clone(), self.source()], m.line, m.raised, m.calls.clone(), m.cause.clone())) }
    pub(crate) fn kept(mut self, k: Kept) -> Exc {
        let ([category, code, extra, line], n, raised, calls, cause) = k;
        // only the line itself was kept: it takes its place among empty ones
        let text = (!line.is_empty()).then(|| Arc::from("\n".repeat(n.saturating_sub(1) as usize) + &line));
        self.more = Some(Box::new(More { text, line: n, calls, out: false, category, code, extra, cause, raised }));
        self
    }
}

impl Interp {
    /// `ВызватьИсключение(Текст, Категория, Код, ДополнительнаяИнформация, Причина)`; an `ИнформацияОбОшибке` alone goes on as it is.
    pub(crate) fn raise(&self, a: &[Value]) -> Exc {
        if let [v] = a { if let Some(x) = info(v) { return x.clone() } }
        let r = (|| -> Res<Exc> {
            if a.len() > 5 { return Err("ВызватьИсключение: слишком много параметров".into()) }
            let text = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined)).map_or(Ok(String::new()), |v| self.text(v));
            let mut x = Exc::from(text(0)?);
            let (code, extra) = (text(2)?, text(3)?);
            let m = x.more();
            (m.raised, m.code, m.extra) = (true, code, extra);
            match given(a, 1) { None | Some(Value::Undefined) => {} Some(Value::Sys(t, v)) if &**t == "КатегорияОшибки" => m.category = v.to_string(), _ => return Err("ВызватьИсключение: второй параметр должен быть значением КатегорияОшибки".into()) }
            match given(a, 4) { None | Some(Value::Undefined) => {} Some(v) => m.cause = Some(info(v).ok_or("ВызватьИсключение: причина должна быть значением ИнформацияОбОшибке")?.clone()) }
            Ok(x)
        })();
        r.unwrap_or_else(|x| x)
    }
    /// `Новый ИнформацияОбОшибке(Описание, Причина)`
    pub(crate) fn error_new(&self, a: &[Value]) -> Res<Obj> {
        let mut x = Exc::from(given(a, 0).map_or(Ok(String::new()), |v| self.text(v))?);
        x.more().raised = true;
        if let Some(v) = given(a, 1).filter(|v| !matches!(v, Value::Undefined)) { x.more().cause = Some(info(v).ok_or("ИнформацияОбОшибке: причина должна быть значением ИнформацияОбОшибке")?.clone()) }
        Ok(Obj::Error(x))
    }
    pub(crate) fn error_get(&self, x: &Exc, low: &str) -> Option<Value> {
        // «ОбщийМодуль.Код(4), Выполнить(2)»: the module goes before the bracket
        let place = || x.place.split('(').next().unwrap_or("");
        Some(match low {
            "описание" | "description" => Value::str(&x.text), "причина" | "cause" => x.cause().map_or(Value::Undefined, |c| Value::obj(Obj::Error(c.clone()))),
            "имямодуля" | "modulename" => Value::str(place()), "исходнаястрока" | "sourceline" => Value::str(&x.source()),
            "номерстроки" | "linenumber" => Value::int(x.place.split_once('(').and_then(|p| p.1.split(')').next()?.parse().ok()).unwrap_or(0)),
            "код" | "code" | "кодошибки" | "errorcode" => Value::str(x.more.as_ref().map_or("", |m| &m.code)),
            "дополнительнаяинформация" | "additionalinfo" => Value::str(x.more.as_ref().map_or("", |m| &m.extra)),
            _ => return None,
        })
    }
    pub(crate) fn error_call(&self, x: &Exc, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            // of this one, or of any in the chain when the second parameter allows it
            "являетсяошибкойкатегории" | "iserrorofcategory" => {
                let Some(Value::Sys(t, k)) = given(a, 0) else { return Err("Нужно значение КатегорияОшибки".into()) };
                if &**t != "КатегорияОшибки" { return Err("Нужно значение КатегорияОшибки".into()) }
                let deep = given(a, 1).map_or(Ok(true), truth)?;
                let mut at = Some(x);
                let mut y = &**k == ALL;
                while let Some(e) = at { y |= e.category() == &**k; at = if deep { e.cause() } else { None } }
                Value::Bool(y)
            }
            _ => return Ok(None),
        }))
    }
    /// Functions about errors, of the global context and of `ОбработкаОшибок`.
    pub(crate) fn error_text(&self, low: &str, a: &[Value]) -> Option<Res> {
        // nothing is sent anywhere: the settings are kept for the configuration
        match low {
            "получитьобщиенастройки" | "getcommonsettings" => return Some(self.about("НастройкиОшибок").and_then(|v| match v { Some(v) => Ok(v), None => self.create("общиенастройкиобработкиошибок", &[]) })),
            "установитьобщиенастройки" | "setcommonsettings" => return Some(self.admin().and_then(|_| self.say_about("НастройкиОшибок", crate::jobs::need(a, 0)?)).map(|_| Value::Undefined)),
            "получитьнастройкипользователя" | "getusersettings" => { let off = Value::Sys("РежимОтправкиИнформацииОбОшибке".into(), "НеОтправлять".into()); let s = std::cell::RefCell::new(vec![]); for (n, v) in [("ОтправлятьОтчетНаКлиенте", off.clone()), ("ОтправлятьОтчетНаСервере", off), ("АдресСервисаОбработкиОшибок", Value::str(""))] { if let Err(x) = crate::interp::struct_put(&s, n, v) { return Some(Err(x)) } } return Some(Ok(Value::obj(Obj::Struct(s)))) }
            _ => {}
        }
        if matches!(low, "категорияошибкидляпользователя" | "errorcategoryforuser") {
            let Some(x) = given(a, 0).and_then(info) else { return Some(Err("Нужно значение ИнформацияОбОшибке".into())) };
            return Some(Ok(Value::Sys("КатегорияОшибки".into(), x.category().into())))
        }
        let how: fn(&Exc) -> String = match low {
            "подробноепредставлениеошибки" | "detailerrordescription" => Exc::full,
            "краткоепредставлениеошибки" | "brieferrordescription" | "сообщениеобошибкедляпользователя" | "errormessageforuser" => Exc::brief,
            "показатьинформациюобошибке" | "showerrorinfo" => |x| x.brief(),
            _ => return None,
        };
        Some(match given(a, 0) {
            Some(v) => match info(v) {
                Some(x) if low.starts_with("показать") || low.starts_with("show") => { self.say(how(x), None); Ok(Value::Undefined) }
                Some(x) => Ok(Value::str(&how(x))),
                // outside of a handler there is no error to speak of
                None if matches!(v, Value::Undefined) => Ok(Value::str("")),
                None => Err("Нужно значение ИнформацияОбОшибке".into()),
            },
            None => Err("Недостаточно фактических параметров".into()),
        })
    }
}
