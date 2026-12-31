//! `ДополнительныеНастройкиАутентификации`: how a person gets a forgotten password back, the list of leaked passwords that nobody may take.
//! The settings lie in the base beside those of `modes.rs`. The password of the mail server is not kept: a base is copied and sent about, and nothing here needs it yet, because the window of entry sends no letters.
use crate::interp::{Exc, Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::own::Own;
use crate::value::Value;
use std::cell::RefCell;
use std::collections::BTreeSet;

const RECOVERY: &str = "НастройкиВосстановленияПароля";
const CHECK: &str = "НастройкиПроверкиРаскрытияПароля";
const SAVING: &str = "НастройкиАвтоматическогоСохраненияАутентификации";
/// The list itself: SHA-1 in Base64, one on a line.
const LIST: &str = "СписокПроверкиРаскрытияПароля";
/// Numbers of the recovery that a base has before anybody has set them.
const NUMBERS: [(&str, i64); 3] = [("длительностьблокировкизапросаобновлениякодаподтверждения", 60), ("максимальноеколичествонеуспешныхпопытокпроверкикодаподтверждения", 3), ("длинакодаподтверждения", 6)];
/// What this program cannot do is not turned on in silence: the property, and what it asks for.
const ABSENT: [(&str, &str); 3] = [("использоватьстандартныйсписокпроверкираскрытияпароля", "Стандартного списка раскрытых паролей нет: задайте свой список"), ("использоватьсервиспроверкираскрытияпароля", "Сервис проверки раскрытия пароля пока не поддерживается"), ("разрешитьсохранение", "Сохранение аутентификации пока не поддерживается")];

/// What a list keeps of a password. Such lists are public, so a quick hash does no harm, and a slow one could not be looked up.
fn mark(password: &str) -> String { crate::picture::base64(&crate::hash::sha1(password.as_bytes())) }
/// A line of a list of hashes: 20 bytes in Base64, or 40 hexadecimal digits as public lists have them.
fn hash(t: &str) -> Result<String, String> {
    let t = t.trim();
    if t.len() == 40 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
        let b: Vec<u8> = (0..20).filter_map(|i| u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()).collect();
        return Ok(crate::picture::base64(&b));
    }

    crate::picture::unbase64(t).ok().filter(|b| b.len() == 20).map(|b| crate::picture::base64(&b)).ok_or_else(|| "СписокПроверкиРаскрытияПароля: нужны значения SHA-1 в формате Base64".into())
}

