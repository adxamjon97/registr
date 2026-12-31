//! Forms without a screen: `Новый ТестируемоеПриложение` in a test of `registr test` finds windows, forms, fields and buttons of the session of the test and works with them as a person does.
//! `Screen` holds what a window would: forms that are open, questions that wait for an answer. Everything else is done by the functions that the window calls, too (`form.rs`, `standard.rs`, `choice.rs`), so events run the same way.
//! Names of objects and methods are those of automated testing of 1C, as published examples have them. Another process is not needed: `УстановитьСоединение` begins the work of the configuration in this one.
use crate::choice::OFFER;
use crate::extra::{value, Extra};
use crate::form::{form, Ask, Item, What};
use crate::input::Input;
use crate::interp::{truth, Interp, Res};
use crate::jobs::{given, need};
use crate::links::Goal;
use crate::meta::{Field, Kind};
use crate::objects::Obj;
use crate::ui::{self, Edit};
use crate::value::Value;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

const APP: &str = "ТестируемоеПриложение";
const WINDOW: &str = "ТестируемоеОкноКлиентскогоПриложения";
const FORM: &str = "ТестируемаяФорма";
const FIELD: &str = "ТестируемоеПолеФормы";
const BUTTON: &str = "ТестируемаяКнопкаФормы";
const TABLE: &str = "ТестируемаяТаблицаФормы";
const GROUP: &str = "ТестируемаяГруппаФормы";
const LABEL: &str = "ТестируемаяДекорацияФормы";
/// Standard commands: how buttons that stand on no form in the configuration are called, after `Форма` or the name of the table.
const COMMANDS: [(&str, &str); 22] = [("writeandclose", "ЗаписатьИЗакрыть"), ("postandclose", "ПровестиИЗакрыть"), ("write", "Записать"), ("post", "Провести"), ("undoposting", "ОтменаПроведения"), ("create", "Создать"), ("createfolder", "СоздатьГруппу"), ("copy", "Скопировать"), ("change", "Изменить"), ("choose", "Выбрать"), ("setdeletionmark", "УстановитьПометкуУдаления"), ("delete", "Удалить"), ("reread", "Перечитать"), ("refresh", "Обновить"), ("generate", "Сформировать"), ("add", "Добавить"), ("moveup", "ПереместитьВверх"), ("movedown", "ПереместитьВниз"), ("sortlistasc", "СортироватьСписокПоВозрастанию"), ("sortlistdesc", "СортироватьСписокПоУбыванию"), ("checkall", "УстановитьФлажки"), ("uncheckall", "СнятьФлажки")];

/// Who gets the answer of a dialog.
enum To { Notify(Value), /** The form has changes nobody wrote. */ Leave(Rc<Obj>) }
struct Dialog { id: usize, title: String, text: String, buttons: Vec<(Value, String)>, to: To, input: Option<(Input, usize, Edit)> }
/// What a list under a field offers.
struct Drop { form: Rc<Obj>, item: usize, all: Vec<(Value, String)> }
#[derive(Default)]
pub(crate) struct Screen {
    begun: Cell<bool>,
    /// The last one is on top.
    over: RefCell<Vec<Rc<Obj>>>,
    /// The first one is seen.
    asked: RefCell<Vec<Dialog>>, ids: Cell<usize>,
    drop: RefCell<Option<Drop>>,
    /// `УстановитьРезультатДиалогаВыбораФайла`: whether a file is chosen, and which.
    files: RefCell<Option<Vec<String>>>,
    /// Messages before this one were closed.
    read: Cell<usize>,
    last: RefCell<String>,
}

#[derive(Clone)]
enum Host { Form(Rc<Obj>), Dialog(usize) }
/// What an object of a test stands for.
#[derive(Clone)]
enum At {
    App, Main, Window(Host), Body(Host), Item(Rc<Obj>, usize),
    /// A standard command of the form or of its table that the bar has by itself.
    Bar(Rc<Obj>, Option<usize>, &'static str, &'static str),
    /// A command of the configuration, something new on the basis of this.
    Own(Rc<Obj>, usize), Make(Rc<Obj>, usize),
    /// Of a dialog: a button, the words, the field.
    Answer(usize, usize), Words(usize), Asked(usize),
}
struct Unit(At);
fn unit(at: At) -> Value { value(Unit(at)) }
pub(crate) fn new(i: &Interp, low: &str, _: &[Value]) -> Res<Option<Value>> {
    if low != "тестируемоеприложение" { return Ok(None) }
    if i.modes.app.window.get() { return Err("ТестируемоеПриложение: формы этого сеанса показывает окно. Сценарии запускает registr test".into()) }
    Ok(Some(unit(At::App)))
}

fn plain(t: &str) -> String { t.replace('\u{a0}', " ").trim().to_lowercase() }
/// `*` is any text, `?` any sign.
fn fits(mask: &str, text: &str) -> bool {
    fn go(m: &[char], t: &[char]) -> bool {
        // where the last `*` stood, and how much of the text it has taken
        let (mut a, mut b, mut star) = (0, 0, None);
        while b < t.len() {
            if a < m.len() && m[a] == '*' { star = Some((a, b)); a += 1 }
            else if a < m.len() && (m[a] == '?' || m[a] == t[b]) { a += 1; b += 1 }
            else if let Some((x, y)) = star { a = x + 1; b = y + 1; star = Some((x, y + 1)) }
            else { return false }
        }
        m[a..].iter().all(|c| *c == '*')
    }
    go(&plain(mask).chars().collect::<Vec<_>>(), &plain(text).chars().collect::<Vec<_>>())
}
fn arg(a: &[Value], n: usize) -> Option<&Value> { given(a, n).filter(|v| !matches!(v, Value::Undefined)) }
fn list(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }
fn texts(v: &[(Value, String)]) -> String { v.iter().map(|x| format!("[{}]", x.1)).collect::<Vec<_>>().join(" ") }
fn kind_of(x: &Item) -> &'static str { match x.what { What::Button => BUTTON, What::Table => TABLE, What::Text | What::Picture => LABEL, What::Input | What::Label | What::Check | What::Radio | What::Other => FIELD, _ => GROUP } }

/// What a person sees of the form: buttons that do nothing here and what the conditional appearance hides are not seen.
fn items(i: &Interp, f: &Rc<Obj>) -> Vec<Item> {
    let mut all = form(f).items.borrow().clone();
    let rules = i.rules(f);
    for (k, x) in all.iter_mut().enumerate().skip(1).filter(|x| !x.1.gone) {
        if x.what == What::Button && x.visible && !i.works(f, &x.command) { x.visible = false }
        if x.look.is_empty() && rules.is_empty() { continue }
        let d = i.dress(f, &rules, k, None);
        if d.visible == Some(false) { x.visible = false }
        if d.enabled == Some(false) { x.enabled = false }
    }
    all
}
/// The element and everything around it.
fn up(all: &[Item], k: usize) -> impl Iterator<Item = usize> + '_ { std::iter::successors((k != 0).then_some(k), |k| Some(all[*k].parent).filter(|p| *p != 0)) }
fn visible(all: &[Item], k: usize) -> bool { up(all, k).all(|k| all[k].visible && !all[k].gone) }
fn page(all: &[Item], pages: usize) -> Option<usize> { let mut kids = all[pages].kids.iter().copied().filter(|k| all[*k].visible && !all[*k].gone); all[pages].row.filter(|r| kids.clone().any(|k| k == *r)).or_else(|| kids.next()) }
/// Why a person cannot get to an element.
fn hidden(i: &Interp, f: &Rc<Obj>, all: &[Item], k: usize) -> Option<String> {
    if !visible(all, k) { return Some("не видно на форме".into()) }
    up(all, k).find_map(|k| {
        let p = all[k].parent;
        if crate::shown::folded(&all[p]) == Some(true) { return Some(format!("группа «{}» свернута", all[p].name)) }
        (all[p].what == What::Pages && page(all, p) != Some(k)).then(|| format!("открыта другая страница, а нужна «{}»", i.title_of(f, k)))
    })
}

