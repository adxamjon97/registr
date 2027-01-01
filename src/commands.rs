//! Commands the configuration describes: common ones and those of objects. Where they are shown, to whom, and how they run.
use crate::form::{form, kind};
use crate::interp::{struct_put, truth, Interp, Res};
use crate::meta::{child, parse, read, txt, type_of, Config, N};
use crate::objects::Obj;
use crate::value::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// `ОбщаяКоманда`, or a command of an object.
#[derive(Debug)]
pub struct Action {
    /// `CommonCommand.Печать`, `Catalog.Товары.Command.Этикетка`, and the same in lower case, as rights and command interfaces have it.
    pub name: String, pub path: String, pub title: String, pub tip: String,
    /// `ActionsPanelTools`, `CommandGroup.Обмен`
    pub group: String, /** `StdPicture.Print` */ pub picture: String,
    /// It waits for a parameter; `takes`: things of which kinds it may be, `many`: several at once.
    pub waits: bool, pub takes: Vec<usize>, pub many: bool,
    /// Whose command it is.
    pub meta: Option<usize>,
}
/// Groups of the platform: name, title, whether it is in forms.
const GROUPS: [(&str, &str, bool); 11] = words!([
    ("NavigationPanelImportant", "Важное", false), ("NavigationPanelOrdinary", "Перейти", false), ("NavigationPanelSeeAlso", "См. также", false),
    ("ActionsPanelCreate", "Создать", false), ("ActionsPanelReports", "Отчёты", false), ("ActionsPanelTools", "Сервис", false),
    ("FormCommandBarImportant", "", true), ("FormCommandBarCreateBasedOn", BASIS, true),
    ("FormNavigationPanelImportant", "Важное", true), ("FormNavigationPanelGoTo", "Перейти", true), ("FormNavigationPanelSeeAlso", "См. также", true),
]);
pub const BASIS: &str = words!("Создать на основании");
/// A place of a command: its order among the others, its title, whether it is in forms.
#[derive(Clone, Debug, PartialEq)]
pub struct Place { at: usize, pub title: String, form: bool }

fn action(cfg: &Config, o: N, above: &str, meta: Option<usize>) -> Option<Action> {
    let p = child(o, "Properties")?;
    let n = txt(p, "Name");
    if n.is_empty() { return None }
    let (name, ty) = (format!("{above}{n}"), child(p, "CommandParameterType"));
    let title = child(p, "Synonym").map(|s| cfg.say(s)).filter(|s| !s.is_empty()).unwrap_or_else(|| crate::ui::label(&n));
    Some(Action { path: name.to_lowercase(), name, title, tip: child(p, "ToolTip").map(|s| cfg.say(s)).unwrap_or_default(), group: txt(p, "Group"), picture: child(p, "Picture").map(|x| txt(x, "Ref")).unwrap_or_default(),
        waits: ty.is_some_and(|t| t.children().any(|x| x.is_element())), takes: ty.map(|t| type_of(cfg, t).refs).unwrap_or_default(), many: txt(p, "ParameterUseMode") == "Multiple", meta })
}
/// Commands in the file of an object.
pub(crate) fn of_object(cfg: &Config, m: usize, o: N) -> Vec<Action> {
    let x = &cfg.objects[m];
    child(o, "ChildObjects").into_iter().flat_map(|c| c.children()).filter(|c| c.tag_name().name() == "Command").filter_map(|c| action(cfg, c, &format!("{}.{}.Command.", x.kind.tag(), x.name), Some(m))).collect()
}
/// The first thing in every file of a folder.
fn each(cfg: &Config, folder: &str, mut f: impl FnMut(N)) -> Result<(), String> {
    let dir = cfg.root.join(folder);
    for n in crate::metadata::names(&dir) {
        let p = dir.join(format!("{n}.xml"));
        let t = read(&p)?;
        if let Some(o) = parse(&p, &t)?.root_element().children().find(|c| c.is_element()) { f(o) }
    }
    Ok(())
}
pub(crate) fn load(cfg: &mut Config) -> Result<(), String> {
    let (mut all, mut places, mut parts) = (vec![], HashMap::new(), HashMap::<String, Vec<String>>::new());
    each(cfg, "CommonCommands", |o| all.extend(action(cfg, o, "CommonCommand.", None)))?;
    each(cfg, "CommandGroups", |o| {
        let Some(p) = child(o, "Properties") else { return };
        let n = txt(p, "Name");
        let (at, form) = match txt(p, "Category").as_str() { "NavigationPanel" => (2, false), "ActionsPanel" => (5, false), "FormCommandBar" => (6, true), "FormNavigationPanel" => (10, true), _ => return };
        let title = child(p, "Synonym").map(|s| cfg.say(s)).filter(|s| !s.is_empty()).unwrap_or_else(|| crate::ui::label(&n));
        places.insert(format!("commandgroup.{}", n.to_lowercase()), Place { at: at * 1000 + 1 + places.len(), title, form });
    })?;
    each(cfg, "FunctionalOptions", |o| {
        let Some(p) = child(o, "Properties") else { return };
        let n = txt(p, "Name").to_lowercase();
        for x in child(p, "Content").into_iter().flat_map(|c| c.children()).filter_map(|x| x.text()) { parts.entry(x.trim().to_lowercase()).or_default().push(n.clone()) }
    })?;
    for (k, (n, t, form)) in GROUPS.iter().enumerate() { places.insert(n.to_lowercase(), Place { at: k * 1000, title: t.to_string(), form: *form }); }
    cfg.actions.extend(all);
    (cfg.places, cfg.optional) = (places, parts);
    Ok(())
}