impl Interp {
    fn leaked(&self) -> Res<String> { Ok(match self.about(LIST)? { Some(Value::Str(t)) => t.to_string(), _ => String::new() }) }
    /// Whether a new password is in the list that this base has.
    pub(crate) fn password_leaked(&self, password: &str) -> Result<bool, String> {
        let look = || -> Res<bool> {
            let own = self.get(&self.kept_settings(CHECK)?, "использоватьзаданныйсписокпроверкираскрытияпароля")?;
            if !crate::interp::truth(&own)? { return Ok(false) }

            let m = mark(password);
            Ok(self.leaked()?.lines().any(|l| l == m))
        };
        look().map_err(|x| x.to_string())
    }
    /// Settings of one kind: those of the base, or as they are before anybody has set them.
    fn kept_settings(&self, kind: &str) -> Res {
        let v = crate::plain::new(&kind.to_lowercase(), &[])?.unwrap_or(Value::Undefined);
        if kind == RECOVERY { for (n, d) in NUMBERS { self.set(&v, n, Value::int(d))? } }
        if let Some(old) = self.about(kind)? { self.fill(&v, &old, None, None)? }
        Ok(v)
    }
    fn keep_authentication(&self, kind: &str, v: &Value) -> Res<()> {
        self.admin()?;
        let inside = match v { Value::Obj(o) => match &**o { Obj::Props(k, s) if *k == kind => Some(s.clone()), _ => None }, _ => None };
        let from = Value::Obj(inside.ok_or_else(|| Exc::from(format!("Нужны {kind}")))?);
        for (n, why) in ABSENT { if self.get(&from, n).is_ok_and(|x| matches!(x, Value::Bool(true))) { return Err(why.into()) } }

        let Some(Value::Obj(copy)) = crate::plain::new(&kind.to_lowercase(), &[])? else { return Ok(()) };
        let Obj::Props(_, to) = &*copy else { return Ok(()) };
        let to = Value::Obj(to.clone());
        self.fill(&to, &from, None, None)?;
        let mut note = String::new();
        if kind == RECOVERY {
            if !matches!(self.get(&to, "способвосстановленияпароля")?, Value::Sys(k, _) if &*k == "СпособВосстановленияПароляПользователяИнформационнойБазы") { return Err("НастройкиВосстановленияПароля: неверный СпособВосстановленияПароля".into()) }
            if !matches!(self.get(&to, "парольsmtp")?, Value::Str(t) if t.is_empty()) { note = ". ПарольSMTP не сохранён: база не хранит его в открытом виде".into() }
            self.set(&to, "парольsmtp", Value::str(""))?;
        }
        self.say_about(kind, &to)?;
        self.journal_note("_$InfoBase$_.ParametersUpdate", String::new(), format!("{kind}{note}"));
        Ok(())
    }
    pub(crate) fn authentication_call(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let kind = |rest: &str| match rest {
            "настройкивосстановленияпароля" | "passwordrecoverysettings" => Some(RECOVERY),
            "настройкипроверкираскрытияпароля" | "passwordleakchecksettings" => Some(CHECK),
            "настройкиавтоматическогосохраненияаутентификации" | "authenticationautosavesettings" => Some(SAVING),
            _ => None,
        };
        if let Some(k) = low.strip_prefix("получить").or_else(|| low.strip_prefix("get")).and_then(kind) { return self.kept_settings(k).map(Some) }
        let Some(k) = low.strip_prefix("установить").or_else(|| low.strip_prefix("set")).and_then(kind) else { return Ok(None) };
        self.keep_authentication(k, need(a, 0)?)?;
        Ok(Some(Value::Undefined))
    }
    /// `СписокПроверкиРаскрытияПароля`
    pub(crate) fn leaks_call(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        self.admin()?;
        let hashed = match low {
            "установитьсписокизпаролей" | "setlistfrompasswords" => false,
            "установитьсписокизсохраняемыхзначенийпаролей" | "setlistfromstoredpasswordvalues" => true,
            "получитьколичествосохраняемыхзначенийпаролей" | "getstoredpasswordvaluescount" => return Ok(Some(Value::int(self.leaked()?.lines().count() as i64))),
            "получитьсписоксохраняемыхзначенийпаролей" | "getstoredpasswordvalueslist" => return Ok(Some(Value::obj(Obj::Array(RefCell::new(self.leaked()?.lines().map(Value::str).collect()))))),
            _ => return Ok(None),
        };
        let mut all = BTreeSet::new();
        let (v, mut n) = (need(a, 0)?, 0);
        while let Some(x) = self.nth(v, n)? {
            let t = self.text(&x)?;
            if !t.trim().is_empty() { all.insert(if hashed { hash(&t)? } else { mark(&t) }); }
            n += 1;
        }
        let text = all.into_iter().collect::<Vec<_>>().join("\n");
        self.say_about(LIST, &if text.is_empty() { Value::Undefined } else { Value::str(&text) })?;
        self.journal_note("_$InfoBase$_.ParametersUpdate", String::new(), LIST.into());
        Ok(Some(Value::Undefined))
    }
    pub(crate) fn authentication_get(low: &str) -> Option<Value> { matches!(low, "списокпроверкираскрытияпароля" | "passwordleakchecklist").then(|| Value::obj(Obj::Own(Own::Leaks))) }
}
