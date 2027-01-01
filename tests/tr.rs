//! The dictionary of the window, `src/tr.txt`: nothing that is shown is missing in it, and nothing Russian is shown past it.
use registr::meta::{Kind, Role};
use registr::tr::{LANGS, TABLE, tr, within};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A text in quotes of a source: its line, what stands before it and whether it is in `t!(…)`, `tr(…)` or `words!(…)`.
struct Text { line: usize, before: String, said: bool, text: String }
/// Russian texts of a source up to its tests.
fn texts(s: &str) -> Vec<Text> {
    let c: Vec<char> = s[..["mod ", "pub(crate) mod "].iter().filter_map(|word| s.find(&format!("#[cfg(test)]\n{word}"))).min().unwrap_or(s.len())].chars().collect();
    let (mut out, mut i, mut line, mut depth, mut words) = (vec![], 0, 1, 0, None);
    let starts = |i: usize, t: &str| t.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    while i < c.len() {
        let begun = i;
        match c[i] {
            '/' if starts(i, "//") => while i < c.len() && c[i] != '\n' { i += 1 },
            '/' if starts(i, "/*") => { while i < c.len() && !starts(i, "*/") { i += 1 } i += 2 }
            // a letter in quotes, not the name of a lifetime
            '\'' if c.get(i + 1) == Some(&'\\') => { i += 3; while c[i] != '\'' { i += 1 } i += 1 }
            '\'' if c.get(i + 2) == Some(&'\'') => i += 3,
            '"' => {
                let marks = c[..i].iter().rev().take_while(|x| **x == '#').count();
                let raw = i > marks && c[i - marks - 1] == 'r';
                let end = if raw { format!("\"{}", "#".repeat(marks)) } else { "\"".into() };
                i += 1;
                while !starts(i, &end) { i += if !raw && c[i] == '\\' { 2 } else { 1 } }
                let text: String = c[begun + 1..i].iter().collect();
                i += end.chars().count();
                let before = c[begun.saturating_sub(24)..begun].iter().collect::<String>().trim_end().to_string();
                if text.chars().any(|x| matches!(x, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')) { out.push(Text { line, said: words.is_some() || ["t!(", "tr("].iter().any(|w| before.strip_suffix(w).is_some_and(|b| !b.ends_with(|x: char| x.is_alphanumeric() || x == '_'))), before, text }) }
            }
            x => {
                if starts(i, "words!(") { words = Some(depth); i += 6 }
                if matches!(x, '(' | '[' | '{') || c[i] == '(' { depth += 1 }
                if matches!(x, ')' | ']' | '}') { depth -= 1; if words == Some(depth) { words = None } }
                i += 1
            }
        }
        line += c[begun..i.min(c.len())].iter().filter(|x| **x == '\n').count();
    }
    out
}
fn sources(dir: &str) -> Vec<(String, String)> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).unwrap() { let p = e.unwrap().path(); if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|e| e == "rs") { out.push(p) } } }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut v = vec![];
    walk(&root, &mut v);
    v.sort();
    let all: Vec<(String, String)> = v.into_iter().map(|p| (p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n"))).collect();
    // whole files of tests are named by `#[path = "…"]` under `#[cfg(test)]`
    let tests: HashSet<String> = all.iter().flat_map(|f| f.1.split("#[cfg(test)]\n#[path = \"").skip(1).map(|t| t.split('"').next().unwrap().to_string())).collect();
    all.into_iter().filter(|f| !tests.contains(&f.0) && f.0 != "tr.rs").collect()
}
/// Rows of the table and the remark over each.
fn table() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut under = "";
    TABLE.lines().filter_map(|l| if l.starts_with('#') { under = l; None } else { Some((under, l.split('\t').collect())) }).collect()
}