impl Interp {
    /// Whether functional options leave a thing of the configuration in sight: one that is on is enough.
    pub(crate) fn optional(&self, path: &str) -> bool {
        self.cfg.optional.get(path).is_none_or(|all| all.iter().any(|n| match self.cfg.options.get(n) {
            Some(Some(c)) => self.freely(|| self.option(n, *c)).and_then(|v| truth(&v)).unwrap_or(true),
            // one that is not kept in a constant is not known here
            _ => true,
        }))
    }
    pub(crate) fn optional_object(&self, m: usize) -> bool { let o = &self.cfg.objects[m]; self.optional(&format!("{}.{}", o.kind.tag().to_lowercase(), o.low)) }
    /// The user may see it, and it is not switched off.
    fn in_sight(&self, a: &Action) -> bool { self.can_named("view", &a.path) && self.optional(&a.path) && a.meta.is_none_or(|m| self.optional_object(m)) }
    /// The commands of a section, in groups. `all`: numbers of commands and groups the command interface gave them, empty: their own.
    pub(crate) fn placed(&self, all: &[(usize, String)]) -> Vec<(String, Vec<usize>)> {
        let mut v: Vec<(&Place, Vec<usize>)> = vec![];
        for (k, g) in all {
            let a = &self.cfg.actions[*k];
            let Some(p) = self.cfg.places.get(&if g.is_empty() { a.group.to_lowercase() } else { g.to_lowercase() }).filter(|p| !p.form && !a.waits) else { continue };
            if v.iter().any(|x| x.1.contains(k)) || !self.in_sight(a) { continue }
            match v.iter_mut().find(|x| x.0 == p) { Some(x) => x.1.push(*k), None => v.push((p, vec![*k])) }
        }
        v.sort_by_key(|x| x.0.at);
        v.into_iter().map(|(p, k)| (crate::tr::tr(&p.title).into(), k)).collect()
    }
    /// Commands for a thing of this kind, in the order of their groups.
    pub fn actions(&self, m: usize) -> Rc<Vec<usize>> {
        if let Some(v) = self.access.fits.borrow().get(&m) { return v.clone() }
        let place = |k: usize| self.cfg.places.get(&self.cfg.actions[k].group.to_lowercase()).filter(|p| p.form);
        let mut v: Vec<usize> = (0..self.cfg.actions.len()).filter(|k| { let a = &self.cfg.actions[*k]; a.takes.contains(&m) && place(*k).is_some() && self.in_sight(a) }).collect();
        v.sort_by_key(|k| place(*k).map(|p| p.at));
        let v = Rc::new(v);
        self.access.fits.borrow_mut().insert(m, v.clone());
        v
    }
    /// The title of the group of a command, empty: it needs none.
    pub fn group_of(&self, k: usize) -> &str { self.cfg.places.get(&self.cfg.actions[k].group.to_lowercase()).map_or("", |p| &p.title) }
    /// A command of the panel of navigation of a form: it leads from a thing to what belongs to it.
    pub fn leads(&self, k: usize) -> bool { self.cfg.places.get(&self.cfg.actions[k].group.to_lowercase()).is_some_and(|p| p.form && p.at >= 8000) }
    /// Those of a form that is open: without what the form hides and what it has as buttons.
    pub fn actions_in(&self, o: &Rc<Obj>) -> Vec<usize> {
        let Some(Value::Ref(m, _)) = self.basis(o) else { return vec![] };
        let f = form(o);
        if f.choosing.get() { return vec![] }
        let items = f.items.borrow();
        self.actions(m).iter().copied().filter(|k| { let p = &self.cfg.actions[*k].path; !f.def.hidden.contains(p) && !items.iter().any(|i| !i.gone && i.command.to_lowercase() == *p) }).collect()
    }
    /// Runs a command for these things, `from`: the form it was pressed in.
    pub fn act_on(&self, k: usize, things: &[Value], from: Option<&Rc<Obj>>) -> Res<()> {
        let a = &self.cfg.actions[k];
        if !a.many && things.len() > 1 { return Err(t!("Команда «{title}» выполняется для одной строки", title = a.title).into()) }
        self.obey(&a.name, if a.many { list(things) } else { things.first().cloned().unwrap_or(Value::Undefined) }, from)
    }
    pub fn act_in(&self, o: &Rc<Obj>, k: usize) -> Res<()> {
        let from = self.basis(o).ok_or(t!("Сначала запишите объект"))?;
        if form(o).dirty.get() && self.main_value(o).is_ok() { return Err(t!("Сначала запишите изменения: команда видит то, что записано").into()) }
        self.act_on(k, &self.all_chosen(o, k, from)?, Some(o))
    }
    /// What a command works on: every chosen row of the list of the form when it takes many, else `from`.
    fn all_chosen(&self, o: &Rc<Obj>, k: usize, from: Value) -> Res<Vec<Value>> {
        let table = if self.cfg.actions[k].many && self.main_value(o).is_err() { self.main_list(o) } else { None };
        let Some(table) = table else { return Ok(vec![from]) };
        let picks = form(o).items.borrow()[table].picks.clone();
        if picks.len() < 2 { return Ok(vec![from]) }
        Ok(self.chosen_rows(o, table, &picks)?.into_iter().filter(|row| matches!(row, Value::Ref(_, id) if *id != [0; 16])).collect())
    }
    /// A button of a form with a command of the configuration.
    pub(crate) fn act_named(&self, o: &Rc<Obj>, name: &str) -> Res<()> {
        let own = || self.main_value(o).ok().and_then(|v| self.get(&v, "ссылка").ok());
        let low = name.to_lowercase();
        let k = self.cfg.actions.iter().position(|a| a.path == low);
        let v = own().or_else(|| self.basis(o)).unwrap_or(Value::Undefined);
        let v = match k.filter(|k| self.cfg.actions[*k].many) { Some(k) => list(&self.all_chosen(o, k, v)?), None => v };
        self.obey(k.map_or(name, |k| &self.cfg.actions[k].name), v, Some(o))
    }
    /// `ОбработкаКоманды` of its module.
    fn obey(&self, name: &str, param: Value, from: Option<&Rc<Obj>>) -> Res<()> {
        let n: Vec<&str> = name.split('.').collect();
        let dir = match n[..] {
            [_, c] => self.cfg.root.join("CommonCommands").join(c),
            [k, m, _, c] => kind(&k.to_lowercase()).and_then(|k| self.cfg.find(k, &m.to_lowercase())).map(|m| self.meta(m).dir.join("Commands").join(c)).ok_or_else(|| t!("Команда «{name}» не найдена", name))?,
            _ => return Err(t!("Команда «{name}» не найдена", name).into()),
        };
        let p = dir.join("Ext/CommandModule.bsl");
        if let Err(x) = std::fs::metadata(&p) { return Err(t!("Команда «{name}»: {x}", name, x).into()) }
        let m = Rc::new(crate::outline::module(name, &p, &HashSet::new()).map_err(|x| format!("{name}: {x}"))?);
        let h = ["обработкакоманды", "commandprocessing"].into_iter().find(|h| m.method(h).is_some()).ok_or_else(|| t!("Команда «{name}»: нет ОбработкаКоманды", name))?;
        let s = RefCell::new(vec![]);
        let from = from.map_or(Value::Undefined, |o| Value::Obj(o.clone()));
        for (n, v) in [("Источник", from.clone()), ("Source", from), ("Уникальность", Value::Undefined), ("Uniqueness", Value::Undefined), ("Окно", Value::Undefined), ("Window", Value::Undefined), ("НавигационнаяСсылка", Value::Undefined), ("URL", Value::Undefined)] { struct_put(&s, n, v)?; }
        self.call_module(m.clone(), h, &mut [param, Value::obj(Obj::Struct(s))][..m.method(h).map_or(0, |x| x.params.len().min(2))].to_vec(), Some(crate::extra::made(Own(m.clone())))).map(|_| ())
    }
}
/// `ЭтотОбъект` of the module of a command: what `ОписаниеОповещения` calls later.
struct Own(Rc<crate::parser::Module>);
impl crate::extra::Extra for Own {
    fn kind(&self) -> &'static str { "МодульКоманды" }
    fn any(&self) -> &dyn std::any::Any { self }
    fn call(&self, i: &Interp, me: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        if self.0.method(low).is_none() { return Ok(None) }
        let n = self.0.method(low).map_or(0, |m| m.params.len()).min(a.len());
        let mut v = a[..n].to_vec();
        let r = i.call_module(self.0.clone(), low, &mut v, Some(me.clone()))?;
        a[..n].clone_from_slice(&v);
        Ok(Some(r))
    }
}
fn list(v: &[Value]) -> Value { Value::obj(Obj::Array(RefCell::new(v.to_vec()))) }