impl Screen {
    // ---- what is open
    fn top(&self) -> Option<Rc<Obj>> { self.over.borrow().last().cloned() }
    fn host(&self) -> Option<Host> { self.asked.borrow().first().map(|d| Host::Dialog(d.id)).or_else(|| self.top().map(Host::Form)) }
    fn is_open(&self, f: &Rc<Obj>) -> bool { self.over.borrow().iter().any(|x| Rc::ptr_eq(x, f)) }
    fn raise(&self, f: &Rc<Obj>) { let mut o = self.over.borrow_mut(); o.retain(|x| !Rc::ptr_eq(x, f)); o.push(f.clone()) }
    fn dialog<T>(&self, id: usize, f: impl FnOnce(&mut Dialog) -> T) -> Res<T> { self.asked.borrow_mut().iter_mut().find(|d| d.id == id).map(f).ok_or_else(|| "окно уже закрыто".into()) }
    fn ask(&self, title: String, text: String, buttons: Vec<(Value, String)>, to: To, input: Option<(Input, usize, Edit)>) {
        self.ids.set(self.ids.get() + 1);
        self.asked.borrow_mut().push(Dialog { id: self.ids.get(), title, text, buttons, to, input });
    }
    fn leave(&self, f: &Rc<Obj>) {
        let buttons = [t!("Записать"), t!("Не записывать"), t!("Отмена")].map(|t| (Value::Undefined, t.to_string())).to_vec();
        self.ask(String::new(), t!("Записать изменения?").into(), buttons, To::Leave(f.clone()), None)
    }
    /// Does what modules asked the window for.
    fn pump(&self, i: &Interp) -> Res<()> {
        loop {
            let all: Vec<Ask> = i.asks.borrow_mut().drain(..).collect();
            if all.is_empty() { return Ok(()) }
            let mut bad = None;
            for a in all { if let Err(x) = self.take(i, a) { bad.get_or_insert(x); } }
            if let Some(x) = bad { return Err(x) }
        }
    }
    fn take(&self, i: &Interp, a: Ask) -> Res<()> {
        let bare = |m: usize| Err(format!("у «{}» нет своей формы, а форму из метаданных сценарий не открывает", ui::title(i, m)).into());
        match a {
            Ask::Open(f) => self.raise(&f),
            Ask::Close(f) if form(&f).open.get() => self.leave(&f),
            Ask::Close(f) => self.over.borrow_mut().retain(|x| !Rc::ptr_eq(x, &f)),
            Ask::Object(m, _) | Ask::New(m, _) | Ask::Section(m) => return bare(m),
            Ask::Question { text, title, buttons, notify } => self.ask(title, text, buttons, To::Notify(notify), None),
            Ask::Warning { text, title, notify } => self.ask(title, text, vec![(Value::Undefined, t!("ОК").into())], To::Notify(notify), None),
            Ask::Input(x, notify) => {
                let (at, edit) = (x.at, ui::cell(i, &x.first(x.at), &x.kinds[x.at].1).edit);
                self.ask(String::new(), x.title.clone(), [t!("ОК"), t!("Отмена")].map(|t| (Value::Undefined, t.to_string())).to_vec(), To::Notify(notify), Some((x, at, edit)))
            }
            Ask::Link(t) => return self.go(i, &t),
            Ask::Files(f, to) => {
                let Some(v) = self.files.take() else { return Err(format!("ждет выбора файла{}: до этого шага нужен УстановитьРезультатДиалогаВыбораФайла", if f.title.is_empty() { String::new() } else { format!(" «{}»", f.title) }).into()) };
                return i.notify(&to, if v.is_empty() { Value::Undefined } else { crate::later::paths_value(v.into_iter()) })
            }
            Ask::Done(d) => return i.ended(d),
            Ask::Seen(_) | Ask::Sheet { .. } | Ask::Paper { .. } | Ask::Printing(_) => {}
        }
        Ok(())
    }
    /// Runs handlers whose time has come. While a question waits they wait, too.
    fn tick(&self, i: &Interp) -> Res<()> {
        self.pump(i)?;
        if !self.asked.borrow().is_empty() { return Ok(()) }
        let now = Instant::now();
        let done: Vec<Res<()>> = i.app_idle(now).into_iter().chain(i.idle(now).into_iter().map(|x| x.1)).collect();
        self.pump(i)?;
        done.into_iter().collect()
    }
    /// Waits until `f` gives something; at once when nothing is going to change by itself.
    fn until<T>(&self, i: &Interp, seconds: f64, f: impl Fn() -> Res<Option<T>>) -> Res<Option<T>> {
        let end = Instant::now() + Duration::from_secs_f64(seconds.clamp(0.0, 1e6));
        loop {
            self.tick(i)?;
            if let Some(v) = f()? { return Ok(Some(v)) }
            let now = Instant::now();
            let Some(at) = i.idle_at().filter(|at| self.asked.borrow().is_empty() && now < end && *at < end) else { return Ok(None) };
            if i.broken() || crate::host::asked() { return Err("Прервано".into()) }
            std::thread::sleep(at.saturating_duration_since(now).min(Duration::from_millis(100)));
        }
    }
    /// One step of a person: what is wrong is told with the name of the step.
    fn step<T>(&self, i: &Interp, at: &At, what: &str, f: impl FnOnce() -> Res<T>) -> Res<T> {
        let text = format!("{}: {what}", self.called(i, at));
        self.last.replace(text.clone());
        let told = |x: crate::interp::Exc| { let mut x = x; x.text = format!("{text}: {}", x.text); x };
        self.tick(i).and_then(|_| self.reach(i, at)).map_err(told)?;
        i.marks.borrow_mut().clear();
        let r = f();
        // what a handler has asked for before its error is seen, too
        let more = self.pump(i);
        r.and_then(|v| more.map(|_| v)).map_err(told)
    }
    /// Whether a person can touch it now.
    fn reach(&self, i: &Interp, at: &At) -> Res<()> {
        let f = match at {
            At::Answer(id, _) | At::Words(id) | At::Asked(id) | At::Window(Host::Dialog(id)) | At::Body(Host::Dialog(id)) => return match self.asked.borrow().first() { Some(d) if d.id == *id => Ok(()), _ => self.dialog(*id, |_| ()).and(Err("над этим окном другой вопрос".into())) },
            At::App | At::Main => None,
            At::Window(Host::Form(f)) | At::Body(Host::Form(f)) | At::Item(f, _) | At::Bar(f, ..) | At::Own(f, _) | At::Make(f, _) => Some(f),
        };
        if let Some(d) = self.asked.borrow().first() { return Err(format!("сначала нужен ответ на вопрос «{}» {}", d.text, texts(&d.buttons)).into()) }
        let Some(f) = f else { return Ok(()) };
        if !self.is_open(f) { return Err("форма уже закрыта".into()) }
        match self.top() { Some(t) if !Rc::ptr_eq(&t, f) && i.blocks_all(&t) => Err(format!("сначала нужно закрыть «{}»", i.form_title(&t)).into()), _ => Ok(()) }
    }

