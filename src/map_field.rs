//! `ГеографическаяСхема` and the field of a form that shows it. 1C describes a scheme by layers; ours is a small set of its own: `Значения` (a map of codes and numbers), `Уровень`, `Область`, `ВыбранныеОбласти`, `ПодписиЗначений`.
//! What a person has chosen and where he has stopped is remembered for his form. `ЗагрузитьКартуОбласти` keeps a detailed map of an area in the cache folder; nothing is taken from the network without an address in the module.
use crate::form::form;
use crate::interp::{struct_put, Interp, Res};
use crate::jobs::{given, need};
use crate::jwt::J;
use crate::map::{place, world, Level, Point, Show, View};
use crate::objects::Obj;
use crate::settings::Store;
use crate::value::Value;
use rust_decimal::prelude::ToPrimitive;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What the field shows now. Codes the map does not know are left out.
#[derive(Clone, Default)]
pub struct Shown { pub values: HashMap<u32, f64>, pub level: Level, pub area: Option<u32>, pub chosen: Vec<u32>, /** Numbers stand on areas. */ pub labels: bool }
impl Shown {
    /// What the map tells about an area: its own number, else the sum of its parts.
    pub fn value(&self, k: u32) -> Option<f64> {
        if let Some(v) = self.values.get(&k) { return Some(*v) }
        let w = world();
        w.kids(k).iter().filter_map(|x| self.value(*x)).fold(None, |a, x| Some(a.unwrap_or(0.0) + x))
    }
    pub fn show(&self) -> Show { Show { level: self.level, area: self.area, deepest: self.values.keys().map(|k| world().area(*k).kind).max().unwrap_or(crate::map::DISTRICT) } }
    /// How the field opens: what the module asks for, else all that has numbers, else the world.
    pub fn home(&self, w: f32, h: f32) -> View {
        let map = world();
        if let Some(a) = self.area { return View::fit(map.area(a).main, w, h) }
        let top = |k: u32| std::iter::successors(Some(k), |k| map.area(*k).parent).last().unwrap_or(k);
        let mut tops = self.values.keys().map(|k| top(*k));
        match tops.next() { Some(t) if tops.all(|x| x == t) => View::fit(map.area(t).main, w, h), _ => View::whole(w, h) }
    }
}
/// A detailed map: lines and names of a GeoJSON file.
#[derive(Default)]
pub struct Detail { pub lines: Vec<([f32; 4], Vec<Point>)>, pub names: Vec<(Point, String)> }
/// No file of a detailed map is greater.
const MOST: u64 = 16 << 20;
const SEEN: &str = "\0map";

