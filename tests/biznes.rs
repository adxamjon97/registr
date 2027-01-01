//! «Registr Biznes», the configuration `examples/biznes`: from an order that lacks goods to the profit, and all the sums to the last tiyin.
//! What is asked and counted is in `tests/biznes/Module.bsl`, a common module that is put into a copy of the configuration.
#[path = "shared/fiscal.rs"]
mod fiscal;
#[path = "shared/operator.rs"]
mod operator;
use registr::interp::Interp;
use registr::users::Login;
use registr::value::Value;
use std::path::{Path, PathBuf};

const MODULE: &str = "ПроверкаБизнеса";

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() { copy(&entry.path(), &target) } else { std::fs::write(&target, std::fs::read(entry.path()).unwrap()).unwrap() }
    }
}

/// A company that has just started: the configuration with the module of the tests, and what the first start fills in.
fn company(name: &str) -> (Folder, Interp) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = Folder(std::env::temp_dir().join(format!("registr-biznes-{name}-{}", std::process::id())));
    copy(&root.join("examples/biznes"), &folder.0);
    let own = std::fs::read_to_string(folder.0.join("CommonModules/Запасы.xml")).unwrap();
    std::fs::write(folder.0.join(format!("CommonModules/{MODULE}.xml")), own.replace("<Name>Запасы<", &format!("<Name>{MODULE}<"))).unwrap();
    copy(&root.join("tests/biznes"), &folder.0.join(format!("CommonModules/{MODULE}/Ext")));
    let host = Interp::open(&folder.0, ":memory:").unwrap();
    host.call_export("ПервыйЗапуск.ЗаполнитьПустуюБазу", vec![]).unwrap();
    (folder, host)
}
/// The same base for a person of this role.
fn entered(folder: &Folder, role: &str) -> Interp {
    Interp::open_as(&folder.0, folder.0.join("base.db").to_str().unwrap(), Login::Name { name: role.into(), password: String::new() }).unwrap_or_else(|error| panic!("{role}: {error}"))
}
/// Runs a line of code in the module of the tests and gives its `Результат`; a failure names the line it has happened in.
fn run(host: &Interp, code: &str) -> String {
    let answer = host.call_export(&format!("{MODULE}.Проверить"), vec![Value::str(code)]);
    let said = host.messages.borrow().join("\n");
    answer.map(|value| value.text().to_string()).unwrap_or_else(|error| panic!("{code}: {}\n{said}", error.text))
}

#[test]
fn an_order_goes_from_missing_goods_to_profit() {
    let (_folder, host) = company("order");
    assert_eq!(run(&host, "Результат = ОтЗаказаДоПрибыли()"), "Закупить,Принять,Отгрузить,Оплатить,", "the steps of the order");
}

#[test]
fn returns_transfers_and_stock_taking_keep_the_sums_whole() {
    let (_folder, host) = company("returns");
    run(&host, "ВозвратыИПересчет()");
}

#[test]
fn goods_of_others_the_past_and_empty_cash_are_guarded() {
    let (_folder, host) = company("refusals");
    run(&host, "Отказы()");
    let said = host.messages.borrow().join("\n").replace('\u{a0}', "");
    for part in ["«Стул» не хватает: нужно 6, свободно 5, в резерве для других 35", "«Касса» не хватает денег: нужно 20000000,01"] {
        assert!(said.contains(part), "{part} is not in {said}");
    }
}

#[test]
fn the_turnover_tax_has_no_vat() {
    let (_folder, host) = company("turnover");
    run(&host, "НалогСОборота()");
}

#[test]
fn hundreds_of_operations_leave_the_balance_whole() {
    let (_folder, host) = company("random");
    let posted: usize = run(&host, "Результат = СлучайныеОперации(300)").parse().unwrap();
    assert!(posted > 150, "only {posted} of 300 were posted");
}

