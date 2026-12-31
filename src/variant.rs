//! Forms of reports: the common ones that serve many reports, the variant of a report a form works with, and the settings a person has changed.
//! `ОсновнаяФорма`, `ОсновнаяФормаНастроек`, `ОсновнаяФормаВарианта` of a report, or those of the configuration when the report names none.
use crate::dcs::{copy, part_of};
use crate::form::{form, Def, Holds, Item, TitleAt, What};
use crate::interp::{truth, Interp, Res};
use crate::meta::{child, txt, Config, Field, Kind, Role, Ty, N};
use crate::objects::Obj;
use crate::settings::Store;
use crate::value::Value;
use std::rc::Rc;

/// The main form, the one of settings, the one of a variant: `CommonForm.X`, `Report.Y.Form.Z`.
pub(crate) fn forms_of(kind: Kind, pr: N) -> [String; 3] { if kind == Kind::Report { ["DefaultForm", "DefaultSettingsForm", "DefaultVariantForm"].map(|t| txt(pr, t)) } else { Default::default() } }
pub(crate) fn usual_forms(root: &std::path::Path) -> [String; 3] {
    let read = || { let p = root.join("Configuration.xml"); let t = crate::meta::read(&p).ok()?; let d = crate::meta::parse(&p, &t).ok()?; let pr = child(d.root_element().children().find(|c| c.is_element())?, "Properties")?; Some(["DefaultReportForm", "DefaultReportSettingsForm", "DefaultReportVariantForm"].map(|t| txt(pr, t))) };
    if root.join("Configuration.xml").exists() { read().unwrap_or_default() } else { Default::default() }
}
/// Which of them a word means.
pub(crate) fn which(word: Option<&str>) -> Option<usize> { Some(match word { None | Some("форма" | "form" | "формаобъекта" | "objectform" | "формаотчета" | "reportform") => 0, Some("форманастроек" | "settingsform") => 1, Some("формаварианта" | "variantform") => 2, _ => return None }) }
/// The full name of the form of a report. A form of the report itself is named by its own name.
pub(crate) fn name_of(cfg: &Config, m: usize, w: usize) -> Option<String> { let o = &cfg.objects[m]; [&o.report_forms[w], &cfg.report_forms[w]].into_iter().find(|n| !n.is_empty()).cloned() }
/// A common form that works for this report: its main attribute is the report, `ОтчетОбъект` without a name.
pub(crate) fn fitted(d: &Def, m: usize) -> Option<Def> {
    let k = d.attrs.iter().position(|a| a.main && matches!(&*a.tag, "ReportObject" | "ОтчетОбъект"))?;
    let mut d = d.clone();
    (d.attrs[k].holds, d.meta) = (Holds::Object(m), Some(m));
    Some(d)
}
const KEY: &str = "ключтекущеговарианта";
const USER: &str = "ТекущиеПользовательскиеНастройки";
impl Interp {
    /// The report a form is of, with the composer of its settings.
    fn report_in(&self, o: &Rc<Obj>) -> Option<(usize, Value)> {
        let Ok(Value::Obj(v)) = self.main_value(o) else { return None };
        let Obj::Data(d) = &*v else { return None };
        if self.meta(d.meta).kind != Kind::Report { return None }
        Some((d.meta, self.report_prop(d, "компоновщикнастроек").ok()??))
    }
    fn full(&self, m: usize) -> String { let o = self.meta(m); format!("{}.{}", o.word(), o.name) }
    fn key_of(&self, o: &Rc<Obj>) -> String { self.form_more(form(o), KEY).map(|v| if matches!(v, Value::Undefined) { String::new() } else { self.text(&v).unwrap_or_default() }).unwrap_or_default() }
    fn param_of(&self, o: &Rc<Obj>, ru: &str, en: &str) -> Value { let p = Value::Obj(form(o).params.clone()); [ru, en].iter().filter_map(|n| self.get(&p, n).ok()).find(|v| !matches!(v, Value::Undefined)).unwrap_or(Value::Undefined) }
    /// Whether the form works with variants at all: a report without a schema does not.
    pub(crate) fn begins_report(&self, o: &Rc<Obj>) -> Res<()> {
        if self.report_in(o).is_none() { return Ok(()) }
        let key = self.param_of(o, "ключварианта", "variantkey");
        if !matches!(key, Value::Undefined) { self.form_more_set(form(o), KEY, &key); }
        Ok(())
    }
    /// After `ПриСозданииНаСервере`: the variant asked for, else the one of the last time, else the first of the schema; then what the person has changed.
    pub(crate) fn load_report(&self, o: &Rc<Obj>) -> Res<()> {
        let Some((m, composer)) = self.report_in(o) else { return Ok(()) };
        if let fixed @ Value::Obj(_) = self.param_of(o, "фиксированныенастройки", "fixedsettings") { if part_of(&fixed).is_some() { self.call_method(&composer, "ЗагрузитьФиксированныеНастройки", vec![fixed])?; } }
        let mut key = self.key_of(o);
        if key.is_empty() { if let Some((_, v)) = self.settings(Store::System, &format!("{}/КлючТекущегоВарианта", self.full(m)))?.into_iter().find(|s| s.0.is_empty()) { key = self.text(&v)? } }
        let given = self.param_of(o, "вариант", "variant");
        self.put_variant(o, m, &composer, &key, Some(given).filter(|v| part_of(v).is_some_and(|p| p.kind == "НастройкиКомпоновкиДанных")))
    }
    /// The settings of a variant by its key: of the schema, else those that were saved. `None`: there is no such one.
    fn variant_by(&self, m: usize, key: &str) -> Res<Option<(String, String, Value)>> {
        let own = self.report_variants(m)?;
        if key.is_empty() { return Ok(own.into_iter().next()) }
        if let Some(v) = own.iter().find(|v| v.0.eq_ignore_ascii_case(key)) { return Ok(Some(v.clone())) }
        let v = match self.variants_kept(m)? {
            Some(s) => self.call_method(&s, "Загрузить", vec![Value::str(&self.full(m)), Value::str(key)])?,
            None => self.settings(Store::Variants, &self.full(m))?.into_iter().find(|s| s.0 == key).map_or(Value::Undefined, |s| s.1),
        };
        Ok(part_of(&v).is_some().then(|| (key.to_string(), String::new(), v.clone())))
    }
    /// `ХранилищеВариантов` of the report or of the configuration, when it is not the standard one.
    fn variants_kept(&self, m: usize) -> Res<Option<Value>> {
        let of = |p: std::path::PathBuf, t: &str| -> Option<String> { let x = crate::meta::read(&p).ok()?; let d = crate::meta::parse(&p, &x).ok()?; let r = d.descendants().find(|n| n.tag_name().name() == t)?; Some(r.text()?.trim().split_once('.')?.1.to_string()) };
        let n = of(self.meta(m).dir.with_extension("xml"), "VariantsStorage").or_else(|| of(self.cfg.root.join("Configuration.xml"), "ReportsVariantsStorage")).filter(|n| !n.is_empty());
        Ok(n.map(|n| Value::obj(Obj::Own(crate::own::Own::Storage(n.into())))))
    }
    fn put_variant(&self, o: &Rc<Obj>, m: usize, composer: &Value, key: &str, given: Option<Value>) -> Res<()> {
        let found = match given { Some(v) => Some((key.to_string(), String::new(), v)), None => self.variant_by(m, key)?.or(self.variant_by(m, "")?) };
        let Some((key, title, set)) = found else { return Ok(()) };
        let set = copy(&set);
        self.form_more_set(form(o), KEY, &Value::str(&key));
        self.form_more_set(form(o), "представлениетекущеговарианта", &Value::str(&title));
        let set = self.fire(o, 0, "beforeloadvariantatserver", vec![set])?.swap_remove(0);
        if part_of(&set).is_some() { self.call_method(composer, "ЗагрузитьНастройки", vec![set.clone()])?; }
        self.form_more_set(form(o), "вариантмодифицирован", &Value::Bool(false));
        self.fire(o, 0, "onloadvariantatserver", vec![set])?;
        let user = match self.param_of(o, "пользовательскиенастройки", "usersettings") { v if part_of(&v).is_some() => v, _ => self.settings(Store::System, &self.user_key(o, m))?.into_iter().find(|s| s.0.is_empty()).map_or(Value::Undefined, |s| s.1) };
        self.put_user_settings(o, composer, user)
    }
    fn user_key(&self, o: &Rc<Obj>, m: usize) -> String { format!("{}/{}/{USER}", self.full(m), self.key_of(o)) }
    fn put_user_settings(&self, o: &Rc<Obj>, composer: &Value, user: Value) -> Res<()> {
        let user = if part_of(&user).is_some() { user } else { self.get(composer, "пользовательскиенастройки")? };
        let user = self.fire(o, 0, "beforeloadusersettingsatserver", vec![user])?.swap_remove(0);
        if part_of(&user).is_some() { self.call_method(composer, "ЗагрузитьПользовательскиеНастройки", vec![user.clone()])?; }
        self.form_more_set(form(o), "пользовательскиенастройкимодифицированы", &Value::Bool(false));
        self.fire(o, 0, "onloadusersettingsatserver", vec![user])?;
        self.fire(o, 0, "onupdateusersettingsetatserver", vec![Value::Bool(true)]).map(|_| ())
    }
    /// `УстановитьТекущийВариант`
    pub(crate) fn turn_variant(&self, o: &Rc<Obj>, key: &str) -> Res<()> {
        let Some((m, composer)) = self.report_in(o) else { self.form_more_set(form(o), KEY, &Value::str(key)); return Ok(()) };
        self.keep_report(o)?;
        self.put_variant(o, m, &composer, key, None)
    }
    /// `УстановитьТекущиеПользовательскиеНастройки`: those kept under this key.
    pub(crate) fn turn_user_settings(&self, o: &Rc<Obj>, key: &str) -> Res<()> {
        let Some((m, composer)) = self.report_in(o) else { return Ok(()) };
        let object = format!("{}/{}", self.full(m), self.key_of(o));
        let v = self.settings(Store::Reports, &object)?.into_iter().find(|s| s.0 == key).map(|s| s.1).ok_or_else(|| format!("Пользовательские настройки «{key}» не найдены"))?;
        self.form_more_set(form(o), "ключтекущихпользовательскихнастроек", &Value::str(key));
        self.put_user_settings(o, &composer, v)
    }
    /// The settings on the screen become a variant: `ПриСохраненииВариантаНаСервере`, then the storage.
    pub fn save_variant(&self, o: &Rc<Obj>, key: &str, title: &str) -> Res<()> {
        let (m, composer) = self.report_in(o).ok_or("У формы нет отчёта с настройками")?;
        let set = self.fire(o, 0, "onsavevariantatserver", vec![self.call_method(&composer, "ПолучитьНастройки", vec![])?])?.swap_remove(0);
        let d = Value::obj(crate::settings::description());
        for (n, v) in [("ключобъекта", self.full(m)), ("ключнастроек", key.to_string()), ("представление", title.to_string())] { self.set(&d, n, Value::str(&v))? }
        match self.variants_kept(m)? {
            Some(s) => { self.call_method(&s, "Сохранить", vec![Value::str(&self.full(m)), Value::str(key), set, d])?; }
            None => { self.settings_call(Store::Variants, "сохранить", &[Value::str(&self.full(m)), Value::str(key), set, d])?; }
        }
        for (n, v) in [(KEY, Value::str(key)), ("представлениетекущеговарианта", Value::str(title)), ("вариантмодифицирован", Value::Bool(false))] { self.form_more_set(form(o), n, &v); }
        Ok(())
    }
    /// What a person has set in a report is there the next time: when the form closes or takes another variant.
    pub(crate) fn keep_report(&self, o: &Rc<Obj>) -> Res<()> {
        let Some((m, composer)) = self.report_in(o) else { return Ok(()) };
        // a form of settings gives them to its owner, and a report that was opened with settings of its own is of one time
        let one_time = part_of(&self.param_of(o, "пользовательскиенастройки", "usersettings")).is_some() || matches!(&form(o).def.kind[..], "Settings" | "Variant");
        if one_time || !self.can_named("saveuserdata", "configuration.") { return Ok(()) }
        let user = self.fire(o, 0, "onsaveusersettingsatserver", vec![self.get(&composer, "пользовательскиенастройки")?])?.swap_remove(0);
        let (full, key) = (self.full(m), self.key_of(o));
        self.keep_settings(&[(Store::System, &format!("{full}/КлючТекущегоВарианта"), "", Some(Value::str(&key))), (Store::System, &format!("{full}/{key}/{USER}"), "", part_of(&user).filter(|p| !p.items.borrow().is_empty()).map(|_| user.clone()))])
    }
    /// `СкомпоноватьРезультат` of a form: the handlers of the form check it, the document of the form gets it.
    pub(crate) fn compose_in(&self, o: &Rc<Obj>) -> Res<()> {
        let v = self.main_value(o)?;
        let f = form(o);
        let k = { let a = f.attrs.borrow(); let own = f.def.result.to_lowercase(); a.iter().position(|a| a.low == own).or_else(|| a.iter().position(|a| a.holds == Holds::Sheet && matches!(&*a.low, "результат" | "result"))).or_else(|| a.iter().position(|a| a.holds == Holds::Sheet)) };
        let k = k.ok_or("В форме нет табличного документа для отчёта")?;
        let to = f.values.borrow()[k].clone();
        if !self.check_form(o)? { return Ok(()) }
        self.call_method(&to, "Очистить", vec![])?;
        self.call_method(&v, "СкомпоноватьРезультат", vec![to]).map(|_| ())
    }
    /// The form shows a report made at once: `СформироватьПриОткрытии`.
    pub(crate) fn opens_report(&self, o: &Rc<Obj>) -> Res<()> {
        if self.report_in(o).is_none() || !truth(&self.param_of(o, "сформироватьприоткрытии", "generateonopen")).unwrap_or(false) { return Ok(()) }
        self.compose_in(o)
    }
    /// The bar of a report form has «Сформировать» unless the form does it itself.
    pub(crate) fn composes(&self, o: &Rc<Obj>) -> bool { form(o).def.kind.as_str() == "Main" && self.report_in(o).is_some() }
    // ---- the settings of a person as fields of a form
    /// `СоздатьЭлементыФормыПользовательскихНастроек`: a field for every setting a person may change, named as the platform names them: `КомпоновщикНастроекПользовательскиеНастройкиЭлемент0Значение`.
    pub(crate) fn make_setting_items(&self, o: &Rc<Obj>, group: Option<usize>, mode: &str) -> Res<()> {
        let Some((_, composer)) = self.report_in(o) else { return Ok(()) };
        let f = form(o);
        let main = f.attrs.borrow().iter().find(|a| a.main).map(|a| a.low.clone()).unwrap_or_default();
        let to = group.unwrap_or(0);
        // what this method has made here before
        let start = NAME.to_lowercase();
        { let mut i = f.items.borrow_mut(); let old: Vec<usize> = i[to].kids.iter().copied().filter(|k| i[*k].low.starts_with(&start)).collect(); let mut all = old.clone(); while let Some(k) = all.pop() { i[k].gone = true; all.extend(i[k].kids.clone()) } i[to].kids.retain(|k| !old.contains(k)); }
        let user = self.get(&composer, "пользовательскиенастройки")?;
        for (n, x) in part_of(&user).map(|p| p.list()).unwrap_or_default().iter().enumerate() {
            let Some(p) = part_of(x) else { continue };
            let value = value_of(p);
            // a whole filter, order or appearance is worked with in the form of settings; a mark is enough for one appearance
            if value.is_none() && !matches!(p.kind, "ЭлементУсловногоОформленияКомпоновкиДанных" | "ГруппаЭлементовОтбораКомпоновкиДанных") { continue }
            let quick = p.str("режимотображения");
            if quick == "Недоступный" || mode != "Все" && mode != "All" && quick == "Обычный" { continue }
            let path = format!("{main}.компоновщикнастроек.пользовательскиенастройки[{n}]");
            let title = self.setting_title(x)?;
            let mut i = f.items.borrow_mut();
            let mut add = |name: String, what: What, up: usize, make: &dyn Fn(&mut Item)| { let k = i.len(); let mut x = Item::new(&name, what, up); make(&mut x); i.push(x); i[up].kids.push(k); k };
            let row = add(format!("{NAME}{n}"), What::Group, to, &|x| x.show_title = false);
            add(format!("{NAME}{n}Использование"), What::Check, row, &|x| { x.path = format!("{path}.использование"); x.title = title.clone(); x.title_at = TitleAt::Right; });
            if let Some(v) = value { add(format!("{NAME}{n}Значение"), What::Input, row, &|x| { x.path = format!("{path}.{v}"); x.title = title.clone(); x.title_at = TitleAt::None; }); }
        }
        Ok(())
    }
    fn setting_title(&self, x: &Value) -> Res<String> {
        let Some(p) = part_of(x) else { return Ok(String::new()) };
        for n in ["представлениепользовательскойнастройки", "представление"] { let t = self.text(&p.at(n))?; if !t.is_empty() { return Ok(t) } }
        let of = [p.at("параметр"), p.at("левоезначение")].into_iter().find(|v| !matches!(v, Value::Undefined)).unwrap_or(Value::Undefined);
        let own = self.known_setting(x).map(|k| k.str("заголовок")).unwrap_or_default();
        Ok(if own.is_empty() { crate::ui::label(self.text(&of)?.rsplit('.').next().unwrap_or("")) } else { own })
    }
    /// The parameter or the field of the schema a setting is about, as `Доступн…` give it.
    fn known_setting(&self, x: &Value) -> Option<Known> {
        let p = part_of(x)?;
        let schema = p.home.borrow().clone();
        let v = if p.kind.starts_with("ЗначениеПараметра") {
            let all = crate::dcs::Part::new("ЗначенияПараметровДанныхКомпоновкиДанных");
            *part_of(&all)?.home.borrow_mut() = schema;
            self.call_method(&self.get(&all, "доступныепараметры").ok()?, "НайтиПараметр", vec![p.at("параметр")]).ok()?
        } else {
            let all = crate::dcs::Part::new("ОтборКомпоновкиДанных");
            *part_of(&all)?.home.borrow_mut() = schema;
            self.call_method(&self.get(&all, "доступныеполяотбора").ok()?, "НайтиПоле", vec![p.at("левоезначение")]).ok()?
        };
        part_of(&v)?;
        Some(Known(v))
    }
    /// A table of a form over `КомпоновщикНастроек.ПользовательскиеНастройки`: a cell of its row. `None`: this is not such a table.
    pub(crate) fn user_setting(&self, all: &Value, row: usize, column: &str) -> Option<Res> {
        if part_of(all)?.kind != "ПользовательскиеНастройкиКомпоновкиДанных" { return None }
        let x = part_of(all)?.list().get(row).cloned()?;
        let p = part_of(&x)?;
        Some(Ok(match USER_COLUMNS.iter().position(|c| c.0 == column || c.1 == column)? {
            0 => Value::Bool(p.used()),
            1 => return Some(self.setting_title(&x).map(|t| Value::str(&t))),
            2 => p.at("видсравнения"),
            3 => value_of(p).map_or(Value::Undefined, |n| p.at(n)),
            4 => Value::Bool(p.str("режимотображения") == "БыстрыйДоступ"),
            _ => Value::Undefined,
        }))
    }
    /// The column of such a table: it is only looked at, the settings are changed in their own form.
    pub(crate) fn user_setting_field(&self, o: &Rc<Obj>, path: &str) -> Option<(Field, bool)> {
        let (up, last) = path.rsplit_once('.')?;
        if !matches!(up.rsplit('.').next(), Some("пользовательскиенастройки" | "usersettings")) { return None }
        let k = USER_COLUMNS.iter().position(|c| c.0 == last || c.1 == last)?;
        if part_of(&self.path_value(o, up).ok()?)?.kind != "ПользовательскиеНастройкиКомпоновкиДанных" { return None }

        let ty = match k { 0 | 4 => Ty::boolean(), 1 => Ty::text(0), _ => Ty { any: true, ..Default::default() } };
        Some((Field { title: String::new(), name: last.into(), low: last.into(), ty, role: Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None }, false))
    }
    /// What a field of a form with a path inside of the composer edits: the mark of use or a value of the type of the schema.
    pub(crate) fn setting_field(&self, o: &Rc<Obj>, path: &str) -> Option<(Field, bool)> {
        let (up, last) = path.rsplit_once('.')?;
        let field = |ty: Ty, edit: bool| Some((Field { title: String::new(), name: last.into(), low: last.into(), ty, role: Role::Attr, required: false, side: "", flag: String::new(), index: false, rule: None }, edit));
        if last == "использование" || last == "use" { return field(Ty::boolean(), true) }
        let any = || Ty { any: true, ..Default::default() };
        if !up.ends_with(']') || !matches!(last, "значение" | "value" | "правоезначение" | "rightvalue") { return self.path_value(o, path).ok().and_then(|_| field(any(), false)) }
        let x = self.path_value(o, up).ok()?;
        let ty = self.known_setting(&x).and_then(|k| self.get(&k.0, "типзначения").ok()).and_then(|t| if let Value::Obj(t) = &t { if let Obj::Types(t) = &**t { Some(t.clone()) } else { None } } else { None });
        field(ty.unwrap_or_else(any), true)
    }
}
struct Known(Value);
impl Known { fn str(&self, n: &str) -> String { part_of(&self.0).map(|p| p.str(n)).unwrap_or_default() } }
/// Columns of a table over the settings of a person, Russian and English; there are no pictures here.
const USER_COLUMNS: [(&str, &str); 7] = [("использование", "use"), ("настройка", "setting"), ("видсравнения", "comparisontype"), ("значение", "value"), ("редактированиевформеотчета", "editinreportform"), ("картинканастройки", "settingpicture"), ("картинказначения", "valuepicture")];
const NAME: &str = "КомпоновщикНастроекПользовательскиеНастройкиЭлемент";
/// The property of a setting that a person fills.
fn value_of(p: &crate::dcs::Part) -> Option<&'static str> { if p.kind.starts_with("ЗначениеПараметра") { Some("значение") } else if p.kind == "ЭлементОтбораКомпоновкиДанных" { Some("правоезначение") } else { None } }
