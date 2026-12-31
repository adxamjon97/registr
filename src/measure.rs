//! `registr measure`: how long everyday questions to a base take. It only reads.
use crate::interp::Interp;
use crate::meta::{Kind, Role};
use crate::objects::Named;
use crate::ui::asked;
use crate::value::Value;
use std::time::Instant;

/// Each question is asked so many times; the middle one counts.
const TIMES: usize = 5;
/// What the platform promises for a base in a file: one second.
pub const LIMIT: f64 = 1000.0;

/// One question and its time in milliseconds.
#[derive(Clone, Debug)]
pub struct Answer { pub name: String, pub what: &'static str, pub rows: usize, pub milliseconds: f64 }
/// All answers, the slowest first.
#[derive(Clone, Debug)]
pub struct Measured { pub answers: Vec<Answer>, pub limit: f64 }
impl Measured {
    #[must_use]
    pub fn is_slow(&self) -> bool { self.answers.iter().any(|answer| answer.milliseconds > self.limit) }
    /// The table for a person.
    #[must_use]
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let wide = self.answers.iter().map(|answer| answer.name.chars().count()).max().unwrap_or(0).max(10);
        let mut text = String::new();
        let _ = writeln!(text, "{:wide$}  {:28} {:>8} {:>10}", "Объект", "Вопрос", "Строк", "мс");
        for answer in &self.answers {
            let mark = if answer.milliseconds > self.limit { "  дольше предела" } else { "" };
            let _ = writeln!(text, "{:wide$}  {:28} {:>8} {:>10.1}{mark}", answer.name, answer.what, answer.rows, answer.milliseconds);
        }
        let slow = self.answers.iter().filter(|answer| answer.milliseconds > self.limit).count();
        let _ = write!(text, "Вопросов {}, дольше {} мс: {slow}", self.answers.len(), self.limit);
        text
    }
}
/// Reads `--limit 1000`.
pub fn limit_of(words: &[&str]) -> Result<f64, String> {
    match words {
        [] => Ok(LIMIT),
        ["--limit", given] => given.parse().ok().filter(|limit: &f64| limit.is_finite() && *limit > 0.0).ok_or_else(|| format!("--limit: нужно число миллисекунд, а не «{given}»")),
        _ => Err("Есть только --limit <миллисекунды>".into()),
    }
}

impl Interp {
    /// Asks what lists, searches and reports ask for every object of the configuration.
    pub fn measure(&self, limit: f64) -> Result<Measured, String> {
        let mut answers = vec![];
        for object in self.cfg.objects.iter() {
            let name = format!("{}.{}", object.kind.ru(), object.name);
            for (what, text) in questions(object, &name) {
                let params = |found: &Value| -> Vec<Named> { vec![Named { name: "Значение".into(), low: "значение".into(), value: found.clone() }] };
                let sample = match what { "по коду" | "по номеру" => self.sample(&name, if what == "по коду" { "Код" } else { "Номер" })?, _ => Value::Undefined };
                let mut times = vec![];
                let mut rows = 0;
                for _ in 0..TIMES {
                    let start = Instant::now();
                    rows = asked(self, &text, params(&sample)).map_err(|error| format!("{name}, {what}: {error}"))?.rows.len();
                    times.push(start.elapsed().as_secs_f64() * 1000.0);
                }
                times.sort_by(f64::total_cmp);
                answers.push(Answer { name: name.clone(), what, rows, milliseconds: times[TIMES / 2] });
            }
        }
        answers.sort_by(|first, second| second.milliseconds.total_cmp(&first.milliseconds));
        Ok(Measured { answers, limit })
    }
    /// A value that is in the base.
    fn sample(&self, name: &str, field: &str) -> Result<Value, String> {
        let rows = asked(self, &format!("ВЫБРАТЬ ПЕРВЫЕ 1 Объекты.{field} КАК Значение ИЗ {name} КАК Объекты УПОРЯДОЧИТЬ ПО Значение УБЫВ"), vec![])?;
        Ok(rows.rows.first().and_then(|row| row.first()).cloned().unwrap_or(Value::Undefined))
    }
}
fn questions(object: &crate::meta::MetaObj, name: &str) -> Vec<(&'static str, String)> {
    let listed = |role: Role| object.fields.iter().filter(|field| field.role == role && !field.ty.store).map(|field| field.name.as_str()).collect::<Vec<_>>();
    match object.kind {
        Kind::Catalog if object.field("наименование").is_some() => {
            let mut list = vec![
                ("первая страница", format!("ВЫБРАТЬ ПЕРВЫЕ 50 * ИЗ {name} КАК Объекты УПОРЯДОЧИТЬ ПО Объекты.Наименование")),
                ("поиск по части слова", format!("ВЫБРАТЬ ПЕРВЫЕ 50 Объекты.Ссылка ИЗ {name} КАК Объекты ГДЕ Объекты.Наименование ПОДОБНО \"%77%\" УПОРЯДОЧИТЬ ПО Объекты.Наименование")),
            ];
            if object.field("код").is_some() { list.push(("по коду", format!("ВЫБРАТЬ Объекты.Ссылка ИЗ {name} КАК Объекты ГДЕ Объекты.Код = &Значение"))) }
            list
        }
        Kind::Document => {
            let mut list = vec![
                ("последние 50", format!("ВЫБРАТЬ ПЕРВЫЕ 50 * ИЗ {name} КАК Объекты УПОРЯДОЧИТЬ ПО Объекты.Дата УБЫВ")),
                ("число по месяцам", format!("ВЫБРАТЬ НАЧАЛОПЕРИОДА(Объекты.Дата, МЕСЯЦ) КАК Месяц, КОЛИЧЕСТВО(*) КАК Число ИЗ {name} КАК Объекты СГРУППИРОВАТЬ ПО НАЧАЛОПЕРИОДА(Объекты.Дата, МЕСЯЦ)")),
            ];
            if object.field("номер").is_some() { list.push(("по номеру", format!("ВЫБРАТЬ Объекты.Ссылка ИЗ {name} КАК Объекты ГДЕ Объекты.Номер = &Значение"))) }
            list
        }
        Kind::Accum => {
            let (dimensions, resources) = (listed(Role::Dim), listed(Role::Res));
            let (Some(first), Some(resource)) = (dimensions.first(), resources.first()) else { return vec![] };
            let turnover = if object.balance { "Приход" } else { "Оборот" };
            let mut list = vec![
                ("обороты по измерению", format!("ВЫБРАТЬ Обороты.{first}, Обороты.{resource}{turnover} ИЗ {name}.Обороты КАК Обороты")),
                ("обороты по месяцам", format!("ВЫБРАТЬ Обороты.Период, СУММА(Обороты.{resource}{turnover}) КАК Всего ИЗ {name}.Обороты(, , Месяц) КАК Обороты СГРУППИРОВАТЬ ПО Обороты.Период")),
                ("последние движения", format!("ВЫБРАТЬ ПЕРВЫЕ 50 * ИЗ {name} КАК Движения УПОРЯДОЧИТЬ ПО Движения.Период УБЫВ")),
            ];
            if object.balance { list.push(("остатки сейчас", format!("ВЫБРАТЬ Остатки.{first}, Остатки.{resource}Остаток ИЗ {name}.Остатки КАК Остатки"))) }
            list
        }
        Kind::Info if object.periodic => listed(Role::Dim).first().map(|first| vec![("срез последних", format!("ВЫБРАТЬ Срез.{first} ИЗ {name}.СрезПоследних КАК Срез"))]).unwrap_or_default(),
        _ => vec![],
    }
}