#[test]
fn each_role_does_its_own_part_of_an_order() {
    let (folder, _) = company("roles");
    let owner = Interp::open(&folder.0, folder.0.join("base.db").to_str().unwrap()).unwrap();
    owner.call_export("ПервыйЗапуск.ЗаполнитьПустуюБазу", vec![]).unwrap();
    run(&owner, "СНачальнымиОстатками()");
    run(&owner, "Результат = Элемент(\"Контрагенты\", \"Мебель Завод\")");
    run(&owner, "Результат = Элемент(\"Контрагенты\", \"Анвар Савдо\")");
    for role in ["Администратор", "Руководитель", "Продавец", "Кладовщик", "Бухгалтер", "Мастер", "Кассир", "ОформительПечати"] { owner.save_user(None, role, role, Some(""), &[role.into()], true, true).unwrap(); }
    run(&owner, "ЗаданиеДляМастера(); Вода = Товар(\"Вода\"); Расценить(Вода, 3000); ЗавезтиТовар(Вода, 5, 2000)");
    drop(owner);

    // the step is offered only to those who can take it: a seller does not buy, a warehouse keeper takes no money
    for (role, step) in [("Продавец", ""), ("Кладовщик", ""), ("Бухгалтер", ""), ("Руководитель", ""), ("Администратор", "")] {
        assert_eq!(run(&entered(&folder, role), &format!("Результат = РаботаРоли(\"{role}\")")), step, "{role}");
    }
    assert_eq!(run(&entered(&folder, "Мастер"), "Результат = РаботаМастера()"), "3 6", "tables and boards of the foreman");
    assert_eq!(run(&entered(&folder, "Кассир"), "Результат = РаботаКассира()"), "", "the shift of a cashier is written into stock and money");
    // a seller ships and the invoice appears by itself, but only an accountant signs it, and the key of the partner is seen by nobody of them
    let (sells, signs) = ("ОбменСчетамиФактурами.Подготовить(Новый Массив(), \"Отправить\")", "Результат = Константы.КлючПартнераЭДО.Получить()");
    assert_eq!(run(&entered(&folder, "Бухгалтер"), "Результат = Итог(\"ВЫБРАТЬ КОЛИЧЕСТВО(СчетФактура.Ссылка) КАК Итог ИЗ Документ.СчетФактура КАК СчетФактура\") > 0"), "Да", "sales of others have made invoices");
    run(&entered(&folder, "Бухгалтер"), sells);
    for (role, code, why) in [("Продавец", sells, "ведёт бухгалтер"), ("Бухгалтер", signs, "Нарушение прав доступа")] {
        let error = entered(&folder, role).call_export(&format!("{MODULE}.Проверить"), vec![Value::str(code)]).unwrap_err();
        assert!(error.text.contains(why), "{role}: {}", error.text);
    }
    // the look of a receipt is changed by those who have the right, the till only prints it
    let changed = "ШаблоныПечатиСервер.Сохранить(ШаблоныПечатиСервер.ШаблонДляПравки(Перечисления.НазначенияПечати.ЧекМагазина))";
    run(&entered(&folder, "ОформительПечати"), changed);
    let error = entered(&folder, "Кассир").call_export(&format!("{MODULE}.Проверить"), vec![Value::str(changed)]).unwrap_err();
    assert!(error.text.contains("Нарушение прав доступа"), "a cashier changed a template: {}", error.text);
    for (role, foreign) in [("Кассир", "РасходДенег"), ("Продавец", "РасходДенег"), ("Кладовщик", "ПоступлениеДенег"), ("Бухгалтер", "РеализацияТоваров"), ("Мастер", "РасходДенег")] {
        let error = entered(&folder, role).call_export(&format!("{MODULE}.Проверить"), vec![Value::str(&format!("Документы.{foreign}.СоздатьДокумент().Записать()"))]).unwrap_err();
        assert!(error.text.contains("Нарушение прав доступа"), "{role} wrote {foreign}: {}", error.text);
        // who does not see a document does not open its form by the name either
        if role == "Продавец" {
            let error = entered(&folder, role).create_form(&format!("Документ.{foreign}.Форма.ФормаДокумента"), &Value::Undefined).map(|_| ()).unwrap_err();
            assert!(error.text.contains("Просмотр: Документ.РасходДенег"), "{role} opened {foreign}: {}", error.text);
        }
    }
}

