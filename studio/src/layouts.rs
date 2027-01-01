//! Templates of the configuration that are spreadsheet documents: where their files are and what they are called.
use crate::project::Project;
use registr::meta::Config;
use std::path::{Path, PathBuf};

pub const COMMON: &str = words!("Общие макеты");

#[derive(Clone, PartialEq, Debug)]
pub struct Layout { /** `Документ.Реализация.Макет.Накладная` */ pub name: String, pub title: String, /** `Template.xml` */ pub path: PathBuf, /** Its object; `None`: it is a common one. */ pub object: Option<usize> }
impl Layout {
    #[must_use]
    pub fn titled(&self, config: &Config) -> String { self.object.map_or(self.title.clone(), |object| format!("{}: {}", config.objects[object].name, self.title)) }
}

/// Files of templates under a folder, by the alphabet. Texts, schemes of reports and pictures are not drawn here.
fn sheets(folder: &Path) -> Vec<(String, PathBuf)> {
    let is_sheet = |path: &Path| {
        let mut head = [0; 600];
        let count = std::fs::File::open(path).and_then(|mut file| std::io::Read::read(&mut file, &mut head)).unwrap_or(0);
        String::from_utf8_lossy(&head[..count]).contains("http://v8.1c.ru/8.2/data/spreadsheet")
    };
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(folder).into_iter().flatten().flatten()
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path().join("Ext/Template.xml")))
        .filter(|(_, path)| is_sheet(path)).collect();
    found.sort_by_cached_key(|(name, _)| name.to_lowercase());
    found
}
/// All of them: those of objects first.
#[must_use]
pub fn read(root: &Path, config: &Config) -> Vec<Layout> {
    let own = config.objects.iter().enumerate().flat_map(|(object, about)| {
        sheets(&about.dir.join("Templates")).into_iter().map(move |(title, path)| Layout { name: format!("{}.{}.Макет.{title}", about.word(), about.name), title, path, object: Some(object) })
    });
    let common = sheets(&root.join("CommonTemplates")).into_iter().map(|(title, path)| Layout { name: format!("ОбщийМакет.{title}"), title, path, object: None });
    own.chain(common).collect()
}
impl Project {
    pub fn layout(&self, name: &str) -> Option<usize> { self.layouts.iter().position(|layout| layout.name.to_lowercase() == name.to_lowercase()) }
}

/// Where modules take a template or its area: the module of its object goes first. `area`: `ПолучитьОбласть("Строка")`, else the name of the template itself.
#[must_use]
pub fn used(project: &Project, layout: usize, area: Option<&str>, texts: &dyn Fn(usize) -> String) -> Option<(usize, usize)> {
    let about = &project.layouts[layout];
    let what = area.unwrap_or(&about.title).to_lowercase();
    let quoted = [format!("\"{what}\""), format!("\"{what}|"), format!("|{what}\"")];
    let find = |file: usize| {
        let text = texts(file).to_lowercase();
        let is_of_it = about.object.is_some() && project.files[file].object == about.object || text.contains(&about.title.to_lowercase());
        if !is_of_it { return None }
        let takes = |line: &str| ["получитьобласть", "getarea", "получитьмакет", "gettemplate", "макет", "template"].iter().any(|word| line.contains(word));
        text.lines().position(|line| takes(line) && quoted.iter().any(|name| line.contains(name)) || area.is_none() && line.contains(&quoted[0]))
    };
    let own = (0..project.files.len()).filter(|file| about.object.is_some() && project.files[*file].object == about.object);
    let other = (0..project.files.len()).filter(|file| about.object.is_none() || project.files[*file].object != about.object);
    own.chain(other).find_map(|file| find(file).map(|line| (file, line + 1)))
}
/// A value that a parameter may have: by the field of the object with this name, or by the name itself.
#[must_use]
pub fn sample(config: &Config, object: Option<usize>, name: &str) -> registr::value::Value {
    use registr::value::Value;
    let low = name.to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| low.contains(word));
    let field = object.and_then(|object| { let about = &config.objects[object]; about.fields.iter().chain(about.tabs.iter().flat_map(|tab| &tab.fields)).find(|field| field.low == low) });
    let (is_number, is_date) = field.map_or((false, false), |field| (field.ty.num.is_some(), field.ty.date));
    if is_date || field.is_none() && says(&["дата", "date", "период"]) { let now = registr::value::now(); return Value::Date(now - now.rem_euclid(registr::value::DAY)) }
    if says(&["номерстроки", "linenumber", "нпп"]) { return Value::int(1) }
    if says(&["прописью"]) { return Value::str(t!("тридцать две тысячи")) }
    if says(&["номер", "number"]) && !is_number { return Value::str("000000118") }
    if says(&["количество", "колво", "quantity"]) { return Value::int(4) }
    if says(&["цена", "price"]) { return Value::int(8000) }
    if is_number || says(&["сумма", "всего", "итог", "total", "amount", "ндс"]) { return Value::int(32000) }
    if says(&["телефон", "phone"]) { return Value::str("+998 90 000 00 00") }
    if says(&["единица", "unit"]) { return Value::str(t!("шт")) }
    if says(&["товар", "номенклатура", "product"]) { return Value::str(t!("Чай зелёный, 100 г")) }
    if says(&["контрагент", "покупатель", "поставщик", "продавец", "организация", "customer", "supplier", "company"]) { return Value::str(t!("ООО «Пример»")) }
    if says(&["склад", "warehouse"]) { return Value::str(t!("Основной склад")) }
    Value::str(&registr::change::title_of(name))
}