#[test]
fn nothing_is_missing_in_the_dictionary() {
    let rows = table();
    let known: HashMap<&str, usize> = rows.iter().enumerate().map(|(n, r)| (r.1[0], n)).collect();
    assert_eq!(known.len(), rows.len(), "a text stands twice");
    let mut used: HashSet<String> = Kind::ALL.iter().chain([&Kind::Recalc, &Kind::Points]).flat_map(|k| [k.title(), k.ru()]).map(Into::into).collect();
    let mut lost: Vec<String> = used.iter().filter(|t| !known.contains_key(t.as_str())).cloned().collect();
    for (f, s) in ["src", "studio/src"].into_iter().flat_map(|d| sources(d).into_iter().map(move |(f, s)| (format!("{d}/{f}"), s))) {
        for t in texts(&s).into_iter().filter(|t| t.said) { if !known.contains_key(t.text.as_str()) { lost.push(format!("{f}:{}: {}", t.line, t.text)) } used.insert(t.text); }
    }
    assert!(lost.is_empty(), "add to src/tr.txt:\n{}", lost.join("\n"));
    let idle: Vec<&str> = rows.iter().filter(|r| !r.0.starts_with("# standard fields") && !used.contains(r.1[0])).map(|r| r.1[0]).collect();
    assert!(idle.is_empty(), "nobody says:\n{}", idle.join("\n"));
}

#[test]
fn rows_have_the_same_values_and_the_right_letters() {
    // names of the language 1C stay as they are written in modules
    const NAMES: [&str; 4] = ["ОбработкаКоманды", "Администрирование", "ЧДЦ", "ЗаказыПокупателей"];
    let marks = |t: &str| -> (Vec<String>, Vec<usize>) {
        let all: Vec<&str> = t.split('{').skip(1).filter_map(|x| x.split_once('}')).map(|x| x.0).collect();
        let mut names: Vec<String> = all.iter().map(|x| x.split('|').next().unwrap().into()).collect();
        names.sort(); names.dedup();
        (names, all.iter().filter(|x| x.contains('|')).map(|x| x.split('|').count() - 1).collect())
    };
    let ends = |t: &str| (t.len() - t.trim_start().len(), t.len() - t.trim_end().len());
    for (_, r) in table() {
        assert_eq!(r.len(), LANGS.len(), "{r:?}");
        for (n, t) in r.iter().enumerate() {
            assert!(!t.trim().is_empty() && marks(t).0 == marks(r[0]).0 && ends(t) == ends(r[0]) && !t.contains("  "), "{r:?}");
            assert!(marks(t).1.iter().all(|k| *k == [3, 1, 2][n]), "forms of a word: {r:?}");
            let rest = NAMES.iter().fold(t.to_string(), |t, n| t.replace(n, ""));
            assert!(n == 0 || !rest.chars().any(|c| ('а'..='я').contains(&c.to_ascii_lowercase()) || ('А'..='Я').contains(&c)), "Russian letters: {r:?}");
        }
        // the new Uzbek alphabet: ş, ç, ö, ğ. Keys and names of programs are not of the language
        let uz = ["Shift", "SHA-256", "PostgreSQL", "{changed}"].iter().fold(r[1].to_string(), |t, n| t.replace(n, "")).to_lowercase();
        assert!(!["sh", "ch", "o'", "g'", "ʻ", "’", "‘"].iter().any(|x| uz.contains(x)), "{r:?}");
    }
}

