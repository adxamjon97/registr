//! One run of a code that fills a template, for the editor of templates: what is taken from the base, the template and the document beside each other.
//! The base is only read, and what the code makes ends with the run.
use crate::db::Stopper;
use crate::interp::{Exc, Frame, Interp, Res};
use crate::jobs::Cargo;
use crate::lexer::Sym;
use crate::meta::{Config, Kind, MetaObj};
use crate::objects::{Named, Obj};
use crate::query::Window;
use crate::sheet::{Data, Fill, Sheet, read_text};
use crate::value::Value;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

/// How many documents of the base are offered as a sample.
const SAMPLES: usize = 20;
/// Names the code sees: the template, the document it fills, the thing that is printed.
pub const SEEN: [&str; 3] = ["Макет", "Лист", "Ссылка"];

pub struct Ask {
    pub cfg: Arc<Config>, pub base: String,
    /// The template as it stands in the editor and where its file is.
    pub layout: String, pub path: PathBuf,
    pub code: String,
    /// What the template belongs to, and the thing of this kind that is printed; `None`: the last one.
    pub object: Option<usize>, pub sample: Option<[u8; 16]>,
}
/// What has come out.
#[derive(Debug, Default)]
pub struct Tried { pub sheet: Option<Cargo>, /** Why the code has stopped. */ pub fault: String, pub samples: Vec<([u8; 16], String)>, pub sample: Option<[u8; 16]>, pub messages: Vec<String>, pub ms: u128 }
impl Tried {
    /// The document the code has filled.
    #[must_use]
    pub fn data(&self) -> Option<Data> {
        let Value::Obj(made) = self.sheet.as_ref()?.value() else { return None };
        crate::sheet::sheet(&made).map(|sheet| sheet.data.borrow().clone())
    }
}

/// Runs the code. An error of the code itself is in `fault`: the samples are still known. `begun` takes what can stop it.
pub fn run(ask: &Ask, begun: impl FnOnce(Stopper)) -> Result<Tried, String> {
    let interp = crate::query_try::opened(&ask.cfg, &ask.base, begun)?;
    let said = |fault: Exc| if crate::db::stopped(&fault.to_string()) { t!("Прервано").to_string() } else { fault.to_string() };
    crate::mcp_tools::only_read(&interp, || interp.freely(|| tried(&interp, ask))).map_err(said)
}
fn tried(interp: &Interp, ask: &Ask) -> Res<Tried> {
    let samples = ask.object.map_or(Ok(vec![]), |object| samples(interp, object))?;
    let sample = ask.sample.filter(|id| samples.iter().any(|one| one.0 == *id)).or(samples.first().map(|one| one.0));
    let printed = ask.object.zip(sample).map_or(Value::Undefined, |(object, id)| Value::Ref(object, id));
    let layout = Value::obj(Obj::Sheet(Box::new(Sheet::new(read_text(&interp.cfg, &ask.path, &ask.layout)?))));
    let sheet = Value::obj(Obj::Sheet(Box::new(Sheet::default())));
    let start = Instant::now();
    let done = interp.run_text(&SEEN.map(Sym::new), vec![layout, sheet.clone(), printed], &ask.code);
    let messages = interp.messages.take();
    Ok(Tried { fault: done.err().map(|fault| fault.to_string()).unwrap_or_default(), sheet: Cargo::of(&sheet).ok(), samples, sample, messages, ms: start.elapsed().as_millis() })
}
/// The last documents, or the first things of a catalog.
fn samples(interp: &Interp, object: usize) -> Res<Vec<([u8; 16], String)>> {
    let about = &interp.cfg.objects[object];
    let (order, filter) = match about.kind { Kind::Document => ("Все.Дата УБЫВ", ""), Kind::Catalog if about.fields.iter().any(|field| field.low == "этогруппа") => ("Все.Наименование", "ГДЕ НЕ Все.ЭтоГруппа "), Kind::Catalog => ("Все.Наименование", ""), _ => return Ok(vec![]) };
    let text = format!("ВЫБРАТЬ ПЕРВЫЕ {SAMPLES} Все.Ссылка, Все.Представление ИЗ {}.{} КАК Все {filter}УПОРЯДОЧИТЬ ПО {order}", about.word(), about.name);
    let (found, _) = interp.piece(&text, &Rc::new(Obj::Struct(RefCell::new(Vec::<Named>::new()))), Window::Rows(0, SAMPLES as u64))?;
    found.rows.iter().filter_map(|row| match row.first() { Some(Value::Ref(_, id)) => Some((*id, row.get(1))), _ => None }).map(|(id, name)| Ok((id, name.map_or(Ok(String::new()), |name| interp.text(name))?))).collect()
}
impl Interp {
    /// Runs a text that sees these names with their values.
    pub(crate) fn run_text(&self, names: &[Sym], values: Vec<Value>, text: &str) -> Res<()> {
        let mut frame = Frame::new(Rc::new(crate::parser::parse_module("", "", &Default::default())?), None, values, None);
        frame.more = names.to_vec();
        self.execute(&mut frame, text, 1)
    }
}

/// The code to begin with: every section of the template in its order, the section of rows in a loop over the table its parameters are of.
#[must_use]
pub fn outline(cfg: &Config, object: Option<usize>, data: &Data) -> String {
    let about = object.map(|object| &cfg.objects[object]);
    let mut areas: Vec<(usize, &str, BTreeSet<String>)> = data.names.iter().filter_map(|(name, area)| area.rows.filter(|_| area.cols.is_none()).map(|rows| (rows.0, name.as_str(), asked(data, rows)))).collect();
    areas.sort_by_key(|area| area.0);
    if areas.is_empty() { return "Лист.Вывести(Макет);\n".into() }

    areas.iter().map(|(_, name, asked)| {
        let table = about.and_then(|about| table_of(about, name, asked));
        let (from, tab) = if table.is_some() { ("СтрокаТаблицы", "  ") } else { ("Ссылка", "") };
        let fill = if asked.is_empty() || about.is_none() { String::new() } else { format!("{tab}Область.Параметры.Заполнить({from});\n") };
        let put = format!("{tab}Область = Макет.ПолучитьОбласть(\"{name}\");\n{fill}{tab}Лист.Вывести(Область);\n");
        table.map_or(put.clone(), |table| format!("Для Каждого СтрокаТаблицы Из Ссылка.{table} Цикл\n{put}КонецЦикла;\n"))
    }).collect::<Vec<_>>().join("\n")
}
/// Names of parameters in these rows.
fn asked(data: &Data, (top, bottom): (usize, usize)) -> BTreeSet<String> {
    data.rows.iter().take(bottom + 1).skip(top).flat_map(|row| row.cells.iter()).flat_map(|(_, cell)| match cell.fill {
        Fill::Param => vec![cell.param.to_lowercase()],
        Fill::Template => cell.text.split('[').skip(1).filter_map(|part| part.split_once(']')).map(|(name, _)| name.to_lowercase()).collect(),
        _ => vec![],
    }).filter(|name| !name.is_empty()).collect()
}
/// The table most parameters of a section are fields of, when the thing itself knows fewer.
fn table_of<'a>(about: &'a MetaObj, section: &str, asked: &BTreeSet<String>) -> Option<&'a str> {
    let own = about.fields.iter().filter(|field| asked.contains(&*field.low)).count();
    about.tabs.iter().map(|tab| (tab.fields.iter().filter(|field| asked.contains(&*field.low)).count(), tab)).filter(|(known, tab)| *known > own || tab.name.eq_ignore_ascii_case(section)).max_by_key(|(known, _)| *known).map(|(_, tab)| tab.name.as_ref())
}