#[test]
fn each_role_opens_its_forms() {
    let (folder, _) = company("forms");
    let base = folder.0.join("base.db");
    let program = |words: &[&str], role: &str| {
        let done = std::process::Command::new(env!("CARGO_BIN_EXE_registr")).args(words).arg(&folder.0).arg(&base).args(if words == ["user"] { vec![role, role] } else { vec![] }).env("REGISTR_USER", if words == ["user"] { "Администратор" } else { role }).env("REGISTR_PASSWORD", "").output().unwrap();
        format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))
    };
    let roles = ["Администратор", "Руководитель", "Продавец", "Кладовщик", "Бухгалтер", "Мастер", "Кассир", "ОформительПечати"];
    for role in roles { assert!(program(&["user"], role).contains("добавлен"), "{role}") }
    for role in roles {
        let said = program(&["forms"], role);
        assert!(said.contains("с ошибками 0"), "{role}: {said}");
    }
}

#[test]
fn a_call_becomes_a_deal_and_a_deal_an_order() {
    let (_folder, host) = company("deal");
    run(&host, "ОтЗвонкаДоЗаказа()");
}

#[test]
fn a_closed_month_holds_the_profit_of_trade() {
    let (_folder, host) = company("month");
    run(&host, "ЗакрытиеМесяца()");
    let said = host.messages.borrow().join("\n");
    assert!(said.contains("Месяц закрыт"), "a document of a closed month says why it is refused: {said}");
}

#[test]
fn accounting_that_is_switched_on_later_has_the_same_entries() {
    let (_folder, host) = company("late");
    run(&host, "ПроводкиЗаднимЧислом()");
}

#[test]
fn the_comparison_of_accounting_and_trade_has_no_difference() {
    let (_folder, host) = company("compare");
    run(&host, "ВозвратыИПересчет(); ЗаданиеДляМастера(); Результат = РаботаМастера()");
    let report = host.cfg.objects.iter().position(|object| object.name == "СверкаСУчетом").unwrap();
    let (_, _, settings) = host.report_variants(report).unwrap().remove(0);
    host.compose_variant(report, &settings).unwrap_or_else(|error| panic!("{error}"));
    let text = std::fs::read_to_string(host.cfg.root.join("Reports/СверкаСУчетом/Templates/Основная/Ext/Template.xml")).unwrap();
    let query = text.split("<query>").nth(1).unwrap().split("</query>").next().unwrap().replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">");
    let code = format!(
        "Запрос = Новый Запрос(\"ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Всего, СУММА(ВЫБОР КОГДА Итоги.Разница <> 0 ТОГДА 1 ИНАЧЕ 0 КОНЕЦ) КАК Расхождений ИЗ (ВЫБРАТЬ Части.Раздел КАК Раздел, СУММА(Части.Учет - Части.Проводки) КАК Разница ИЗ ({query}) КАК Части СГРУППИРОВАТЬ ПО Части.Раздел) КАК Итоги\"); Запрос.УстановитьПараметр(\"НачалоПериода\", '20270101'); Запрос.УстановитьПараметр(\"КонецПериода\", '20270131235959'); Строки = Запрос.Выполнить().Выгрузить(); Результат = \"\" + Строки[0].Всего + \" \" + Строки[0].Расхождений"
    );
    assert_eq!(run(&host, &code.replace('\n', " ")), "8 0", "sections of the report and those that differ");
}

#[test]
fn accounts_and_rules_are_in_the_menu_of_an_accountant() {
    let (_folder, host) = company("accounts");
    let section = registr::sections::interface(&host).into_iter().find(|section| section.name == "Бухгалтерия").expect("the section of accounting");
    for name in ["СчетаУчета", "СчетаПроводок", "ЗакрытиеМесяца", "ОборотноСальдоваяВедомость"] {
        let object = host.cfg.objects.iter().position(|object| object.name == name).unwrap();
        assert!(section.has(object), "{name} is not in the menu");
    }
    let first = |name: &str, column: &str| {
        let list = host.open_named(name, &Value::Undefined).unwrap().unwrap_or_else(|| panic!("{name}: the window has a list"));
        host.show_form(&list).unwrap();
        let place = |low: &str| registr::form::form(&list).items.borrow().iter().position(|item| item.low == low).unwrap_or_else(|| panic!("{name}: {low}"));
        assert!(host.count_rows(&list, place("список")).unwrap() > 10, "{name}: rows");
        host.show_text(&list, place(column), Some(0))
    };
    assert_eq!(first("ПланСчетов.СчетаУчета.ФормаСписка", "списоккод"), "0000", "accounts go by their code");
    assert_eq!(first("РегистрСведений.СчетаПроводок.ФормаСписка", "списокпериод"), "01.01.2020", "a register by days shows no time");
}