impl Detail {
    pub fn read(text: &str) -> Result<Detail, String> {
        let j = J::read(text)?;
        let mut d = Detail::default();
        match j.str("type") {
            Some("FeatureCollection") => for f in j.items("features") { d.feature(f)? },
            Some("Feature") => d.feature(&j)?,
            _ => return Err(t!("Это не карта GeoJSON").into()),
        }
        if d.lines.is_empty() && d.names.is_empty() { return Err(t!("В карте GeoJSON нет ни линий, ни названий").into()) }
        Ok(d)
    }
    fn feature(&mut self, f: &J) -> Result<(), String> {
        let name = f.get("properties").and_then(|p| [&*format!("name:{}", crate::tr::code()), "name"].iter().find_map(|n| p.str(n))).unwrap_or("").to_string();
        let from = self.lines.len();
        let Some(g) = f.get("geometry") else { return Ok(()) };
        let spot = self.geometry(g, 0)?;
        if !name.is_empty() { if let Some(p) = spot.or_else(|| self.lines.get(from).map(|l| l.1[l.1.len() / 2])) { self.names.push((p, name)) } }
        Ok(())
    }
    /// Gives the place of a point.
    fn geometry(&mut self, g: &J, deep: usize) -> Result<Option<Point>, String> {
        if deep > 4 { return Ok(None) }
        let at = g.get("coordinates");
        match g.str("type") {
            Some("Point") => return point(at.ok_or("GeoJSON")?).map(Some),
            Some("GeometryCollection") => for x in g.items("geometries") { self.geometry(x, deep + 1)?; },
            Some("LineString" | "Polygon" | "MultiLineString" | "MultiPolygon") => if let Some(c) = at { self.lines_of(c)? },
            _ => {}
        }
        Ok(None)
    }
    fn lines_of(&mut self, c: &J) -> Result<(), String> {
        let J::List(l) = c else { return Err(t!("Это не карта GeoJSON").into()) };
        if !matches!(l.first(), Some(J::List(p)) if matches!(p.first(), Some(J::Num(_)))) { for x in l { self.lines_of(x)? } return Ok(()) }
        let p = l.iter().map(point).collect::<Result<Vec<_>, _>>()?;
        if p.len() > 1 { self.lines.push((p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]), p)) }
        Ok(())
    }
}
fn point(j: &J) -> Result<Point, String> {
    let n = |k: usize, most: f64| if let J::List(l) = j { if let Some(J::Num(n)) = l.get(k) { n.to_f64().filter(|x| x.abs() <= most) } else { None } } else { None };
    match (n(0, 180.0), n(1, 90.0)) { (Some(x), Some(y)) => { let p = place(x, y); Ok([p.0 as f32, p.1 as f32]) } _ => Err(t!("В карте GeoJSON неверные координаты: нужны долгота и широта").into()) }
}
fn folder() -> std::path::PathBuf { crate::source::cache().join("maps") }
thread_local! { static DETAILS: RefCell<HashMap<u32, Option<Rc<Detail>>>> = RefCell::default() }
/// The detailed map of an area that was loaded once, today or earlier.
pub fn detail(k: u32) -> Option<Rc<Detail>> {
    if let Some(d) = DETAILS.with(|d| d.borrow().get(&k).cloned()) { return d }
    let d = std::fs::read_to_string(folder().join(format!("{}.geojson", world().area(k).code))).ok().and_then(|t| Detail::read(&t).ok()).map(Rc::new);
    DETAILS.with(|x| x.borrow_mut().insert(k, d.clone()));
    d
}