    // ---- where a person goes
    fn show(&self, i: &Interp, f: Option<Rc<Obj>>) -> Res<()> { if let Some(f) = f { i.show_form(&f)?; } Ok(()) }
    fn section(&self, i: &Interp, m: usize) -> Res<()> {
        let o = &i.cfg.objects[m];
        let own = self.over.borrow().iter().find(|f| i.form_link(f).is_some_and(|l| l == i.link_to_list(m))).cloned();
        if let Some(f) = own { self.raise(&f); return Ok(()) }
        let name = format!("{}.{}.{}", o.word(), o.name, if matches!(o.kind, Kind::Report | Kind::Processor) { "Форма" } else { "ФормаСписка" });
        if !i.has_form(&name) { return self.take(i, Ask::Section(m)) }
        self.show(i, i.create_form(&name, &Value::Undefined)?)
    }
    /// A navigation link, or `e1cib/command/Документ.Заказ.Создать`.
    fn go(&self, i: &Interp, link: &str) -> Res<()> {
        if let Some(c) = link.trim().strip_prefix("e1cib/command/") { return self.command(i, c) }
        match i.goal(link)? {
            Goal::Thing(m, id) => {
                let own = self.over.borrow().iter().find(|f| i.form_link(f).is_some_and(|l| l == i.link_to(m, &id, ""))).cloned();
                if let Some(f) = own { self.raise(&f); return Ok(()) }
                if i.object_form(m, Some(id))? { Ok(()) } else { self.take(i, Ask::Object(m, Some(id))) }
            }
            Goal::Section(m) => self.section(i, m),
            Goal::Form(name) => self.show(i, i.open_named(&name, &Value::Undefined)?),
            Goal::Web(url) => Err(format!("ссылка ведет в браузер: {url}").into()),
        }
    }
    fn command(&self, i: &Interp, name: &str) -> Res<()> {
        let low = name.to_lowercase();
        let p: Vec<&str> = low.split('.').collect();
        let no = || format!("команды «{name}» нет");
        let act = |path: String| i.cfg.actions.iter().position(|a| a.path == path).ok_or_else(|| no().into()).and_then(|k| i.act_on(k, &[], None));
        if let ["общаякоманда" | "commoncommand", c] = p[..] { return act(format!("commoncommand.{c}")) }
        let [k, m, ref rest @ ..] = p[..] else { return Err(no().into()) };
        let kind = crate::form::kind(k).ok_or_else(no)?;
        let m = i.cfg.find(kind, m).ok_or_else(no)?;
        match rest {
            ["создать" | "create"] => { i.need("insert", m)?; if i.new_in(m, None)? { Ok(()) } else { self.take(i, Ask::Object(m, None)) } }
            ["открытьсписок" | "openlist"] => self.section(i, m),
            ["команда" | "command", c] | [c] => act(format!("{}.{}.command.{c}", kind.tag().to_lowercase(), i.cfg.objects[m].low)),
            _ => Err(no().into()),
        }
    }
    fn close(&self, i: &Interp, h: &Host) -> Res<()> {
        match h {
            Host::Form(f) if form(f).dirty.get() => self.leave(f),
            Host::Form(f) => { i.close_form(f, Value::Undefined, false)?; }
            // Esc is the last answer
            Host::Dialog(id) => { let n = self.dialog(*id, |d| d.buttons.len())?; self.answer(i, *id, n.saturating_sub(1))? }
        }
        Ok(())
    }
    fn answer(&self, i: &Interp, id: usize, n: usize) -> Res<()> {
        let v = self.dialog(id, |d| match &d.input { Some((x, at, edit)) if n == 0 => x.take(*at, edit).map_err(crate::interp::Exc::from), _ => Ok(d.buttons.get(n).map_or(Value::Undefined, |b| b.0.clone())) })??;
        let k = self.asked.borrow().iter().position(|d| d.id == id);
        let Some(k) = k else { return Ok(()) };
        let d = self.asked.borrow_mut().remove(k);
        match (d.to, n) {
            (To::Notify(to), _) => i.notify(&to, v),
            (To::Leave(f), 0) => { if i.write_form(&f, None)? { i.close_form(&f, Value::Undefined, false)?; } Ok(()) }
            (To::Leave(f), 1) => i.close_form(&f, Value::Undefined, false).map(|_| ()),
            _ => Ok(()),
        }
    }

    // ---- names and search
    fn name(&self, i: &Interp, at: &At) -> String {
        let ru = |c: &str| COMMANDS.iter().find(|x| x.0.eq_ignore_ascii_case(c)).map_or(c, |x| x.1).to_string();
        match at {
            At::App | At::Main | At::Window(_) | At::Body(Host::Dialog(_)) => String::new(),
            At::Body(Host::Form(f)) => form(f).def.name.clone(),
            At::Item(f, k) => form(f).items.borrow()[*k].name.clone(),
            At::Bar(_, None, c, _) => format!("Форма{}", ru(c)),
            At::Bar(f, Some(t), c, _) => format!("{}{}", form(f).items.borrow()[*t].name, ru(c)),
            At::Own(_, k) => i.cfg.actions[*k].name.rsplit('.').next().unwrap_or("").into(),
            At::Make(_, m) => i.cfg.objects[*m].name.clone(),
            At::Answer(_, n) => format!("Button{n}"),
            At::Words(_) => "Message".into(),
            At::Asked(_) => "InputFld".into(),
        }
    }
    fn title(&self, i: &Interp, at: &At) -> String {
        match at {
            At::App | At::Main => i.caption().unwrap_or_default(),
            At::Window(Host::Form(f)) | At::Body(Host::Form(f)) => i.form_title(f),
            At::Window(Host::Dialog(id)) | At::Body(Host::Dialog(id)) => self.dialog(*id, |d| if d.title.is_empty() { d.text.clone() } else { d.title.clone() }).unwrap_or_default(),
            At::Item(f, k) => i.title_of(f, *k),
            At::Bar(_, None, _, t) => t.to_string(),
            At::Bar(..) => String::new(),
            At::Own(_, k) => i.cfg.actions[*k].title.clone(),
            At::Make(_, m) => ui::title(i, *m),
            At::Answer(id, n) => self.dialog(*id, |d| d.buttons[*n].1.clone()).unwrap_or_default(),
            At::Words(id) | At::Asked(id) => self.dialog(*id, |d| d.text.clone()).unwrap_or_default(),
        }
    }
    /// For a message: `форма «Заказ», кнопка «Скидка»`.
    fn called(&self, i: &Interp, at: &At) -> String {
        let of = |f: &Rc<Obj>, what: &str, name: String| format!("форма «{}», {what} «{name}»", i.form_title(f));
        match at {
            At::App => "приложение".into(), At::Main => "главное окно".into(),
            At::Window(h) | At::Body(h) => format!("{} «{}»", if matches!(h, Host::Form(_)) { "форма" } else { "вопрос" }, self.title(i, at)),
            At::Item(f, k) => { let x = kind_of(&form(f).items.borrow()[*k]); of(f, match x { BUTTON => "кнопка", TABLE => "таблица", GROUP => "группа", LABEL => "надпись", _ => "поле" }, self.name(i, at)) }
            At::Bar(f, ..) | At::Own(f, _) | At::Make(f, _) => of(f, "кнопка", self.name(i, at)),
            At::Answer(..) => format!("вопрос, кнопка «{}»", self.title(i, at)),
            At::Words(id) | At::Asked(id) => format!("вопрос «{}»", self.dialog(*id, |d| d.text.clone()).unwrap_or_default()),
        }
    }
    /// Everything inside, in the order it is seen; `deep`: what is inside of that, too.
    fn inside(&self, i: &Interp, at: &At, deep: bool) -> Vec<At> {
        let mut out = vec![];
        match at {
            At::App => {
                let hosts: Vec<Host> = self.asked.borrow().iter().map(|d| Host::Dialog(d.id)).chain(self.over.borrow().iter().rev().cloned().map(Host::Form)).collect();
                out.push(At::Main);
                for h in hosts { let w = At::Window(h); out.push(w.clone()); if deep { out.extend(self.inside(i, &w, true)) } }
            }
            // forms of ours lie in one window
            At::Main => for x in self.inside(i, &At::App, false).into_iter().skip(1) { let At::Window(h) = x else { continue }; let b = At::Body(h); out.push(b.clone()); if deep { out.extend(self.inside(i, &b, true)) } },
            At::Window(h) => { let b = At::Body(h.clone()); out.push(b.clone()); if deep { out.extend(self.inside(i, &b, true)) } }
            At::Body(Host::Dialog(id)) => { let _ = self.dialog(*id, |d| { out.push(if d.input.is_some() { At::Asked(*id) } else { At::Words(*id) }); out.extend((0..d.buttons.len()).map(|n| At::Answer(*id, n))) }); }
            At::Body(Host::Form(f)) => {
                let all = items(i, f);
                if all[0].autofill && all[0].bar.is_none_or(|b| all[b].autofill) {
                    out.extend(i.standard(f).into_iter().chain(i.more(f)).map(|(c, t)| At::Bar(f.clone(), None, c, t)));
                    if let Some(Value::Ref(m, _)) = i.basis(f) { out.extend(i.makes(m).into_iter().map(|m| At::Make(f.clone(), m))) }
                    out.extend(i.actions_in(f).into_iter().map(|k| At::Own(f.clone(), k)));
                }
                self.kids(i, f, &all, 0, deep, &mut out)
            }
            At::Item(f, k) => { let all = items(i, f); self.kids(i, f, &all, *k, deep, &mut out) }
            _ => {}
        }
        out
    }
    fn kids(&self, i: &Interp, f: &Rc<Obj>, all: &[Item], k: usize, deep: bool, out: &mut Vec<At>) {
        for x in all[k].bar.iter().chain(&all[k].kids).copied().filter(|x| !all[*x].gone && !all[*x].tag.ends_with("Addition")) {
            out.push(At::Item(f.clone(), x));
            if deep { self.kids(i, f, all, x, true, out) }
        }
        if all[k].what == What::Table && all[k].autofill { out.extend(i.table_commands(f, k).into_iter().filter(|c| COMMANDS.iter().any(|x| x.0 == *c)).map(|c| At::Bar(f.clone(), Some(k), c, ""))) }
    }
    fn find(&self, i: &Interp, at: &At, a: &[Value], most: usize) -> Res<Vec<At>> {
        let ty = match arg(a, 0) { None => None, Some(Value::Type(t)) => Some(t.to_string()), Some(_) => return Err("НайтиОбъект: первый параметр: нужен Тип".into()) };
        let (title, name) = (arg(a, 1).map(|t| i.text(t)).transpose()?.filter(|t| !t.is_empty()), arg(a, 2).map(|t| i.text(t)).transpose()?.filter(|t| !t.is_empty()));
        // «Да» and «Нет» are the answers of 1C to the question about changes
        let leave = |x: &At, t: &str| matches!(x, At::Answer(id, n) if self.dialog(*id, |d| matches!(d.to, To::Leave(_))).unwrap_or(false) && [t!("Да"), t!("Нет"), t!("Отмена")].get(*n).is_some_and(|w| fits(t, w)));
        Ok(self.inside(i, at, true).into_iter().filter(|x| {
            ty.as_ref().is_none_or(|t| Unit(x.clone()).kind().to_lowercase() == *t) && name.as_ref().is_none_or(|n| plain(&self.name(i, x)) == plain(n)) && title.as_ref().is_none_or(|t| fits(t, &self.title(i, x)) || leave(x, t))
        }).take(most).collect())
    }