#[test]
fn a_module_that_is_switched_off_leaves_the_menu() {
    let (_folder, host) = company("modules");
    let menu = |host: &Interp| registr::sections::interface(host).iter().map(|section| section.name.clone()).collect::<Vec<_>>().join(",");
    assert!(menu(&host).contains("CRM"), "the section is there from the first start: {}", menu(&host));
    run(&host, "Константы.ИспользоватьCRM.Установить(Ложь)");
    assert!(!menu(&host).contains("CRM"), "the section is gone: {}", menu(&host));
    assert_eq!(run(&host, "Результат = Заказы.ДелаНаСегодня().Количество()"), "0", "the first page works without the module");
}

#[test]
fn a_recipe_gives_the_cost_and_the_profit_of_own_goods() {
    let (_folder, host) = company("recipe");
    assert_eq!(run(&host, "Результат = ОтРецептаДоПрибыли()"), "Произвести,Выпустить,Отгрузить", "the steps of the order");
}

#[test]
fn a_hundred_tasks_of_production_leave_the_balance_whole() {
    let (_folder, host) = company("tasks");
    run(&host, "СлучайноеПроизводство(100)");
}

#[test]
fn production_that_is_switched_off_leaves_the_menu_and_the_orders() {
    let (_folder, host) = company("workshop");
    let in_menu = || registr::sections::interface(&host).iter().any(|section| section.name == "Производство");
    assert!(in_menu(), "the section is there from the first start");
    run(&host, "ЗаданиеДляМастера()");
    let step = "Результат = Заказы.ХодЗаказа(ЗаказИзделия()).Шаг";
    assert_eq!(run(&host, step), "Произвести", "own goods are made");
    run(&host, "Константы.ИспользоватьПроизводство.Установить(Ложь)");
    assert!(!in_menu(), "the section is gone");
    assert_eq!(run(&host, step), "Закупить", "without the module goods are bought");
}

#[test]
fn wages_of_a_month_are_counted_once_and_taxes_are_paid() {
    let (_folder, host) = company("wages");
    run(&host, "ЗарплатаЗаМесяц()");
}

#[test]
fn a_plan_of_a_month_gives_tasks_and_a_purchase_once() {
    let (_folder, host) = company("plan");
    run(&host, "ПланМесяца()");
    assert!(host.messages.borrow().join("\n").contains("На этот месяц уже есть"), "the second plan says why it is refused");
}

#[test]
fn a_budget_stands_beside_the_facts_of_the_month() {
    let (_folder, host) = company("budget");
    run(&host, "БюджетМесяца()");
}

#[test]
fn shifts_of_a_till_keep_stock_money_and_accounting_whole() {
    let (_folder, host) = company("shop");
    run(&host, "ДниМагазина()");
}