/// Russian words of the window that are not said to anybody: names of the language and of its objects, words that are looked for, notes to the log.
const SILENT: &[(&str, &str)] = &[
    ("phone.rs", "номерстроки|количеств|наименование|сумма|ссылка"),
    // a title of the project, cut before it is translated
    ("view.rs", "Форма "),
    ("app/endpoints.rs", r"{gap}\nФункция {handler}(Запрос)\n  Ответ = Новый HTTPСервисОтвет(200);\n  \n  Возврат Ответ;\nКонецФункции\n"),
    ("modules.rs", "HTTPСервис.{service}.Модуль|HTTPСервис."),
    // names of procedures and of new parts of a form
    ("app/forms.rs", "НаКлиенте|Команда"),
    ("form_edit_side.rs", "Колонка{k}"),
    ("form_edit_tree.rs", "Реквизит|Параметр|Команда"),
    ("role/view.rs", "ГДЕ ИСТИНА|ГДЕ #Поле = &Склад"),
    ("vars.rs", "Число|Строка|Булево"),
    ("app/book.rs", "новый|Новый "),
    ("builder.rs", "процедура|функция|если|иначеесли|иначе|для|пока|попытка|исключение|выбрать|уничтожить|Ссылка|остатки|срезпоследних|срезпервых|границы|обороты|остаткииобороты|оборотыдткт|движенияссубконто|фактическийпериоддействия|данныеграфика|задачипоисполнителю|регистрбухгалтерии|Остатки|Обороты|ОстаткиИОбороты|СрезПоследних|СрезПервых|ОборотыДтКт|ДвиженияССубконто|ФактическийПериодДействия|ДанныеГрафика|ЗадачиПоИсполнителю|Границы|{pad}Запрос = Новый Запрос();\\n{pad}Запрос.Текст =\\n{pad}{string};"),
    ("builder/canvas.rs", "{name} КАК {}|ИСТИНА"),
    ("builder/package.rs", "УНИЧТОЖИТЬ {n}"),
    ("call.rs", "новый|истина|ложь|неопределено|и|или|не|ждать|знач|экспорт|процедура|функция|асинх|конецпроцедуры|конецфункции|Неопределено|для"),
    ("reference.rs", "Новый |Новый {}"),
    ("reference/find.rs", "е|ывает|ивает|ывать|ивать|ться|ется|ится|ить|ать|ять|еть|уть|ает|яет|ует|ами|ями|ого|его|ому|ему|ыми|ими|ит|ет|ют|ых|их|ов|ев|ей|ой|ый|ий|ая|ое|ые|ам|ям|ах|ях|ом|ем|ы|и|а|я|о|у|ю|ь"),
    ("reference/own.rs", " из |параметры:|возвращаемое значение:|пример:|примеры:"),
    ("access.rs", "админ"),
    ("app.rs", "Документы|движения|новый|Справочники|Перечисления|РегистрыНакопления|РегистрыСведений|Константы|ПланыВидовХарактеристик|ПланыОбмена|БизнесПроцессы|Задачи|Отчеты|Обработки|ЖурналыДокументов|ПараметрыСеанса|СоздатьЭлемент|СоздатьГруппу|НайтиПоКоду|НайтиПоНаименованию|НайтиПоРеквизиту|ПустаяСсылка|Выбрать|СоздатьДокумент|НайтиПоНомеру|СоздатьНаборЗаписей|ПолучитьБазу|ПолучитьДанныеГрафика|СоздатьСчет|СоздатьВидРасчета|ПолучитьГраницу|УстановитьГраницу|Проверить|Восстановить|СоздатьМенеджерЗаписи|Получить|ПолучитьПоследнее|СрезПоследних|СрезПервых|Установить|СоздатьМенеджерЗначения|СоздатьУзел|ЭтотУзел|СоздатьБизнесПроцесс|СоздатьЗадачу|Создать"),
    ("forms.rs", "жирный|полужирный|крупнее|влево|по центру|вправо|линия снизу|на всю ширину|добавить строку|удалить строку|штрихкод|qr-код|логотип|отменить изменение|пробная печать|новая|новый|горизонтальноеположение|Право|очистить|оплата|оплатить|подсказкаввода|печать|напечатать|распечатать|провести|обновить|удалить|добавить|создать|найти|рассчитать|пересчитать|ссылка|проведен|ПолеТабличногоДокумента|ПолеHTMLДокумента|ПолеКартинки|ПолеТекстовогоДокумента|ПолеPDFДокумента|номерстроки|редактированиетекста|шапка|наличные|карта|возврат|вернуть|оплачено|открыть смену|новая смена|закрыть смену|горизонтальноеположение|Право"),
    ("forms/hands.rs", ".номерстроки"),
    ("forms/days.rs", "конецпериодаотображения|отображатьтекущуюдату"),
    ("forms/place.rs", "ПолеИндикатора|картинкашапки|ПолеТекстовогоДокумента|полетекстовогодокумента|обновить|перечитать|установитьфлажки|снятьфлажки|диалогвосклицание|диалогстоп|информация|диалогинформация|диалогвопрос|справка|изменить|создатьэлементсписка|создатьгруппу|записатьизакрыть|записать|сохранитьфайл|печать|печатьсразу|пометитьнаудаление|удалить|удалитьнепосредственно|переместитьвлево|переместитьвправо|переместитьвверх|переместитьвниз|отчет|сформироватьотчет|открытьфайл|найти|сортироватьсписокповозрастанию|сортироватьсписокпоубыванию|провести|регламентноезадание|установитьинтервал|журналрегистрации|полевводаочистить|полевводаоткрыть|выбратьзначение|бизнеспроцессстарт|перейтиповнешнейссылке|пользователь|настройки|изменитьформу|выполнитьзадачу|вводнаосновании|скопировать|отображениеподсказки|ОтображатьСверху|ОтображатьСлева|ОтображатьСнизу|ОтображатьСправа|ОтображатьАвто|Кнопка|картинка|отображение|отображение|Картинка|Авто|Картинка|положениевкоманднойпанели|ВДополнительномПодменю|толькововсехдействиях|картинказначений|ПолеКартинки"),
    ("journal.rs", " от |Документ.|БизнесПроцесс."),
    ("list.rs", "наименование|дата"),
    ("keyboard.rs", "йцукенгшщзхъ|фывапролджэ|ячсмитьбюё"),
    ("login.rs", "Имя пользователя не сохранено: {x}"),
    ("object.rs", "колич|вес|объем|объём|остаток|цена|сумма|скидка|стоимость|процент|курс|ставка|дата|срок|это|есть|нужн|можно|использовать|разреш|комментарий|описание|адрес|Таблица{n}"),
    ("modules.rs", "МодульУправляемогоПриложения|МодульСеанса|{}.{}.Форма.{n}|Форма {n}|Команда {n}|ОбщаяФорма.{n}|{n}: Общая форма|ОбщийМодуль.|ОбщаяФорма.|Форма|Команда"),
    ("page/edit.rs", "Гистограмма|ГистограммаСНакоплением|ГистограммаГоризонтальная|График|ГрафикСОбластями|Круговая|Отчет.{r}|Отчет.{n}|&НачалоПериода|&КонецПериода"),
    ("preview.rs", "количествоэкземпляров|имяпринтера|ключпараметровпечати|имяпараметровпечати|размерстраницы|ширинастраницы|ориентациястраницы|масштабпечати|автомасштаб|разборпокопиям"),
    ("project.rs", "ОбщийМодуль.{n}|Общие модули › {n}|этотобъект|движения|дополнительныесвойства|обменданными|отбор"),
    ("report.rs", "Последний|Отчет.{}|Равно|фиксациясверху|Содержит"),
    ("scheme.rs", r#"номер|дата|наименование|код|день|ПроверкаУсловия|ОбработкаВыбораВарианта|ПриСозданииЗадач|Обработка|  Результат = Истина;|  Результат = \"{}\";|ТочкаМаршрутаБизнесПроцесса, ФормируемыеЗадачи, Отказ|  Для Каждого Задача Из ФормируемыеЗадачи Цикл\n    \n  КонецЦикла;|Вариант{n}"#),
    ("sheets.rs", "фиксациясверху|фиксацияслева"),
    ("tempo/board.rs", "Форма|{own}.Менеджер|Регистр|Последовательность"),
    ("tongues.rs", "Русский"),
    ("tongue_ask.rs", "Agar … Unda → Если … Тогда"),
    ("work.rs", "планир|бюджет|магаз|ОтменаПроведения|номер|код|комментарий|дата|настрой|админ|нси|продаж|маркет|клиент|закуп|достав|склад|запас|товар|произв|казнач|деньг|денеж|банк|касс|бухг|финанс|налог|кадр|зарплат|персонал|отчет|главное|е|Форма|ФормаСписка|ссылка|Проведение|Запись|Наименование|родитель|Сеанс не отмечен в базе: {x}"),
    ("app/layouts.rs", "ОбщийМакет.{name}|{}.{}.Макет.{name}"),
    ("app/plugins.rs", "// Плагин:|// Плагин: {}|// Описание:|// Описание: {}|// Клавиши:|// Клавиши: Ctrl+Alt+1"),
    ("forms/tiles.rs", "видфлажка|Выключатель|круассан|пряник|вафл|торт|пирож|кекс|все|чай|кофе|какао|хлеб|булк|булоч|выпеч|батон|молок|молоч|кефир|сметан|творог|масло|сыр|вода|воды|напит|сок|лимонад|конфет|шоколад|сладост|печень|сахар|мыло|порошок|хозяйств|хозтовар|чист|бытов|яблок|фрукт|овощ|мука|рис|круп|макарон|гречк|кольц|серьг|цепоч|браслет|ювелир|одежд|рубаш|футбол|телефон|смартфон|шапка|горизонтальноеположение|Право|Центр"),
    ("layout_side.rs", "ЧДЦ=2|ЧДЦ=0|ЧДЦ=2; ЧРГ=' '; ЧН=-|ДФ=dd.MM.yyyy|ДЛФ=DD|31 декабря 2026 г."),
    ("layouts.rs", "{}.{}.Макет.{title}|ОбщийМакет.{title}|получитьобласть|получитьмакет|макет|дата|период|номерстроки|нпп|прописью|номер|количество|колво|цена|сумма|всего|итог|ндс|телефон|единица|товар|номенклатура|контрагент|покупатель|поставщик|продавец|организация|склад"),
    ("plugins.rs", "фон|панель|линия|текст|пояснение|выделение|наведение|акцент|кнопка|ошибка|предупреждение|ключевые слова|строки|числа|комментарии|функции|директивы|типы"),
    ("sides.rs", "ОбщийМодуль|ОбщаяФорма|HTTPСервис|Роль|{word}.{object}.Форма.{form}|Форма {form}|Команда {command}|Модуль"),
    ("work/anew.rs", "ссылка"),
    ("work/home.rs", "НачальнаяСтраница|Скрыто|Страница"),
    ("work/tabs.rs", "наименование|номер|код"),
];
#[test]
fn nothing_is_shown_past_the_dictionary() {
    let mut lost = vec![];
    // words of the language in the editor, what is written to a terminal, and the names that icons are found by
    for (f, s) in sources("studio/src").into_iter().filter(|f| f.0 != "bsl.rs" && f.0 != "shape.rs" && f.0 != "main.rs" && f.0 != "signs.rs") {
        let allowed: HashSet<&str> = SILENT.iter().filter(|x| x.0 == f).flat_map(|x| x.1.split('|')).collect();
        for t in texts(&s).into_iter().filter(|t| !t.said && !allowed.contains(t.text.as_str())) { lost.push(format!("{f}:{}: {} {}", t.line, t.before, t.text)) }
    }
    assert!(lost.is_empty(), "wrap in t!(…) or add to SILENT:\n{}", lost.join("\n"));
}

#[test]
fn standard_fields_have_names_in_each_language() {
    let cfg = registr::meta::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo")).unwrap();
    let mut seen = 0;
    for f in cfg.objects.iter().flat_map(|o| &o.fields).filter(|f| f.role == Role::Std && f.title.is_empty()) {
        for l in ["uz", "en"] { let t = within(l, || f.label()); assert!(t.is_ascii() || !t.chars().any(|c| matches!(c, 'а'..='я' | 'А'..='Я')), "{} {t}", f.name); }
        seen += 1;
    }
    assert!(seen > 10);
}

/// `cargo test --release --test tr -- --ignored --nocapture`: what a look-up costs, for it is done for each text of each frame.
#[test]
#[ignore]
fn how_long_a_word_takes() {
    let rows = table();
    for l in ["ru", "uz"] {
        within(l, || {
            let at = std::time::Instant::now();
            let mut n = 0;
            for _ in 0..1000 { for r in &rows { n += std::hint::black_box(tr(std::hint::black_box(r.1[0]))).len() } }
            println!("{l}: {:.1} ns a text, {n}", at.elapsed().as_nanos() as f64 / 1000.0 / rows.len() as f64);
        });
    }
}