    // ---- fields and tables
    /// The row a person stands on: the first one when he has just come.
    fn row(&self, i: &Interp, f: &Rc<Obj>, t: usize) -> Res<Option<usize>> {
        let (now, n) = (form(f).items.borrow()[t].row, i.count_rows(f, t)?);
        if now.is_some_and(|r| r < n) || n == 0 { return Ok(now.filter(|r| *r < n)) }
        i.stand(f, t, Some(0))?;
        Ok(Some(0))
    }
    fn row_of(&self, i: &Interp, f: &Rc<Obj>, k: usize) -> Res<Option<usize>> {
        let Some(t) = i.table_of(f, k) else { return Ok(None) };
        self.row(i, f, t)?.map(Some).ok_or_else(|| "в таблице нет строк".into())
    }
    /// The field a person may change, and its row.
    fn open_field(&self, i: &Interp, f: &Rc<Obj>, k: usize) -> Res<(Field, Option<usize>)> {
        let all = items(i, f);
        if let Some(x) = hidden(i, f, &all, k) { return Err(x.into()) }
        let Some((mut x, _)) = i.item_field(f, k) else { return Err("этих данных в этой версии нет".into()) };
        let row = self.row_of(i, f, k)?;
        let d = i.dress(f, &i.rules(f), k, row);
        if up(&all, k).any(|k| !all[k].enabled) || d.enabled == Some(false) { return Err("недоступно".into()) }
        if all[k].what == What::Label || !i.editable(f, k) || d.read_only == Some(true) { return Err("только просмотр".into()) }
        x.title = i.title_of(f, k);
        Ok((x, row))
    }
    fn enter(&self, i: &Interp, f: &Rc<Obj>, k: usize, row: Option<usize>, v: Value) -> Res<()> {
        self.drop.replace(None);
        i.enter(f, k, row, v)?;
        i.item_relink(f, k, row);
        Ok(())
    }
    fn write(&self, i: &Interp, f: &Rc<Obj>, k: usize, text: &str) -> Res<()> {
        let (x, row) = self.open_field(i, f, k)?;
        if !i.choice_list(f, k).is_empty() { return self.pick(i, f, k, text) }
        let now = ui::cell(i, &i.show_value(f, k, row)?, &x).edit;
        let edit = typed(&x, now, text)?;
        if matches!(edit, Edit::Text(_) | Edit::Lost(_)) && form(f).items.borrow()[k].event("edittextchange").is_some() { i.typing(f, k, text)?; self.pump(i)? }
        let wish = i.item_wish(f, k, row, &x);
        let edit = match edit { Edit::Lost(t) => i.meant(&wish, &t).map_or(Edit::Lost(t), |c| Edit::Pick(Some(c))), e => e };
        if let Some(t) = ui::trouble(&edit, &x) {
            let more = if !matches!(edit, Edit::Lost(_)) { String::new() } else if let Some(n) = i.item_first(f, &wish) { format!(", сначала нужно поле «{n}»") } else {
                let v = i.offer(&wish, text, 5)?;
                if v.is_empty() { String::new() } else { format!(", подходят: {}", v.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(", ")) }
            };
            return Err(format!("значение не принято: {t}{more}").into())
        }
        self.enter(i, f, k, row, ui::value(&edit, &x).unwrap_or(Value::Undefined))
    }
    /// What the list under a field offers.
    fn offers(&self, i: &Interp, f: &Rc<Obj>, k: usize, find: &str) -> Res<Vec<(Value, String)>> {
        let (x, row) = self.open_field(i, f, k)?;
        let own = i.choice_list(f, k);
        if !own.is_empty() { return Ok(own) }
        Ok(i.offer(&i.item_wish(f, k, row, &x), find, OFFER)?.into_iter().map(|c| (Value::Ref(c.meta, c.id), c.text)).collect())
    }
    /// Takes one of what is offered by its words.
    fn pick(&self, i: &Interp, f: &Rc<Obj>, k: usize, text: &str) -> Res<()> {
        let row = self.open_field(i, f, k)?.1;
        let seen = self.drop.borrow().as_ref().filter(|d| Rc::ptr_eq(&d.form, f) && d.item == k).map(|d| d.all.clone());
        let mut all = match seen { Some(v) => v, None => self.offers(i, f, k, "")? };
        // a long list is looked through by the text
        if !all.iter().any(|x| fits(text, &x.1)) { all.extend(self.offers(i, f, k, text.trim_matches('*'))?) }
        let Some((v, _)) = all.iter().find(|x| fits(text, &x.1)) else { return Err(format!("в списке нет «{text}», есть: {}", all.iter().take(10).map(|x| x.1.as_str()).collect::<Vec<_>>().join(", ")).into()) };
        self.enter(i, f, k, row, v.clone())
    }
    /// The button of choice of a field: the module, then the form of choice, then the list under the field.
    fn choose(&self, i: &Interp, f: &Rc<Obj>, k: usize) -> Res<()> {
        self.open_field(i, f, k)?;
        if !i.start_choice(f, k)? { let all = self.offers(i, f, k, "")?; self.drop.replace(Some(Drop { form: f.clone(), item: k, all })); }
        Ok(())
    }
    fn press(&self, i: &Interp, at: &At) -> Res<()> {
        self.drop.replace(None);
        match at {
            At::Answer(id, n) => self.answer(i, *id, *n),
            At::Bar(f, None, c, _) => i.command(f, &format!("Form.StandardCommand.{c}")),
            At::Bar(f, Some(t), c, _) => { let n = form(f).items.borrow()[*t].name.clone(); self.table(i, f, *t, &n, c) }
            At::Own(f, k) => i.act_in(f, *k),
            At::Make(f, m) => i.make_in(f, *m),
            At::Item(f, k) => {
                let all = items(i, f);
                if let Some(x) = hidden(i, f, &all, *k) { return Err(x.into()) }
                if up(&all, *k).any(|k| !all[k].enabled) { return Err("недоступно".into()) }
                let x = &all[*k];
                if x.what != What::Button { return if x.link { i.press(f, *k) } else { Err("это не кнопка и не ссылка".into()) } }
                let low = x.command.to_lowercase();
                if let ["form", "item", n, "standardcommand", c] = low.split('.').collect::<Vec<_>>()[..] {
                    let t = all.iter().position(|y| y.low == n && !y.gone).ok_or_else(|| format!("нет элемента «{n}»"))?;
                    if all[t].what == What::Table { form(f).current.set(Some(*k)); return self.table(i, f, t, &all[t].name, c) }
                    if c == "choose" { return self.choose(i, f, t) }
                }
                i.press(f, *k)
            }
            _ => Err("это не кнопка".into()),
        }
    }
    /// A standard command of a table.
    fn table(&self, i: &Interp, f: &Rc<Obj>, t: usize, name: &str, c: &str) -> Res<()> {
        if !matches!(c, "add" | "create" | "createfolder" | "refresh") { self.row(i, f, t)?; }
        // rows are typed in where they are
        if c == "change" && !i.is_list(f, t) { return Ok(()) }
        i.command(f, &format!("Form.Item.{name}.StandardCommand.{c}"))
    }
    /// Columns by which rows are looked for: the element, its name and heading.
    fn columns(&self, i: &Interp, f: &Rc<Obj>, t: usize) -> Vec<(usize, String, String)> {
        let all = items(i, f);
        (1..all.len()).filter(|k| all[*k].field() && !all[*k].path.is_empty() && !all[*k].gone && i.table_of(f, *k) == Some(t) && visible(&all, *k)).map(|k| (k, all[k].name.clone(), i.title_of(f, k))).collect()
    }
    fn column(&self, i: &Interp, f: &Rc<Obj>, t: usize, name: &str) -> Res<usize> {
        let all = self.columns(i, f, t);
        let same = |x: &str| plain(x) == plain(name);
        all.iter().find(|c| same(&c.1) || same(&c.2)).map(|c| c.0).ok_or_else(|| format!("нет колонки «{name}», есть: {}", all.iter().map(|c| c.2.as_str()).collect::<Vec<_>>().join(", ")).into())
    }

