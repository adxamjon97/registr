//! Modes of a session: the safe one, the exclusive one, the block of new sessions, rules of passwords, the end of the program; and what a module asks about the start and the configuration.
//! What is said about a base lies in it beside the settings, see `settings.rs`.
use crate::builtins::props;
use crate::interp::{secs, truth, Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;
use std::cell::{Cell, RefCell};

const BLOCK: &str = "БлокировкаСеансов";
const ALONE: &str = "МонопольныйРежим";
use crate::allow::{Jail, UNSAFE};
use std::rc::Rc;

/// `ЗавершитьРаботуСистемы`: whether the person is asked first, whether the program starts again.
#[derive(Clone, Debug, PartialEq)]
pub struct Leave { pub ask: bool, pub again: bool, pub args: String }
#[derive(Default)]
pub struct Modes {
    /// The safe mode: how many times it was turned on and how many times it was put aside; the privileged mode it has taken away.
    safe: Cell<u32>, aside: Cell<u32>, kept: Cell<u32>,
    /// Something limits the code: only then the rest is looked at. `floor`: a method does not turn off the safe mode of the one that called it. `outside`: the text that runs is not of the configuration.
    jailed: Cell<bool>, floor: Cell<u32>, outside: Cell<bool>,
    /// The profile the safe mode works with, rules that were read, the rule of the whole base.
    profile: RefCell<Rc<str>>, rules: RefCell<std::collections::HashMap<Rc<str>, Rc<Jail>>>, base: RefCell<Option<Option<Rc<Jail>>>>,
    alone: Cell<bool>, leave: RefCell<Option<Leave>>,
    /// `ПараметрЗапуска`
    start: RefCell<String>,
    pub(crate) outer: crate::outer::Here,
    /// The method that runs now works at the client, see `sides.rs`.
    pub(crate) client: Cell<bool>,
    pub(crate) reuse: crate::reuse::Kept,
    pub(crate) app: crate::launch::App,
    /// Modules of `ХранилищаНастроек`.
    pub(crate) storages: RefCell<std::collections::HashMap<Box<str>, std::rc::Rc<crate::parser::Module>>>,
}
/// The modes a method began with: it ends with the same.
pub(crate) struct Before { free: u32, safe: u32, aside: u32, kept: u32, deep: Option<Box<Deep>> }
struct Deep { floor: u32, outside: bool, profile: Rc<str>, rule: Option<Rc<Jail>> }
impl Modes {
    /// Profiles have changed.
    pub(crate) fn fresh(&self) { self.rules.borrow_mut().clear(); *self.base.borrow_mut() = None; }
    /// External code is here: from now on each method is looked at.
    pub(crate) fn watch(&self) { self.jailed.set(true) }
}

/// Codes of languages with a country, as `ПолучитьДопустимыеКодыЛокализации` gives them, and how they are called.
const LOCALES: [(&str, &str); 34] = [
    ("az_AZ", "Азербайджанский (Азербайджан)"), ("en_GB", "Английский (Великобритания)"), ("en_US", "Английский (США)"), ("ar_EG", "Арабский (Египет)"), ("hy_AM", "Армянский (Армения)"), ("be_BY", "Белорусский (Беларусь)"), ("bg_BG", "Болгарский (Болгария)"),
    ("hu_HU", "Венгерский (Венгрия)"), ("vi_VN", "Вьетнамский (Вьетнам)"), ("el_GR", "Греческий (Греция)"), ("ka_GE", "Грузинский (Грузия)"), ("he_IL", "Иврит (Израиль)"), ("es_ES", "Испанский (Испания)"), ("it_IT", "Итальянский (Италия)"), ("kk_KZ", "Казахский (Казахстан)"),
    ("zh_CN", "Китайский (Китай)"), ("ky_KG", "Киргизский (Киргизия)"), ("lv_LV", "Латышский (Латвия)"), ("lt_LT", "Литовский (Литва)"), ("de_DE", "Немецкий (Германия)"), ("pl_PL", "Польский (Польша)"), ("pt_PT", "Португальский (Португалия)"), ("ro_RO", "Румынский (Румыния)"),
    ("ru_RU", "Русский (Россия)"), ("sk_SK", "Словацкий (Словакия)"), ("tg_TJ", "Таджикский (Таджикистан)"), ("tr_TR", "Турецкий (Турция)"), ("tk_TM", "Туркменский (Туркмения)"), ("uz_UZ", "Узбекский (Узбекистан)"), ("uk_UA", "Украинский (Украина)"), ("fi_FI", "Финский (Финляндия)"),
    ("fr_FR", "Французский (Франция)"), ("cs_CZ", "Чешский (Чехия)"), ("et_EE", "Эстонский (Эстония)"),
];
fn locale(code: &str) -> String {
    let c = code.trim().replace('-', "_").to_lowercase();
    match LOCALES.iter().find(|l| l.0.to_lowercase() == c) {
        Some(l) => l.1.into(),
        None => LOCALES.iter().rfind(|l| l.0.split('_').next() == Some(&*c)).map_or_else(|| code.trim().into(), |l| l.1.split(" (").next().unwrap_or(l.1).into()),
    }
}
/// Rules about passwords: Russian and English names after `Получить` or `Установить`; whether we keep to it.
const RULES: [(&str, &str, bool); 7] = [
    ("МинимальнуюДлинуПаролейПользователей", "userpasswordminlength", true), ("ПроверкуСложностиПаролейПользователей", "userpasswordstrengthcheck", true),
    ("МаксимальныйСрокДействияПаролейПользователей", "userpasswordmaxeffectiveperiod", false), ("МинимальныйСрокДействияПаролейПользователей", "userpasswordmineffectiveperiod", false),
    ("ОграничениеПовторенияПаролейПользователейСредиПоследних", "userpasswordreuselimit", false), ("СрокПредупрежденияОбИстеченииСрокаДействияПаролейПользователей", "userpasswordexpirationnotificationperiod", false),
    ("ПроверкуРаскрытияПаролейПользователей", "userpasswordleakcheck", true),
];

impl Interp {
    /// The safe mode works now.
    pub(crate) fn safe(&self) -> bool { self.modes.safe.get() > 0 && self.modes.aside.get() == 0 }
    /// The profile of the safe mode that works now.
    pub(crate) fn safe_profile(&self) -> Option<String> { self.safe().then(|| self.modes.profile.borrow().to_string()) }
    /// The profile of the safe mode lets the privileged one be turned on.
    pub(crate) fn privileged_too(&self) -> bool { self.rule_now().is_some_and(|r| r.profile.privileged) }
    /// The rule for the code that runs now.
    fn rule_now(&self) -> Option<Rc<Jail>> {
        let m = &self.modes;
        if !self.safe() { return m.base.borrow().clone().flatten() }
        let name = m.profile.borrow().clone();
        if let Some(r) = m.rules.borrow().get(&name) { return Some(r.clone()) }
        let r = self.safe_rule(&name);
        m.rules.borrow_mut().insert(name, r.clone());
        Some(r)
    }
    /// The safe mode is on from now to the end of the method, or of the session where there is no method.
    pub(crate) fn make_safe(&self, profile: &str) {
        let m = &self.modes;
        if m.safe.get() == 0 { m.kept.set(self.access.free.replace(0)); *m.profile.borrow_mut() = profile.into() }
        m.safe.set(m.safe.get() + 1);
        m.jailed.set(true);
        crate::allow::put(self.rule_now());
    }
    /// An `Асинх` method goes on after `Ждать` in the safe mode it was called in; `end_module` ends it.
    pub(crate) fn safe_again(&self, profile: &Option<String>) {
        let Some(p) = profile.as_ref().filter(|_| !self.safe()) else { return };
        self.make_safe(p);
        self.modes.floor.set(self.modes.safe.get());
    }
    /// Text that somebody has given is run: it does not get out of the safe mode by itself.
    pub(crate) fn given_text<T>(&self, f: impl FnOnce() -> T) -> T {
        let m = &self.modes;
        if !self.safe() { return f() }
        let was = (m.outside.replace(true), m.floor.replace(m.safe.get()));
        let r = f();
        m.outside.set(was.0);
        m.floor.set(was.1);
        r
    }
    /// The privileged and the safe mode of a method end with it; a privileged module has the first from the start, an external one the second, and so has code of an extension: `body` tells whose it is.
    pub(crate) fn begin_module(&self, module: &crate::parser::Module, body: &[crate::parser::Stmt]) -> Before {
        let m = &self.modes;
        if m.base.borrow().is_none() { let r = self.base_rule(); if r.is_some() { m.jailed.set(true) } *m.base.borrow_mut() = Some(r) }
        let mut was = Before { free: self.access.free.get(), safe: m.safe.get(), aside: m.aside.get(), kept: m.kept.get(), deep: None };
        if m.jailed.get() {
            let outer = self.outer_mode(&module.name).or_else(|| self.held(module, body).then(|| Some("".into())));
            let (floor, outside) = (m.floor.get(), m.outside.replace(matches!(outer, Some(Some(_)))));
            let profile = m.profile.borrow().clone();
            if let Some(Some(p)) = outer {
                // it does not matter that the caller has put the safe mode aside
                let inside = self.safe();
                m.aside.set(0);
                // the mode without a profile gives the least: that of the caller may give more
                if inside && p.is_empty() { *m.profile.borrow_mut() = p }
                else if !inside { *m.profile.borrow_mut() = p; if m.safe.get() == 0 { m.kept.set(self.access.free.get()) } self.access.free.set(0); m.safe.set(m.safe.get() + 1) }
            }
            m.floor.set(m.safe.get());
            was.deep = Some(Box::new(Deep { floor, outside, profile, rule: crate::allow::put(self.rule_now()) }));
        }
        if was.free == 0 && self.limited() && !self.safe() { if *module.free.get_or_init(|| module.name.strip_prefix("ОбщийМодуль.").is_some_and(|n| self.flag("CommonModules", n, "Privileged"))) { self.access.free.set(1); } }
        was
    }
    pub(crate) fn end_module(&self, b: Before) {
        let m = &self.modes;
        self.access.free.set(b.free); m.safe.set(b.safe); m.aside.set(b.aside); m.kept.set(b.kept);
        if let Some(d) = b.deep { m.floor.set(d.floor); m.outside.set(d.outside); *m.profile.borrow_mut() = d.profile; crate::allow::put(d.rule); }
        // the method itself was the first to turn something on
        else if m.jailed.get() { crate::allow::put(None); m.floor.set(0); m.outside.set(false); }
    }
    /// Objects of other programs are not for the safe mode; files, addresses and programs are looked at where they are opened, see `allow.rs`.
    pub(crate) fn guard(&self, low: &str, _: &[Value]) -> Res<()> {
        if !self.modes.jailed.get() { return Ok(()) }
        if self.safe() && matches!(low, "comобъект" | "comobject") { return Err(format!("{UNSAFE} ({low})").into()) }
        Ok(())
    }
    /// `ПараметрЗапуска`: what the program was started with.
    pub fn started_with(&self, text: &str) { *self.modes.start.borrow_mut() = text.into() }
    pub(crate) fn start_text(&self) -> String { self.modes.start.borrow().clone() }
    /// A module has asked the program to end; a window looks at it after each action. Gives it once.
    pub fn leaving(&self) -> Option<Leave> { self.modes.leave.borrow_mut().take() }
    /// Whether somebody may enter now: the base may be taken by one session, or closed for a time. `REGISTR_UC`: the code that opens a closed one.
    pub(crate) fn door(&self) -> Result<(), String> {
        let now = crate::value::now();
        if let Some(b) = self.about(BLOCK).map_err(|x| x.to_string())? {
            let g = |n: &str| self.get(&b, n).unwrap_or(Value::Undefined);
            let at = |n: &str| if let Value::Date(d) = g(n) { d } else { 0 };
            let (from, to, code) = (at("начало"), at("конец"), g("кодразрешения").text());
            let open = !code.is_empty() && std::env::var("REGISTR_UC").is_ok_and(|c| c == code);
            if matches!(g("установлена"), Value::Bool(true)) && now >= from && (to == 0 || now < to) && !open {
                let text = g("сообщение").text();
                return Err(format!("Начало сеанса с информационной базой запрещено.{}{text}", if text.is_empty() { "" } else { "\n" }));
            }
        }
        if let Some(Value::Str(id)) = self.about(ALONE).map_err(|x| x.to_string())? { if self.seated(&id)? { return Err("Начало сеанса невозможно: другой сеанс работает с базой в монопольном режиме".into()) } }
        Ok(())
    }
    fn seated(&self, id: &str) -> Result<bool, String> { let all = crate::sessions::others(&self.db, None)?; Ok(all.iter().any(|x| crate::value::hex(x) == id)) }
    fn alone(&self, on: bool) -> Res<()> {
        if on == self.modes.alone.get() { return Ok(()) }
        if self.trans.get().0 > 0 { return Err("Монопольный режим нельзя изменить внутри транзакции".into()) }
        let me = self.seat.borrow().as_ref().map(|s| s.id());
        if on {
            if !crate::sessions::others(&self.db, me)?.is_empty() { return Err("Ошибка установки монопольного режима: с информационной базой работают другие пользователи".into()) }
            // without a seat others have nothing to know this session by
            if let Some(me) = me { self.say_about(ALONE, &Value::str(&crate::value::hex(&me)))? }
        } else { self.say_about(ALONE, &Value::Undefined)? }
        self.modes.alone.set(on);
        Ok(())
    }
    /// A new password against the rules of the base.
    pub(crate) fn password_fits(&self, user: &str, password: &str) -> Result<(), String> {
        let rule = |k: usize| self.about(RULES[k].0).map_err(|x| x.to_string());
        let n = password.chars().count();
        if let Some(Value::Num(least)) = rule(0)? { if rust_decimal::Decimal::from(n) < least { return Err(format!("Пароль короче {} символов", least.normalize())) } }
        if matches!(rule(1)?, Some(Value::Bool(true))) {
            let low = password.to_lowercase();
            let kinds = [password.chars().any(|c| c.is_uppercase()), password.chars().any(|c| c.is_lowercase()), password.chars().any(|c| c.is_numeric()), password.chars().any(|c| !c.is_alphanumeric())].iter().filter(|y| **y).count();
            if n < 7 || kinds < 3 || !user.trim().is_empty() && low.contains(&user.trim().to_lowercase()) { return Err("Пароль слишком прост: нужно не меньше 7 символов, среди них заглавные и строчные буквы, цифры или другие знаки, и без имени пользователя".into()) }
        }
        if matches!(rule(6)?, Some(Value::Bool(true))) && self.password_leaked(password)? { return Err("Пароль есть в списке раскрытых: задайте другой".into()) }
        Ok(())
    }
    fn rule(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let (get, rest) = if let Some(r) = low.strip_prefix("получить").or_else(|| low.strip_prefix("get")) { (true, r) } else if let Some(r) = low.strip_prefix("установить").or_else(|| low.strip_prefix("set")) { (false, r) } else { return Ok(None) };
        let Some(r) = RULES.iter().find(|r| r.0.to_lowercase() == rest || r.1 == rest) else { return Ok(None) };
        let yes = r.1.ends_with("check");
        if get { return Ok(Some(self.about(r.0)?.unwrap_or(if yes { Value::Bool(false) } else { Value::int(0) }))) }
        self.admin()?;
        let v = need(a, 0)?;
        let v = if yes { Value::Bool(truth(v)?) } else { Value::int(secs(v)?) };
        if !r.2 && !v.eq(&Value::int(0)) { return Err("Сроки действия и повторение паролей пока не поддерживаются".into()) }
        self.say_about(r.0, &v)?;
        Ok(Some(Value::Undefined))
    }
    pub(crate) fn modes_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let m = &self.modes;
        (|| -> Res<Option<Value>> { Ok(Some(match low {
            "установитьбезопасныйрежим" | "setsafemode" => {
                // a name of a profile turns it on, too
                let (on, name) = match need(a, 0)? { Value::Str(s) => (!s.is_empty(), s.to_string()), v => (truth(v)?, String::new()) };
                if on { self.make_safe(&name) }
                else if m.safe.get() > m.floor.get() { m.safe.set(m.safe.get() - 1); if m.safe.get() == 0 { self.access.free.set(m.kept.get()) } crate::allow::put(self.rule_now()); }
                Value::Undefined
            }
            "безопасныйрежим" | "safemode" => match self.safe_profile() { Some(p) if !p.is_empty() => Value::str(&p), p => Value::Bool(p.is_some()) },
            "установитьотключениебезопасногорежима" | "setsafemodedisabled" | "setdisablesafemode" => { if m.outside.get() { return Err(UNSAFE.into()) } let n = m.aside.get(); m.aside.set(if truth(need(a, 0)?)? { n + 1 } else { n.saturating_sub(1) }); if m.jailed.get() { crate::allow::put(self.rule_now()); } Value::Undefined }
            "получитьотключениебезопасногорежима" | "getsafemodedisabled" | "getdisablesafemode" => Value::Bool(m.aside.get() > 0),
            // data of a separated base: there is one base here, so nothing leads out of it
            "установитьбезопасныйрежимразделенияданных" | "setdataseparationsafemode" => { need(a, 0)?; truth(need(a, 1)?)?; Value::Undefined }
            "безопасныйрежимразделенияданных" | "dataseparationsafemode" => Value::Bool(false),
            "установитьмонопольныйрежим" | "setexclusivemode" => { self.alone(truth(need(a, 0)?)?)?; Value::Undefined }
            "монопольныйрежим" | "exclusivemode" => Value::Bool(m.alone.get()),
            "обновитьповторноиспользуемыезначения" | "refreshreusablevalues" => { m.reuse.clear(true); Value::Undefined }
            // a session reads the configuration once; a new one comes with a new start
            "конфигурацияизменена" | "configurationchanged" | "конфигурациябазыданныхизмененадинамически" | "databaseconfigurationchangeddynamically" | "infobaseconfigurationchangeddynamically" => Value::Bool(false),
            "текущийрежимзапуска" | "currentrunmode" => if self.jobs.me.is_some() { Value::Undefined } else { Value::Sys("РежимЗапускаКлиентскогоПриложения".into(), "УправляемоеПриложение".into()) },
            "каталогпрограммы" | "bindir" => { let p = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_string_lossy().into_owned())).unwrap_or_default(); Value::str(&format!("{p}{}", std::path::MAIN_SEPARATOR)) }
            "текущаяуниверсальнаядатавмиллисекундах" | "currentuniversaldateinmilliseconds" => Value::int(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) + 62_135_596_800_000),
            "завершитьработусистемы" | "exit" => { let y = |i: usize, d: bool| given(a, i).map_or(Ok(d), truth); *m.leave.borrow_mut() = Some(Leave { ask: y(0, true)?, again: y(1, false)?, args: given(a, 2).map_or(Ok(String::new()), |v| self.text(v))? }); Value::Undefined }
            "прекратитьработусистемы" | "terminate" => { *m.leave.borrow_mut() = Some(Leave { ask: false, again: given(a, 0).map_or(Ok(false), truth)?, args: given(a, 1).map_or(Ok(String::new()), |v| self.text(v))? }); Value::Undefined }
            "получитьдопустимыекодылокализации" | "getavailablelocalecodes" => Value::obj(Obj::Array(RefCell::new(LOCALES.iter().map(|l| Value::str(l.0)).collect()))),
            "представлениекодалокализации" | "localecodepresentation" => Value::str(&locale(&self.text(need(a, 0)?)?)),
            "текущийязыксистемы" | "currentsystemlanguage" => Value::str(&self.lang()),
            "кодлокализацииинформационнойбазы" | "infobaselocalecode" => Value::str(&self.cfg.lang),
            "получитьразмерданныхбазыданных" | "getdatabasedatasize" => Value::int(self.db.size()?),
            "получитьнавигационнуюссылкуинформационнойбазы" | "getinfobaseurl" => Value::str(&match self.jobs.file() { None => "e1c://filev/:memory:".into(), Some(f) => match f.split_once("://") { None => format!("e1c://filev/{}", f.trim_start_matches('/')), Some(_) => { let t = crate::system::connection(Some(f)); let mut p = t.split('"'); format!("e1c://server/{}/{}", p.nth(1).unwrap_or(""), p.nth(1).unwrap_or("")) } } }),
            "получитьполноеимяпредопределенногозначения" | "getpredefinedvaluefullname" => match need(a, 0)? {
                Value::Ref(m, id) => { let o = self.meta(*m); let n = if *id == [0; 16] { "ПустаяСсылка".into() } else { o.values.iter().find(|v| v.2 == *id).map(|v| v.0.clone()).ok_or("Значение не является предопределенным")? }; Value::str(&format!("{}.{}.{n}", o.kind.ru(), o.name)) }
                Value::Sys(t, v) => Value::str(&format!("{t}.{v}")),
                _ => return Err("Значение не является предопределенным".into()),
            },
            "установитьблокировкусеансов" | "setsessionslock" => { self.admin()?; let v = need(a, 0)?; if !matches!(v, Value::Obj(o) if matches!(&**o, Obj::Props("БлокировкаСеансов", _))) { return Err("Нужна БлокировкаСеансов".into()) } let v = self.lock_as(v, true)?; self.say_about(BLOCK, &v)?; Value::Undefined }
            "получитьблокировкусеансов" | "getsessionslock" => match self.about(BLOCK)? { Some(v) => self.lock_as(&v, false)?, None => new_block()? },
            _ => return self.rule(low, a),
        })) })().transpose()
    }
    /// `БлокировкаСеансов` as a structure for the base, and back.
    fn lock_as(&self, v: &Value, keep: bool) -> Res {
        let n = new_block()?;
        if let Value::Obj(o) = &n { if let Obj::Props(_, to) = &**o {
            self.fill(&Value::Obj(to.clone()), &match v { Value::Obj(x) => match &**x { Obj::Props(_, s) => Value::Obj(s.clone()), _ => v.clone() }, v => v.clone() }, None, None)?;
            if keep { return Ok(Value::Obj(to.clone())) }
        } }
        Ok(n)
    }
}
/// `Новый БлокировкаСеансов`
pub(crate) fn new_block() -> Res {
    props("БлокировкаСеансов", vec![("Начало", Value::Date(0)), ("Конец", Value::Date(0)), ("Сообщение", Value::str("")), ("КодРазрешения", Value::str("")), ("Параметр", Value::str("")), ("Установлена", Value::Bool(false))])
}
/// English names of its properties, `KeyCode` and `Use` are those of the documentation, `PermissionCode` and `Setup` are kept for code that was written before.
const NAMES: [(&str, &str); 8] = [("keycode", "кодразрешения"), ("use", "установлена"), ("begin", "начало"), ("end", "конец"), ("message", "сообщение"), ("permissioncode", "кодразрешения"), ("parameter", "параметр"), ("setup", "установлена")];
/// The Russian name of a property of such an object: `Use` is another one here than elsewhere.
pub(crate) fn prop_ru<'a>(kind: &str, low: &'a str) -> &'a str { NAMES.iter().find(|n| kind == BLOCK && n.0 == low).map_or_else(|| crate::builtins::prop_ru(low), |n| n.1) }
impl From<crate::users::Refusal> for Exc { fn from(x: crate::users::Refusal) -> Exc { String::from(x).into() } }
