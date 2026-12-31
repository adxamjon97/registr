//! The second screen of a cash desk: what is bought, how much it is, and a code to pay by. `ПоказатьПокупателю`.
use crate::barcode::{Code, Kind};
use crate::interp::{Interp, Res};
use crate::jobs::given;
use crate::objects::Obj;
use crate::value::Value;
use std::rc::Rc;

/// `code`: the text of a QR code to pay by; empty: there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bill { pub lines: Vec<(String, String)>, pub total: String, pub code: String }
impl Bill {
    /// What the window shows when a person tries the screen.
    #[must_use]
    pub fn sample() -> Bill {
        Bill { lines: vec![(t!("Чай чёрный, 2 шт").into(), "30\u{a0}000".into()), (t!("Сахар, 1 кг").into(), "14\u{a0}000".into())], total: "44\u{a0}000".into(), code: "https://example.ru/pay/154".into() }
    }
}

impl Interp {
    /// What the customer sees now; `None`: the screen is free.
    #[must_use]
    pub fn bill(&self) -> Option<Bill> { self.customer.borrow().clone() }

    /// Rows, the total, the text of a code. The first two columns of a row are shown; nothing at all clears the screen.
    pub(crate) fn show_to_customer(&self, given_values: &[Value]) -> Res<Value> {
        let some = |at: usize| given(given_values, at).filter(|value| !matches!(value, Value::Undefined));
        if some(0).is_none() && some(1).is_none() { *self.customer.borrow_mut() = None; return Ok(Value::Undefined) }
        let words = |at: usize| some(at).map_or(Ok(String::new()), |value| self.text(value));
        let bill = Bill { lines: some(0).map_or(Ok(vec![]), |value| self.lines_of(value))?, total: words(1)?, code: words(2)? };
        if !bill.code.is_empty() { Code::new(Kind::Qr, &bill.code).draw()?; }
        *self.customer.borrow_mut() = Some(bill);
        Ok(Value::Undefined)
    }

    fn lines_of(&self, rows: &Value) -> Res<Vec<(String, String)>> {
        let wrong = || t!("Строки для покупателя: нужен массив структур или таблица значений").to_string();
        let Value::Obj(object) = rows else { return Err(wrong().into()) };
        let all: Vec<Value> = match &**object {
            Obj::Array(items) => items.borrow().clone(),
            Obj::Table(table) => table.rows.borrow().iter().map(|row| Value::Obj(Rc::clone(row))).collect(),
            _ => return Err(wrong().into()),
        };
        all.iter().map(|row| {
            let Value::Obj(row) = row else { return Err(wrong().into()) };
            let cells: Vec<Value> = match &**row {
                Obj::Struct(fields) => fields.borrow().iter().take(2).map(|field| field.value.clone()).collect(),
                Obj::Row(_, cells) => cells.borrow().iter().take(2).cloned().collect(),
                _ => return Err(wrong().into()),
            };
            let cell = |at: usize| cells.get(at).map_or(Ok(String::new()), |value| self.text(value));
            Ok((cell(0)?, cell(1)?))
        }).collect()
    }
}
