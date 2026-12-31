//! Properties of `ПользовательИнформационнойБазы` that a configuration keeps with a user: they live with him, and the program itself acts by `АутентификацияТокеномДоступа` alone (`bearer.rs`).
use crate::interp::{truth, Interp, Res};
use crate::value::Value;

/// How a property is kept.
enum K { Text, Yes, Mode, /** Read and never kept: nothing is known. */ None, /** `Структура` without fields. */ Empty }
/// Names in lower case, Russian and English.
const ALL: [(&str, &str, K); 13] = [
    ("имяполитикипаролей", "passwordpolicyname", K::Text), ("адресэлектроннойпочты", "email", K::Text), ("пользовательос", "osuser", K::Text),
    ("запрещеноизменятьпароль", "cannotchangepassword", K::Yes), ("запрещеновосстанавливатьпароль", "cannotrecoverypassword", K::Yes),
    ("аутентификацияopenid", "openidauthentication", K::Yes), ("аутентификацияopenidconnect", "openidconnectauthentication", K::Yes), ("аутентификациятокеномдоступа", "accesstokenauthentication", K::Yes), ("аутентификацияос", "osauthentication", K::Yes),
    ("режимзапуска", "runmode", K::Mode), ("основнойинтерфейс", "defaultinterface", K::None), ("датаустановкипароля", "passwordsettingdate", K::None), ("разделениеданных", "dataseparation", K::Empty),
];
const MODE: &str = "РежимЗапускаКлиентскогоПриложения";
/// Lines `имя=значение`.
pub type More = Vec<(String, String)>;
pub fn read(t: &str) -> More { t.lines().filter_map(|l| l.split_once('=')).map(|(n, v)| (n.into(), v.into())).collect() }
pub fn write(m: &More) -> String { m.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("\n") }
fn find(low: &str) -> Option<&'static (&'static str, &'static str, K)> { ALL.iter().find(|p| p.0 == low || p.1 == low) }

pub(crate) fn get(m: &More, low: &str) -> Option<Value> {
    let (n, _, k) = find(low)?;
    let v = m.iter().find(|x| x.0 == *n).map(|x| x.1.as_str());
    Some(match k {
        K::Text => Value::str(v.unwrap_or("")), K::Yes => Value::Bool(v == Some("1")), K::Mode => Value::Sys(MODE.into(), v.unwrap_or("Авто").into()), K::None => Value::Undefined,
        K::Empty => Value::obj(crate::objects::Obj::Struct(Default::default())),
    })
}
/// `None`: there is no such property.
pub(crate) fn set(i: &Interp, m: &mut More, low: &str, v: &Value) -> Option<Res<()>> {
    let (n, _, k) = find(low)?;
    let t = match k {
        K::Text => match i.text(v) { Ok(t) => t.lines().next().unwrap_or("").to_string(), Err(x) => return Some(Err(x)) },
        K::Yes => match truth(v) { Ok(b) => if b { "1".into() } else { String::new() }, Err(x) => return Some(Err(x)) },
        K::Mode => match v { Value::Sys(t, x) if &**t == MODE => x.to_string(), Value::Undefined => String::new(), _ => return Some(Err("Нужен РежимЗапускаКлиентскогоПриложения".into())) },
        K::None | K::Empty => return Some(Ok(())),
    };
    m.retain(|x| x.0 != *n);
    if !t.is_empty() { m.push((n.to_string(), t)) }
    Some(Ok(()))
}