    // ---- the picture
    /// What is on the screen, for a person who reads why a test has failed.
    fn picture(&self, i: &Interp) -> String {
        let mut o = String::new();
        for d in self.asked.borrow().iter() {
            let _ = writeln!(o, "вопрос: {}{} {}", if d.title.is_empty() { String::new() } else { format!("{}: ", d.title) }, d.text, texts(&d.buttons));
            if let Some((x, at, edit)) = &d.input { let _ = writeln!(o, "  введено: {}", x.take(*at, edit).map_or_else(|x| x, |v| ui::show(i, &v))); }
        }
        let Some(f) = self.top() else { return o + "открытых форм нет" };
        let _ = writeln!(o, "форма: {}{}", i.form_title(&f), if form(&f).dirty.get() { " (изменена)" } else { "" });
        let all = items(i, &f);
        let std: Vec<String> = self.inside(i, &At::Body(Host::Form(f.clone())), false).iter().filter(|x| matches!(x, At::Bar(_, None, ..))).map(|x| format!("[{}]", self.title(i, x))).collect();
        if !std.is_empty() { let _ = writeln!(o, "  {}", std.join(" ")); }
        self.draw(i, &f, &all, 0, 1, &mut o);
        let under: Vec<String> = self.over.borrow().iter().rev().skip(1).map(|f| i.form_title(f)).collect();
        if !under.is_empty() { let _ = writeln!(o, "под ней: {}", under.join(", ")); }
        o.trim_end().into()
    }
    fn draw(&self, i: &Interp, f: &Rc<Obj>, all: &[Item], k: usize, deep: usize, o: &mut String) {
        const ROWS: usize = 10;
        let pad = "  ".repeat(deep);
        for k in all[k].bar.iter().chain(&all[k].kids).copied().filter(|k| all[*k].visible && !all[*k].gone && !all[*k].tag.ends_with("Addition")) {
            let (x, title) = (&all[k], i.title_of(f, k));
            let off = if up(all, k).any(|k| !all[k].enabled) { " (недоступно)" } else { "" };
            match x.what {
                What::Button => { let _ = writeln!(o, "{pad}[{title}]{off}"); }
                What::Text | What::Picture => if !title.is_empty() { let _ = writeln!(o, "{pad}{title}"); },
                What::Pages => {
                    let on = page(all, k);
                    let _ = writeln!(o, "{pad}страницы: {}", x.kids.iter().filter(|p| all[**p].visible && !all[**p].gone).map(|p| if Some(*p) == on { format!("<{}>", i.title_of(f, *p)) } else { i.title_of(f, *p) }).collect::<Vec<_>>().join(" | "));
                    if let Some(p) = on { self.draw(i, f, all, p, deep + 1, o) }
                }
                What::Table => {
                    let n = i.count_rows(f, k).unwrap_or(0);
                    let _ = writeln!(o, "{pad}таблица {}, строк {n}{off}", if title.is_empty() { &x.name } else { &title });
                    let cols = self.columns(i, f, k);
                    if n > 0 { let _ = writeln!(o, "{pad}    {}", cols.iter().map(|c| c.2.as_str()).collect::<Vec<_>>().join(" | ")); }
                    // the rows around the current one
                    let from = x.row.map_or(0, |r| (r + 1).saturating_sub(ROWS));
                    for r in (from..n).take(ROWS) { let _ = writeln!(o, "{pad}  {} {}", if x.row == Some(r) { ">" } else { " " }, cols.iter().map(|c| i.show_text(f, c.0, Some(r))).collect::<Vec<_>>().join(" | ")); }
                    if from + ROWS < n { let _ = writeln!(o, "{pad}    …"); }
                }
                _ if x.field() => { let _ = writeln!(o, "{pad}{}: {}{}", if title.is_empty() { &x.name } else { &title }, i.show_text(f, k, None), if off.is_empty() && x.what != What::Label && !i.editable(f, k) { " (только просмотр)" } else { off }); }
                _ if crate::shown::folded(x) == Some(true) => { let _ = writeln!(o, "{pad}{title} (свернута)"); }
                _ => self.draw(i, f, all, k, deep, o),
            }
        }
    }
}
/// The text as the field takes it.
fn typed(x: &Field, now: Edit, text: &str) -> Res<Edit> {
    Ok(match now {
        Edit::Flag(_) => Edit::Flag(match plain(text).as_str() { "да" | "истина" | "true" | "yes" => true, "нет" | "ложь" | "false" | "no" | "" => false, _ => return Err(format!("нужно Да или Нет, а не «{text}»").into()) }),
        Edit::Pick(_) | Edit::Lost(_) => if text.trim().is_empty() { Edit::Pick(None) } else { Edit::Lost(text.into()) },
        Edit::Text(_) => {
            let mask = x.rule.as_ref().map_or("", |r| &r.mask);
            let t = if mask.is_empty() || x.ty.str.is_none() { text.to_string() } else { ui::masked(mask, text) };
            Edit::Text(match x.ty.str { Some(n @ 1..) if x.ty.count() == 1 => t.chars().take(n as usize).collect(), _ => t })
        }
    })
}
impl Interp {
    /// The last step of a test with forms and what is on the screen; `None`: it had no forms.
    pub(crate) fn steps_told(&self) -> Option<String> {
        let s = self.modes.app.steps.clone();
        if s.last.borrow().is_empty() { return None }
        let last = s.last.borrow().clone();
        Some(format!("последний шаг: {last}\n{}", s.picture(self)))
    }
}

