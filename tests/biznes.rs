//! «Registr Biznes», the configuration `examples/biznes`: from an order that lacks goods to the profit, and all the sums to the last tiyin.
//! What is asked and counted is in `tests/biznes/Module.bsl`, a common module that is put into a copy of the configuration.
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
    for role in ["Администратор", "Руководитель", "Продавец", "Кладовщик", "Бухгалтер", "Мастер", "Кассир"] { owner.save_user(None, role, role, Some(""), &[role.into()], true, true).unwrap(); }
    run(&owner, "ЗаданиеДляМастера(); Вода = Товар(\"Вода\"); Расценить(Вода, 3000); ЗавезтиТовар(Вода, 5, 2000)");
    drop(owner);

    // the step is offered only to those who can take it: a seller does not buy, a warehouse keeper takes no money
    for (role, step) in [("Продавец", ""), ("Кладовщик", ""), ("Бухгалтер", ""), ("Руководитель", ""), ("Администратор", "")] {
        assert_eq!(run(&entered(&folder, role), &format!("Результат = РаботаРоли(\"{role}\")")), step, "{role}");
    }
    assert_eq!(run(&entered(&folder, "Мастер"), "Результат = РаботаМастера()"), "3 6", "tables and boards of the foreman");
    assert_eq!(run(&entered(&folder, "Кассир"), "Результат = РаботаКассира()"), "", "the shift of a cashier is written into stock and money");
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
    let roles = ["Администратор", "Руководитель", "Продавец", "Кладовщик", "Бухгалтер", "Мастер", "Кассир"];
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
