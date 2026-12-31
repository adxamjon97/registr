//! Scales: a weight from the device, and one that stands in the bar code of a label. `ПолучитьВесСВесов`, `РазобратьВесовойШтрихкод`.
use crate::devices::{Devices, Scales, Talk};
use crate::files::{Code, decode};
use crate::interp::{Interp, Res, struct_put};
use crate::jobs::need;
use crate::objects::Obj;
use crate::port::Port;
use crate::value::Value;
use rust_decimal::Decimal;
use std::cell::RefCell;
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
/// How long the plate may swing.
const PATIENCE: Duration = Duration::from_secs(3);
const ENQ: u8 = 0x05;
const ACK: u8 = 0x06;
const DC1: u8 = 0x11;
const STX: u8 = 0x02;
const ETX: u8 = 0x03;

/// Kilograms, and whether the plate stands still.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weight { pub kilograms: Decimal, pub is_still: bool }

/// Reads «ST,GS,+  1.245kg» and what is like it: the number, the unit after it, words that say that the plate moves.
fn weight(line: &str) -> Option<Weight> {
    let line = line.trim().replace(',', if line.matches(',').count() == 1 && !line.contains('.') { "." } else { " " }).to_lowercase();
    let start = line.find(|sign: char| sign.is_ascii_digit())?;
    let end = line[start..].find(|sign: char| !sign.is_ascii_digit() && sign != '.').map_or(line.len(), |at| start + at);
    let number: Decimal = line[start..end].trim_end_matches('.').parse().ok()?;
    let unit = line[end..].trim_start();
    // grams are said by small scales; no unit at all means kilograms
    let is_grams = unit.starts_with('g') || (unit.starts_with('г') && !unit.starts_with("гк"));
    let kilograms = if is_grams { number / Decimal::ONE_THOUSAND } else { number };
    let is_below = line[..start].trim_end().ends_with('-');
    let is_moving = line[..start].split(|sign: char| !sign.is_alphanumeric()).any(|word| matches!(word, "us" | "u" | "ol" | "s d" | "sd"));
    Some(Weight { kilograms: if is_below { -kilograms } else { kilograms }.normalize(), is_still: !is_moving })
}

/// The answer of CAS between STX and ETX: the state, the sign, six places of the number, two of the unit, a sum of all.
fn cas(answer: &[u8]) -> Option<Weight> {
    let start = answer.iter().position(|byte| *byte == STX)? + 1;
    let body = answer.get(start..start + 11).filter(|_| answer.get(start + 11) == Some(&ETX))?;
    if body[..10].iter().fold(0, |sum, byte| sum ^ byte) != body[10] { return None }
    let told = decode(&body[1..10], Code::Oem);
    // a number without a point is in grams
    let mut found = weight(&told)?;
    if !told.contains('.') && !told.to_lowercase().contains(" g") { found.kilograms = (found.kilograms / Decimal::ONE_THOUSAND).normalize() }
    Some(Weight { is_still: body[0] == b'S', ..found })
}

/// One answer of the scales; `None`: nothing that can be read came.
fn once(port: &mut Port, set: &Scales, time: Duration) -> R<Option<Weight>> {
    match set.talk {
        Talk::Line => {
            if !set.ask.is_empty() { port.write(format!("{}\r\n", set.ask).as_bytes())? }
            Ok(port.next_line(time)?.as_deref().and_then(weight))
        }
        Talk::Cas => {
            port.write(&[ENQ])?;
            if port.read(time, Some(1))? != [ACK] { return Ok(None) }
            port.write(&[DC1])?;
            Ok(cas(&port.read(time, Some(15))?))
        }
    }
}

impl Scales {
    /// The weight when the plate stands still.
    ///
    /// # Errors
    /// The scales are silent, or the plate moves all the time.
    pub fn weigh(&self) -> R<Weight> {
        if self.place.address.trim().is_empty() { return Err(t!("Весы не выбраны").into()) }
        let mut port = Port::device(&self.place.target(), self.place.speed, Code::Oem)?;
        let end = Instant::now() + PATIENCE;
        let mut last = None;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            let Some(found) = once(&mut port, self, left.min(Duration::from_secs(1)))? else { continue };
            if found.is_still { return Ok(found) }
            last = Some(found);
        }
        Err(if last.is_some() { t!("Груз на весах не успокоился") } else { t!("Весы не отвечают: проверьте порт, скорость и обмен") }.into())
    }
}

/// The goods code and kilograms of `21 00123 01245 K`: the prefix, five digits of the goods, five of grams, the check digit.
fn marked(code: &str, prefix: u32) -> Option<(String, Decimal)> {
    let digits: Vec<u32> = code.trim().chars().map(|sign| sign.to_digit(10)).collect::<Option<_>>()?;
    let sum: u32 = digits.iter().enumerate().map(|(at, digit)| digit * if at % 2 == 0 { 1 } else { 3 }).sum();
    if digits.len() != 13 || sum % 10 != 0 || digits[0] * 10 + digits[1] != prefix { return None }
    let code = code.trim();
    Some((code[2..7].into(), Decimal::new(code[7..12].parse().ok()?, 3).normalize()))
}

impl Interp {
    pub(crate) fn device_function(&self, low: &str, given_values: &[Value]) -> Option<Res<Value>> {
        Some(match low {
            "получитьвессвесов" | "getscalesweight" => self.weight_now(),
            "разобратьвесовойштрихкод" | "parseweightbarcode" => self.weight_of(given_values),
            "показатьпокупателю" | "showtocustomer" => self.show_to_customer(given_values),
            _ => return None,
        })
    }

    fn weight_now(&self) -> Res<Value> {
        let set = Devices::here().scales.ok_or_else(|| t!("Весы не настроены: откройте «Настройки», «Устройства»").to_string())?;
        Ok(Value::Num(set.weigh()?.kilograms))
    }

    /// `Код` and `Вес`; `Неопределено` for a usual code.
    fn weight_of(&self, given_values: &[Value]) -> Res<Value> {
        let code = self.text(need(given_values, 0)?)?;
        let prefix = Devices::here().scales.map_or(Some(Scales::default().prefix), |set| set.is_marked.then_some(set.prefix));
        let Some((goods, kilograms)) = prefix.and_then(|prefix| marked(&code, prefix)) else { return Ok(Value::Undefined) };
        let fields = RefCell::new(vec![]);
        struct_put(&fields, "Код", Value::str(&goods))?;
        struct_put(&fields, "Вес", Value::Num(kilograms))?;
        Ok(Value::obj(Obj::Struct(fields)))
    }
}

#[cfg(test)]
#[path = "scales_tests.rs"]
mod tests;