/// What a person does at the till: presses a card, pays with a note, takes the change, returns the goods and closes the shift.
#[test]
fn the_till_sells_returns_and_closes_by_its_buttons() {
    let (_folder, host) = company("till");
    run(&host, "Вода = Товар(\"Вода\"); Расценить(Вода, 3000); ЗавезтиТовар(Вода, 5, 2000)");
    let till = host.create_form("ОбщаяФорма.РабочееМестоКассира", &Value::Undefined).unwrap().unwrap();
    host.show_form(&till).unwrap();
    let place = |low: &str| registr::form::form(&till).items.borrow().iter().position(|item| item.low == low).unwrap_or_else(|| panic!("no element {low}"));
    let press = |low: &str, answer: &str| {
        host.press(&till, place(low)).unwrap_or_else(|error| panic!("{low}: {}", error.text));
        assert_eq!(host.messages.borrow_mut().drain(..).chain(host.notices.borrow_mut().drain(..)).collect::<Vec<_>>().join("\n"), answer, "what the person is told after {low}");
    };
    let shown = |low: &str| host.show_text(&till, place(low), None).replace('\u{a0}', "");
    let choose = |table: &str| {
        let table = place(table);
        registr::form::form(&till).items.borrow_mut()[table].row = Some(0);
        host.choose_row(&till, table, None).unwrap_or_else(|error| panic!("{}", error.text));
    };
    let enter = |low: &str, row: Option<usize>, number: &str| host.enter(&till, place(low), row, Value::Num(number.parse().unwrap())).unwrap_or_else(|error| panic!("{low}: {}", error.text));
    assert!(registr::form::form(&till).items.borrow()[place("поиск")].look.iter().any(|look| look.0 == "подсказкаввода" && look.1.text().contains("штрих")), "the search says what may be typed");

    press("открытьсмену", "");
    choose("витрина");
    choose("витрина");
    assert_eq!(shown("итого"), "6000", "two bottles of water");
    press("наличными", "");
    enter("полученнаясумма", None, "10000");
    assert_eq!(shown("сдача"), "4000", "the change");
    press("оплачено", "Чек оплачен: № 1");
    assert_eq!(shown("итого"), "0", "the next customer begins with an empty receipt");

    choose("проданные");
    enter("возвратколичество", Some(0), "1");
    assert_eq!(shown("суммавозврата"), "3000", "one bottle comes back");
    press("оформитьвозврат", "Деньги возвращены: 3\u{a0}000");
    assert_eq!(shown("должнобыть"), "3000", "the money in the till");
    enter("посчитаннаясумма", None, "3000");
    press("закрытьсмену", "");
    assert_eq!(run(&host, "Результат = Формат(РозничныеПродажи.ДенегПоУчету(РозничныеПродажи.КассовыеМеста()[0]), \"ЧГ=\")"), "3000", "the records agree with the till");
}

/// The till refuses a sale that the tax office cannot get, registers each receipt and closes the day of the module with the shift.
#[test]
fn a_till_with_a_fiscal_module_sells_only_what_it_registers() {
    let (_folder, host) = company("till_fiscal");
    let module = fiscal::start(false);
    run(&host, &format!("Место = РозничныеПродажи.КассовыеМеста()[0].ПолучитьОбъект(); Место.ФискальныйМодуль = Истина; Место.АдресМодуля = \"{}\"; Место.Записать(); Вода = Товар(\"Вода\"); Расценить(Вода, 3000); ЗавезтиТовар(Вода, 5, 2000)", module.address));
    let told = || {
        let warnings = host.asks.borrow_mut().drain(..).filter_map(|ask| if let registr::form::Ask::Warning { text, .. } = ask { Some(text) } else { None }).collect::<Vec<_>>();
        host.messages.borrow_mut().drain(..).chain(host.notices.borrow_mut().drain(..)).chain(warnings).collect::<Vec<_>>().join("\n")
    };
    let till = Screen::open(&host, "ОбщаяФорма.РабочееМестоКассира");
    till.press("открытьсмену");
    assert_eq!((told().as_str(), module.state.lock().unwrap().is_open), ("", true), "the day of the module opens with the shift");
    assert!(till.shown("состояниемодуля", None).contains("ZZ000000000000"), "the state is on the screen: {}", till.shown("состояниемодуля", None));

    till.choose("витрина", 0);
    till.press("картой");
    assert_eq!((told().as_str(), till.shown("итого", None).as_str()), ("Нет кода ИКПУ или кода упаковки: Вода", "3000"), "no payment without the codes");
    run(&host, "Карточка = Элемент(\"Номенклатура\", \"Вода\").ПолучитьОбъект(); Карточка.ИКПУ = \"02202001001000001\"; Карточка.КодУпаковки = \"1504957\"; Карточка.Записать()");

    module.state.lock().unwrap().is_out = true;
    till.press("картой");
    assert!(!told().is_empty(), "the module is pulled out");
    assert_eq!((till.shown("итого", None).as_str(), module.state.lock().unwrap().receipts.len()), ("3000", 0), "the receipt waits");
    module.state.lock().unwrap().is_out = false;
    till.press("картой");
    assert_eq!((told().as_str(), till.shown("итого", None).as_str()), ("Чек оплачен: № 1", "0"), "paid");
    assert_eq!(module.state.lock().unwrap().registered, [1], "registered at once");

    till.choose("витрина", 0);
    module.state.lock().unwrap().loses_an_answer = true;
    till.press("картой");
    assert!(told().contains("№ 2"), "the customer has paid, the receipt is registered later");
    till.press("закрытьсмену");
    told();
    let state = module.state.lock().unwrap();
    assert_eq!((state.registered.len(), state.is_open, state.sent), (2, false, 2), "the rest is registered, the day is closed");
}

