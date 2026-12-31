//! What a thing with parents says about them: `Уровень()`, `ПолноеНаименование()`, `ПолныйКод()`, `ПринадлежитЭлементу()` of a reference and of an object.
use crate::interp::{Interp, Res};
use crate::value::Value;

impl Interp {
    /// `None`: this kind of things has no parents, or it is another method.
    pub(crate) fn above_call(&self, v: &Value, meta: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        if !matches!(low, "уровень" | "level" | "полноенаименование" | "fulldescr" | "полныйкод" | "fullcode" | "принадлежитэлементу" | "belongstoitem") || self.meta(meta).field("родитель").is_none() { return Ok(None) }
        let up = self.parents(v)?;
        let joined = |field: &str| -> Res {
            let all: Vec<String> = up.iter().rev().chain([v]).map(|x| self.get(x, field).and_then(|t| self.text(&t)).map(|t| t.trim().to_string())).collect::<Res<_>>()?;
            Ok(Value::str(&all.join("/")))
        };
        Ok(Some(match low {
            "уровень" | "level" => Value::int(up.len() as i64),
            "полноенаименование" | "fulldescr" => joined("наименование")?,
            "полныйкод" | "fullcode" => joined("код")?,
            _ => { let of = a.first().ok_or("Недостаточно фактических параметров")?; Value::Bool(up.iter().any(|x| x.eq(of))) }
        }))
    }
    /// From the nearest one to the root; a ring in the data does not go on without end.
    fn parents(&self, v: &Value) -> Res<Vec<Value>> {
        let mut all: Vec<Value> = vec![];
        let mut at = self.get(v, "родитель")?;
        while matches!(&at, Value::Ref(_, id) if *id != [0; 16]) && !all.iter().any(|x| x.eq(&at)) {
            let next = self.get(&at, "родитель")?;
            all.push(std::mem::replace(&mut at, next));
        }
        Ok(all)
    }
}