impl Interp {
    pub fn is_map(&self, o: &Rc<Obj>, item: usize) -> bool { matches!(form(o).items.borrow()[item].tag.as_str(), "GeographicalSchemaField" | "ПолеГеографическойСхемы") }
    fn scheme(&self, o: &Rc<Obj>, item: usize) -> Option<Value> { let p = form(o).items.borrow()[item].path.clone(); self.path_value(o, &p).ok().filter(|v| matches!(v, Value::Obj(x) if matches!(&**x, Obj::Props("ГеографическаяСхема", _)))) }
    fn codes(&self, v: &Value) -> Vec<u32> { match v { Value::Obj(a) => match &**a { Obj::Array(a) => a.borrow().iter().filter_map(|c| if let Value::Str(c) = c { world().by_code(c) } else { None }).collect(), Obj::Fixed(x) => self.codes(&Value::Obj(x.clone())), _ => vec![] }, _ => vec![] } }
    pub fn map_shown(&self, o: &Rc<Obj>, item: usize) -> Shown {
        let Some(s) = self.scheme(o, item) else { return Shown { labels: true, ..Default::default() } };
        let get = |n: &str| self.get(&s, n).unwrap_or(Value::Undefined);
        let text = |n: &str| if let Value::Str(t) = get(n) { t.trim().to_string() } else { String::new() };
        let mut values = HashMap::new();
        let v = get("значения");
        if let Value::Obj(m) = &v { let m = if let Obj::Fixed(x) = &**m { x } else { m }; if let Obj::Map(m) = &**m { for (c, n) in m.borrow().items.iter().flatten() { if let (Value::Str(c), Value::Num(n)) = (c, n) { if let (Some(k), Some(n)) = (world().by_code(c), n.to_f64()) { values.insert(k, n); } } } } }
        let level = match text("уровень").to_lowercase().as_str() { "страны" | "countries" => Level::Countries, "области" | "regions" => Level::Regions, "районы" | "districts" => Level::Districts, _ => Level::Auto };
        Shown { values, level, area: world().by_code(&text("область")), chosen: self.codes(&get("выбранныеобласти")), labels: !matches!(get("подписизначений"), Value::Bool(false)) }
    }
    /// The person presses an area; `many`: the others stay chosen. `Выбор(Элемент, КодОбласти, СтандартнаяОбработка)` may forbid it, `ПриИзменении` comes after.
    pub fn press_area(&self, o: &Rc<Obj>, item: usize, area: u32, many: bool) -> Res<()> {
        let code = Value::str(&world().area(area).code);
        for e in ["selection", "areaselection"] { if !matches!(self.fire(o, item, e, vec![Self::item_value(o, item), code.clone(), Value::Bool(true)])?[2], Value::Bool(true)) { return Ok(()) } }
        let Some(s) = self.scheme(o, item) else { return Ok(()) };
        let mut c = self.codes(&self.get(&s, "выбранныеобласти")?);
        let had = c.contains(&area);
        let again = had && (many || c.len() == 1);
        c.retain(|x| many && *x != area);
        if !again { c.push(area) }
        self.set(&s, "выбранныеобласти", Value::obj(Obj::Array(RefCell::new(c.iter().map(|k| Value::str(&world().area(*k).code)).collect()))))?;
        self.fire(o, item, "onchange", vec![Self::item_value(o, item)])?;
        Ok(())
    }
    fn maps_of(&self, o: &Rc<Obj>) -> String { format!("{}/Карты", form(o).def.name) }
    /// Where the person has stopped the last time: the centre and the scale; nothing when the module asks for another area now.
    pub fn map_seen(&self, o: &Rc<Obj>, item: usize) -> Option<(f64, f64, f64)> {
        let v = form(o).items.borrow()[item].look.iter().find(|x| x.0 == SEEN)?.1.clone();
        let n = |p: &str| if let Ok(Value::Num(n)) = self.get(&v, p) { n.to_f64() } else { None };
        let area = |v: &Value| self.get(v, "область").ok().and_then(|a| self.text(&a).ok()).unwrap_or_default();
        if self.scheme(o, item).is_some_and(|s| area(&s) != area(&v)) { return None }
        Some((n("x")?, n("y")?, n("масштаб")?)).filter(|s| s.2 > 0.0)
    }
    /// Keeps it for the next opening; `None`: the usual view, only the choice is kept. A base that is busy only means that it is not remembered.
    pub fn keep_map(&self, o: &Rc<Obj>, item: usize, at: Option<(f64, f64, f64)>) -> Res<()> {
        let Some(s) = self.scheme(o, item) else { return Ok(()) };
        let v = RefCell::new(vec![]);
        if let Some((x, y, z)) = at { for (n, k) in [("X", x), ("Y", y), ("Масштаб", z)] { struct_put(&v, n, rust_decimal::Decimal::from_f64_retain(k).map_or(Value::Undefined, |d| Value::Num(d.round_dp(9))))? } }
        for n in ["Область", "ВыбранныеОбласти"] { struct_put(&v, n, self.get(&s, &n.to_lowercase())?)? }
        let v = Value::obj(Obj::Struct(v));
        let name = { let i = &mut form(o).items.borrow_mut()[item]; i.look.retain(|x| x.0 != SEEN); i.look.push((SEEN.into(), v.clone())); i.name.clone() };
        if self.can_named("saveuserdata", "configuration.") { let _ = self.keep_settings(&[(Store::System, &self.maps_of(o), &name, Some(v))]); }
        Ok(())
    }
    /// Before `ПриСозданииНаСервере`, as with groups: the module may still say otherwise.
    pub(crate) fn begin_maps(&self, o: &Rc<Obj>) -> Res<()> {
        let n = form(o).items.borrow().len();
        if !(0..n).any(|k| self.is_map(o, k)) { return Ok(()) }
        for (name, v) in self.settings(Store::System, &self.maps_of(o))? {
            let Some(k) = (0..n).find(|k| self.is_map(o, *k) && form(o).items.borrow()[*k].name == name) else { continue };
            if let (Some(s), Ok(c)) = (self.scheme(o, k), self.get(&v, "выбранныеобласти")) { self.set(&s, "выбранныеобласти", c)?; }
            form(o).items.borrow_mut()[k].look.push((SEEN.into(), v));
        }
        Ok(())
    }
    /// `НазваниеОбластиКарты(КодОбласти, КодЯзыка)`: how the map calls an area, in the language of the session if none is given; an empty text for a code it does not know.
    /// `ЗагрузитьКартуОбласти(КодОбласти, Адрес, SHA256)`: a GeoJSON file of the disk or of an https address; the sum may be left out for a file only. Gives how many lines and names there are.
    pub(crate) fn map_function(&self, low: &str, a: &[Value]) -> Option<Res> {
        if matches!(low, "названиеобластикарты" | "mapareaname") {
            return Some((|| {
                let code = self.text(need(a, 0)?)?;
                let lang = given(a, 1).map_or_else(|| Ok(self.lang()), |v| self.text(v))?.trim().to_lowercase();
                Ok(Value::str(world().by_code(&code).map_or("", |k| world().name(k, &lang))))
            })())
        }
        if !matches!(low, "загрузитькартуобласти" | "loadareamap") { return None }
        let go = || -> Res {
            let (code, from) = (self.text(need(a, 0)?)?, self.text(need(a, 1)?)?);
            let sum = given(a, 2).map_or(Ok(String::new()), |v| self.text(v))?.trim().to_lowercase();
            let k = world().by_code(&code).ok_or_else(|| t!("Нет области с кодом «{code}»", code))?;
            let to = folder().join(format!("{}.geojson", world().area(k).code));
            let digest = |b: &[u8]| { use sha2::Digest; crate::value::hex(&sha2::Sha256::digest(b)) };
            let count = |d: &Detail| Value::int((d.lines.len() + d.names.len()) as i64);
            // it is here already: the network is not needed
            if !sum.is_empty() && std::fs::read(&to).is_ok_and(|b| digest(&b) == sum) { if let Some(d) = detail(k) { return Ok(count(&d)) } }
            let bytes = if from.contains("://") {
                if sum.len() != 64 { return Err(t!("Для карты из сети нужна её сумма SHA-256").into()) }
                std::fs::create_dir_all(folder()).map_err(|x| format!("{}: {x}", folder().display()))?;
                let part = folder().join(format!("{}.part", crate::value::hex(&crate::db::new_id())));
                let r = crate::http_client::fetch_file(&from, vec![("Accept".into(), "application/geo+json, application/json".into())], &part, MOST).and_then(|c| if c == 200 { std::fs::read(&part).map_err(|x| x.to_string()) } else { Err(t!("Сервер карты ответил: {c}", c)) });
                let _ = std::fs::remove_file(&part);
                r?
            } else {
                crate::allow::read(&from)?;
                let size = std::fs::metadata(&from).map_err(|x| format!("{from}: {x}"))?.len();
                if size > MOST { return Err(t!("Карта больше 16 МБ").into()) }
                std::fs::read(&from).map_err(|x| format!("{from}: {x}"))?
            };
            if !sum.is_empty() && digest(&bytes) != sum { return Err(t!("Карта не принята: сумма SHA-256 другая").into()) }
            let d = Rc::new(Detail::read(std::str::from_utf8(&bytes).map_err(|_| t!("Это не карта GeoJSON"))?)?);
            std::fs::create_dir_all(folder()).and_then(|_| std::fs::write(&to, &bytes)).map_err(|x| format!("{}: {x}", to.display()))?;
            DETAILS.with(|x| x.borrow_mut().insert(k, Some(d.clone())));
            Ok(count(&d))
        };
        Some(go())
    }
}