/// A form as a person has it on the screen.
struct Screen<'a> { host: &'a Interp, form: std::rc::Rc<registr::objects::Obj> }
impl<'a> Screen<'a> {
    fn open(host: &'a Interp, name: &str) -> Self {
        let form = host.create_form(name, &Value::Undefined).unwrap_or_else(|error| panic!("{name}: {}", error.text)).unwrap();
        host.show_form(&form).unwrap();
        Screen { host, form }
    }
    fn place(&self, low: &str) -> usize { registr::form::form(&self.form).items.borrow().iter().position(|item| item.low == low).unwrap_or_else(|| panic!("no element {low}")) }
    fn press(&self, low: &str) { self.host.press(&self.form, self.place(low)).unwrap_or_else(|error| panic!("{low}: {}", error.text)) }
    fn shown(&self, low: &str, row: Option<usize>) -> String { self.host.show_text(&self.form, self.place(low), row).replace('\u{a0}', "") }
    fn enter(&self, low: &str, row: Option<usize>, value: Value) { self.host.enter(&self.form, self.place(low), row, value).unwrap_or_else(|error| panic!("{low}: {}", error.text)) }
    fn choose(&self, table: &str, row: usize) {
        let table = self.place(table);
        registr::form::form(&self.form).items.borrow_mut()[table].row = Some(row);
        self.host.choose_row(&self.form, table, None).unwrap_or_else(|error| panic!("{}", error.text));
    }
}

#[test]
fn prices_discounts_and_bonuses_keep_the_sums_whole() {
    let (_folder, host) = company("prices");
    run(&host, "ЦеныСкидкиИБонусы()");
}

/// The prices are counted from the cost, a rule is switched on in the list, the card of a customer and the bonuses work at the till.
#[test]
fn a_receipt_is_printed_by_the_template_a_person_has_changed() {
    let (_folder, host) = company("templates");
    run(&host, "ШаблоныПечати()");
}

#[test]
fn labels_fill_a_sheet_and_documents_are_printed_together() {
    let (_folder, host) = company("together");
    run(&host, "ПечатьМногих()");
}

#[test]
fn receipts_are_registered_in_a_fiscal_module() {
    for as_form in [false, true] {
        let (_folder, host) = company(if as_form { "fiscal_form" } else { "fiscal" });
        let module = fiscal::start(as_form);
        run(&host, &format!("ДеньСМодулем(\"{}\")", module.address));
        {
            let state = module.state.lock().unwrap();
            assert_eq!((state.receipts.len(), state.registered.len(), state.is_open), (2, 2, false), "a sale, a return and the end of the day");
            let sale = &state.receipts[0];
            assert_eq!((fiscal::number(sale, "ReceivedCash"), fiscal::number(sale, "PaymentType"), fiscal::number(sale, "Operation")), (4_200_000, 1, 0), "money in tiyins");
            assert_eq!(fiscal::number(&state.receipts[1], "Operation"), 1, "a return");
        }
        module.state.lock().unwrap().loses_an_answer = true;
        run(&host, &format!("ПотерянныйОтвет(\"{}\")", module.address));
        assert_eq!(module.state.lock().unwrap().registered.len(), 3, "the same receipt is registered once");
    }
}

#[test]
fn an_invoice_is_made_by_its_sale_and_checked() {
    let (_folder, host) = company("invoice");
    run(&host, "СчетИзПродажи()");
    let (_folder, host) = company("simplified");
    run(&host, "УпрощенныйНДС()");
}

const OF_A_SUPPLIER: &str = r#"{"FacturaDoc":{"FacturaNo":"77","FacturaDate":"2026-12-30"},"ContractDoc":{"ContractNo":"5","ContractDate":"2026-02-01"},"SellerTin":"302222222","Seller":{"Name":"Mebel Zavod MCHJ"},"ProductList":{"Products":[{"Name":"Стул","CatalogCode":"02202001001000001","PackageCode":"1504957","PackageName":"dona","Count":10,"Summa":100000,"DeliverySum":1000000,"VatRate":12,"VatSum":120000,"DeliverySumWithVat":1120000},{"Name":"Полка настенная","CatalogCode":"02202001001000077","PackageCode":"1504957","PackageName":"dona","Count":"2","Summa":"100000","DeliverySum":"200000","VatRate":12,"VatSum":"24000","DeliverySumWithVat":"224000"}]}}"#;

