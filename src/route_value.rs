//! `ГрафическаяСхема` as `ПолучитьКартуМаршрута` gives it: the map of a process with the place where the process stood then, and its blocks.
//! A form shows it in a field of a graphical scheme; the block a person has pressed is the `ТекущийЭлемент` of the field.
use crate::form::form;
use crate::interp::{Interp, Res};
use crate::jobs::need;
use crate::meta::Kind;
use crate::objects::Obj;
use crate::own::Own;
use crate::route::{Stand, Step};
use crate::value::Value;
use std::rc::Rc;

/// `process`: none for an empty scheme. `stand`: none for the map without a process.
#[derive(Debug, Default)]
pub struct Plan { pub process: Option<usize>, pub stand: Option<Stand> }
#[derive(Clone, Debug)]
pub enum Scheme { Plan(Rc<Plan>), /** `ЭлементыГрафическойСхемы` */ Blocks(Rc<Plan>), Block(Rc<Plan>, usize, Step) }
impl PartialEq for Scheme {
    fn eq(&self, o: &Scheme) -> bool { match (self, o) { (Scheme::Plan(a), Scheme::Plan(b)) | (Scheme::Blocks(a), Scheme::Blocks(b)) => Rc::ptr_eq(a, b), (Scheme::Block(a, x, _), Scheme::Block(b, y, _)) => x == y && a.process == b.process, _ => false } }
}
impl Scheme {
    pub fn type_name(&self) -> &'static str {
        match self {
            Scheme::Plan(_) => "ГрафическаяСхема", Scheme::Blocks(_) => "ЭлементыГрафическойСхемы",
            Scheme::Block(_, _, s) => match s {
                Step::Start => "ЭлементГрафическойСхемыСтарт", Step::Task => "ЭлементГрафическойСхемыДействие", Step::Condition => "ЭлементГрафическойСхемыУсловие", Step::Switch => "ЭлементГрафическойСхемыВыборВарианта",
                Step::Split => "ЭлементГрафическойСхемыРазделение", Step::Join => "ЭлементГрафическойСхемыСлияние", Step::Action => "ЭлементГрафическойСхемыОбработка", Step::Nested => "ЭлементГрафическойСхемыВложенныйБизнесПроцесс", Step::End => "ЭлементГрафическойСхемыЗавершение",
            },
        }
    }
}
pub(crate) fn plan(process: Option<usize>, stand: Option<Stand>) -> Value { value(Scheme::Plan(Rc::new(Plan { process, stand }))) }
fn value(s: Scheme) -> Value { Value::obj(Obj::Own(Own::Scheme(s))) }

impl Interp {
    fn scheme_at(&self, p: &Rc<Plan>, k: usize) -> Option<Value> { let s = self.route(p.process?)?.0.points.get(k)?.step; Some(value(Scheme::Block(p.clone(), k, s))) }
    pub(crate) fn scheme_get(&self, s: &Scheme, low: &str) -> Option<Value> {
        match s {
            Scheme::Plan(p) => matches!(low, "элементыграфическойсхемы" | "graphicalschemaitems").then(|| value(Scheme::Blocks(p.clone()))),
            Scheme::Blocks(p) => { let k = self.route(p.process?)?.0.points.iter().position(|x| x.name.to_lowercase() == low)?; self.scheme_at(p, k) }
            Scheme::Block(p, k, _) => {
                let (r, points) = self.route(p.process?)?;
                let x = r.points.get(*k)?;
                Some(match low { "имя" | "name" => Value::str(&x.name), "текст" | "text" => Value::str(x.shown()), "значение" | "value" => Value::Ref(points, x.id), _ => return None })
            }
        }
    }
    pub(crate) fn scheme_nth(&self, s: &Scheme, k: usize) -> Option<Value> { if let Scheme::Blocks(p) = s { self.scheme_at(p, k) } else { None } }
    pub(crate) fn scheme_call(&self, s: &Scheme, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Scheme::Blocks(p) = s else { return Ok(None) };
        Ok(Some(match low {
            "количество" | "count" => Value::int(p.process.and_then(|m| self.route(m)).map_or(0, |r| r.0.points.len()) as i64),
            "найти" | "find" => self.scheme_get(s, &self.text(need(a, 0)?)?.to_lowercase()).unwrap_or(Value::Undefined),
            "получить" | "get" => self.scheme_at(p, crate::interp::idx(need(a, 0)?)?).ok_or("Индекс находится за границами коллекции")?,
            _ => return Ok(None),
        }))
    }
    /// `ПолучитьКартуМаршрута`: of a manager without `id`, else of a process that is written.
    pub(crate) fn route_map(&self, process: usize, id: Option<&[u8; 16]>) -> Res {
        if self.meta(process).kind != Kind::Process { return Err("Метод объекта не обнаружен (ПолучитьКартуМаршрута)".into()) }
        Ok(plan(Some(process), id.map(|id| self.way_of(process, id)).transpose()?))
    }
    pub fn is_scheme(&self, o: &Rc<Obj>, item: usize) -> bool { matches!(form(o).items.borrow()[item].tag.as_str(), "GraphicalSchemaField" | "ПолеГрафическойСхемы") }
    /// What the field shows now.
    pub fn scheme_shown(&self, o: &Rc<Obj>, item: usize) -> Option<Rc<Plan>> {
        let p = form(o).items.borrow()[item].path.clone();
        match self.path_value(o, &p).ok()? { Value::Obj(x) => if let Obj::Own(Own::Scheme(Scheme::Plan(p))) = &*x { Some(p.clone()) } else { None }, _ => None }
    }
    /// The block that is chosen in the field; one of another process is none.
    pub fn scheme_block(&self, o: &Rc<Obj>, item: usize) -> Option<usize> {
        let p = self.scheme_shown(o, item)?;
        form(o).items.borrow()[item].look.iter().find_map(|x| match &x.1 { Value::Obj(v) if x.0 == CHOSEN => if let Obj::Own(Own::Scheme(Scheme::Block(q, k, _))) = &**v { (q.process == p.process).then_some(*k) } else { None }, _ => None })
    }
    pub(crate) fn scheme_current(&self, o: &Rc<Obj>, item: usize) -> Value { self.scheme_shown(o, item).and_then(|p| self.scheme_at(&p, self.scheme_block(o, item)?)).unwrap_or(Value::Undefined) }
    /// The person presses a block, or an empty place; twice: `Выбор(Элемент, СтандартнаяОбработка)`.
    pub fn press_block(&self, o: &Rc<Obj>, item: usize, block: Option<usize>, twice: bool) -> Res<()> {
        let v = self.scheme_shown(o, item).and_then(|p| self.scheme_at(&p, block?));
        {
            let mut all = form(o).items.borrow_mut();
            all[item].look.retain(|x| x.0 != CHOSEN);
            if let Some(v) = v { all[item].look.push((CHOSEN.into(), v)) }
        }
        form(o).current.set(Some(item));
        self.fire(o, item, "onactivate", vec![Self::item_value(o, item)])?;
        if twice && block.is_some() { self.fire(o, item, "selection", vec![Self::item_value(o, item), Value::Bool(true)])?; }
        Ok(())
    }
}
const CHOSEN: &str = "\0block";