impl Extra for Unit {
    fn kind(&self) -> &'static str {
        match &self.0 { At::App => APP, At::Main | At::Window(_) => WINDOW, At::Body(_) => FORM, At::Item(f, k) => kind_of(&form(f).items.borrow()[*k]), At::Bar(..) | At::Own(..) | At::Make(..) | At::Answer(..) => BUTTON, At::Words(_) => LABEL, At::Asked(_) => FIELD }
    }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, i: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let s = &i.modes.app.steps;
        let win = matches!(self.0, At::Main | At::Window(_));
        Ok(Some(match low {
            "заголовок" | "caption" if win => Value::str(&s.title(i, &self.0)),
            "основное" | "main" if win => Value::Bool(matches!(self.0, At::Main)),
            "текстзаголовка" | "titletext" if !win && !matches!(self.0, At::App) => Value::str(&s.title(i, &self.0)),
            "имя" | "name" if !win && !matches!(self.0, At::App | At::Body(_)) => Value::str(&s.name(i, &self.0)),
            "имяформы" | "formname" if matches!(self.0, At::Body(_)) => Value::str(&s.name(i, &self.0)),
            _ => return Ok(None),
        }))
    }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        let s = i.modes.app.steps.clone();
        let at = &self.0;
        if let At::App = at { if let "установитьсоединение" | "connect" = low {
            s.last.replace("приложение: УстановитьСоединение".into());
            // as a window does it when it opens
            if !s.begun.replace(true) && !i.begin_work()? { s.begun.set(false); return Err("УстановитьСоединение: конфигурация не разрешила начать работу".into()) }
            s.pump(i)?;
            return Ok(Some(Value::Undefined))
        } }
        if !s.begun.get() { return Err("ТестируемоеПриложение: сначала нужно УстановитьСоединение()".into()) }
        // what every one of them has
        let seconds = |n: usize, usual: f64| arg(a, n).map_or(Ok(usual), |v| crate::interp::num(v).map(|n| rust_decimal::prelude::ToPrimitive::to_f64(&n).unwrap_or(usual)));
        // a search is a step only while it has found nothing: a failure tells what a person has done last
        let done = s.last.borrow().clone();
        let looked = |what: &str| -> Res<()> { let t = |n| arg(a, n).map_or(Ok(String::new()), |v| i.text(v)); s.last.replace(format!("{}: {what}({})", s.called(i, at), [t(0)?, t(1)?, t(2)?].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "))); Ok(()) };
        let first = |sec: f64| -> Res<Option<At>> { let x = s.until(i, sec, || Ok(s.find(i, at, a, 1)?.pop()))?; if x.is_some() { s.last.replace(done.clone()); } else { let t = s.last.take(); s.last.replace(format!("{t}: не найдено")); } Ok(x) };
        let r = match low {
            "найтиобъект" | "findobject" => { looked("НайтиОбъект")?; Some(first(seconds(3, 0.0)?)?.map_or(Value::Undefined, unit)) }
            "найтиобъекты" | "findobjects" => { looked("НайтиОбъекты")?; first(seconds(3, 0.0)?)?; Some(list(s.find(i, at, a, usize::MAX)?.into_iter().map(unit).collect())) }
            "ожидатьотображениеобъекта" | "waitforobjectdisplayed" => { looked("ОжидатьОтображениеОбъекта")?; Some(Value::Bool(first(seconds(3, 60.0)?)?.is_some())) }
            "получитьподчиненныеобъекты" | "getchildobjects" => { s.tick(i)?; Some(list(s.inside(i, at, false).into_iter().map(unit).collect())) }
            "получитьродителя" | "getparent" => Some(match at {
                At::App => Value::Undefined, At::Main | At::Window(_) => unit(At::App), At::Body(h) => unit(At::Window(h.clone())),
                At::Item(f, k) => unit(match form(f).items.borrow()[*k].parent { 0 => At::Body(Host::Form(f.clone())), p => At::Item(f.clone(), p) }),
                At::Bar(f, Some(t), ..) => unit(At::Item(f.clone(), *t)), At::Bar(f, ..) | At::Own(f, _) | At::Make(f, _) => unit(At::Body(Host::Form(f.clone()))),
                At::Answer(id, _) | At::Words(id) | At::Asked(id) => unit(At::Body(Host::Dialog(*id))),
            }),
            _ => None,
        };
        if r.is_some() { return Ok(r) }
        match at {
            At::App | At::Main | At::Window(_) => self.window(i, &s, low, a),
            At::Body(h) => self.body(i, &s, h, low, a),
            At::Item(f, k) => { let what = form(f).items.borrow()[*k].what; if what == What::Table { self.rows(i, &s, f, *k, low, a) } else { self.item(i, &s, f, *k, low, a) } }
            At::Asked(id) => self.asked(i, &s, *id, low, a),
            _ => self.button(i, &s, low),
        }
    }
}
const NOTHING: Value = Value::Undefined;
impl Unit {
    /// The application and its windows.
    fn window(&self, i: &Interp, s: &Screen, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = &self.0;
        let app = matches!(at, At::App);
        Ok(Some(match low {
            "разорватьсоединение" | "disconnect" if app => { s.begun.set(false); NOTHING }
            "получитьактивноеокно" | "getactivewindow" if app => { s.tick(i)?; unit(s.host().map_or(At::Main, At::Window)) }
            "установитьрезультатдиалогавыборафайла" | "setfiledialogresult" if app => {
                let names = match arg(a, 1) { None => vec![], Some(Value::Obj(o)) => match &**o { Obj::Array(v) => v.borrow().iter().map(|v| i.text(v)).collect::<Res<_>>()?, _ => return Err("УстановитьРезультатДиалогаВыбораФайла: нужно имя файла или массив имен".into()) }, Some(v) => vec![i.text(v)?] };
                s.files.replace(Some(if truth(need(a, 0)?)? { names } else { vec![] }));
                NOTHING
            }
            "очиститьрезультатдиалогавыборафайла" | "clearfiledialogresult" if app => { s.files.replace(None); NOTHING }
            "выполнитькоманду" | "executecommand" => { let t = i.text(need(a, 0)?)?; s.step(i, if app { at } else { &At::Main }, &format!("ВыполнитьКоманду «{t}»"), || s.go(i, &t))?; NOTHING }
            "активизировать" | "activate" if !app => { if let At::Window(Host::Form(f)) = at { s.step(i, at, "Активизировать", || { s.raise(f); Ok(()) })? } NOTHING }
            "закрыть" | "close" if !app => { let At::Window(h) = at else { return Err("главное окно теста не закрывается".into()) }; s.step(i, at, "Закрыть", || s.close(i, h))?; NOTHING }
            "получитьтекстысообщенийпользователю" | "getusermessagetexts" if !app => { let m = i.messages.borrow(); list(m.iter().skip(s.read.get().min(m.len())).map(|t| Value::str(t)).collect()) }
            "закрытьпанельсообщенийпользователю" | "closeusermessagespanel" if !app => { s.read.set(i.messages.borrow().len()); NOTHING }
            _ => return Ok(None),
        }))
    }
    fn body(&self, i: &Interp, s: &Screen, h: &Host, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = &self.0;
        Ok(Some(match (low, h) {
            ("активизировать" | "activate", Host::Form(f)) => { s.step(i, at, "Активизировать", || { s.raise(f); Ok(()) })?; NOTHING }
            ("текущаямодифицированность" | "currentmodified", Host::Form(f)) => Value::Bool(form(f).dirty.get()),
            ("получитьтекущийэлемент" | "getcurrentitem", Host::Form(f)) => form(f).current.get().map_or(NOTHING, |k| unit(At::Item(f.clone(), k))),
            ("найтикнопкупоумолчанию" | "finddefaultbutton", Host::Form(f)) => {
                let all = items(i, f);
                let own = (1..all.len()).find(|k| all[*k].what == What::Button && all[*k].main && all[*k].enabled && hidden(i, f, &all, *k).is_none()).map(|k| At::Item(f.clone(), k));
                own.or_else(|| s.inside(i, at, false).into_iter().find(|x| matches!(x, At::Bar(_, None, ..)))).map_or(NOTHING, unit)
            }
            ("найтикнопкупоумолчанию" | "finddefaultbutton", Host::Dialog(id)) => unit(At::Answer(*id, 0)),
            ("ожидатьзакрытие" | "waitforclosing", _) => { let sec = arg(a, 0).map_or(Ok(60.0), |v| crate::interp::num(v).map(|n| rust_decimal::prelude::ToPrimitive::to_f64(&n).unwrap_or(0.0)))?; Value::Bool(s.until(i, sec, || Ok(s.reach_open(h).then_some(())))?.is_some()) }
            ("выполнитьвыборизсписка" | "executechoicefromlist" | "выполнитьвыборизменю" | "executechoicefrommenu", Host::Dialog(id)) => {
                let t = i.text(need(a, 0)?)?;
                s.step(i, at, &format!("ВыполнитьВыборИзСписка «{t}»"), || { let n = s.dialog(*id, |d| d.buttons.iter().position(|b| fits(&t, &b.1)).ok_or_else(|| format!("в списке нет «{t}», есть: {}", texts(&d.buttons))))??; s.answer(i, *id, n) })?;
                NOTHING
            }
            _ => return Ok(None),
        }))
    }
    fn button(&self, i: &Interp, s: &Screen, low: &str) -> Res<Option<Value>> {
        let at = &self.0;
        Ok(Some(match low {
            "нажать" | "click" if !matches!(at, At::Words(_)) => { s.step(i, at, "Нажать", || s.press(i, at))?; NOTHING }
            "активизировать" | "activate" => { s.step(i, at, "Активизировать", || Ok(()))?; NOTHING }
            "текущаявидимость" | "currentvisible" | "текущаядоступность" | "currentenable" => Value::Bool(true),
            _ => return Ok(None),
        }))
    }
    /// The field of `ПоказатьВводСтроки` and the like.
    fn asked(&self, i: &Interp, s: &Screen, id: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = &self.0;
        let shown = || s.dialog(id, |d| d.input.as_ref().map_or(String::new(), |(x, at, e)| x.take(*at, e).map_or_else(|_| if let Edit::Text(t) | Edit::Lost(t) = e { t.clone() } else { String::new() }, |v| ui::show(i, &v))));
        Ok(Some(match low {
            "ввеститекст" | "inputtext" | "очистить" | "clear" => {
                let t = if low.starts_with('в') || low.starts_with('i') { i.text(need(a, 0)?)? } else { String::new() };
                s.step(i, at, &format!("ВвестиТекст «{t}»"), || {
                    let kinds = s.dialog(id, |d| d.input.as_ref().map(|(x, at, _)| (*at, x.kinds.clone())))?.unwrap_or_default();
                    let take = |n: usize| -> Res<Edit> {
                        let x = &kinds.1[n].1;
                        let e = typed(x, ui::cell(i, &crate::db::default(&x.ty), x).edit, &t)?;
                        let e = match e { Edit::Lost(t) => i.meant(&i.wish(x, &|_| None), &t).map_or(Edit::Lost(t), |c| Edit::Pick(Some(c))), e => e };
                        match ui::trouble(&e, x) { Some(t) => Err(format!("значение не принято: {t}").into()), None => Ok(e) }
                    };
                    // where several types are allowed, a person takes the one that suits
                    let (n, e) = match take(kinds.0) { Ok(e) => (kinds.0, e), Err(x) => (0..kinds.1.len()).find_map(|n| take(n).ok().map(|e| (n, e))).ok_or(x)? };
                    s.dialog(id, |d| if let Some(x) = &mut d.input { (x.1, x.2) = (n, e) })
                })?;
                NOTHING
            }
            "получитьпредставлениеданных" | "getdatapresentation" | "получитьтекстредактирования" | "getedittext" | "получитьотображаемыйтекст" | "getdisplayedtext" => Value::str(&shown()?),
            "активизировать" | "activate" => NOTHING,
            "текущаявидимость" | "currentvisible" | "текущаядоступность" | "currentenable" => Value::Bool(true),
            _ => return Ok(None),
        }))
    }
    /// Fields, buttons, groups and labels of a form.
    fn item(&self, i: &Interp, s: &Screen, f: &Rc<Obj>, k: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = &self.0;
        let x = form(f).items.borrow()[k].clone();
        let field = kind_of(&x) == FIELD;
        if let Some(v) = self.state(i, f, k, low) { return Ok(Some(v)) }
        Ok(Some(match low {
            "активизировать" | "activate" => {
                s.step(i, at, "Активизировать", || {
                    let all = items(i, f);
                    if !visible(&all, k) { return Err("не видно на форме".into()) }
                    if x.what == What::Page { return if page(&all, x.parent) == Some(k) { Ok(()) } else { i.turn_page(f, x.parent, k) } }
                    if let Some(x) = hidden(i, f, &all, k) { return Err(x.into()) }
                    if let Some(t) = i.table_of(f, k) { s.row(i, f, t)?; }
                    form(f).current.set(Some(k));
                    Ok(())
                })?;
                NOTHING
            }
            "нажать" | "click" if x.what == What::Button || x.link => { s.step(i, at, "Нажать", || s.press(i, at))?; NOTHING }
            "получитьтекущуюстраницу" | "getcurrentpage" if x.what == What::Pages => page(&items(i, f), k).map_or(NOTHING, |p| unit(At::Item(f.clone(), p))),
            "ввеститекст" | "inputtext" if field => { let t = i.text(need(a, 0)?)?; s.step(i, at, &format!("ВвестиТекст «{t}»"), || s.write(i, f, k, &t))?; NOTHING }
            "очистить" | "clear" if field => { s.step(i, at, "Очистить", || { let row = s.open_field(i, f, k)?.1; i.clear(f, k, row)?; i.item_relink(f, k, row); Ok(()) })?; NOTHING }
            "установитьотметку" | "setcheck" if x.what == What::Check => {
                s.step(i, at, "УстановитьОтметку", || { let row = s.open_field(i, f, k)?.1; let on = matches!(i.show_value(f, k, row)?, Value::Bool(true)); s.enter(i, f, k, row, Value::Bool(!on)) })?;
                NOTHING
            }
            "выбрать" | "startchoosing" if field => { s.step(i, at, "Выбрать", || s.choose(i, f, k))?; NOTHING }
            "открыть" | "open" if field => { s.step(i, at, "Открыть", || { let row = s.row_of(i, f, k)?; let v = i.show_value(f, k, row)?; if matches!(&v, Value::Ref(_, id) if *id != [0; 16]) { i.show_ref(&v) } else { Err("открывать нечего".into()) } })?; NOTHING }
            "открытьвыпадающийсписок" | "opendroplist" if field => { s.step(i, at, "ОткрытьВыпадающийСписок", || { let all = s.offers(i, f, k, "")?; s.drop.replace(Some(Drop { form: f.clone(), item: k, all })); Ok(()) })?; NOTHING }
            "закрытьвыпадающийсписок" | "closedroplist" if field => { s.drop.replace(None); NOTHING }
            "выпадающийсписокоткрыт" | "droplistisopen" if field => Value::Bool(s.drop.borrow().as_ref().is_some_and(|d| Rc::ptr_eq(&d.form, f) && d.item == k)),
            "ожидатьформированиявыпадающегосписка" | "waitfordroplistgeneration" if field => Value::Bool(s.drop.borrow().is_some()),
            "выполнитьвыборизспискавыбора" | "executechoicefromchoicelist" | "выполнитьвыборизвыпадающегосписка" | "executechoicefromdroplist" | "выбратьвариант" | "selectoption" if field => { let t = i.text(need(a, 0)?)?; s.step(i, at, &format!("выбрать из списка «{t}»"), || s.pick(i, f, k, &t))?; NOTHING }
            "получитьпредставлениеспискавыбора" | "getchoicelistpresentation" if field => list(s.offers(i, f, k, "")?.iter().map(|x| Value::str(&x.1)).collect()),
            "получитьпредставлениеданных" | "getdatapresentation" | "получитьотображаемыйтекст" | "getdisplayedtext" | "получитьтекстредактирования" | "getedittext" if field => { s.tick(i)?; Value::str(&i.show_text(f, k, s.row_of(i, f, k)?)) }
            _ => return Ok(None),
        }))
    }
    /// What may be asked of any element.
    fn state(&self, i: &Interp, f: &Rc<Obj>, k: usize, low: &str) -> Option<Value> {
        let all = items(i, f);
        Some(match low {
            "текущаявидимость" | "currentvisible" => Value::Bool(visible(&all, k)),
            "текущаядоступность" | "currentenable" => Value::Bool(up(&all, k).all(|k| all[k].enabled)),
            "текущийтолькопросмотр" | "currentreadonly" if !matches!(all[k].what, What::Button) => Value::Bool(!i.editable(f, k)),
            "получитьтекстподсказки" | "gettooltiptext" => Value::str(&all[k].tip),
            _ => return None,
        })
    }
    fn rows(&self, i: &Interp, s: &Screen, f: &Rc<Obj>, t: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let at = &self.0;
        if let Some(v) = self.state(i, f, t, low) { return Ok(Some(v)) }
        let step = |what: &str, g: &dyn Fn() -> Res<()>| s.step(i, at, what, || { if let Some(x) = hidden(i, f, &items(i, f), t) { return Err(x.into()) } g() }).map(|_| Some(NOTHING));
        // a person changes rows only where the form lets him
        let run = |what: &str, own: &str, of_list: &str| step(what, &|| {
            let c = if i.is_list(f, t) { of_list } else { own };
            if c.is_empty() || !i.allows(f, t, c) { return Err("форма этого не разрешает".into()) }
            let name = form(f).items.borrow()[t].name.clone();
            s.table(i, f, t, &name, c)
        });
        let to = |what: &str, g: &dyn Fn(usize, usize) -> Option<usize>| step(what, &|| {
            let n = i.count_rows(f, t)?;
            let r = form(f).items.borrow()[t].row.filter(|r| *r < n);
            match r.map_or((n > 0).then_some(0), |r| g(r, n)) { Some(r) => i.stand(f, t, Some(r)), None => Err("дальше строк нет".into()) }
        });
        match low {
            "активизировать" | "activate" => step("Активизировать", &|| { form(f).current.set(Some(t)); s.row(i, f, t).map(|_| ()) }),
            "добавитьстроку" | "addrow" => run("ДобавитьСтроку", "add", "create"),
            "скопироватьстроку" | "copyrow" => run("СкопироватьСтроку", "copy", "copy"),
            "изменитьстроку" | "changerow" => run("ИзменитьСтроку", "change", "change"),
            "удалитьстроку" | "deleterow" => run("УдалитьСтроку", "delete", "setdeletionmark"),
            "переключитьпометкуудалениястроки" | "switchrowdeletemark" => run("ПереключитьПометкуУдаленияСтроки", "", "setdeletionmark"),
            "закончитьредактированиестроки" | "endeditrow" => {
                if arg(a, 0).map_or(Ok(false), truth)? { return Err("ЗакончитьРедактированиеСтроки: отмена правки строки не поддерживается".into()) }
                run("ЗакончитьРедактированиеСтроки", "endedit", "")
            }
            "выделитьвсестроки" | "selectallrows" => run("ВыделитьВсеСтроки", "selectall", "selectall"),
            "выбрать" | "choose" => step("Выбрать", &|| { s.row(i, f, t)?.ok_or("в таблице нет строк")?; i.choose_row(f, t, None) }),
            "перейтикпервойстроке" | "gotofirstrow" => to("ПерейтиКПервойСтроке", &|_, _| Some(0)),
            "перейтикпоследнейстроке" | "gotolastrow" => step("ПерейтиКПоследнейСтроке", &|| match i.count_rows(f, t)? { 0 => Err("в таблице нет строк".into()), n => i.stand(f, t, Some(n - 1)) }),
            "перейтикследующейстроке" | "gotonextrow" => to("ПерейтиКСледующейСтроке", &|r, n| Some(r + 1).filter(|r| *r < n)),
            "перейтикпредыдущейстроке" | "gotopreviousrow" => to("ПерейтиКПредыдущейСтроке", &|r, _| r.checked_sub(1)),
            "перейтикстроке" | "gotorow" => {
                let want: Vec<(String, String)> = match need(a, 0)? { Value::Obj(o) => match &**o {
                    Obj::Map(m) => m.borrow().items.iter().flatten().map(|(k, v)| Ok((i.text(k)?, i.text(v)?))).collect::<Res<_>>()?,
                    Obj::Struct(m) => m.borrow().iter().map(|n| Ok((n.name.to_string(), i.text(&n.value)?))).collect::<Res<_>>()?,
                    _ => vec![],
                }, _ => vec![] };
                if want.is_empty() { return Err("ПерейтиКСтроке: нужно Соответствие: колонка и текст в ней".into()) }
                step(&format!("ПерейтиКСтроке {}", want.iter().map(|x| format!("{} = «{}»", x.0, x.1)).collect::<Vec<_>>().join(", ")), &|| {
                    let cols = want.iter().map(|x| Ok((s.column(i, f, t, &x.0)?, plain(&x.1)))).collect::<Res<Vec<_>>>()?;
                    let r = (0..i.count_rows(f, t)?).find(|r| cols.iter().all(|c| plain(&i.show_text(f, c.0, Some(*r))) == c.1)).ok_or("такой строки нет")?;
                    i.stand(f, t, Some(r))
                })
            }
            "получитьтекстячейки" | "getcelltext" => {
                s.tick(i)?;
                let k = s.column(i, f, t, &i.text(need(a, 0)?)?)?;
                let r = s.row(i, f, t)?.ok_or("ПолучитьТекстЯчейки: в таблице нет строк")?;
                Ok(Some(Value::str(&i.show_text(f, k, Some(r)))))
            }
            "получитьвыделенныестроки" | "getselectedrows" => {
                let now = s.row(i, f, t)?;
                let picks = form(f).items.borrow()[t].picks.clone();
                let mut out = vec![];
                for r in if picks.len() > 1 { picks } else { now.into_iter().collect() } {
                    let m = i.create("соответствие", &[])?;
                    for (k, _, title) in s.columns(i, f, t) { i.call_method(&m, "Вставить", vec![Value::str(&title), Value::str(&i.show_text(f, k, Some(r)))])?; }
                    out.push(m)
                }
                Ok(Some(list(out)))
            }
            _ => Ok(None),
        }
    }
}
impl Screen { /** Whether what is waited for has closed. */ fn reach_open(&self, h: &Host) -> bool { match h { Host::Form(f) => !self.is_open(f), Host::Dialog(id) => self.dialog(*id, |_| ()).is_err() } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_by_a_mask() {
        assert_eq!([fits("Заказ*", "Заказ 00001"), fits("*каз*1", "заказ 001"), fits("Заказ", "Заказ 1"), fits("Записать?", "Записать!"), fits("*", ""), fits("a*b", "ab")], [true, true, false, true, true, true]);
    }
}