#[test]
fn invoices_go_to_an_operator_and_come_from_suppliers() {
    let (folder, host) = company("operator");
    let operator = operator::start();
    run(&host, &format!("ГотовыйОператор(\"{}\")", operator.address));
    run(&host, "Отправка()");
    {
        let state = operator.state.lock().unwrap();
        let sent = &state.drafts[0];
        let field = |path: &[&str]| path.iter().fold(sent, |at, name| at.get(name).unwrap_or_else(|| panic!("{name}"))).write();
        assert_eq!((state.drafts.len(), state.strangers), (1, 0));
        assert_eq!((field(&["SellerTin"]), field(&["BuyerTin"]), field(&["ContractDoc", "ContractNo"]), field(&["ContractDoc", "ContractDate"])), (r#""300000001""#.into(), r#""301111111""#.into(), r#""14""#.into(), r#""2026-01-05""#.into()));
        let goods = field(&["ProductList", "Products"]);
        assert!([r#""CatalogCode":"02202001001000001""#, r#""DeliverySum":520000"#, r#""VatRate":12"#, r#""VatSum":62400"#, r#""DeliverySumWithVat":582400"#].iter().all(|part| goods.contains(part)), "{goods}");
        assert!(state.signed[0].0 == "OUT1/sign" && state.signed[0].1.contains("SIGNED+0a"), "the signature goes with its stamp of time: {:?}", state.signed);
    }

    // the answer about a draft is lost: the second time it is found, not made again
    operator.state.lock().unwrap().loses_an_answer = true;
    assert!(run(&host, "Счет = ПродатьСтул(); Результат = Подписать(Счет, \"Отправить\")").contains("Нет связи"), "the queue is told of");
    assert_eq!(run(&host, "Счет = Документы.СчетФактура.НайтиПоНомеру(\"000000002\", ТекущаяДата()); Результат = Подписать(Счет, \"Отправить\") + Счет.Идентификатор"), "OUT2");
    assert_eq!(operator.state.lock().unwrap().drafts.len(), 2, "no invoice twice");

    // the customers answer; an unknown code changes nothing
    operator.state.lock().unwrap().codes = vec![3, 4];
    assert_eq!(run(&host, "Итог = ОбменСчетамиФактурами.Получить(); Результат = \"\" + Итог.Ответов + XMLСтрока(Документы.СчетФактура.НайтиПоРеквизиту(\"Идентификатор\", \"OUT1\").Состояние) + Документы.СчетФактура.НайтиПоРеквизиту(\"Идентификатор\", \"OUT2\").Пояснение"), "2ПодтвержденNarx notöğri");
    operator.state.lock().unwrap().codes = vec![99, 4];
    assert_eq!(run(&host, "Результат = ОбменСчетамиФактурами.Получить().Ответов"), "0");
    // a rejected one is followed by a new one when the sale is posted again
    assert_eq!(run(&host, "Старый = Документы.СчетФактура.НайтиПоРеквизиту(\"Идентификатор\", \"OUT2\"); Старый.Основание.ПолучитьОбъект().Записать(РежимЗаписиДокумента.Проведение); Результат = ЕгоСчет(Старый.Основание).Состояние = Перечисления.СостоянияСчетов.ЖдетПодписи И ЕгоСчет(Старый.Основание) <> Старый"), "Да");

    operator.state.lock().unwrap().incoming.push((OF_A_SUPPLIER.into(), 2));
    run(&host, "Входящие()");
    operator.state.lock().unwrap().incoming.push((OF_A_SUPPLIER.into(), 2));
    assert_eq!(run(&host, "ОбменСчетамиФактурами.Получить(); Счет = Документы.СчетФактура.НайтиПоРеквизиту(\"Идентификатор\", \"IN2\"); Результат = Подписать(Счет, \"Отклонить\", \"Не наш товар\") + Счет.Пояснение"), "Не наш товар");
    assert!(operator.state.lock().unwrap().signed.iter().any(|(what, body)| what == "IN2/reject" && body.contains("Не наш товар")), "the supplier learns why");
    assert_eq!(run(&host, "Результат = ОбменСчетамиФактурами.СведенияПоИНН(\"302222222\").МФО + ОбменСчетамиФактурами.ПоискКодов(\"suv\")[1].КодУпаковки"), "000011504958");

    // without the internet sales go on and nothing is lost
    operator.state.lock().unwrap().is_down = true;
    assert_eq!(run(&host, "Счет = ПродатьСтул(); Подписать(Счет, \"Отправить\"); Результат = XMLСтрока(Счет.Состояние)"), "ЖдетПодписи");
    drop(folder);
}

#[test]
fn a_price_a_discount_and_a_card_go_through_their_forms() {
    let (_folder, host) = company("price_forms");
    run(&host, "ЗавезтиТовар(Товар(\"Вода\"), 9, 10000); НоваяСкидка(\"Летняя\", 10, Новый Структура(\"Действует\", Ложь)); Карта = Элемент(\"Контрагенты\", \"Азиз\").ПолучитьОбъект(); Карта.НомерКарты = \"777\"; Карта.Записать()");
    let number = |text: &str| Value::Num(text.parse().unwrap());
    let prices = Screen::open(&host, "Документ.УстановкаЦен.Форма.ФормаДокумента");
    prices.enter("наценка", None, number("40"));
    prices.press("посебестоимости");
    assert_eq!(prices.shown("товарыцена", Some(0)), "15500", "11 200 with VAT, 40 % more, rounded to 500");
    prices.enter("товарыцена", Some(0), number("10000"));
    assert_eq!(prices.shown("товарынаценка", Some(0)), "-11 %", "a price below the cost");
    prices.enter("товарыцена", Some(0), number("20000"));
    assert!(host.write_form(&prices.form, Some("Проведение")).unwrap(), "the document is posted");

    let rules = Screen::open(&host, "Справочник.Скидки.Форма.ФормаСписка");
    assert_eq!((rules.shown("правиланазвание", Some(0)).as_str(), rules.shown("правилаусловие", Some(0)).as_str()), ("Летняя, 10 %", "На все товары"), "a rule in words");
    host.stand(&rules.form, rules.place("правила"), Some(0)).unwrap();
    rules.enter("правиладействует", Some(0), Value::Bool(true));

    let till = Screen::open(&host, "ОбщаяФорма.РабочееМестоКассира");
    till.press("открытьсмену");
    till.choose("витрина", 0);
    assert_eq!((till.shown("итого", None).as_str(), till.shown("скидкачека", None).as_str(), till.shown("чекбезскидки", Some(0)).as_str()), ("18000", "-2000", "20000"), "the sum with the discount and the one struck out");
    let aziz = host.call_export(&format!("{MODULE}.Элемент"), vec![Value::str("Контрагенты"), Value::str("Азиз")]).unwrap();
    till.enter("покупатель", None, aziz.clone());
    assert_eq!(till.shown("будетначислено", None), "За этот чек начислим: 360 бонусов", "2 % of the sum");
    till.press("картой");
    till.choose("витрина", 0);
    till.enter("покупатель", None, aziz);
    till.enter("платитьбонусами", None, Value::Bool(true));
    assert_eq!((till.shown("итого", None).as_str(), till.shown("оплатабонусами", None).as_str()), ("17640", "-360"), "the bonuses of the first receipt pay for the second");
    till.press("картой");
    assert_eq!(till.shown("покупатель", None), "", "the next customer has no card yet");
    till.choose("проданные", 0);
    assert_eq!(till.shown("суммавозврата", None), "17640", "what was paid comes back");
}

#[test]
fn planning_that_is_switched_off_leaves_the_menu() {
    let (_folder, host) = company("planning");
    let in_menu = || registr::sections::interface(&host).iter().any(|section| section.name == "Планирование");
    assert!(in_menu(), "the section is there from the first start");
    run(&host, "Константы.ИспользоватьПланирование.Установить(Ложь)");
    assert!(!in_menu(), "the section is gone");
}
