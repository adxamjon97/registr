"""Objects of «Registr Biznes» (examples/biznes). Run: python3 tools/config/biznes.py [--again]"""
import sys
from pathlib import Path
from objects import HEAD, Configuration, Form, kind, text
from reports import MONEY, scheme
from sheet import label as label_sheet, receipt as receipt_sheet, sheet as printed_sheet

ROOT = Path(__file__).resolve().parents[2]
words = dict(line.split("|", 1) for line in (Path(__file__).parent / "words.txt").read_text(encoding="utf-8").splitlines() if line and line[0] != "#")
cfg = Configuration(ROOT / "examples/biznes", "biznes", words, "--again" in sys.argv)
SUM, COUNT = "n15.2", "n15.3"


def named(name):
    """The properties that say which form is the main one."""
    return f"<DefaultObjectForm>{name}</DefaultObjectForm>"


def refs(tag, *names):
    return f"<{tag}>" + "".join(f'<xr:Item xsi:type="xr:MDObjectRef">{name}</xr:Item>' for name in names) + f"</{tag}>"


for name, code in (("Русский", "ru"), ("Узбекский", "uz"), ("Английский", "en")):
    cfg.put("Language", name, f"<LanguageCode>{code}</LanguageCode>")

# ---- accounting: an account has a name by its meaning, its number stands only here and can be changed in the base
ANALYTICS = {"Контрагенты": "Контрагенты", "Номенклатура": "Номенклатура", "Склады": "Склады", "ДенежныеСчета": "ДенежныеСчета", "Статьи": "СтатьиДоходовИРасходов", "Сотрудники": "Сотрудники"}
ACCOUNTS = """Материалы 1010 Active Номенклатура,Склады Сырьё и материалы
Производство 2010 Active Номенклатура Основное производство
ГотоваяПродукция 2810 Active Номенклатура,Склады Готовая продукция на складе
Товары 2910 Active Номенклатура,Склады Товары на складах
Покупатели 4010 ActivePassive Контрагенты Счета к получению от покупателей
НДСКЗачету 4410 ActivePassive - Авансовые платежи по налогам, НДС к зачёту
Касса 5010 Active ДенежныеСчета Денежные средства в кассе
Банк 5110 Active ДенежныеСчета Расчётный счёт
Поставщики 6010 ActivePassive Контрагенты Счета к оплате поставщикам
НалогиКУплате 6410 ActivePassive - Задолженность по платежам в бюджет
СтраховыеПлатежи 6520 ActivePassive - Платежи в государственные целевые фонды
РасчетыСПерсоналом 6710 ActivePassive Сотрудники Расчёты с персоналом по оплате труда
УставныйКапитал 8330 Passive - Паи и вклады
НераспределеннаяПрибыль 8710 ActivePassive - Нераспределённая прибыль отчётного периода
ДоходПродукция 9010 Passive *Номенклатура Доходы от реализации готовой продукции
ДоходТовары 9020 Passive *Номенклатура Доходы от реализации товаров
ДоходУслуги 9030 Passive *Номенклатура Доходы от выполнения работ и оказания услуг
ВозвратТоваров 9040 Active *Номенклатура Возврат проданных товаров
СебестоимостьПродукции 9110 Active *Номенклатура Себестоимость реализованной готовой продукции
СебестоимостьТоваров 9120 Active *Номенклатура Себестоимость реализованных товаров
ПрочиеДоходы 9390 Passive *Статьи Прочие операционные доходы
РасходыПоРеализации 9410 Active *Статьи Расходы по реализации
АдминистративныеРасходы 9420 Active *Статьи Административные расходы
ПрочиеРасходы 9430 Active *Статьи Прочие операционные расходы
ФинансовыйРезультат 9910 ActivePassive - Конечный финансовый результат
Вспомогательный 0000 ActivePassive - Вспомогательный счёт для ввода остатков""".splitlines()
# the kind of an entry, debit, credit; `-`: the side comes from the document (the money place, the item of expenses)
RULES = """ПокупкаТоваров Товары Поставщики
ПокупкаУслуг ПрочиеРасходы Поставщики
НДСПокупки НДСКЗачету Поставщики
ПродажаТоваров Покупатели ДоходТовары
ПродажаУслуг Покупатели ДоходУслуги
НДСПродажи Покупатели НалогиКУплате
СписаниеСебестоимости СебестоимостьТоваров Товары
ВозвратПродажи ВозвратТоваров Покупатели
НДСВозврата НалогиКУплате Покупатели
ВозвратСебестоимости Товары СебестоимостьТоваров
ВозвратТоваровПоставщику Поставщики Товары
НДСВозвратаПоставщику Поставщики НДСКЗачету
ПеремещениеМеждуСкладами Товары Товары
НаличныеДеньги Касса Касса
ДеньгиВБанке Банк Банк
РасчетыСПокупателями Покупатели Покупатели
РасчетыСПоставщиками Поставщики Поставщики
ПрочийДоход - ПрочиеДоходы
ПрочийРасход ПрочиеРасходы -
ВзносСобственника - УставныйКапитал
ВыплатаСобственнику НераспределеннаяПрибыль -
НачальныйОстаток Вспомогательный Вспомогательный
ЗачетНДС НалогиКУплате НДСКЗачету
ЗакрытиеСчетов ФинансовыйРезультат ФинансовыйРезультат
ГодоваяПрибыль НераспределеннаяПрибыль НераспределеннаяПрибыль
УчетТоваров Товары Товары
УчетМатериалов Материалы Материалы
УчетПродукции ГотоваяПродукция ГотоваяПродукция
ПродажаПродукции Покупатели ДоходПродукция
СписаниеПродукции СебестоимостьПродукции ГотоваяПродукция
ВозвратПродукции ГотоваяПродукция СебестоимостьПродукции
РасходМатериалов Производство Материалы
РаботаВПроизводстве Производство РасчетыСПерсоналом
ВыпускИзделий ГотоваяПродукция Производство
НачислениеОплатыТруда - РасчетыСПерсоналом
УдержаниеНалога РасчетыСПерсоналом НалогиКУплате
НачислениеСоцналога - СтраховыеПлатежи""".splitlines()

# ---- kinds
for name, values in {
    "РежимыНалогообложения": "НДС УпрощенныйНДС НалогСОборота", "ВидыСтавокНДС": "Основная Упрощенная Нулевая БезНДС", "ВидыНоменклатуры": "Товар Материал Продукция Услуга",
    "ВидыДенежныхСчетов": "Касса Банк", "ВидыРасчетов": "СПокупателем СПоставщиком", "ВидыПоступленияДенег": "ОплатаОтПокупателя ВозвратОтПоставщика ПрочийДоход ВзносСобственника",
    "ВидыРасходаДенег": "ОплатаПоставщику ВозвратПокупателю ПрочийРасход ВыплатаСобственнику ВыплатаСотруднику УплатаНалога", "ВидыНалогов": "НалогНаДоходы СоциальныйНалог НДС", "РазделыПрибыли": "Выручка СебестоимостьПродаж ПрочиеДоходы ПрочиеРасходы",
    "РазделыСверки": "СверкаТовары СверкаПокупатели СверкаПоставщики СверкаДеньги СверкаСотрудники СверкаВыручка СверкаСебестоимость СверкаПрочее",
    "ВидыПроводок": " ".join(one.split(" ")[0] for one in RULES), "ИтогиСтадий": "ВРаботе Успех Отказ", "ИсточникиСделок": "Звонок Сайт Рекомендация ПостоянныйКлиент Реклама Другое", "ВидыСобытий": "ТелефонныйЗвонок Встреча Поручение Письмо",
    "ВидыЧеков": "ЧекПродажи ЧекВозврата", "СпособыОплаты": "Наличные Карта",
    "НазначенияПечати": "ЧекМагазина ЭтикеткаТовара СчетНаОплату РасходнаяНакладная", "МестаПриготовления": "Кухня Бар", "ВидыБумаги": "Лента80 Лента58 Этикетка Лист ЛистАльбомный",
    "НаправленияСчетов": "Исходящий Входящий", "СостоянияСчетов": "ЕстьОшибки ЖдетПодписи ЖдетОтвета ЖдетНас Подтвержден Отклонен Аннулирован", "ОператорыЭДО": "Didox",
}.items():
    cfg.put("Enum", name, children=[f'<EnumValue uuid="{cfg.ident("Enum", name, one)}"><Properties><Name>{one}</Name><Synonym>{text(cfg.says(one))}</Synonym></Properties></EnumValue>' for one in values.split()])

WEEK = ("Понедельник", "Вторник", "Среда", "Четверг", "Пятница", "Суббота", "Воскресенье")
# ---- catalogs: name, length of the code, length of the name, folders, fields
CATALOGS = {
    "Организации": (3, 100, False, ["ПолноеНаименование s250", "ИНН s14#", "РежимНалогообложения Enum.РежимыНалогообложения!", "РегистрационныйКодНДС s20", "Директор s100", "ГлавныйБухгалтер s100", "Адрес s250", "Телефон s50"]),
    "Контрагенты": (6, 100, True, ["ПолноеНаименование s250", "ИНН s14#", "Покупатель b", "Поставщик b", "Телефон s50", "Почта s100", "Адрес s250", "ДоговорнаяОтсрочка n3", "НомерКарты s20#", "ГруппаПокупателя Catalog.ГруппыПокупателей",
                                  "Ответственный Catalog.Сотрудники", "НомерДоговора s50", "ДатаДоговора d", "РегистрационныйКодНДС s20", "РасчетныйСчет s30", "МФО s10", "Комментарий s250"]),
    "Единицы": (3, 25, False, ["НалоговыйКод n10"]),
    "Номенклатура": (6, 150, True, ["Артикул s25#", "Штрихкод s50#", "ВидНоменклатуры Enum.ВидыНоменклатуры!", "Единица Catalog.Единицы!", "СтавкаНДС Enum.ВидыСтавокНДС", "МестоПриготовления Enum.МестаПриготовления", "ИКПУ s17", "КодУпаковки s20", "НазваниеУпаковки s100", "Маркируемый b", "Фото vs+"]),
    "Склады": (3, 50, False, ["Ответственный Catalog.Сотрудники", "Адрес s250"]),
    "Сотрудники": (4, 100, False, ["Должность s100", "Телефон s50", "Пользователь s100#"]),
    "ДенежныеСчета": (3, 100, False, ["Организация Catalog.Организации!", "ВидСчета Enum.ВидыДенежныхСчетов!", "НомерСчета s30", "БИК s10"]),
    "ВидыЦен": (3, 50, False, []),
    "СтатьиДоходовИРасходов": (3, 100, False, ["СчетРасходов ChartOfAccounts.СчетаУчета"]),
    "Рецепты": (6, 150, False, ["Изделие Catalog.Номенклатура!#", f"Количество n15.3!", "Основной b"]),
    "СтадииСделок": (3, 50, False, ["Порядок n3!", "Итог Enum.ИтогиСтадий!"]),
    "КассовыеМеста": (3, 50, False, ["Организация Catalog.Организации!", "Склад Catalog.Склады!", "ДенежныйСчет Catalog.ДенежныеСчета!", "СчетКарт Catalog.ДенежныеСчета!", "Контрагент Catalog.Контрагенты!", "ФискальныйМодуль b", "АдресМодуля s150", "Широта n10.6", "Долгота n10.6"]),
    "ГруппыПокупателей": (3, 50, False, []),
    # a rule of a discount: what is empty does not limit it
    "Скидки": (3, 100, False, ["Действует b", "Процент n5.2!", "Номенклатура Catalog.Номенклатура", f"СуммаОт {SUM}", "ГруппаПокупателя Catalog.ГруппыПокупателей", "ДатаНачала d", "ДатаОкончания d", "ЧасНачала n2", "ЧасОкончания n2",
                              *(f"{one} b" for one in WEEK)]),
    # how something is printed: a template of this base. Without one that of the configuration works; where the fields come from is always code
    "ШаблоныПечати": (3, 100, False, ["Назначение Enum.НазначенияПечати!#", "Действует b", "Бумага Enum.ВидыБумаги!", "ШиринаЭтикетки n3", "ВысотаЭтикетки n3", "Макет vs", "Логотип vs"]),
}
PARTS = {"Рецепты": {"Товары": ["Номенклатура Catalog.Номенклатура!", "Количество n15.3!", "Цена n15.2"]}}  # tables of catalogs
CARDED = ("Контрагенты", "Рецепты", "Скидки")  # catalogs with a form of their own
# a customer is found by the card and the telephone, too
FOUND_BY = {"Контрагенты": "<InputByString>" + "".join(f"<xr:Field>Catalog.Контрагенты.{one}</xr:Field>" for one in ("StandardAttribute.Description", "StandardAttribute.Code", "Attribute.НомерКарты", "Attribute.Телефон")) + "</InputByString>"}
for name, (code, length, folders, fields) in CATALOGS.items():
    tree = "<Hierarchical>true</Hierarchical><HierarchyType>HierarchyFoldersAndItems</HierarchyType>" if folders else ""
    cfg.put("Catalog", name, f"{tree}<CodeLength>{code}</CodeLength><DescriptionLength>{length}</DescriptionLength><CodeType>String</CodeType><CheckUnique>true</CheckUnique><Autonumbering>true</Autonumbering>" + FOUND_BY.get(name, "") + (named(f"Catalog.{name}.Form.ФормаЭлемента") if name in CARDED else "") + ("<DefaultListForm>Catalog.Скидки.Form.ФормаСписка</DefaultListForm>" if name == "Скидки" else ""),
            [cfg.field(f"Catalog.{name}", one) for one in fields] + [cfg.table("Catalog", name, table, lines) for table, lines in PARTS.get(name, {}).items()] + ["<Form>ФормаЭлемента</Form>"] * (name in CARDED) + ["<Form>ФормаСписка</Form>"] * (name == "Скидки"))

# ---- constants
CONSTANTS = {"ОсновнаяОрганизация": "Catalog.Организации", "ОсновнойСклад": "Catalog.Склады", "ОсновнойСчет": "Catalog.ДенежныеСчета", "ОсновнойВидЦен": "Catalog.ВидыЦен",
             "СтатьяИнвентаризации": "Catalog.СтатьиДоходовИРасходов", "РазрешитьОтрицательныеОстатки": "b", "СтатьяУслуг": "Catalog.СтатьиДоходовИРасходов", "СтатьяЗарплаты": "Catalog.СтатьиДоходовИРасходов", "ИспользоватьCRM": "b", "ИспользоватьБухгалтерию": "b", "ИспользоватьПроизводство": "b", "ИспользоватьПланирование": "b", "ИспользоватьМагазин": "b", "ОкруглениеЦен": SUM, "ПроцентБонусов": "n5.2", "ДоляОплатыБонусами": "n3",
             "ИспользоватьСчетаФактуры": "b", "ОператорЭДО": "Enum.ОператорыЭДО", "АдресОператора": "s150", "КлючПартнераЭДО": "s250", "КлючиДоступаЭИмзо": "s500"}
for name, spec in CONSTANTS.items():
    cfg.put("Constant", name, kind(spec))

# ---- registers
REGISTERS = {
    "ТоварыНаСкладах": ("Balance", ["Организация Catalog.Организации", "Склад Catalog.Склады#", "Номенклатура Catalog.Номенклатура#"], [f"Количество {COUNT}", f"Стоимость {SUM}"]),
    "РезервыТоваров": ("Balance", ["Организация Catalog.Организации", "Склад Catalog.Склады", "Номенклатура Catalog.Номенклатура#", "Заказ Document.ЗаказПокупателя#"], [f"Количество {COUNT}"]),
    "ЗаказыПокупателей": ("Balance", ["Заказ Document.ЗаказПокупателя#", "Номенклатура Catalog.Номенклатура#"], [f"Количество {COUNT}"]),
    "ЗаказыПоставщикам": ("Balance", ["Заказ Document.ЗаказПоставщику#", "Номенклатура Catalog.Номенклатура#"], [f"Количество {COUNT}"]),
    "Взаиморасчеты": ("Balance", ["Организация Catalog.Организации", "ВидРасчетов Enum.ВидыРасчетов", "Контрагент Catalog.Контрагенты#", "Заказ Document.ЗаказПокупателя Document.ЗаказПоставщику#"], [f"Сумма {SUM}"]),
    "РасчетыССотрудниками": ("Balance", ["Организация Catalog.Организации", "Сотрудник Catalog.Сотрудники#"], [f"Сумма {SUM}"]),
    "РасчетыПоНалогам": ("Balance", ["Организация Catalog.Организации", "ВидНалога Enum.ВидыНалогов"], [f"Сумма {SUM}"]),
    "ДеньгиНаСчетах": ("Balance", ["Организация Catalog.Организации", "ДенежныйСчет Catalog.ДенежныеСчета#"], [f"Сумма {SUM}"]),
    "Продажи": ("Turnovers", ["Организация Catalog.Организации", "Контрагент Catalog.Контрагенты#", "Номенклатура Catalog.Номенклатура#", "Склад Catalog.Склады", "Ответственный Catalog.Сотрудники",
                             "Заказ Document.ЗаказПокупателя"], [f"Количество {COUNT}", f"Сумма {SUM}", f"СуммаНДС {SUM}", f"Себестоимость {SUM}"]),
    "ПрочиеДоходыИРасходы": ("Turnovers", ["Организация Catalog.Организации", "Статья Catalog.СтатьиДоходовИРасходов#"], [f"Доход {SUM}", f"Расход {SUM}"]),
    "БонусыПокупателей": ("Balance", ["Покупатель Catalog.Контрагенты#"], [f"Сумма {SUM}"]),
}
for name, (sort, sides, figures) in REGISTERS.items():
    owner = f"AccumulationRegister.{name}"
    cfg.put("AccumulationRegister", name, f"<RegisterType>{sort}</RegisterType><DataLockControlMode>Managed</DataLockControlMode>",
            [cfg.field(owner, one, "Resource") for one in figures] + [cfg.field(owner, one, "Dimension") for one in sides])
for name, sides, figures in (("ЦеныНоменклатуры", ["Номенклатура Catalog.Номенклатура!", "ВидЦены Catalog.ВидыЦен!"], [f"Цена {SUM}"]), ("СтавкиНДС", ["СтавкаНДС Enum.ВидыСтавокНДС!"], ["Процент n5.2"]),
                              ("СтавкиНалогов", ["ВидНалога Enum.ВидыНалогов!"], ["Процент n5.2"]), ("ОкладыСотрудников", ["Сотрудник Catalog.Сотрудники!"], [f"Оклад {SUM}"]),
                              ("СчетаПроводок", ["ВидПроводки Enum.ВидыПроводок!"], ["СчетДт ChartOfAccounts.СчетаУчета", "СчетКт ChartOfAccounts.СчетаУчета"])):
    owner = f"InformationRegister.{name}"
    cfg.put("InformationRegister", name, ("<InformationRegisterPeriodicity>RecorderPosition</InformationRegisterPeriodicity><WriteMode>RecorderSubordinate</WriteMode>" if name == "ЦеныНоменклатуры" else "<InformationRegisterPeriodicity>Day</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode>") + "<DataLockControlMode>Managed</DataLockControlMode>",
            [cfg.field(owner, one, "Resource") for one in figures] + [cfg.field(owner, one, "Dimension") for one in sides])

# what the fiscal module has answered about a receipt; without an answer the receipt is still to be registered
cfg.put("InformationRegister", "ФискальныеЧеки", "<InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode><DataLockControlMode>Managed</DataLockControlMode>",
        [cfg.field("InformationRegister.ФискальныеЧеки", one, "Resource") for one in ("НомерВБазеМодуля s50", "ЗаводскойНомер s40", "НомерМодуля s20", "НомерВМодуле n15", "ВремяРегистрации s20", "ФискальныйПризнак s20", "QRКод s300", "Ошибка s500")]
        + [cfg.field("InformationRegister.ФискальныеЧеки", "Чек Document.ЧекПокупателя!", "Dimension")])

# the key an operator of electronic documents gives for some hours after a company has signed in; nobody sees it in a form
cfg.put("InformationRegister", "СеансыОператора", "<InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode><DataLockControlMode>Managed</DataLockControlMode>",
        [cfg.field("InformationRegister.СеансыОператора", one, "Resource") for one in ("КлючСеанса s1000", "ДействуетДо dt", "ПолученоДо dt")] + [cfg.field("InformationRegister.СеансыОператора", "Организация Catalog.Организации!", "Dimension")])

# ---- accounts and entries
DIMENSION = "ChartOfCharacteristicTypes.ВидыСубконто"
FLAG, COUNTED = "ChartOfAccounts.СчетаУчета.AccountingFlag.Количественный", "ChartOfAccounts.СчетаУчета.ExtDimensionAccountingFlag.Суммовой"
cfg.put("ChartOfCharacteristicTypes", "ВидыСубконто", "<CodeLength>3</CodeLength><CodeType>String</CodeType><CodeAllowedLength>Variable</CodeAllowedLength><DescriptionLength>50</DescriptionLength><CheckUnique>true</CheckUnique><Autonumbering>true</Autonumbering>"
        + kind(" ".join(f"Catalog.{one}" for one in ANALYTICS.values())), [])
cfg.predefined("ChartOfCharacteristicTypes", "ВидыСубконто", [(name, f"<Code>{number:03}</Code><Description>{words[catalog].split('|')[0]}</Description>"
               f'<Type><v8:Type xmlns:d="http://v8.1c.ru/8.1/data/enterprise/current-config">d:CatalogRef.{catalog}</v8:Type></Type>') for number, (name, catalog) in enumerate(ANALYTICS.items(), 1)])


def flag_field(tag, name):
    return f'<{tag} uuid="{cfg.ident("ChartOfAccounts.СчетаУчета", tag, name)}"><Properties><Name>{name}</Name><Synonym>{text(cfg.says(name))}</Synonym>{kind("b")}</Properties></{tag}>'


def account(line):
    name, code, sort, kinds, called = line.split(" ", 4)
    rows = "".join(f'<ExtDimensionType name="{DIMENSION}.{one.lstrip("*")}"><Turnover>{str(one[0] == "*").lower()}</Turnover><AccountingFlags><Flag ref="{COUNTED}">true</Flag></AccountingFlags></ExtDimensionType>' for one in kinds.split(",") if one != "-")
    return name, (f"<Code>{code}</Code><Description>{called}</Description><AccountType>{sort}</AccountType><OffBalance>false</OffBalance><Order>{code}</Order>"
                  f'<AccountingFlags><Flag ref="{FLAG}">{str(name in ("Товары", "Материалы", "ГотоваяПродукция")).lower()}</Flag></AccountingFlags>' + (f"<ExtDimensionTypes>{rows}</ExtDimensionTypes>" if rows else ""))


cfg.put("ChartOfAccounts", "СчетаУчета", f"<ExtDimensionTypes>{DIMENSION}</ExtDimensionTypes><MaxExtDimensionCount>2</MaxExtDimensionCount><CodeLength>8</CodeLength><DescriptionLength>120</DescriptionLength>"
        "<CodeSeries>WholeChartOfAccounts</CodeSeries><CheckUnique>true</CheckUnique><DefaultPresentation>AsCode</DefaultPresentation><AutoOrderByCode>true</AutoOrderByCode><OrderLength>8</OrderLength>",
        [cfg.field("ChartOfAccounts.СчетаУчета", "ЗакрыватьЕжемесячно b"), flag_field("AccountingFlag", "Количественный"), flag_field("ExtDimensionAccountingFlag", "Суммовой")])
cfg.predefined("ChartOfAccounts", "СчетаУчета", [account(line) for line in ACCOUNTS])
cfg.put("AccountingRegister", "Бухгалтерия", "<ChartOfAccounts>ChartOfAccounts.СчетаУчета</ChartOfAccounts><Correspondence>true</Correspondence><PeriodAdjustmentLength>0</PeriodAdjustmentLength><DataLockControlMode>Managed</DataLockControlMode>",
        [cfg.field("AccountingRegister.Бухгалтерия", f"Сумма {SUM}", "Resource", "<Balance>true</Balance>"), cfg.field("AccountingRegister.Бухгалтерия", f"Количество {COUNT}", "Resource", f"<Balance>false</Balance><AccountingFlag>{FLAG}</AccountingFlag>"),
         cfg.field("AccountingRegister.Бухгалтерия", "Содержание s150"), cfg.field("AccountingRegister.Бухгалтерия", "Организация Catalog.Организации", "Dimension", "<Balance>true</Balance>")])

# ---- documents
ROWS = ["Номенклатура Catalog.Номенклатура!", f"Количество {COUNT}!", f"Цена {SUM}", f"Сумма {SUM}", "СтавкаНДС Enum.ВидыСтавокНДС", "ПроцентНДС n5.2", f"СуммаНДС {SUM}", f"Всего {SUM}"]
OWN, PARTNER, STORE, WHO, TOTAL = "Организация Catalog.Организации!", "Контрагент Catalog.Контрагенты!#", "Склад Catalog.Склады!", "Ответственный Catalog.Сотрудники", f"СуммаДокумента {SUM}"
VAT, NOTE = ["ЦенаВключаетНДС b", f"СуммаНДС {SUM}"], "Комментарий s250"
MONEY_FIELDS = [OWN, "ДенежныйСчет Catalog.ДенежныеСчета!"]
DETAIL = " ".join(f"Catalog.{one}" for one in ANALYTICS.values())
LEDGER = "Операция ЗакрытиеМесяца"
SHIFT_MONEY, SHIFT_COUNT = ("ПродажиНаличными", "ПродажиПоКартам", "ВозвратыНаличными", "ВозвратыНаКарты"), ("ОстатокНаНачало", "РасхождениеНаНачало", "ДолжноБыть", "Посчитано", "Расхождение")
DOCUMENTS = {  # name: fields, tables, registers, entered on the basis of
    "ЗаказПокупателя": ([OWN, PARTNER, STORE, "ДатаОтгрузки d", "Сделка Document.Сделка#", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS}, "ЗаказыПокупателей РезервыТоваров", "Сделка"),
    "РеализацияТоваров": ([OWN, PARTNER, STORE, "Заказ Document.ЗаказПокупателя#", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS},
                          "ТоварыНаСкладах РезервыТоваров ЗаказыПокупателей Продажи Взаиморасчеты", "ЗаказПокупателя"),
    "ВозвратОтПокупателя": ([OWN, PARTNER, STORE, "Основание Document.РеализацияТоваров!#", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS}, "ТоварыНаСкладах Продажи Взаиморасчеты", "РеализацияТоваров"),
    "ЗаказПоставщику": ([OWN, PARTNER, STORE, "ДатаПоступления d", "Основание Document.ЗаказПокупателя#", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS}, "ЗаказыПоставщикам", "ЗаказПокупателя Производство ПланПродаж"),
    "ПоступлениеТоваров": ([OWN, PARTNER, STORE, "Заказ Document.ЗаказПоставщику#", "СтатьяУслуг Catalog.СтатьиДоходовИРасходов", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS}, "ТоварыНаСкладах РезервыТоваров ЗаказыПоставщикам Взаиморасчеты ПрочиеДоходыИРасходы", "ЗаказПоставщику"),
    "ВозвратПоставщику": ([OWN, PARTNER, STORE, "Основание Document.ПоступлениеТоваров!#", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS}, "ТоварыНаСкладах Взаиморасчеты ПрочиеДоходыИРасходы", "ПоступлениеТоваров"),
    "ПеремещениеТоваров": ([OWN, "Отправитель Catalog.Склады!", "Получатель Catalog.Склады!", WHO, NOTE], {"Товары": ROWS[:2]}, "ТоварыНаСкладах", ""),
    "Инвентаризация": ([OWN, STORE, "Статья Catalog.СтатьиДоходовИРасходов", WHO, NOTE],
                       {"Товары": ["Номенклатура Catalog.Номенклатура!", f"КоличествоУчет {COUNT}", f"Количество {COUNT}", f"Цена {SUM}"]}, "ТоварыНаСкладах ПрочиеДоходыИРасходы", ""),
    "Производство": ([OWN, "Изделие Catalog.Номенклатура!#", f"Количество {COUNT}!", "Рецепт Catalog.Рецепты#", STORE, "Исполнитель Catalog.Сотрудники#", "Заказ Document.ЗаказПокупателя#", "Готово b", WHO, NOTE],
                     {"Товары": ["Номенклатура Catalog.Номенклатура!", "НаЕдиницу n15.6", f"Количество {COUNT}!", f"Цена {SUM}"]}, "ТоварыНаСкладах РезервыТоваров РасчетыССотрудниками", "ЗаказПокупателя"),
    "ПоступлениеДенег": ([*MONEY_FIELDS, "ВидОперации Enum.ВидыПоступленияДенег!", "Контрагент Catalog.Контрагенты#", "Статья Catalog.СтатьиДоходовИРасходов", "Заказ Document.ЗаказПокупателя Document.ЗаказПоставщику#",
                          "Основание Document.РеализацияТоваров Document.ВозвратПоставщику#", TOTAL, WHO, NOTE], {}, "ДеньгиНаСчетах Взаиморасчеты ПрочиеДоходыИРасходы",
                         "ЗаказПокупателя РеализацияТоваров ВозвратПоставщику"),
    "РасходДенег": ([*MONEY_FIELDS, "ВидОперации Enum.ВидыРасходаДенег!", "Контрагент Catalog.Контрагенты#", "Сотрудник Catalog.Сотрудники#", "ВидНалога Enum.ВидыНалогов", "Статья Catalog.СтатьиДоходовИРасходов", "Заказ Document.ЗаказПокупателя Document.ЗаказПоставщику#",
                     "Основание Document.ПоступлениеТоваров Document.ВозвратОтПокупателя#", TOTAL, WHO, NOTE], {}, "ДеньгиНаСчетах Взаиморасчеты ПрочиеДоходыИРасходы РасчетыССотрудниками РасчетыПоНалогам",
                    "ЗаказПоставщику ПоступлениеТоваров ВозвратОтПокупателя"),
    "ПеремещениеДенег": ([OWN, "Отправитель Catalog.ДенежныеСчета!", "Получатель Catalog.ДенежныеСчета!", f"СуммаДокумента {SUM}!", WHO, NOTE], {}, "ДеньгиНаСчетах", ""),
    "НачислениеЗарплаты": ([OWN, "РабочихДней n2!", "Статья Catalog.СтатьиДоходовИРасходов!", f"СоциальныйНалог {SUM}", TOTAL, WHO, NOTE],
                           {"Начисления": ["Сотрудник Catalog.Сотрудники!", f"Оклад {SUM}", "Дней n2", f"Начислено {SUM}", f"Сдельно {SUM}", f"Налог {SUM}", f"КВыплате {SUM}"]}, "РасчетыССотрудниками РасчетыПоНалогам ПрочиеДоходыИРасходы", ""),
    "ВводОстатков": ([OWN, WHO, NOTE], {"Товары": ["Склад Catalog.Склады!", "Номенклатура Catalog.Номенклатура!", f"Количество {COUNT}!", f"Стоимость {SUM}"],
                                       "Расчеты": ["ВидРасчетов Enum.ВидыРасчетов!", "Контрагент Catalog.Контрагенты!", f"Сумма {SUM}!"],
                                       "Деньги": ["ДенежныйСчет Catalog.ДенежныеСчета!", f"Сумма {SUM}!"]}, "ТоварыНаСкладах Взаиморасчеты ДеньгиНаСчетах", ""),
    "Операция": ([OWN, "Содержание s150", f"СуммаДокумента {SUM}", WHO, NOTE], {"Проводки": ["СчетДт ChartOfAccounts.СчетаУчета!", f"АналитикаДт {DETAIL}", f"АналитикаДт2 {DETAIL}", "СчетКт ChartOfAccounts.СчетаУчета!",
                 f"АналитикаКт {DETAIL}", f"АналитикаКт2 {DETAIL}", f"Количество {COUNT}", f"Сумма {SUM}!", "Содержание s150"]}, "", ""),
    "ЗакрытиеМесяца": ([OWN, WHO, NOTE], {}, "", ""),
    # a receipt writes only the bonuses of the customer; the shift that is closed writes all its receipts into stock and money at once
    "ЧекПокупателя": (["Смена Document.КассоваяСмена!#", "ВидЧека Enum.ВидыЧеков!", "СпособОплаты Enum.СпособыОплаты!", "Основание Document.ЧекПокупателя#", OWN, "Покупатель Catalog.Контрагенты#", *VAT, TOTAL, f"Получено {SUM}", f"СуммаСкидки {SUM}", f"БонусыОплачено {SUM}", f"БонусыНачислено {SUM}", WHO, NOTE],
                      {"Товары": [*ROWS, f"СуммаСкидки {SUM}", f"СуммаБонусов {SUM}", "ПравилоСкидки Catalog.Скидки"]}, "БонусыПокупателей", ""),
    "КассоваяСмена": (["КассовоеМесто Catalog.КассовыеМеста!#", "Закрыта b", "НачалоСмены dt", OWN, PARTNER, STORE, "ДенежныйСчет Catalog.ДенежныеСчета!", "СчетКарт Catalog.ДенежныеСчета!", "Чеков n6", *(f"{one} {SUM}" for one in (*SHIFT_MONEY, *SHIFT_COUNT)),
                       f"СуммаНДС {SUM}", TOTAL, WHO, NOTE], {"Товары": ["Номенклатура Catalog.Номенклатура!", "СменаПродажи Document.КассоваяСмена", f"Количество {COUNT}", f"СуммаНДС {SUM}", f"Всего {SUM}"],
                                                                                 "Деньги": ["ДругойСчет Catalog.ДенежныеСчета!", f"Сумма {SUM}!", "Время dt"]}, "ТоварыНаСкладах Продажи ДеньгиНаСчетах ПрочиеДоходыИРасходы", ""),
    "УстановкаЦен": (["ВидЦены Catalog.ВидыЦен!", "Наценка n7.2", WHO, NOTE], {"Товары": ["Номенклатура Catalog.Номенклатура!", f"Себестоимость {SUM}", f"ПрежняяЦена {SUM}", f"Цена {SUM}"]}, "ЦеныНоменклатуры", ""),
    "ПланПродаж": ([OWN, STORE, WHO, NOTE], {"Товары": ["Номенклатура Catalog.Номенклатура!", f"Количество {COUNT}!"]}, "", ""),  # its date is the first day of the month
    "Бюджет": ([OWN, WHO, NOTE], {"Статьи": ["Раздел Enum.РазделыПрибыли!", "Статья Catalog.СтатьиДоходовИРасходов", f"Сумма {SUM}"]}, "", ""),
    # an electronic invoice is not posted: the sale or the purchase beside it is
    "СчетФактура": ([OWN, "Контрагент Catalog.Контрагенты#", "Направление Enum.НаправленияСчетов!#", "Состояние Enum.СостоянияСчетов!#", "Основание Document.РеализацияТоваров#", "Поступление Document.ПоступлениеТоваров#", "НомерСчета s50", "ДатаОтгрузки d",
                     "НомерДоговора s50", "ДатаДоговора d", "ИННКонтрагента s14", "НазваниеКонтрагента s250", "Идентификатор s50#", "НачатоСоздание dt", "Отправлен dt", "СрокОтвета d", "Пояснение s300", f"СуммаНДС {SUM}", TOTAL, WHO, NOTE],
                    {"Товары": ["Номенклатура Catalog.Номенклатура", "Наименование s250", "ИКПУ s17", "КодУпаковки s20", "НазваниеУпаковки s100", f"Количество {COUNT}", f"Цена {SUM}", f"Сумма {SUM}", "СтавкаНДС Enum.ВидыСтавокНДС", "ПроцентНДС n5.2", f"СуммаНДС {SUM}", f"Всего {SUM}"],
                     "КодыМаркировки": ["Номенклатура Catalog.Номенклатура!", "КодМаркировки s200!"]}, "", ""),
    "Сделка": ([OWN, PARTNER, "Тема s150", "Стадия Catalog.СтадииСделок!#", "Источник Enum.ИсточникиСделок", "ПлановаяДата d", "ПричинаОтказа s250", *VAT, TOTAL, WHO, NOTE], {"Товары": ROWS}, "", ""),
    "Событие": (["ВидСобытия Enum.ВидыСобытий!", "Тема s150!", "Срок dt!#", "Контрагент Catalog.Контрагенты#", "Сделка Document.Сделка#", "Выполнено b", "Результат s250", WHO, NOTE], {}, "", "Сделка ЗаказПокупателя"),
}
POSTED = [name for name, told in DOCUMENTS.items() if told[2] or name in LEDGER.split()]
KEPT = [name for name in POSTED if name not in ("ЗаказПокупателя", "ЗаказПоставщику", "УстановкаЦен", "ЧекПокупателя")]  # an order is a promise, a receipt waits for its shift: no entries
PRINTED = {"ЗаказПокупателя": "Счет|Счёт на оплату|Tölov hisobi|Invoice", "РеализацияТоваров": "Накладная|Накладная|Yuk xati|Delivery note"}
for name, (fields, tables, registers, basis) in DOCUMENTS.items():
    owner = f"Document.{name}"
    from_what = refs("BasedOn", *(f"Document.{one}" for one in basis.split())) if basis else ""
    children = [cfg.field(owner, one) for one in fields] + [cfg.table("Document", name, table, lines) for table, lines in tables.items()] + ["<Form>ФормаДокумента</Form>", "<Form>ФормаСписка</Form>"]
    cfg.put("Document", name, f"<NumberType>String</NumberType><NumberLength>9</NumberLength><NumberPeriodicity>Year</NumberPeriodicity><CheckUnique>true</CheckUnique><Autonumbering>true</Autonumbering>{from_what}"
            + named(f"{owner}.Form.ФормаДокумента") + f"<DefaultListForm>{owner}.Form.ФормаСписка</DefaultListForm><Posting>{'Allow' if name in POSTED else 'Deny'}</Posting>"
            + refs("RegisterRecords", *(f"{'InformationRegister' if one == 'ЦеныНоменклатуры' else 'AccumulationRegister'}.{one}" for one in registers.split()), *["AccountingRegister.Бухгалтерия"] * (name in KEPT)), children)

# ---- forms of documents
TRADE, BUY = "ЗаказПокупателя РеализацияТоваров ВозвратОтПокупателя", "ЗаказПоставщику ПоступлениеТоваров ВозвратПоставщику"
MAIN = "<MainAttribute>true</MainAttribute><SavedData>true</SavedData>"
STRING, FIGURE = kind("s0"), kind(SUM)
RESULTS = ("Прибыль", "НДСКУплате")
READ, BOLD = "<ReadOnly>true</ReadOnly>//", '<Font ref="style:NormalTextFont" bold="true" kind="StyleItem"/>'


def goods(form, name, wide=True, more=()):
    """The table of goods: a row counts itself."""
    path, count = f"Объект.Товары.{{}}", {"OnChange": "ТоварыПересчитать"}
    items = [form.label("ТоварыНомерСтроки", path.format("LineNumber")), form.input("ТоварыНоменклатура", path.format("Номенклатура"), events={"OnChange": "ТоварыНоменклатураПриИзменении"})]
    if name == "Инвентаризация":
        items += [form.input("ТоварыКоличествоУчет", path.format("КоличествоУчет"), READ), form.input("ТоварыКоличество", path.format("Количество"), title="По факту|Aslida|Counted"), form.input("ТоварыЦена", path.format("Цена"))]
    elif wide:
        items += [form.input("ТоварыКоличество", path.format("Количество"), events=count), form.input("ТоварыЦена", path.format("Цена"), events=count),
                  form.input("ТоварыСумма", path.format("Сумма"), events={"OnChange": "ТоварыСуммаПриИзменении"}), *([form.input("ТоварыСтавкаНДС", path.format("СтавкаНДС"), events={"OnChange": "ТоварыСтавкаНДСПриИзменении"})] if name in BUY.split() else []),
                  form.input("ТоварыПроцентНДС", path.format("ПроцентНДС"), READ),
                  form.input("ТоварыСуммаНДС", path.format("СуммаНДС"), READ), form.input("ТоварыВсего", path.format("Всего"), READ)]
    else:
        items += [form.input("ТоварыКоличество", path.format("Количество"))]
    return form.table("Товары", "Объект.Товары", items + list(more), events={"AfterDeleteRow": "ТоварыПослеУдаления"} if wide and name != "Инвентаризация" else None)


def heading(form):
    return form.group("ГруппаНомер", [form.input("Номер", "Объект.Number"), form.input("Дата", "Объект.Date"), form.input("Организация")])


def totals(form):
    return form.group("ГруппаИтоги", [form.check("ЦенаВключаетНДС", events={"OnChange": "ЦенаВключаетНДСПриИзменении"}), form.label("СуммаНДС", "Объект.СуммаНДС"), form.label("СуммаДокумента", "Объект.СуммаДокумента", "//" + BOLD)])


def put_form(name, form, items, attributes=(), commands=(), events=None, bar="", extra="", looks=""):
    path = cfg.form_file(f"Documents/{name}", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document")
    main = ("Объект", f"<Type><v8:Type>cfg:DocumentObject.{name}</v8:Type></Type>", MAIN + extra)
    cfg.write(path, form.whole(items, [main, *attributes], commands, events or {"OnCreateAtServer": "ПриСозданииНаСервере"}, bar, looks=looks))


for name, (fields, tables, _, _) in DOCUMENTS.items():
    if name in ("ЗаказПокупателя", "Сделка", "Событие", "Производство", "НачислениеЗарплаты", "ПланПродаж", "Бюджет", "ЧекПокупателя", "КассоваяСмена", "УстановкаЦен", "СчетФактура"):
        continue
    form, own = Form(cfg), {one.split(" ")[0] for one in fields}
    pairs = [one for one in ("Содержание", "Контрагент", "Склад", "Заказ", "Основание", "ДатаПоступления", "Отправитель", "Получатель", "Статья", "СтатьяУслуг") if one in own]
    if "ВидОперации" in own:
        first = [form.input("ВидОперации", events={"OnChange": "ВидОперацииПриИзменении"}), form.input("ДенежныйСчет"), form.input("СуммаДокумента", "Объект.СуммаДокумента")]
        pairs = ["Контрагент", "Статья", "Заказ", "Основание"]
        items = [heading(form), form.group("ГруппаДеньги", first), form.group("ГруппаШапка", [form.input(one) for one in pairs] + ([form.input("Сотрудник", events={"OnChange": "СотрудникПриИзменении"}), form.input("ВидНалога", events={"OnChange": "СотрудникПриИзменении"})] if "Сотрудник" in own else []))]
    else:
        items = [heading(form), form.group("ГруппаШапка", [form.input(one) for one in pairs] + ([form.input("СуммаДокумента", "Объект.СуммаДокумента")] if name == "ПеремещениеДенег" else []))] if pairs else [heading(form)]
    if name == "ЗакрытиеМесяца":
        items.append(form.group("ГруппаИтоги", [form.label(one, title=cfg.says(one)) for one in RESULTS]))
    if name in ("ВводОстатков", "Операция"):
        for table, lines in tables.items():
            items.append(form.table(table, f"Объект.{table}", [form.input(f"{table}{one.split(' ')[0]}", f"Объект.{table}.{one.split(' ')[0]}") for one in lines], f"<Title>{text(cfg.says(table))}</Title>"))
    elif tables:
        items.append(goods(form, name, len(tables["Товары"]) > 5))
    if "СуммаНДС" in own:
        items.append(totals(form))
    items.append(form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")]))
    commands, bar = [], ""
    if name == "Инвентаризация":
        commands, bar = [("ЗаполнитьПоОстаткам", "Заполнить по остаткам|Qoldiq böyiça töldiriş|Fill with what is in stock", "")], form.button("ЗаполнитьПоОстаткам", bar=True)
    elif name in PRINTED:
        sheet, called = PRINTED[name].split("|", 1)
        commands, bar = [(sheet, called, "")], form.button(sheet, bar=True)
    told = {} if name in ("ПеремещениеТоваров", "Инвентаризация", "ВводОстатков", "Операция", "ЗакрытиеМесяца") else {"AfterWrite": "ПослеЗаписи"}
    told = {"AfterWriteAtServer": "ПослеЗаписиНаСервере"} if name == "ЗакрытиеМесяца" else told
    put_form(name, form, items, [(one, FIGURE, "") for one in RESULTS] if name == "ЗакрытиеМесяца" else (), commands, {"OnCreateAtServer": "ПриСозданииНаСервере", **told}, bar)

# lists: what a document is told by, not all it has
LISTED = {"ВидСобытия": 14, "Тема": 30, "Срок": 18, "Стадия": 16, "ВидОперации": 18, "Изделие": 28, "Контрагент": 24, "Отправитель": 20, "Получатель": 20, "Склад": 18, "ВидЦены": 18, "Наценка": 12, "ДенежныйСчет": 18, "Статья": 18, "ДатаОтгрузки": 15, "ДатаПоступления": 15, "ПлановаяДата": 15, "Содержание": 30, "СуммаДокумента": 15, "Количество": 12, "Готово": 8, "Выполнено": 8, "Источник": 14, "КассовоеМесто": 16, "Закрыта": 9, "Смена": 26, "ВидЧека": 11, "СпособОплаты": 11, "Покупатель": 24, "Расхождение": 14, "Комментарий": 16}
for name, (fields, *_) in DOCUMENTS.items():
    if name == "СчетФактура":
        continue
    form, own = Form(cfg), [one.split(" ")[0].rstrip("!#") for one in fields]
    columns = [("Дата", "Date", 22), ("Номер", "Number", 14)] + [(one, one, wide) for one, wide in LISTED.items() if one in own]
    table = form.table("Список", "Список", [form.label(f"Список{one}", f"Список.{path}", f"//<Width>{wide}</Width>") for one, path, wide in columns])
    source = (f"<Type><v8:Type>cfg:DynamicList</v8:Type></Type><MainAttribute>true</MainAttribute>", f'<Settings xsi:type="DynamicList"><ManualQuery>false</ManualQuery><DynamicDataRead>true</DynamicDataRead><MainTable>Document.{name}</MainTable></Settings>')
    cfg.write(cfg.form_file(f"Documents/{name}", "ФормаСписка", "Форма списка|Röyxat oynasi|Form of the list"), form.whole([table], [("Список", *source)]))

# wages: the days are changed by hand, the rest counts itself
form = Form(cfg)
line, count = "Объект.Начисления.{}", {"OnChange": "НачисленияПересчитать"}
staff = form.table("Начисления", "Объект.Начисления", [form.input("НачисленияСотрудник", line.format("Сотрудник"), events={"OnChange": "НачисленияСотрудникПриИзменении"}), form.input("НачисленияОклад", line.format("Оклад"), events=count),
                   form.input("НачисленияДней", line.format("Дней"), events=count)] + [form.input(f"Начисления{one}", line.format(one), READ) for one in ("Начислено", "Сдельно", "Налог", "КВыплате")], events={"AfterDeleteRow": "НачисленияПослеУдаления"})
put_form("НачислениеЗарплаты", form, [heading(form), form.group("ГруппаШапка", [form.input("РабочихДней", events={"OnChange": "РабочихДнейПриИзменении"}), form.input("Статья"), form.label("СоциальныйНалог", "Объект.СоциальныйНалог", "//" + BOLD), form.label("СуммаДокумента", "Объект.СуммаДокумента", "//" + BOLD, title="Всего к выплате|Jami qölga|Total to pay")]), staff,
                                      form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")])], (), [("ЗаполнитьСотрудников", "Заполнить|Töldiriş|Fill in", "")], {"OnCreateAtServer": "ПриСозданииНаСервере"}, form.button("ЗаполнитьСотрудников", bar=True))

# the order: its chain of documents, the next step, what there is for each row
form = Form(cfg)
chain = form.group("ГруппаЦепочка", [form.input("Состояние", "Состояние", READ + "<TitleLocation>None</TitleLocation>" + BOLD)]
                   + [form.label(one, one, "//<TitleLocation>None</TitleLocation><Hiperlink>true</Hiperlink>", events={"Click": "ЦепочкаНажатие"}) for one in ("Сделка", "Выпуск", "Закупка", "Отгрузка", "Оплата")]
                   + [form.button("СледующийШаг", more="<DefaultButton>true</DefaultButton>")])
state = form.label("ТоварыНаСкладе", "Объект.Товары.НаСкладе")
items = [heading(form), chain, form.group("ГруппаШапка", [form.input("Контрагент"), form.input("Склад"), form.input("ДатаОтгрузки")]), goods(form, "ЗаказПокупателя", True, [state]),
         totals(form), form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")])]
links = {"Сделка": "Document.Сделка", "Выпуск": "Document.Производство", "Закупка": "Document.ЗаказПоставщику", "Отгрузка": "Document.РеализацияТоваров", "Оплата": "Document.ПоступлениеДенег"}
path = cfg.form_file("Documents/ЗаказПокупателя", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document")
extra = f'<Columns><AdditionalColumns table="Объект.Товары"><Column name="НаСкладе" id="1"><Title>{text("На складе|Omborda|In stock")}</Title>{STRING}</Column></AdditionalColumns></Columns>'
cfg.write(path, form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.ЗаказПокупателя</v8:Type></Type>", MAIN + extra), ("Состояние", STRING, ""), ("Шаг", STRING, "")]
                           + [(one, kind(spec), "") for one, spec in links.items()],
                           [("СледующийШаг", "Отгрузить|Jönatiş|Ship", ""), ("Счет", "Счёт на оплату|Tölov hisobi|Invoice", "")],
                           {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWriteAtServer": "ПослеЗаписиНаСервере", "AfterWrite": "ПослеЗаписи", "NotificationProcessing": "ОбработкаОповещения"}, form.button("Счет", bar=True)))

BIG = '<Font ref="style:NormalTextFont" bold="true" kind="StyleItem" scale="200"/>'
NOZERO = f"//<Format>{text('|'.join(["ЧДЦ=2; ЧН=' '"] * 3))}</Format>"
ROUND = f"<Format>{text('ЧДЦ=0; ЧН=0|ЧДЦ=0; ЧН=0|ЧДЦ=0; ЧН=0')}</Format>"
# ---- CRM: a deal, a task or a call, the board of deals, the card of a partner
form = Form(cfg)
NOLABEL = "<TitleLocation>None</TitleLocation>"
LINK = f"//{NOLABEL}<Hiperlink>true</Hiperlink>"
items = [form.group("ГруппаНомер", [form.input("Номер", "Объект.Number"), form.input("Дата", "Объект.Date"), form.input("Организация")]),
         form.group("ГруппаХод", [form.input("Стадия"), form.label("Заказ", "Заказ", LINK, events={"Click": "ЗаказНажатие"}), form.button("ОформитьЗаказ", more="<DefaultButton>true</DefaultButton>")]),
         form.group("ГруппаШапка", [form.input("Контрагент"), form.input("Тема"), form.input("Источник")]),
         form.group("ГруппаПлан", [form.input("ПлановаяДата"), form.input("СуммаДокумента"), form.input("ПричинаОтказа")]),
         goods(form, "Сделка"), totals(form), form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")])]
items[-2] = items[-2].replace('name="СуммаДокумента"', 'name="ИтогДокумента"').replace('name="СуммаДокументаРасш', 'name="ИтогДокументаРасш').replace('name="СуммаДокументаКонт', 'name="ИтогДокументаКонт')
cfg.write(cfg.form_file("Documents/Сделка", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.Сделка</v8:Type></Type>", MAIN), ("Заказ", kind("Document.ЗаказПокупателя"), "")],
                     [("ОформитьЗаказ", "Оформить заказ|Buyurtma qiliş|Make an order", ""), ("НовоеСобытие", "Звонок или задача|Qönğiroq yoki vazifa|Call or task", "")],
                     {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWriteAtServer": "ПослеЗаписиНаСервере", "AfterWrite": "ПослеЗаписи", "NotificationProcessing": "ОбработкаОповещения"}, form.button("НовоеСобытие", bar=True)))

form = Form(cfg)
items = [form.group("ГруппаЧто", [form.input("ВидСобытия"), form.input("Срок"), form.check("Выполнено", events={"OnChange": "ВыполненоПриИзменении"})]), form.input("Тема"),
         form.group("ГруппаКто", [form.input("Контрагент"), form.input("Сделка"), form.input("Ответственный")]), form.input("Результат"), form.input("Комментарий")]
cfg.write(cfg.form_file("Documents/Событие", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.Событие</v8:Type></Type>", MAIN)], (), {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWrite": "ПослеЗаписи"}))


def table_type(columns):
    """A table of values: (name, title, type)."""
    return "<Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns>" + "".join(f'<Column name="{name}" id="{number}"><Title>{text(title)}</Title>{kind(spec)}</Column>' for number, (name, title, spec) in enumerate(columns, 1)) + "</Columns>"


# a column of the board for each stage that is not a refusal: cards stand one under another
form, COLUMNS = Form(cfg), range(1, 7)
CARD = (("Клиент", "Клиент|Mijoz|Customer", "s0"), ("Сумма", "Сумма|Summa|Amount", SUM), ("Пояснение", "Что дальше|Keyin nima|What is next", "s0"), ("Ссылка", "Ссылка|Havola|Reference", "Document.Сделка"))
ONLY_LOOK = "<ReadOnly>true</ReadOnly><ChangeRowSet>false</ChangeRowSet><CommandBarLocation>None</CommandBarLocation>"
columns = []
for number in COLUMNS:
    name = f"Стадия{number}"
    lines = [form.label(f"{name}Клиент", f"{name}.Клиент", "//" + NOLABEL + BOLD), form.label(f"{name}Сумма", f"{name}.Сумма", "//" + NOLABEL + ROUND), form.label(f"{name}Пояснение", f"{name}.Пояснение", "//" + NOLABEL)]
    table = form.table(name, name, [form.columns(f"{name}Карточка", lines)], ONLY_LOOK + "<Header>false</Header>", {"Selection": "КарточкаВыбор"})
    columns.append(form.group(f"Колонка{number}", [form.label(f"Название{number}", f"Название{number}", "//" + NOLABEL + BOLD), table], "Vertical", look="NormalSeparation"))
# buttons of a bar do not take the person off the card: 1C and Registr both know which one is meant
tools = form.button("НоваяСделка", bar=True, more="<DefaultButton>true</DefaultButton>") + "".join(form.button(name, bar=True) for name in ("Назад", "Вперед", "ОформитьЗаказ"))
who = form.input("Сотрудник", "Сотрудник", title="Чьи сделки|Kimning bitimlari|Whose deals", events={"OnChange": "СотрудникПриИзменении"})
cfg.put("CommonForm", "ДоскаСделок", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "ДоскаСделок", ""), form.whole([who, form.group("Доска", columns, "AlwaysHorizontal")],
          [(f"Стадия{number}", table_type(CARD), "") for number in COLUMNS] + [(f"Название{number}", STRING, "") for number in COLUMNS] + [("Сотрудник", kind("Catalog.Сотрудники"), "")],
          [("НоваяСделка", "Сделка|Bitim|Deal", ""), ("Назад", "На стадию назад|Oldingi bosqiçga|Stage back", ""), ("Вперед", "На стадию вперёд|Keyingi bosqiçga|Stage forward", ""), ("ОформитьЗаказ", "Оформить заказ|Buyurtma qiliş|Make an order", "")],
          {"OnCreateAtServer": "ПриСозданииНаСервере", "NotificationProcessing": "ОбработкаОповещения"}, tools, "Сделки|Bitimlar|Deals", False))

# the card of a partner: who it is, what it owes, all that has been between us
form, words["История"] = Form(cfg), "История|Tarix|History"
HISTORY = (("Дата", "Дата|Sana|Date", "d"), ("Что", "Что было|Nima böldi|What happened", "s0"), ("Сумма", "Сумма|Summa|Amount", SUM), ("Ссылка", "Ссылка|Havola|Reference", "Document.Сделка Document.Событие Document.ЗаказПокупателя Document.РеализацияТоваров Document.ПоступлениеДенег"))
figures = form.group("Показатели", [form.group(f"Карточка{name}", [form.label(name, name, f"//{NOLABEL}{ROUND}{BIG}")], "Vertical", title, "NormalSeparation") for name, title in (
    ("Долг", "Долг нам|Bizga qarzi|Owes us"), ("Куплено", "Куплено за год, без НДС|Bir yillik xaridi, QQSsiz|Bought in a year, no VAT"), ("ВРаботе", "Сделки в работе|Ochiq bitimlar|Open deals"))], "AlwaysHorizontal")
items = [form.group("ГруппаИмя", [form.input("Наименование", "Объект.Description"), form.input("ИНН", events={"OnChange": "ИННПриИзменении"}), form.button("ЗаполнитьПоИНН"), form.input("Телефон")]),
         form.group("ГруппаПрочее", [form.input("Почта"), form.input("Адрес"), form.input("Ответственный")]),
         form.group("ГруппаУсловия", [form.input("ПолноеНаименование"), form.input("ДоговорнаяОтсрочка"), form.input("Parent", "Объект.Parent")]),
         form.group("ГруппаСчетаФактуры", [form.input("НомерДоговора"), form.input("ДатаДоговора"), form.input("РегистрационныйКодНДС"), form.input("РасчетныйСчет"), form.input("МФО")]), form.group("ГруппаКарта", [form.input("НомерКарты"), form.input("ГруппаПокупателя")]),
         form.group("ГруппаКто", [form.check("Покупатель"), form.check("Поставщик"), form.input("Комментарий")]), figures,
         form.table("История", "История", [form.label("ИсторияДата", "История.Дата"), form.label("ИсторияЧто", "История.Что"), form.label("ИсторияСумма", "История.Сумма", NOZERO)],
                    ONLY_LOOK + f"<Title>{text(words['История'])}</Title><TitleLocation>Top</TitleLocation>", {"Selection": "ИсторияВыбор"})]
cfg.write(cfg.form_file("Catalogs/Контрагенты", "ФормаЭлемента", "Форма элемента|Element oynasi|Form of an item"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:CatalogObject.Контрагенты</v8:Type></Type>", MAIN), ("История", table_type(HISTORY), ""), *((name, FIGURE, "") for name in ("Долг", "Куплено", "ВРаботе"))],
                     [("НоваяСделка", "Сделка|Bitim|Deal", ""), ("НовоеСобытие", "Звонок или задача|Qönğiroq yoki vazifa|Call or task", ""), ("Бонусы", "Бонусы|Bonus|Bonuses", ""), ("ЗаполнитьПоИНН", "Заполнить|Töldiriş|Fill in", "")],
                     {"OnCreateAtServer": "ПриСозданииНаСервере", "NotificationProcessing": "ОбработкаОповещения"}, "".join(form.button(one, bar=True) for one in ("НоваяСделка", "НовоеСобытие", "Бонусы"))))

# production: what is made, of what, how much it costs; a recipe is the same for one batch
form = Form(cfg)
MADE = {"Цена": ("Себестоимость|Tannarxi|Cost", SUM), "Сумма": ("Сумма|Summa|Amount", SUM), "НаСкладе": ("На складе|Omborda|In stock", "s0")}
rows = [form.label("ТоварыНомерСтроки", "Объект.Товары.LineNumber"), form.input("ТоварыНоменклатура", "Объект.Товары.Номенклатура", title="Расход|Sarf|Used", events={"OnChange": "ТоварыПриИзменении"}),
        form.input("ТоварыНаЕдиницу", "Объект.Товары.НаЕдиницу", READ, title="На единицу|Bittasiga|For one"), form.input("ТоварыКоличество", "Объект.Товары.Количество", title="На всё|Hammasiga|For all", events={"OnChange": "ТоварыПриИзменении"}),
        form.input("ТоварыЦена", "Объект.Товары.Цена", title="Расценка за работу|Iş haqi|Rate for work", events={"OnChange": "ТоварыПриИзменении"})] + [form.label(f"Товары{one}Расчет", f"Объект.Товары.{one}Расчет") for one in MADE]
extra = '<Columns><AdditionalColumns table="Объект.Товары">' + "".join(f'<Column name="{one}Расчет" id="{number}"><Title>{text(title)}</Title>{kind(spec)}</Column>' for number, (one, (title, spec)) in enumerate(MADE.items(), 1)) + "</AdditionalColumns></Columns>"
FACTS = {"СебестоимостьЕдиницы": "Себестоимость одной|Bittasining tannarxi|Cost of one", "СебестоимостьВсего": "Всего|Jami|Total"}
items = [heading(form), form.group("ГруппаХод", [form.input("Состояние", "Состояние", READ + "<TitleLocation>None</TitleLocation>" + BOLD), form.label("Заказ", "Объект.Заказ", "//<TitleLocation>None</TitleLocation><Hiperlink>true</Hiperlink>", events={"Click": "ЗаказНажатие"}),
                                                form.button("ЗаказатьМатериалы"), form.button("ГотовоКСкладу", more="<DefaultButton>true</DefaultButton>")]),
         form.group("ГруппаШапка", [form.input("Изделие", events={"OnChange": "ИзделиеПриИзменении"}), form.input("Количество", events={"OnChange": "РецептПриИзменении"}), form.input("Рецепт", events={"OnChange": "РецептПриИзменении"})]),
         form.group("ГруппаМесто", [form.input("Склад", events={"OnChange": "ТоварыПриИзменении"}), form.input("Исполнитель"), *(form.label(one, one, "//" + BOLD, title) for one, title in FACTS.items())]),
         form.table("Товары", "Объект.Товары", rows, f"<Title>{text('Расход материалов и работы|Material va iş sarfi|Materials and work')}</Title>", {"AfterDeleteRow": "ТоварыПриИзменении"}), form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")])]
cfg.write(cfg.form_file("Documents/Производство", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.Производство</v8:Type></Type>", MAIN + extra), ("Состояние", STRING, "")] + [(one, FIGURE, "") for one in FACTS],
                     [("ГотовоКСкладу", "Готово, на склад|Tayyor böldi|Done, to the warehouse", ""), ("ЗаказатьМатериалы", "Заказать материалы|Materialga buyurtma|Order materials", "")],
                     {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWriteAtServer": "ПослеЗаписиНаСервере", "AfterWrite": "ПослеЗаписи", "NotificationProcessing": "ОбработкаОповещения"}))
form = Form(cfg)
items = [form.group("ГруппаИмя", [form.input("Изделие", events={"OnChange": "ИзделиеПриИзменении"}), form.input("Количество", title="На сколько штук|Neçta uçun|For how many"), form.check("Основной")]), form.input("Наименование", "Объект.Description"),
         form.table("Товары", "Объект.Товары", [form.input("ТоварыНоменклатура", "Объект.Товары.Номенклатура", title="Материал или работа|Material yoki iş|Material or work"), form.input("ТоварыКоличество", "Объект.Товары.Количество"),
                                               form.input("ТоварыЦена", "Объект.Товары.Цена", title="Расценка за работу|Iş haqi|Rate for work")], f"<Title>{text('Что нужно|Nima kerak|What it takes')}</Title>")]
cfg.write(cfg.form_file("Catalogs/Рецепты", "ФормаЭлемента", "Форма элемента|Element oynasi|Form of an item"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:CatalogObject.Рецепты</v8:Type></Type>", MAIN)], (), {"OnCreateAtServer": "ПриСозданииНаСервере"}))

# planning: what is going to be sold in a month, what is to be made and bought for it; the budget beside the facts
RED = '<dcscor:value xsi:type="v8ui:Color">style:NegativeTextColor</dcscor:value>'


def reddened(*rules):
    """Cells that turn red: (the column, the flag of the row)."""
    return ('<ConditionalAppearance xmlns:dcsset="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core">'
            + "".join(f'<dcsset:item><dcsset:selection><dcsset:item><dcsset:field>{column}</dcsset:field></dcsset:item></dcsset:selection><dcsset:filter><dcsset:item xsi:type="dcsset:FilterItemComparison">'
                      f'<dcsset:left xsi:type="dcscor:Field">{flag}</dcsset:left><dcsset:comparisonType>Equal</dcsset:comparisonType><dcsset:right xsi:type="xs:boolean">true</dcsset:right></dcsset:item></dcsset:filter>'
                      f'<dcsset:appearance><dcscor:item xsi:type="dcsset:SettingsParameterValue"><dcscor:parameter>ЦветТекста</dcscor:parameter>{RED}</dcscor:item></dcsset:appearance></dcsset:item>' for column, flag in rules) + "</ConditionalAppearance>")


def month(form, more=()):
    """The heading of a document about a month: any day of it may be chosen."""
    return form.group("ГруппаНомер", [form.input("Дата", "Объект.Date", f"//<Format>{BY_MONTH}</Format><EditFormat>{BY_MONTH}</EditFormat>", title="Месяц|Oy|Month", events={"OnChange": "ДатаПриИзменении"}), form.input("Организация", events={"OnChange": "ДатаПриИзменении"}), *more])


def added(table, columns):
    """Columns that a form counts beside those of the document."""
    return (f'<Columns><AdditionalColumns table="Объект.{table}">' + "".join(f'<Column name="{name}" id="{number}"><Title>{text(title)}</Title>{kind(spec)}</Column>' for number, (name, title, spec) in enumerate(columns, 1)) + "</AdditionalColumns></Columns>")


QUANTITY = f"//<Format>{text('ЧН=0|ЧН=0|ЧН=0')}</Format>"
BY_MONTH = text("ДФ='MMMM yyyy'|ДФ='MMMM yyyy'|ДФ='MMMM yyyy'")
form = Form(cfg)
STEPS = (("Продано", "Продано|Sotildi|Sold", COUNT), ("Остаток", "На складе|Omborda|In stock", COUNT), ("ВРаботе", "В работе|Işda|In work", COUNT), ("Сделать", "Сделать|Yasaş kerak|To make", COUNT))
NEEDS = (("Номенклатура", "Материал или товар|Material yoki tovar|Material or goods", "Catalog.Номенклатура"), ("Нужно", "Нужно|Kerak|Needed", COUNT), ("Остаток", "На складе|Omborda|In stock", COUNT), ("ВПути", "В пути|Yölda|On the way", COUNT),
         ("Купить", "Купить|Sotib oliş|To buy", "s0"), ("Мало", "Мало|Kam|Short", "b"))
change = {"OnChange": "ПланПриИзменении"}
items = [month(form, [form.input("Склад")]),
         form.table("Товары", "Объект.Товары", [form.input("ТоварыНоменклатура", "Объект.Товары.Номенклатура", title="Товар|Mahsulot|Product", events=change), form.input("ТоварыКоличество", "Объект.Товары.Количество", title="План продаж|Sotiş rejasi|Sales plan", events=change)]
                    + [form.label(f"Товары{one}", f"Объект.Товары.{one}", QUANTITY + BOLD * (one == "Сделать")) for one, *_ in STEPS], events={"AfterDeleteRow": "ПланПриИзменении"}),
         form.table("Потребность", "Потребность", [form.label(f"Потребность{one}", f"Потребность.{one}", QUANTITY if spec == COUNT else "") for one, _, spec in NEEDS[:-1]], ONLY_LOOK + f"<Title>{text('Что нужно купить|Kerakli material|What it takes')}</Title><TitleLocation>Top</TitleLocation>"),
         form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")])]
cfg.write(cfg.form_file("Documents/ПланПродаж", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.ПланПродаж</v8:Type></Type>", MAIN + added("Товары", STEPS)), ("Потребность", table_type(NEEDS), "")],
                     [("ВПроизводство", "В производство|Işlab çiqarişga|To production", ""), ("ЗаказатьМатериалы", "Заказать материалы|Materialga buyurtma|Order materials", "")],
                     {"OnCreateAtServer": "ПриСозданииНаСервере", "NotificationProcessing": "ОбработкаОповещения"}, form.button("ВПроизводство", bar=True) + form.button("ЗаказатьМатериалы", bar=True, more="<DefaultButton>true</DefaultButton>"), looks=reddened(("ПотребностьКупить", "Потребность.Мало"))))
form = Form(cfg)
SPENT = (("Факт", "Фактически|Haqiqatda|Actual", SUM), ("Отклонение", "Отклонение|Farqi|Difference", SUM), ("Исполнение", "Исполнение, %|Bajarilişi, %|Done, %", "n6.0"), ("Перерасход", "Перерасход|Oşib ketdi|Overspent", "b"))
BOTTOM = (("ПрибыльПлан", "Прибыль по плану|Foyda, reja|Profit planned"), ("ПрибыльФакт", "Прибыль фактически|Foyda, haqiqatda|Profit actual"), ("ВнеБюджета", "Вне бюджета|Byudjetda yözilmagan|Not in the budget"))
items = [month(form), form.table("Статьи", "Объект.Статьи", [form.input("СтатьиРаздел", "Объект.Статьи.Раздел", events=change), form.input("СтатьиСтатья", "Объект.Статьи.Статья", events=change), form.input("СтатьиСумма", "Объект.Статьи.Сумма", title="План|Reja|Planned", events=change),
                                                                 form.label("СтатьиФакт", "Объект.Статьи.Факт", "//" + ROUND), form.label("СтатьиОтклонение", "Объект.Статьи.Отклонение", "//" + ROUND),
                                                                 form.item("ProgressBarField", "СтатьиИсполнение", "Объект.Статьи.Исполнение", "<MaxValue>100</MaxValue><ShowPercent>true</ShowPercent>")], events={"AfterDeleteRow": "ПланПриИзменении"}),
         form.group("ГруппаИтоги", [form.label(one, one, "//" + ROUND + BOLD, title) for one, title in BOTTOM]), form.group("ГруппаПодвал", [form.input("Ответственный"), form.input("Комментарий")])]
cfg.write(cfg.form_file("Documents/Бюджет", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.Бюджет</v8:Type></Type>", MAIN + added("Статьи", SPENT)), *((one, FIGURE, "") for one, _ in BOTTOM)], [("ЗаполнитьБюджет", "Заполнить|Töldiriş|Fill in", "")],
                     {"OnCreateAtServer": "ПриСозданииНаСервере"}, form.button("ЗаполнитьБюджет", bar=True), looks=reddened(("СтатьиОтклонение", "Объект.Статьи.Перерасход"), ("СтатьиИсполнение", "Объект.Статьи.Перерасход"))))

# ---- prices: many goods in one document, by hand or from the cost
WARNING = '<dcscor:value xsi:type="v8ui:Color">#B26A00</dcscor:value>'
form = Form(cfg)
SHOWN = "//" + ROUND
counted = {"OnChange": "ТоварыЦенаПриИзменении"}
items = [form.group("ГруппаНомер", [form.input("Дата", "Объект.Date", events={"OnChange": "ВидЦеныПриИзменении"}), form.input("ВидЦены", events={"OnChange": "ВидЦеныПриИзменении"}), form.input("Ответственный")]),
         form.group("ГруппаНаценка", [form.input("Наценка", "Объект.Наценка", "<Width>12</Width><HorizontalStretch>false</HorizontalStretch>", "Наценка, %|Ustama, %|Markup, %"), form.button("ПоСебестоимости")]),
         form.table("Товары", "Объект.Товары", [form.input("ТоварыНоменклатура", "Объект.Товары.Номенклатура", title="Товар|Tovar|Goods", events={"OnChange": "ТоварыНоменклатураПриИзменении"}), form.label("ТоварыСебестоимость", "Объект.Товары.Себестоимость", SHOWN),
                    form.label("ТоварыПрежняяЦена", "Объект.Товары.ПрежняяЦена", SHOWN), form.input("ТоварыЦена", "Объект.Товары.Цена", SHOWN, "Новая цена|Yangi narx|New price", counted), form.label("ТоварыНаценка", "Объект.Товары.НаценкаСтроки")]),
         form.note("Пояснение", "Себестоимость показана с НДС, как и цена. Цена ниже себестоимости выделена цветом.|Tannarx ham narx kabi QQS bilan körsatilgan. Tannarxdan past narx boşqa rangda.|The cost is shown with VAT, like the price. A price below the cost has another colour."),
         form.input("Комментарий")]
PRICED = (("НаценкаСтроки", "Наценка|Ustama|Markup", "s0"), ("НижеСебестоимости", "Ниже себестоимости|Tannarxdan past|Below the cost", "b"))
put_form("УстановкаЦен", form, items, (), [("ПоСебестоимости", "Рассчитать от себестоимости|Tannarxdan hisoblaş|Count from the cost", ""), ("ЗаполнитьТовары", "Заполнить|Töldiriş|Fill in", "")], None, form.button("ЗаполнитьТовары", bar=True),
         added("Товары", PRICED), reddened(*((one, "Объект.Товары.НижеСебестоимости") for one in ("ТоварыЦена", "ТоварыНаценка"))).replace(RED, WARNING))

# rules of discounts: a list with switches, and a rule
form = Form(cfg)
RULE = (("Ссылка", "Скидка|Çegirma|Discount", "Catalog.Скидки"), ("Название", "Скидка|Çegirma|Discount", "s0"), ("Условие", "Условие|Şarti|Condition", "s0"), ("Действует", "Действует|Işlaydi|In use", "b"))
switch = form.item("CheckBoxField", "ПравилаДействует", "Правила.Действует", "<CheckBoxType>Switcher</CheckBoxType>", None, {"OnChange": "ПравилаДействуетПриИзменении"})
rules = form.table("Правила", "Правила", [form.columns("ПравилаСкидка", [form.label("ПравилаНазвание", "Правила.Название", "//" + BOLD), form.label("ПравилаУсловие", "Правила.Условие")]), switch],
                   "<Representation>List</Representation><TitleLocation>None</TitleLocation><CommandBarLocation>None</CommandBarLocation><ChangeRowSet>false</ChangeRowSet><Header>false</Header>", {"Selection": "ПравилаВыбор"})
note = form.note("Пояснение", "Если подходит несколько скидок, действует самая большая: они не складываются.|Bir neçta çegirma töğri kelsa, eng kattasi işlaydi: ular qöşilmaydi.|When several discounts fit, the largest one works: they are not added up.")
cfg.write(cfg.form_file("Catalogs/Скидки", "ФормаСписка", "Форма списка|Röyxat oynasi|Form of the list"),
          form.whole([rules, note], [("Правила", table_type(RULE), "")], [("НоваяСкидка", "Новая скидка|Yangi çegirma|New discount", "")], {"OnCreateAtServer": "ПриСозданииНаСервере", "NotificationProcessing": "ОбработкаОповещения"},
                     form.button("НоваяСкидка", bar=True, more="<DefaultButton>true</DefaultButton>"), words["Скидки"], False))
form = Form(cfg)
BOTH = "<ChoiceFoldersAndItems>FoldersAndItems</ChoiceFoldersAndItems>"
items = [form.group("ГруппаИмя", [form.input("Наименование", "Объект.Description"), form.input("Процент", title="Скидка, %|Çegirma, %|Discount, %"), form.check("Действует")]),
         form.group("ГруппаУсловия", [form.input("Номенклатура", "Объект.Номенклатура", BOTH, "Товар или группа|Tovar yoki guruh|Goods or a group"), form.input("СуммаОт"), form.input("ГруппаПокупателя")], title="На что и кому|Nimaga va kimga|For what and for whom"),
         form.group("ГруппаСрок", [form.input(one) for one in ("ДатаНачала", "ДатаОкончания", "ЧасНачала", "ЧасОкончания")], title="Когда|Qaçon|When"), form.group("ГруппаДни", [form.check(one) for one in WEEK]),
         form.note("Пояснение", "Пустое условие ничего не ограничивает. Дни недели не отмечены: скидка действует каждый день.|Böş şart heç narsani çeklamaydi. Hafta kunlari belgilanmasa, çegirma har kuni işlaydi.|An empty condition limits nothing. No day of the week is marked: the discount works every day.")]
cfg.write(cfg.form_file("Catalogs/Скидки", "ФормаЭлемента", "Форма элемента|Element oynasi|Form of an item"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:CatalogObject.Скидки</v8:Type></Type>", MAIN)], (), {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWrite": "ПослеЗаписи"}))

# the bonuses of a customer
form = Form(cfg)
BONUS = (("Остаток", "Остаток бонусов|Bonus qoldiği|Bonuses left"), ("Накоплено", "Накоплено|Yiğildi|Earned"), ("Потрачено", "Потрачено|Işlatildi|Used"), ("ВсегоКуплено", "Всего куплено|Jami xarid|Bought in all"))
MOVED = (("Дата", "Дата|Sana|Date", "d"), ("Документ", "Документ|Hujjat|Document", "s0"), ("Бонусы", "Бонусы|Bonus|Bonuses", "s0"), ("Ссылка", "Ссылка|Havola|Reference", "Document.ЧекПокупателя"))
items = [form.group("ГруппаПокупатель", [form.input("Покупатель", "Покупатель", title="Покупатель|Mijoz|Customer", more=f"<InputHint>{text('Имя, телефон или карта|Ismi, telefoni yoki kartasi|Name, telephone or card')}</InputHint>", events={"OnChange": "ПокупательПриИзменении"}), form.label("НомерКарты", "НомерКарты", title="Карта|Karta|Card")]),
         form.group("Показатели", [form.group(f"Карточка{name}", [form.label(name, name, f"//{NOLABEL}{ROUND}{BIG}")], "Vertical", title, "NormalSeparation") for name, title in BONUS], "AlwaysHorizontal"),
         form.table("Движения", "Движения", [form.label("ДвиженияДата", "Движения.Дата"), form.label("ДвиженияДокумент", "Движения.Документ"), form.label("ДвиженияБонусы", "Движения.Бонусы", "<HorizontalAlign>Right</HorizontalAlign>//")],
                    ONLY_LOOK + f"<Title>{text('Движение бонусов|Harakati|Movements')}</Title><TitleLocation>Top</TitleLocation>", {"Selection": "ДвиженияВыбор"}), form.note("Пояснение", "")]
cfg.put("CommonForm", "БонусыПокупателя", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "БонусыПокупателя", ""), form.whole(items, [("Покупатель", kind("Catalog.Контрагенты"), ""), ("НомерКарты", STRING, ""), *((name, FIGURE, "") for name, _ in BONUS), ("Движения", table_type(MOVED), "")],
          (), {"OnCreateAtServer": "ПриСозданииНаСервере"}, "", words["БонусыПокупателя"], False))

# ---- the shop: a till in three pages, a receipt and a shift that are only looked at
HIDDEN, LARGE = "<Visible>false</Visible>", "<Height>2</Height>"
TITLED = f'<Font ref="style:NormalTextFont" bold="true" kind="StyleItem" scale="140"/>'
TILE = "<Representation>List</Representation><TitleLocation>None</TitleLocation><CommandBarLocation>None</CommandBarLocation><ReadOnly>true</ReadOnly>"
NARROW = "<HorizontalStretch>false</HorizontalStretch>"
GROUPS = (("Группа", "Группа|Guruh|Group", "Catalog.Номенклатура"), ("Фото", "Фото|Surat|Photo", "s0"), ("Название", "Название|Nomi|Name", "s0"))
GOODS = (("Товар", "Товар|Tovar|Goods", "Catalog.Номенклатура"), ("Фото", "Фото|Surat|Photo", "s0"), ("Название", "Название|Nomi|Name", "s0"), ("Цена", "Цена|Narxi|Price", SUM), ("ВЧеке", "В чеке|Çekda|In the receipt", COUNT))
RECEIPT = (("Товар", "Товар|Tovar|Goods", "Catalog.Номенклатура"), ("Название", "Название|Nomi|Name", "s0"), ("Цена", "Цена|Narxi|Price", SUM), ("Расчет", "Расчёт|Hisob|Sum", "s0"), ("Количество", "Количество|Soni|Quantity", COUNT), ("БезСкидки", "Без скидки|Çegirmasiz|Without the discount", "s0"),
           ("Сумма", "Сумма|Summa|Amount", SUM), ("Меньше", "Меньше|Kam|Less", "s0"), ("Больше", "Больше|Köp|More", "s0"))
SOLD = (("Чек", "Чек|Çek|Receipt", "Document.ЧекПокупателя"), ("Номер", "Чек|Çek|Receipt", "s0"), ("Товары", "Товары|Tovar|Goods", "s0"), ("Оплата", "Оплата|Tölov|Payment", "s0"), ("Сумма", "Сумма|Summa|Amount", SUM), ("Действие", "Возврат|Qaytariş|Return", "s0"))
BACK = (("Товар", "Товар|Tovar|Goods", "Catalog.Номенклатура"), ("Можно", "Можно вернуть|Qaytarsa böladi|May be returned", COUNT), ("Количество", "Вернуть|Qaytariladi|To return", COUNT), ("Цена", "Цена|Narxi|Price", SUM), ("Сумма", "Сумма|Summa|Amount", SUM), ("Оплачено", "Оплачено|Tölangan|Paid", SUM), ("Было", "Было|Bor edi|There was", COUNT), ("Вернули", "Вернули|Qaytarilgan|Returned", COUNT))
RESULT = (("Показатель", "Показатель|Körsatkiç|Figure", "s0"), ("Значение", "Значение|Qiymati|Value", "s0"), ("Плохо", "Плохо|Yomon|Bad", "b"))
form = Form(cfg)


def titled(name, title):
    return form.note(name, title, "//" + TITLED)


def told(name, title, look=BIG):
    """A figure a person looks for first."""
    return form.label(name, name, "<TitleLocation>Left</TitleLocation>//" + ROUND + look, title)


def pressed(name, main=False, width=0):
    return form.button(name, more="<DefaultButton>true</DefaultButton>" * main + (f"<Width>{width}</Width>" if width else "") + LARGE)


def tiles(name, columns, more="", events=None):
    return form.table(name, name, [form.columns(f"{name}Плитка", columns)], f"{TILE}{more}<Header>false</Header>", events)


opening = form.group("ГруппаОткрытие", [titled("СменаНеОткрыта", "Смена не открыта|Smena oçilmagan|No shift is open"), form.note("ПояснениеОткрытия", "Перед началом продаж посчитайте деньги в кассе.|Savdoni boşlaşdan oldin kassadagi maydani sanang.|Count the money in the till before you start."),
                                       form.input("НаНачало", "НаНачало", NARROW, "Наличные в кассе|Kassadagi naqd pul|Cash in the till"), form.label("ПоУчету", "ПоУчету", "//" + ROUND, "По учёту|Hisob böyiça|By the records"), pressed("ОткрытьСмену", True, 46)], "Vertical")
goods_side = form.group("ГруппаТовары", [
    form.group("ГруппаПоиск", [form.input("Поиск", "Поиск", "<TitleLocation>None</TitleLocation><HorizontalStretch>true</HorizontalStretch><ClearButton>true</ClearButton>" + f"<InputHint>{text('Название или штрихкод|Nomi yoki ştrix-kod|Name or barcode')}</InputHint>", events={"OnChange": "ПоискПриИзменении", "EditTextChange": "ПоискИзменениеТекстаРедактирования"}),
                               form.button("Очистить", more="<Representation>Picture</Representation>" + LARGE)], "AlwaysHorizontal"),
    form.group("ГруппаКарточки", [tiles("Группы", [form.item("PictureField", "ГруппыФото", "Группы.Фото"), form.label("ГруппыНазвание", "Группы.Название")], "<Width>12</Width>" + NARROW, {"Selection": "ГруппыВыбор"}),
                                  tiles("Витрина", [form.item("PictureField", "ВитринаФото", "Витрина.Фото"), form.label("ВитринаНазвание", "Витрина.Название"), form.label("ВитринаЦена", "Витрина.Цена", "//" + ROUND), form.label("ВитринаВЧеке", "Витрина.ВЧеке")], "", {"Selection": "ВитринаВыбор"})], "AlwaysHorizontal")], "Vertical")
steps = form.item("ColumnGroup", "ЧекСколько", None, "").replace("</ColumnGroup>", "<ChildItems>" + "".join(form.label(f"Чек{one}", f"Чек.{one}", "//<Hiperlink>true</Hiperlink>", events={"Click": f"Чек{one}Нажатие"}) for one in ("Меньше", "Больше")) + "</ChildItems></ColumnGroup>")
steps = steps.replace('">', '"><Group>Horizontal</Group><ShowTitle>false</ShowTitle>', 1)
STRUCK = '<Font ref="style:NormalTextFont" strikeout="true" kind="StyleItem"/>'
RIGHT, ACROSS = "<HorizontalAlign>Right</HorizontalAlign>//", "<Width>42</Width>"
sums = form.columns("ЧекСуммы", [form.label("ЧекСумма", "Чек.Сумма", "<Width>10</Width>" + RIGHT + ROUND + BOLD), form.label("ЧекБезСкидки", "Чек.БезСкидки", "<Width>10</Width>" + RIGHT + STRUCK)])
by_bonus = form.group("ГруппаБонус", [form.item("CheckBoxField", "ПлатитьБонусами", "ПлатитьБонусами", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Оплатить бонусами|Bonus bilan tölaş|Pay with bonuses", {"OnChange": "ПлатитьБонусамиПриИзменении"}),
                                      form.label("ОплатаБонусами", "ОплатаБонусами", "<HorizontalAlign>Right</HorizontalAlign>//" + NOLABEL + ROUND + BOLD)], "AlwaysHorizontal")
receipt_side = form.group("ГруппаЧек", [form.input("Покупатель", "Покупатель", f"{NOLABEL}<HorizontalStretch>true</HorizontalStretch><ClearButton>true</ClearButton><InputHint>{text('Карта покупателя|Mijoz kartasi|Card of the customer')}</InputHint>", events={"OnChange": "ПокупательПриИзменении"}),
                                        form.table("Чек", "Чек", [form.columns("ЧекТовар", [form.label("ЧекНазвание", "Чек.Название"), form.label("ЧекРасчет", "Чек.Расчет")]), sums, steps], TILE + ACROSS + NARROW + "<Header>false</Header>"),
                                        told("СкидкаЧека", "Скидка|Çegirma|Discount", "<HorizontalAlign>Right</HorizontalAlign>" + BOLD), by_bonus, told("Итого", "Итого|Jami|Total"), form.label("БудетНачислено", "БудетНачислено", "//" + NOLABEL), form.group("ГруппаОплатить", [pressed("Наличными", True, 20), pressed("Картой", width=20)], "AlwaysHorizontal")], "Vertical", more=ACROSS + NARROW)
draft_side = form.group("ГруппаЛистЧека", [form.item("CheckBoxField", "ПоказыватьЧек", "ПоказыватьЧек", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Показывать чек|Çekni körsatiş|Show the receipt", {"OnChange": "ПоказыватьЧекПриИзменении"}),
                                            form.item("SpreadSheetDocumentField", "ЛистЧека", "ЛистЧека", "<TitleLocation>None</TitleLocation><Width>36</Width><HorizontalStretch>false</HorizontalStretch><ShowGrid>false</ShowGrid><ShowHeaders>false</ShowHeaders>"), form.button("НапечататьЕще", more=LARGE)], "Vertical", more="<Width>36</Width>" + NARROW)
selling = form.group("ГруппаПродажа", [goods_side, receipt_side, draft_side], "AlwaysHorizontal")
paying = form.group("ГруппаНаличные", [titled("ОплатаНаличными", "Оплата наличными|Naqd tölov|Cash payment"), told("КОплате", "К оплате|Tölaş kerak|To pay"), form.input("ПолученнаяСумма", "ПолученнаяСумма", NARROW, "Покупатель дал|Mijoz berdi|The customer gave", {"OnChange": "ПолученнаяСуммаПриИзменении", "EditTextChange": "ПолученнаяСуммаИзменениеТекстаРедактирования"}),
                                     form.group("ГруппаКупюры", [form.button(f"Купюра{number}") for number in range(1, 5)], "AlwaysHorizontal"), told("Сдача", "Сдача|Qaytim|Change"), form.group("ГруппаОплачено", [pressed("Оплачено", True), pressed("ВернутьсяКЧеку")], "AlwaysHorizontal")], "Vertical")
returning = [titled("ЗаголовокВозврата", "Возврат|Qaytariş|Return"), form.input("НомерЧека", "НомерЧека", NARROW + "<ClearButton>true</ClearButton>" + f"<InputHint>{text('Номер чека другой смены|Boşqa smenaning çek raqami|Number of a receipt of another shift')}</InputHint>", "Номер чека|Çek raqami|Receipt number", {"OnChange": "НомерЧекаПриИзменении"}),
             form.table("Проданные", "Проданные", [form.label(f"Проданные{one}", f"Проданные.{one}", f"//{ROUND}" if one == "Сумма" else "") for one in ("Номер", "Товары", "Оплата", "Сумма")] + [form.label("ПроданныеДействие", "Проданные.Действие", "//<Hiperlink>true</Hiperlink>", events={"Click": "ПроданныеВернуть"})], ONLY_LOOK, {"Selection": "ПроданныеВыбор"}),
             form.group("ГруппаВозврат", [form.table("Возвращаемое", "Возвращаемое", [form.label("ВозвратТовар", "Возвращаемое.Товар"), form.label("ВозвратМожно", "Возвращаемое.Можно"), form.input("ВозвратКоличество", "Возвращаемое.Количество", events={"OnChange": "ВозвратКоличествоПриИзменении"}), form.label("ВозвратЦена", "Возвращаемое.Цена", "//" + ROUND), form.label("ВозвратСумма", "Возвращаемое.Сумма", "//" + ROUND)],
                                                                            "<ChangeRowSet>false</ChangeRowSet><CommandBarLocation>None</CommandBarLocation>"), told("СуммаВозврата", "Вернуть покупателю|Mijozga qaytariladi|To give back"), form.group("ГруппаКнопкиВозврата", [pressed("ОформитьВозврат", True), pressed("ОтменитьВозврат")], "AlwaysHorizontal")], "Vertical"),
             form.note("ПояснениеВозврата", "Деньги возвращаются так же, как были уплачены. Товар возвращается на склад.|Pul qanday tölangan bölsa, şunday qaytadi. Tovar omborga qaytib kiradi.|Money goes back the way it was paid. The goods return to the warehouse.")]
FIGURES = (("Чеков", "Чеки|Çeklar|Receipts"), ("НаличнымиЗаСмену", "Наличные|Naqd|Cash"), ("КартойЗаСмену", "Карта|Karta|Card"), ("Возвращено", "Возвращено|Qaytarilgan|Returned"))
closing = form.group("ГруппаЗакрытие", [titled("ЗакрытиеСмены", "Закрытие смены|Smenani yopiş|Closing the shift"), form.group("ГруппаПоказатели", [form.group(f"Карточка{name}", [form.label(name, name, f"//{NOLABEL}{ROUND}{BIG}")], "Vertical", title, "NormalSeparation") for name, title in FIGURES], "AlwaysHorizontal"),
                                      told("ДолжноБыть", "Должно быть в кассе|Kassada böliş kerak|Must be in the till"), form.input("ПосчитаннаяСумма", "ПосчитаннаяСумма", NARROW, "Посчитано в кассе|Sanab çiqilgan pul|Counted in the till"),
                                      form.group("ГруппаКнопкиСмены", [pressed("ЗакрытьСмену", True), pressed("ВнестиДеньги"), pressed("ЗабратьДеньги")], "AlwaysHorizontal")], "Vertical")
moving = form.group("ГруппаДеньги", [form.label("ЗаголовокДенег", "ЗаголовокДенег", "//" + NOLABEL + TITLED), form.input("ДругойСчет", "ДругойСчет", NARROW), form.input("СуммаДенег", "СуммаДенег", NARROW, "Сумма|Summa|Amount"),
                                     form.group("ГруппаКнопкиДенег", [pressed("ПровестиДеньги", True), pressed("ОтменитьДеньги")], "AlwaysHorizontal")], "Vertical")
closed = form.group("ГруппаИтогиСмены", [titled("СменаЗакрыта", "Смена закрыта|Smena yopildi|The shift is closed"), form.group("ГруппаКнопкиИтогов", [pressed("НоваяСмена", True), pressed("ПечататьИтоги")], "AlwaysHorizontal"),
                                        form.table("Итоги", "Итоги", [form.label("ИтогиПоказатель", "Итоги.Показатель"), form.label("ИтогиЗначение", "Итоги.Значение", "<HorizontalAlign>Right</HorizontalAlign>//")], ONLY_LOOK + "<Header>false</Header>"), form.label("СостояниеСмены", "СостояниеСмены", "//" + NOLABEL)], "Vertical")
nothing = form.note("СменыНет", "Смена не открыта. Откройте её на странице «Продажа».|Smena oçilmagan. Uni «Sotuv» bölimida oçing.|No shift is open. Open it on the page «Sale».")


def page(name, title, items):
    made = form.group(name, items, "Vertical", title).replace("<UsualGroup", "<Page", 1).replace("<Representation>None</Representation>", "", 1)
    return "</Page>".join(made.rsplit("</UsualGroup>", 1))


place = form.input("КассовоеМесто", "КассовоеМесто", NARROW, "Касса|Kassa|Till", {"OnChange": "КассовоеМестоПриИзменении"})
number = form.number()
pages = (f'<Pages name="Страницы" id="{number}"><PagesRepresentation>TabsOnTop</PagesRepresentation>{form.tail("Страницы", False)}{form.events({"OnCurrentPageChange": "СтраницыПриСменеСтраницы"})}<ChildItems>\n' + page("СтраницаПродажа", "Продажа|Sotuv|Sale", [opening, selling, paying])
         + page("СтраницаВозврат", "Возврат|Qaytariş|Return", returning) + page("СтраницаСмена", "Смена|Smena|Shift", [closing, moving, closed, nothing]) + "</ChildItems></Pages>\n")
TILL = {"ОткрытьСмену": "Открыть смену|Smenani oçiş|Open the shift", "Очистить": "Очистить чек|Tozalaş|Clear the receipt", "Наличными": "Наличные|Naqd|Cash", "Картой": "Карта|Karta|Card", "Оплачено": "Оплачено, чек|Tölandi, çek çiqariş|Paid, print the receipt",
        "ВернутьсяКЧеку": "Вернуться к чеку|Çekka qaytiş|Back to the receipt", "ОформитьВозврат": "Вернуть деньги|Pulni qaytariş|Give the money back", "ОтменитьВозврат": "Отменить|Bekor qiliş|Cancel", "ЗакрытьСмену": "Закрыть смену|Smenani yopiş|Close the shift",
        "ВнестиДеньги": "Внести деньги|Pul soliş|Put money in", "ЗабратьДеньги": "Забрать деньги|Pul oliş|Take money out", "ПровестиДеньги": "Записать|Yoziş|Write down", "ОтменитьДеньги": "Отменить|Bekor qiliş|Cancel", "НоваяСмена": "Новая смена|Yangi smena|New shift", "НапечататьЕще": "Напечатать ещё|Yana bosiş|Print again", "ПечататьИтоги": "Печать итогов|Çop etiş|Print the totals",
        **{f"Купюра{number}": f"{number}|{number}|{number}" for number in range(1, 5)}}
KEYS = {"Наличными": "F9", "Картой": "F10"}
cfg.put("CommonForm", "РабочееМестоКассира", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "РабочееМестоКассира", ""), form.whole([place, form.label("СостояниеМодуля", "СостояниеМодуля", "//" + NOLABEL), pages],
          [("КассовоеМесто", kind("Catalog.КассовыеМеста"), ""), ("ТекущаяСмена", kind("Document.КассоваяСмена"), ""), ("ЗакрытаяСмена", kind("Document.КассоваяСмена"), ""), ("ТекущаяГруппа", kind("Catalog.Номенклатура"), ""), ("ЧекВозврата", kind("Document.ЧекПокупателя"), ""), ("ПоследнийЧек", kind("Document.ЧекПокупателя"), ""), ("ЛистЧека", "<Type><v8:Type xmlns:mxl=\"http://v8.1c.ru/8.2/data/spreadsheet\">mxl:SpreadsheetDocument</v8:Type></Type>", ""), ("ДругойСчет", kind("Catalog.ДенежныеСчета"), ""), ("Покупатель", kind("Catalog.Контрагенты"), "")]
          + [(name, STRING, "") for name in ("БудетНачислено", "Поиск", "НомерЧека", "ЗаголовокДенег", "СостояниеСмены", "СостояниеМодуля")] + [(name, FIGURE, "") for name in ("НаНачало", "ПоУчету", "СкидкаЧека", "ОплатаБонусами", "Итого", "КОплате", "ПолученнаяСумма", "Сдача", "СуммаВозврата", "ДолжноБыть", "ПосчитаннаяСумма", "СуммаДенег", *(one for one, _ in FIGURES))]
          + [(name, kind("b"), "") for name in ("ПоказыватьЧек", "ПлатитьБонусами", "ИдетОплата", "ИдутДеньги", "ДеньгиВКассу", "БылаСмена")] + [("Группы", table_type(GROUPS), ""), ("Витрина", table_type(GOODS), ""), ("Чек", table_type(RECEIPT), ""), ("Проданные", table_type(SOLD), ""), ("Возвращаемое", table_type(BACK), ""), ("Итоги", table_type(RESULT), "")],
          [(name, called, f"<Shortcut>{KEYS[name]}</Shortcut>" if name in KEYS else "") for name, called in TILL.items()], {"OnCreateAtServer": "ПриСозданииНаСервере", "OnOpen": "ПриОткрытии", "ExternalEvent": "ВнешнееСобытие"}, "", words["РабочееМестоКассира"], False, reddened(("ИтогиЗначение", "Итоги.Плохо"))))

form = Form(cfg)
lines = [form.label(f"Товары{one}", f"Объект.Товары.{one}") for one in ("Номенклатура", "Количество", "Цена", "СуммаСкидки", "ПравилоСкидки", "СуммаБонусов", "СуммаНДС", "Всего")]
items = [form.group("ГруппаНомер", [form.input("Номер", "Объект.Number"), form.input("Дата", "Объект.Date"), form.input("Смена")]), form.group("ГруппаШапка", [form.input(one) for one in ("ВидЧека", "СпособОплаты", "Покупатель", "Основание")]),
         form.table("Товары", "Объект.Товары", lines, ONLY_LOOK), form.group("ГруппаИтоги", [form.label(one, f"Объект.{one}") for one in ("СуммаСкидки", "БонусыОплачено", "БонусыНачислено")]),
         form.group("ГруппаОплата", [form.label("СуммаНДС", "Объект.СуммаНДС"), form.label("СуммаДокумента", "Объект.СуммаДокумента", "//" + BOLD), form.input("Получено"), form.input("Ответственный")])]
cfg.write(cfg.form_file("Documents/ЧекПокупателя", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.ЧекПокупателя</v8:Type></Type>", MAIN)], (), {"OnCreateAtServer": "ПриСозданииНаСервере"}))
form = Form(cfg)
lines = [form.label(f"Товары{one}", f"Объект.Товары.{one}") for one in ("Номенклатура", "Количество", "СуммаНДС", "Всего", "СменаПродажи")]
items = [form.group("ГруппаНомер", [form.input("Номер", "Объект.Number"), form.input("Дата", "Объект.Date", title="Закрыта|Yopilgan vaqti|Closed"), form.input("НачалоСмены")]), form.group("ГруппаШапка", [form.input(one) for one in ("КассовоеМесто", "Склад", "Ответственный")]),
         form.group("ГруппаПродажи", [form.label(one, f"Объект.{one}", "//" + ROUND) for one in SHIFT_MONEY]), form.group("ГруппаКасса", [form.label(one, f"Объект.{one}", "//" + ROUND + BOLD * (one == "Расхождение")) for one in SHIFT_COUNT]),
         form.table("Товары", "Объект.Товары", lines, ONLY_LOOK), form.table("Деньги", "Объект.Деньги", [form.label(f"Деньги{one}", f"Объект.Деньги.{one}", title=called) for one, called in (("Время", "Время|Vaqti|Time"), ("ДругойСчет", "Откуда или куда|Qayerdan yoki qayerga|From or to"), ("Сумма", "Внесено или забрано|Solindi yoki olindi|Put in or taken out"))],
                                                                           ONLY_LOOK + f"<Title>{text('Деньги в кассу и из кассы|Kassaga va kassadan pul|Money in and out')}</Title><TitleLocation>Top</TitleLocation>"), form.group("ГруппаПодвал", [form.label("СуммаНДС", "Объект.СуммаНДС"), form.label("СуммаДокумента", "Объект.СуммаДокумента", "//" + BOLD), form.input("Комментарий")])]
cfg.write(cfg.form_file("Documents/КассоваяСмена", "ФормаДокумента", "Форма документа|Hujjat oynasi|Form of the document"),
          form.whole(items, [("Объект", "<Type><v8:Type>cfg:DocumentObject.КассоваяСмена</v8:Type></Type>", MAIN)], (), {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWrite": "ПослеЗаписи"}))

# the look of receipts, labels and documents: fields, the template and what is printed by it, side by side
form = Form(cfg)
FIELDS = (("Имя", "Имя|Ismi|Key", "s0"), ("Название", "Поле|Maydon|Field", "s0"), ("Значение", "Пример|Misol|Example", "s0"), ("ВСтроке", "В строке|Qatorda|In a row", "b"))
SAMPLES = {"ОбразецЧек": "Document.ЧекПокупателя", "ОбразецТовар": "Catalog.Номенклатура", "ОбразецСчет": "Document.ЗаказПокупателя", "ОбразецНакладная": "Document.РеализацияТоваров"}
SHEET = "<TitleLocation>None</TitleLocation><ShowGrid>{}</ShowGrid><ShowHeaders>false</ShowHeaders>"
TOOLS = {"Полужирный": "Жирный|Qalin|Bold", "Крупнее": "Крупнее|Katta|Bigger", "Влево": "Влево|Çapga|Left", "ПоЦентру": "По центру|Örtaga|Centre", "Вправо": "Вправо|Öngga|Right", "ЛинияСнизу": "Линия снизу|Pastki çiziq|Line below", "НаВсюШирину": "На всю ширину|Butun eniga|Whole width",
         "ДобавитьСтроку": "Добавить строку|Qator qöşiş|Add a row", "УдалитьСтроку": "Удалить строку|Qatorni öçiriş|Delete the row", "КакШтрихкод": "Штрихкод|Ştrix-kod|Barcode", "КакQRКод": "QR-код|QR kod|QR code"}
WORKS = {"Сохранить": "Сохранить|Saqlaş|Save", "ПробнаяПечать": "Пробная печать|Sinov bosişi|Trial print", "Отменить": "Отменить изменение|Ortga qaytariş|Undo", "ИсходныйВид": "Исходный вид|Dastlabki köriniş|The first look", "ЗагрузитьЛоготип": "Логотип|Logotip|Logo", "УбратьЛоготип": "Убрать логотип|Logotipni oliş|Remove the logo"}
what = form.group("ГруппаЧто", [form.input("Назначение", "Назначение", NARROW, "Что печатаем|Nimani bosamiz|What is printed", {"OnChange": "НазначениеПриИзменении"}), form.input("Бумага", "Бумага", NARROW + "<ListChoiceMode>true</ListChoiceMode>", "Бумага|Qoğoz|Paper", {"OnChange": "БумагаПриИзменении"}),
                                form.input("ШиринаЭтикетки", "ШиринаЭтикетки", "<Width>6</Width>" + NARROW, "Ширина, мм|Eni, mm|Width, mm", {"OnChange": "БумагаПриИзменении"}), form.input("ВысотаЭтикетки", "ВысотаЭтикетки", "<Width>6</Width>" + NARROW, "Высота, мм|Böyi, mm|Height, mm", {"OnChange": "БумагаПриИзменении"}),
                                *(form.input(name, name, NARROW, "Образец|Namuna|Sample", {"OnChange": "ОбразецПриИзменении"}) for name in SAMPLES)])
works = form.group("ГруппаДействия", [form.button("Сохранить", more="<DefaultButton>true</DefaultButton>")] + [form.button(name, more="<Representation>Picture</Representation>" if name == "Отменить" else "") for name in WORKS if name != "Сохранить"])
fields = form.group("ГруппаПоля", [form.table("Поля", "Поля", [form.label("ПоляНазвание", "Поля.Название"), form.label("ПоляЗначение", "Поля.Значение")], ONLY_LOOK + "<Width>30</Width>" + NARROW, {"Selection": "ПоляВыбор"}),
                                   form.note("ПояснениеПолей", "Дважды нажмите на поле, и оно встанет в ячейку.|Maydonni ikki marta bosing, u katakka tuşadi.|Press a field twice to put it into the cell.")], "Vertical", "Поля|Maydonlar|Fields", more="<Width>32</Width>" + NARROW)
tools = form.group("ГруппаЯчейка", [form.button(name, more="<Representation>Picture</Representation>") for name in TOOLS])
draft = form.group("ГруппаМакет", [form.label("Часть", "Часть", "//" + NOLABEL), form.input("Текст", "Текст", NOLABEL + f"<HorizontalStretch>true</HorizontalStretch><InputHint>{text('Текст ячейки|Katakdagi matn|Text of the cell')}</InputHint>", events={"OnChange": "ТекстПриИзменении"}), tools,
                                   form.item("SpreadSheetDocumentField", "Макет", "Макет", SHEET.format("true"), events={"OnActivate": "МакетПриАктивизации"})], "Vertical", "Макет|Maket|Template")
outcome = form.group("ГруппаРезультат", [form.label("Ошибка", "Ошибка", "//" + NOLABEL + BOLD), form.item("SpreadSheetDocumentField", "ЛистПробы", "ЛистПробы", SHEET.format("false"))], "Vertical", "Результат|Natija|Result")
cfg.put("CommonForm", "РедакторШаблонов", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "РедакторШаблонов", ""), form.whole([what, works, form.group("ГруппаТри", [fields, draft, outcome], "AlwaysHorizontal")],
          [("Назначение", kind("Enum.НазначенияПечати"), ""), ("Бумага", kind("Enum.ВидыБумаги"), ""), ("ШиринаЭтикетки", kind("n3"), ""), ("ВысотаЭтикетки", kind("n3"), "")] + [(name, kind(sort), "") for name, sort in SAMPLES.items()]
          + [(name, STRING, "") for name in ("Часть", "Текст", "Ошибка")] + [(name, "<Type><v8:Type xmlns:mxl=\"http://v8.1c.ru/8.2/data/spreadsheet\">mxl:SpreadsheetDocument</v8:Type></Type>", "") for name in ("Макет", "ЛистПробы")] + [("Поля", table_type(FIELDS), "")],
          [(name, called, "") for name, called in (WORKS | TOOLS).items()], {"OnCreateAtServer": "ПриСозданииНаСервере", "OnOpen": "ПриОткрытии", "BeforeClose": "ПередЗакрытием"}, "", words["РедакторШаблонов"], False))

# which parts of the program are in use
form = Form(cfg)
cfg.put("CommonForm", "Модули", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "Модули", ""), form.whole(
    [form.item("CheckBoxField", "ИспользоватьCRM", "ИспользоватьCRM", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "CRM: сделки, задачи, звонки|CRM: bitimlar, vazifalar, qönğiroqlar|CRM: deals, tasks, calls", {"OnChange": "МодульПриИзменении"}),
     form.item("CheckBoxField", "ИспользоватьПроизводство", "ИспользоватьПроизводство", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Производство: рецепты, выпуск, себестоимость|Işlab çiqariş: retsept, topşiriq, tannarx|Production: recipes, output, cost", {"OnChange": "МодульПриИзменении"}),
     form.item("CheckBoxField", "ИспользоватьМагазин", "ИспользоватьМагазин", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Магазин: касса, смены, чеки|Dökon: kassa, smena, çeklar|Shop: till, shifts, receipts", {"OnChange": "МодульПриИзменении"}),
     form.item("CheckBoxField", "ИспользоватьПланирование", "ИспользоватьПланирование", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Планирование: план продаж, бюджет|Reja: savdo rejasi, byudjet|Planning: sales plan, budget", {"OnChange": "МодульПриИзменении"}),
     form.item("CheckBoxField", "ИспользоватьБухгалтерию", "ИспользоватьБухгалтерию", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Бухгалтерия: проводки, ведомость, закрытие месяца|Buxgalteriya: yozuvlar, qaydnoma, oyni yopiş|Accounting: entries, trial balance, month closing", {"OnChange": "МодульПриИзменении"}),
     form.item("CheckBoxField", "ИспользоватьСчетаФактуры", "ИспользоватьСчетаФактуры", "<TitleLocation>Right</TitleLocation><CheckBoxType>Switcher</CheckBoxType>", "Налоги: электронные счета-фактуры, ИКПУ|Soliq: elektron hisob-faktura, MXIK|Taxes: electronic invoices, product codes", {"OnChange": "МодульПриИзменении"}),
     form.note("Пояснение", "Выключенный модуль исчезает из меню, его данные остаются.|Öçirilgan modul menyudan yöqoladi, ma'lumoti saqlanib turadi.|A module that is switched off leaves the menu, its data stays.")],
    [(name, kind("b"), "") for name in ("ИспользоватьCRM", "ИспользоватьМагазин", "ИспользоватьПроизводство", "ИспользоватьПланирование", "ИспользоватьБухгалтерию", "ИспользоватьСчетаФактуры")], (), {"OnCreateAtServer": "ПриСозданииНаСервере"}, "", "Модули|Modullar|Modules", False))
cfg.put("FunctionalOption", "ИспользоватьCRM", "<Location>Constant.ИспользоватьCRM</Location><PrivilegedGetMode>true</PrivilegedGetMode>"
        + "<Content>" + "".join(f"<xr:Object>{one}</xr:Object>" for one in ("Catalog.СтадииСделок", "Document.Сделка", "Document.Событие", "Report.ВоронкаПродаж", "CommonCommand.ДоскаСделок")) + "</Content>")
PRODUCTION_REPORTS = ("ВыпускПродукции", "ПотребностьВМатериалах")
cfg.put("FunctionalOption", "ИспользоватьПроизводство", "<Location>Constant.ИспользоватьПроизводство</Location><PrivilegedGetMode>true</PrivilegedGetMode><Content>"
        + "".join(f"<xr:Object>{one}</xr:Object>" for one in ("Catalog.Рецепты", "Document.Производство", *(f"Report.{one}" for one in PRODUCTION_REPORTS))) + "</Content>")
SHOP = ["CommonCommand.РабочееМестоКассира", "Document.КассоваяСмена", "Document.ЧекПокупателя", "Report.ПродажиМагазина", "Catalog.Скидки", "CommonCommand.БонусыПокупателя", "Catalog.ГруппыПокупателей", "Catalog.КассовыеМеста"]
cfg.put("FunctionalOption", "ИспользоватьМагазин", "<Location>Constant.ИспользоватьМагазин</Location><PrivilegedGetMode>true</PrivilegedGetMode><Content>" + "".join(f"<xr:Object>{one}</xr:Object>" for one in SHOP) + "</Content>")
PLANS, PLAN_REPORTS = ("ПланПродаж", "Бюджет"), ("ИсполнениеПлана", "ИсполнениеБюджета")
PLANNING = [f"Document.{one}" for one in PLANS] + [f"Report.{one}" for one in PLAN_REPORTS]
cfg.put("FunctionalOption", "ИспользоватьПланирование", "<Location>Constant.ИспользоватьПланирование</Location><PrivilegedGetMode>true</PrivilegedGetMode><Content>" + "".join(f"<xr:Object>{one}</xr:Object>" for one in PLANNING) + "</Content>")
ACCOUNTING_REPORTS = ("ОборотноСальдоваяВедомость", "СальдоПоАналитике", "ЖурналПроводок", "КарточкаСчета", "СверкаСУчетом")
cfg.put("FunctionalOption", "ИспользоватьБухгалтерию", "<Location>Constant.ИспользоватьБухгалтерию</Location><PrivilegedGetMode>true</PrivilegedGetMode><Content>"
        + "".join(f"<xr:Object>{one}</xr:Object>" for one in ("ChartOfAccounts.СчетаУчета", "AccountingRegister.Бухгалтерия", "InformationRegister.СчетаПроводок", *(f"Document.{one}" for one in LEDGER.split()),
                                                              *(f"Report.{one}" for one in ACCOUNTING_REPORTS), "CommonCommand.ПроводкиДокумента", "Catalog.СтатьиДоходовИРасходов.Attribute.СчетРасходов")) + "</Content>")
cfg.put("CommonCommand", "ПроводкиДокумента", "<Group>FormNavigationPanelGoTo</Group><Representation>Auto</Representation>" + kind(" ".join(f"Document.{one}" for one in KEPT)).replace("Type>", "CommandParameterType>", 1).replace("</Type>", "</CommandParameterType>")
        + "<ParameterUseMode>Single</ParameterUseMode><ModifiesData>false</ModifiesData>")
# accounting listens to the documents, they do not know about it
for name, event in (("ФормированиеПроводок", "Posting"), ("ОтменаПроводок", "UndoPosting")):
    cfg.put("EventSubscription", name, "<Source>" + "".join(f"<v8:Type>cfg:DocumentObject.{one}</v8:Type>" for one in KEPT if one not in LEDGER.split()) + f"</Source><Event>{event}</Event><Handler>CommonModule.ПроводкиДокументов.{name}</Handler>")
for name, group in (("ДоскаСделок", "NavigationPanelImportant"), ("Модули", "NavigationPanelImportant"), ("РабочееМестоКассира", "NavigationPanelImportant"), ("БонусыПокупателя", "NavigationPanelOrdinary"), ("РедакторШаблонов", "NavigationPanelImportant")):
    cfg.put("CommonCommand", name, f"<Group>{group}</Group><Representation>Auto</Representation><ModifiesData>false</ModifiesData>")

# ---- labels of many goods and many documents at once
def choice(values):
    """A row of buttons, one of them is pressed: value and words."""
    return "<RadioButtonType>Tumbler</RadioButtonType><ChoiceList>" + "".join(
        f'<xr:Item><xr:Presentation/><xr:CheckState>0</xr:CheckState><xr:Value xsi:type="FormChoiceListDesTimeValue"><Presentation>{text(called)}</Presentation><Value xsi:type="xs:string">{value}</Value></xr:Value></xr:Item>' for value, called in values) + "</ChoiceList>"
SPREAD = "<Type><v8:Type xmlns:mxl=\"http://v8.1c.ru/8.2/data/spreadsheet\">mxl:SpreadsheetDocument</v8:Type></Type>"
OWN_ROWS = "<Width>40</Width>" + NARROW
PAPERS = (("Принтер", "Принтер этикеток|Yorliq printeri|Label printer"), ("Лист", "A4, книжная|A4, tik|A4, portrait"), ("Альбом", "A4, альбомная|A4, yotiq|A4, landscape"))
def beside(name, top, rows, commands, attributes):
    """What is printed at the left, the paper at the right."""
    form = Form(cfg)
    table = top(form) + rows(form)
    shown = form.group("ГруппаЛист", [form.label("Пояснение", "Пояснение", "//" + NOLABEL), form.item("SpreadSheetDocumentField", "ЛистПробы", "ЛистПробы", SHEET.format("false"))], "Vertical")
    works = form.group("ГруппаДействия", [form.button(one, more="<DefaultButton>true</DefaultButton>" if one == "Напечатать" else "") for one in commands])
    cfg.put("CommonForm", name, "<FormType>Managed</FormType>")
    cfg.write(cfg.form_file("", name, ""), form.whole([works, form.group("ГруппаДве", [form.group("ГруппаЧто", table, "Vertical", more="<Width>42</Width>" + NARROW), shown], "AlwaysHorizontal")],
              [("Пояснение", STRING, ""), ("ЛистПробы", SPREAD, ""), *attributes], [(one, called, "") for one, called in commands.items()], {"OnCreateAtServer": "ПриСозданииНаСервере"}, "", words[name], False))
LABELS = (("Номенклатура", words["Номенклатура"], "Catalog.Номенклатура"), ("Количество", "Этикеток|Yorliqlar soni|Labels", "n5"))
beside("ПечатьЭтикеток", lambda form: [form.item("RadioButtonField", "Бумага", "Бумага", NOLABEL + choice(PAPERS), events={"OnChange": "БумагаПриИзменении"}), form.label("Предупреждение", "Предупреждение", "//" + NOLABEL)],
       lambda form: [form.table("Товары", "Товары", [form.input("ТоварыНоменклатура", "Товары.Номенклатура"), form.input("ТоварыКоличество", "Товары.Количество")], OWN_ROWS, {"OnChange": "ТоварыПриИзменении"})],
       {"Напечатать": "Печать|Bosiş|Print", "ИзменитьВид": "Изменить вид этикетки|Yorliq körinişini özgartiriş|Change the look"}, [("Бумага", STRING, ""), ("Предупреждение", STRING, ""), ("Товары", table_type(LABELS), "")])
PRINTED = (("Пометка", "Печатать|Bosilsin|Print", "b"), ("Документ", "Документ|Hujjat|Document", "Document.ЗаказПокупателя Document.РеализацияТоваров"), ("ЭтоАльбом", "Альбомная|Yotiq|Landscape", "b"))
beside("ПечатьСписком", lambda form: [], lambda form: [form.table("Документы", "Документы", [form.check("ДокументыПометка", "Документы.Пометка"), form.label("ДокументыДокумент", "Документы.Документ"), form.check("ДокументыЭтоАльбом", "Документы.ЭтоАльбом")],
       "<ChangeRowSet>false</ChangeRowSet><CommandBarLocation>None</CommandBarLocation>" + OWN_ROWS, {"OnChange": "ДокументыПриИзменении"})], {"Напечатать": "Напечатать все|Hammasini bosiş|Print all"}, [("Документы", table_type(PRINTED), "")])
for name, whose in (("ПечатьЭтикеток", "Catalog.Номенклатура Document.ПоступлениеТоваров"), ("ПечатьСписком", "Document.ЗаказПокупателя Document.РеализацияТоваров")):
    cfg.put("CommonCommand", name, "<Group>FormCommandBarImportant</Group><Representation>Auto</Representation><Picture><xr:Ref>StdPicture.Print</xr:Ref><xr:LoadTransparent>true</xr:LoadTransparent></Picture>" + kind(whose).replace("Type>", "CommandParameterType>", 1).replace("</Type>", "</CommandParameterType>")
            + "<ParameterUseMode>Multiple</ParameterUseMode><ModifiesData>false</ModifiesData>")

# ---- taxes: electronic invoices, tax codes of goods, the settings of an operator
def painted(*rules):
    """Cells of a list by a value: (the column, the field, the value, the color of the text)."""
    return ('<ConditionalAppearance xmlns:dcsset="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core">'
            + "".join(f'<dcsset:item><dcsset:selection><dcsset:item><dcsset:field>{column}</dcsset:field></dcsset:item></dcsset:selection><dcsset:filter><dcsset:item xsi:type="dcsset:FilterItemComparison">'
                      f'<dcsset:left xsi:type="dcscor:Field">{field}</dcsset:left><dcsset:comparisonType>Equal</dcsset:comparisonType><dcsset:right xsi:type="dcscor:DesignTimeValue">{value}</dcsset:right></dcsset:item></dcsset:filter>'
                      f'<dcsset:appearance><dcscor:item xsi:type="dcsset:SettingsParameterValue"><dcscor:parameter>ЦветТекста</dcscor:parameter>{color}</dcscor:item></dcsset:appearance></dcsset:item>' for column, field, value, color in rules) + "</ConditionalAppearance>")


GREEN = '<dcscor:value xsi:type="v8ui:Color">#1E8A4C</dcscor:value>'
STATES = {"ЕстьОшибки": RED, "Отклонен": RED, "ЖдетНас": WARNING, "ЖдетПодписи": WARNING, "Подтвержден": GREEN}
MAIN_BUTTON, LINKED = "<DefaultButton>true</DefaultButton>", f"//{NOLABEL}<Hiperlink>true</Hiperlink>"
SIDES = (("Исходящий", words["Исходящий"]), ("Входящий", words["Входящий"]))
form = Form(cfg)
columns = [("НомерСчета", "НомерСчета", 14), ("Дата", "ДатаОтгрузки", 15), ("Номер", "Number", 14), ("Контрагент", "Контрагент", 24), ("ИННКонтрагента", "ИННКонтрагента", 15), ("СуммаДокумента", "СуммаДокумента", 19), ("Состояние", "Состояние", 20), ("Пояснение", "Пояснение", 32)]
titles = {"Дата": "Дата|Sana|Date", "НомерСчета": "Номер|Raqami|Number", "ИННКонтрагента": "ИНН|STIR|Tax number", "СуммаДокумента": "Сумма с НДС|QQS bilan|With VAT"}
table = form.table("Список", "Список", [form.label(f"Список{one}", f"Список.{path}", f"//<Width>{wide}</Width>", titles.get(one)) for one, path, wide in columns])
source = ("<Type><v8:Type>cfg:DynamicList</v8:Type></Type><MainAttribute>true</MainAttribute>", '<Settings xsi:type="DynamicList"><ManualQuery>false</ManualQuery><DynamicDataRead>true</DynamicDataRead><MainTable>Document.СчетФактура</MainTable></Settings>')
switch = form.group("ГруппаВид", [form.item("RadioButtonField", "Направление", "Направление", NOLABEL + choice(SIDES), events={"OnChange": "НаправлениеПриИзменении"}), form.label("Новых", "Новых", "//" + NOLABEL + BOLD)])
commands = {"ПодписатьВыбранные": "Подписать и отправить|Imzolab yuboriş|Sign and send", "Обменяться": "Получить ответы|Javoblarni oliş|Get answers"}
cfg.write(cfg.form_file("Documents/СчетФактура", "ФормаСписка", "Форма списка|Röyxat oynasi|Form of the list"),
          form.whole([switch, table], [("Список", *source), ("Направление", STRING, ""), ("Новых", STRING, "")], [(one, called, "") for one, called in commands.items()],
                     {"OnCreateAtServer": "ПриСозданииНаСервере", "NotificationProcessing": "ОбработкаОповещения"}, form.button("ПодписатьВыбранные", bar=True, more=MAIN_BUTTON) + form.button("Обменяться", bar=True),
                     looks=painted(*((f"Список{column}", "Список.Состояние", f"Перечисление.СостоянияСчетов.{state}", color) for state, color in STATES.items() for column in ("Состояние", "Пояснение"))), without=("Create", "Copy")))

form, FAULTS = Form(cfg), range(1, 6)
line = "Объект.Товары.{}"
rows = [form.label("ТоварыНомерСтроки", line.format("LineNumber")), form.columns("ТоварыЧто", [form.label("ТоварыНаименование", line.format("Наименование"), "//<Width>26</Width>", "Товар|Tovar|Goods"), form.label("ТоварыИКПУ", line.format("ИКПУ"), "//<Width>26</Width>"), form.label("ТоварыНазваниеУпаковки", line.format("НазваниеУпаковки"), "//<Width>12</Width>")]),
        form.input("ТоварыНоменклатура", line.format("Номенклатура"), more="<Width>20</Width>", title="Наш товар|Bizdagi tovar|Our goods")] + [form.label(f"Товары{one}", line.format(one), f"//<Width>{wide}</Width>") for one, wide in (("Количество", 9), ("Цена", 16), ("Сумма", 18), ("ПроцентНДС", 9), ("СуммаНДС", 16), ("Всего", 18))]
faults = [form.group(f"Замечание{number}", [form.label(f"Текст{number}", f"Текст{number}", "//" + NOLABEL), form.label(f"Исправить{number}", f"Исправить{number}", LINKED, events={"Click": "ИсправитьНажатие"})]) for number in FAULTS]
items = [form.group("ГруппаНомер", [form.label("Номер", "Объект.Number"), form.label("НомерСчета", "Объект.НомерСчета", title="Номер у поставщика|Yetkazuvçidagi raqami|Number of the supplier"), form.label("ДатаОтгрузки", "Объект.ДатаОтгрузки", title="Дата|Sana|Date"), form.label("Состояние", "Объект.Состояние", "//" + NOLABEL + BOLD)]),
         form.label("Пояснение", "Объект.Пояснение", "//" + NOLABEL), form.group("Замечания", [*faults, form.label("Проверено", "Проверено", "//" + NOLABEL)], "Vertical", look="NormalSeparation"),
         form.group("ГруппаСтороны", [form.group("ГруппаКто", [form.label("Организация", "Объект.Организация"), form.label("Контрагент", "Объект.Контрагент", "//<Hiperlink>true</Hiperlink>"), form.label("ИННКонтрагента", "Объект.ИННКонтрагента")], "Vertical"),
                                      form.group("ГруппаПочему", [form.label("НомерДоговора", "Объект.НомерДоговора"), form.label("ДатаДоговора", "Объект.ДатаДоговора"), form.label("Основание", "Объект.Основание", "//<Hiperlink>true</Hiperlink>"), form.label("Поступление", "Объект.Поступление", "//<Hiperlink>true</Hiperlink>")], "Vertical")]),
         form.table("Товары", "Объект.Товары", rows, "<ChangeRowSet>false</ChangeRowSet><CommandBarLocation>None</CommandBarLocation>"),
         form.group("ГруппаМаркировка", [form.input("НовыйКод", "НовыйКод", title="Считайте код маркировки|Markirovka kodini skanerlang|Scan a code of marking", events={"OnChange": "НовыйКодПриИзменении"}),
                                         form.table("КодыМаркировки", "Объект.КодыМаркировки", [form.input("КодыМаркировкиНоменклатура", "Объект.КодыМаркировки.Номенклатура"), form.input("КодыМаркировкиКодМаркировки", "Объект.КодыМаркировки.КодМаркировки")], "<Height>4</Height>")], "Vertical", words["КодыМаркировки"], "NormalSeparation"),
         form.group("ГруппаИтоги", [form.label("БезНалога", "БезНалога", title="Без НДС|QQSsiz|Without VAT"), form.label("СуммаНДС", "Объект.СуммаНДС"), form.label("СуммаДокумента", "Объект.СуммаДокумента", "//" + BOLD, title="Итого|Jami|Total")]), form.input("Комментарий")]
commands = {"Подписать": "Подписать и отправить|Imzolab yuboriş|Sign and send", "Подтвердить": "Подтвердить|Tasdiqlaş|Confirm", "Отклонить": "Отклонить|Rad etiş|Reject", "СоздатьПоступление": "Создать поступление|Kirim hujjatini yaratiş|Make a purchase"}
put_form("СчетФактура", form, items, [(f"{one}{number}", STRING, "") for number in FAULTS for one in ("Текст", "Исправить")] + [("Проверено", STRING, ""), ("НовыйКод", kind("s200"), ""), ("БезНалога", FIGURE, ""), ("КудаИдти", "<Type><v8:Type>v8:ValueListType</v8:Type></Type>", "")], [(one, called, "") for one, called in commands.items()],
         {"OnCreateAtServer": "ПриСозданииНаСервере", "AfterWriteAtServer": "ПослеЗаписиНаСервере", "NotificationProcessing": "ОбработкаОповещения"}, "".join(form.button(one, bar=True, more=MAIN_BUTTON if one in ("Подписать", "Подтвердить") else "") for one in commands))

form = Form(cfg)
KEYS_OF = (("Владелец", "Владелец|Egasi|Owner", "s0"), ("Организация", "Организация|Taşkilot|Company", "s0"), ("ИНН", "ИНН|STIR|Tax number", "s0"), ("ДействуетДо", words["ДействуетДо"], "d"), ("Номер", "Номер|Raqami|Number", "n5"))
cfg.put("CommonForm", "ВыборКлючаПодписи", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "ВыборКлючаПодписи", ""), form.whole(
    [form.label("Пояснение", "Пояснение", "//" + NOLABEL), form.table("Ключи", "Ключи", [form.label(f"Ключи{one}", f"Ключи.{one}") for one, *_ in KEYS_OF if one != "Номер"], ONLY_LOOK, {"Selection": "КлючиВыбор"}),
     form.note("Пароль", "Пароль спросит программа E-IMZO. Registr его не видит и не хранит.|Parolni E-IMZO dasturi söraydi. Registr uni körmaydi va saqlamaydi.|The program E-IMZO asks for the password. Registr neither sees nor keeps it.")],
    [("Пояснение", STRING, ""), ("Ключи", table_type(KEYS_OF), "")], [("Подписать", "Подписать|Imzolaş|Sign", ""), ("НайтиКлючи", "Обновить|Yangilaş|Refresh", "")], {"OnOpen": "ПриОткрытии"},
    form.button("Подписать", bar=True, more=MAIN_BUTTON) + form.button("НайтиКлючи", bar=True), words["ВыборКлючаПодписи"], False))

form = Form(cfg)
CODES = (("Номенклатура", "Товар|Tovar|Goods", "Catalog.Номенклатура"), ("ИКПУ", words["ИКПУ"], "s17"), ("КодУпаковки", words["КодУпаковки"], "s20"), ("НазваниеУпаковки", words["НазваниеУпаковки"], "s100"), ("Маркируемый", "Маркировка|Markirovka|Marked", "b"), ("Изменен", "Изменён|Özgardi|Changed", "b"))
WHICH = (("БезКода", "Без кода|Kodsiz|Without a code"), ("Все", "Все товары|Hamma tovar|All goods"))
cfg.put("CommonForm", "КодыТоваров", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "КодыТоваров", ""), form.whole(
    [form.item("RadioButtonField", "Показать", "Показать", NOLABEL + choice(WHICH), events={"OnChange": "ПоказатьПриИзменении"}), form.label("Пояснение", "Пояснение", "//" + NOLABEL),
     form.table("Товары", "Товары", [form.label("ТоварыНоменклатура", "Товары.Номенклатура"), *(form.input(f"Товары{one}", f"Товары.{one}", events={"OnChange": "ТоварыПриИзменении"}) for one in ("ИКПУ", "КодУпаковки", "НазваниеУпаковки")), form.check("ТоварыМаркируемый", "Товары.Маркируемый", {"OnChange": "ТоварыПриИзменении"}, "<Width>14</Width>")],
                "<ChangeRowSet>false</ChangeRowSet><CommandBarLocation>None</CommandBarLocation>")],
    [("Показать", STRING, ""), ("Пояснение", STRING, ""), ("Товары", table_type(CODES), "")], [("Сохранить", "Сохранить|Saqlaş|Save", ""), ("НайтиКод", "Выбрать ИКПУ|MXIK tanlaş|Choose a code", "")],
    {"OnCreateAtServer": "ПриСозданииНаСервере", "BeforeClose": "ПередЗакрытием"}, form.button("Сохранить", bar=True, more=MAIN_BUTTON) + form.button("НайтиКод", bar=True), words["КодыТоваров"], False))

form = Form(cfg)
FOUND = (("ИКПУ", words["ИКПУ"], "s17"), ("Наименование", "Название|Nomi|Name", "s0"), ("КодУпаковки", words["КодУпаковки"], "s20"), ("НазваниеУпаковки", words["НазваниеУпаковки"], "s100"))
cfg.put("CommonForm", "ПоискИКПУ", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "ПоискИКПУ", ""), form.whole(
    [form.input("Поиск", "Поиск", title="Название или код|Nomi yoki kodi|Name or code", events={"OnChange": "ПоискПриИзменении"}), form.label("Пояснение", "Пояснение", "//" + NOLABEL), form.table("Коды", "Коды", [form.label(f"Коды{one}", f"Коды.{one}") for one, *_ in FOUND], ONLY_LOOK, {"Selection": "КодыВыбор"})],
    [("Поиск", STRING, ""), ("Пояснение", STRING, ""), ("Коды", table_type(FOUND), "")], [("Выбрать", "Выбрать|Tanlaş|Choose", "")], {"OnCreateAtServer": "ПриСозданииНаСервере", "OnOpen": "ПриОткрытии"}, form.button("Выбрать", bar=True, more=MAIN_BUTTON), words["ПоискИКПУ"], False))

form = Form(cfg)
KEPT_SETTINGS = ("ОператорЭДО", "АдресОператора", "КлючПартнераЭДО", "КлючиДоступаЭИмзо")
saved = {"OnChange": "НастройкаПриИзменении"}
cfg.put("CommonForm", "НастройкиНалогов", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "НастройкиНалогов", ""), form.whole(
    [form.group("ГруппаКомпания", [form.input("Организация", "Организация", title=words["Организация"], events={"OnChange": "ОрганизацияПриИзменении"}), form.input("Режим", "Режим", title=words["РежимНалогообложения"], events={"OnChange": "РежимПриИзменении"}), form.label("ПояснениеРежима", "ПояснениеРежима", "//" + NOLABEL), form.label("Ставки", "Ставки", LINKED, events={"Click": "СтавкиНажатие"})], "Vertical", "Как компания платит НДС|Kompaniya QQSni qanday tölaydi|How the company pays VAT", "NormalSeparation"),
     form.group("ГруппаОператор", [form.input("ОператорЭДО", "ОператорЭДО", title=words["ОператорЭДО"], events=saved), form.input("АдресОператора", "АдресОператора", title=words["АдресОператора"], events=saved), form.input("КлючПартнераЭДО", "КлючПартнераЭДО", "<PasswordMode>true</PasswordMode>", words["КлючПартнераЭДО"], saved), form.group("ГруппаСеанс", [form.label("Сеанс", "Сеанс", "//" + NOLABEL), form.button("Войти")]),
                                   form.note("Предупреждение", "Подключение ещё не проверено на настоящем операторе. Сначала попробуйте на его тестовом адресе.|Ulaniş hali haqiqiy operatorda sinalmagan. Avval uning sinov manzilida tekşiring.|The link has not been tried with a real operator yet. Try the test address of the operator first.")], "Vertical", "Оператор электронных документов|Elektron hujjat operatori|Operator of electronic documents", "NormalSeparation"),
     form.group("ГруппаПодпись", [form.group("ГруппаЭИмзо", [form.label("СостояниеЭИмзо", "СостояниеЭИмзо", "//" + NOLABEL), form.button("ПроверитьЭИмзо")]), form.input("КлючиДоступаЭИмзо", "КлючиДоступаЭИмзо", "<PasswordMode>true</PasswordMode>", words["КлючиДоступаЭИмзо"], saved)], "Vertical", "Подпись E-IMZO|E-IMZO imzosi|Signature of E-IMZO", "NormalSeparation")],
    [("Организация", kind("Catalog.Организации"), ""), ("Режим", kind("Enum.РежимыНалогообложения"), ""), ("ПояснениеРежима", STRING, ""), ("Ставки", STRING, ""), ("Сеанс", STRING, ""), ("СостояниеЭИмзо", STRING, ""), *((one, kind(CONSTANTS[one]), "") for one in KEPT_SETTINGS)],
    [("Войти", "Войти к оператору|Operatorga kiriş|Sign in", ""), ("ПроверитьЭИмзо", "Проверить|Tekşiriş|Check", "")], {"OnCreateAtServer": "ПриСозданииНаСервере", "NotificationProcessing": "ОбработкаОповещения"}, "", words["НастройкиНалогов"], False))

TAXES = ["Document.СчетФактура", "CommonCommand.КодыТоваров", "CommonCommand.НастройкиНалогов"]
cfg.put("FunctionalOption", "ИспользоватьСчетаФактуры", "<Location>Constant.ИспользоватьСчетаФактуры</Location><PrivilegedGetMode>true</PrivilegedGetMode><Content>" + "".join(f"<xr:Object>{one}</xr:Object>" for one in TAXES) + "</Content>")
for name in ("КодыТоваров", "НастройкиНалогов"):
    cfg.put("CommonCommand", name, "<Group>NavigationPanelImportant</Group><Representation>Auto</Representation><ModifiesData>false</ModifiesData>")
for name, event in (("СозданиеСчетаФактуры", "Posting"), ("ОтменаСчетаФактуры", "UndoPosting")):
    cfg.put("EventSubscription", name, f"<Source><v8:Type>cfg:DocumentObject.РеализацияТоваров</v8:Type></Source><Event>{event}</Event><Handler>CommonModule.СчетаФактуры.{name}</Handler>")
# every three minutes: an operator asks not to come more often than once a minute
cfg.put("ScheduledJob", "ОбменСчетамиФактурами", "<MethodName>CommonModule.ОбменСчетамиФактурами.ПоРасписанию</MethodName><Description/><Key/><Use>true</Use><Predefined>true</Predefined><RestartCountOnFailure>0</RestartCountOnFailure><RestartIntervalOnFailure>0</RestartIntervalOnFailure>")
cfg.write("ScheduledJobs/ОбменСчетамиФактурами/Ext/Schedule.xml", '<?xml version="1.0" encoding="UTF-8"?>\n<JobSchedule xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:ent="http://v8.1c.ru/8.1/data/enterprise" version="2.18">\n'
          '\t<Schedule BeginDate="0001-01-01" EndDate="0001-01-01" BeginTime="00:00:00" EndTime="00:00:00" CompletionTime="00:00:00" CompletionInterval="0" RepeatPeriodInDay="180" RepeatPause="0" WeekDayInMonth="0" DayInMonth="0" WeeksPeriod="1" DaysRepeatPeriod="1">\n'
          "\t\t<ent:WeekDays>1 2 3 4 5 6 7</ent:WeekDays>\n\t\t<ent:Months>1 2 3 4 5 6 7 8 9 10 11 12</ent:Months>\n\t</Schedule>\n</JobSchedule>\n")

# ---- the first page
form = Form(cfg)
CARDS = {"Выручка": "Продажи за месяц, без НДС|Bu oygi savdo, QQSsiz|Sales of the month, no VAT", "Прибыль": "Прибыль за месяц|Bu oygi foyda|Profit of the month",
         "ДолгПокупателей": "Долг покупателей|Mijozlar qarzi|Owed by customers", "Деньги": "Деньги на счетах и в кассе|Hisob va kassadagi pul|Money at hand"}
cards = form.group("Карточки", [form.group(f"Карточка{name}", [form.label(name, name, f"//<TitleLocation>None</TitleLocation>{ROUND}<Hiperlink>true</Hiperlink>{BIG}", events={"Click": "КарточкаНажатие"})], "Vertical", title, "NormalSeparation")
                                for name, title in CARDS.items()], "AlwaysHorizontal")
table = form.table("Дела", "Дела", [form.label("ДелаДело", "Дела.Дело", title="Что сделать|Nima qiliş kerak|What to do"), form.label("ДелаСумма", "Дела.Сумма", NOZERO), form.label("ДелаСрок", "Дела.Срок", title="Срок|Muddat|Due")],
                   f"<ReadOnly>true</ReadOnly><ChangeRowSet>false</ChangeRowSet><CommandBarLocation>None</CommandBarLocation><Title>{text('Дела на сегодня|Bugungi işlar|To do today')}</Title><TitleLocation>Top</TitleLocation>", {"Selection": "ДелаВыбор"})
value_table = '<Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns>' + "".join(
    f'<Column name="{name}" id="{number}"><Title>{text(title)}</Title>{kind(spec)}</Column>' for number, (name, title, spec) in enumerate(
        (("Дело", "Дело|Iş|Task", "s0"), ("Сумма", "Сумма|Summa|Amount", SUM), ("Срок", "Срок|Muddat|Due", "d"), ("Ссылка", "Ссылка|Havola|Reference", "Document.ЗаказПокупателя Document.Сделка Document.Событие")), 1)) + "</Columns>"
cfg.put("CommonForm", "ГлавнаяСтраница", "<FormType>Managed</FormType>")
cfg.write(cfg.form_file("", "ГлавнаяСтраница", ""), form.whole([cards, table], [(name, FIGURE, "") for name in CARDS] + [("Дела", value_table, "")], (),
          {"OnCreateAtServer": "ПриСозданииНаСервере", "OnOpen": "ПриОткрытии", "NotificationProcessing": "ОбработкаОповещения"}, "", "Главная|Boş sahifa|Home", False))
cfg.write("Ext/HomePageWorkArea.xml", '<?xml version="1.0" encoding="UTF-8"?>\n<HomePageWorkArea xmlns="http://v8.1c.ru/8.3/xcf/extrnprops" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" '
          'xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">\n\t<WorkingAreaTemplate>OneColumn</WorkingAreaTemplate>\n'
          "\t<Column>\n\t\t<Item><Form>CommonForm.ГлавнаяСтраница</Form><Height>30</Height><Visibility><xr:Common>true</xr:Common></Visibility></Item>\n\t</Column>\n</HomePageWorkArea>\n")

# ---- common modules
for name, where in {"РасчетСумм": "<ClientManagedApplication>true</ClientManagedApplication><Server>true</Server>", "ЗначенияПоУмолчанию": "<Server>true</Server><ServerCall>true</ServerCall>",
                    "Цены": "<Server>true</Server><ServerCall>true</ServerCall>", "Запасы": "<Server>true</Server>", "Возвраты": "<Server>true</Server>", "РасчетыСКонтрагентами": "<Server>true</Server>", "Заказы": "<Server>true</Server>", "Сделки": "<Server>true</Server>", "РасчетПроизводства": "<Server>true</Server>", "РасчетЗарплаты": "<Server>true</Server>", "РасчетПлана": "<Server>true</Server>", "РозничныеПродажи": "<Server>true</Server>", "СкидкиИБонусы": "<Server>true</Server>", "ПроводкиДокументов": "<Server>true</Server>",
                    "ПечатьДокументов": "<Server>true</Server><ServerCall>true</ServerCall>", "ПечатьПоШаблону": "<Server>true</Server><ServerCall>true</ServerCall>", "ШаблоныПечатиСервер": "<Server>true</Server><ServerCall>true</ServerCall>",
                    "ПечатьВместе": "<Server>true</Server><ServerCall>true</ServerCall>", "ПечатьНаПринтере": "<ClientManagedApplication>true</ClientManagedApplication>", "ФискальныеЧеки": "<Server>true</Server><ServerCall>true</ServerCall>",
                    "ФискальныйМодуль": "<ClientManagedApplication>true</ClientManagedApplication><Server>true</Server>", "ПервыйЗапуск": "<Server>true</Server><ServerCall>true</ServerCall>",
                    "СчетаФактуры": "<Server>true</Server><ServerCall>true</ServerCall>", "ОбменСчетамиФактурами": "<Server>true</Server><ServerCall>true</ServerCall>", "ОператорСчетовDidox": "<Server>true</Server>", "ПодписьСчетов": "<ClientManagedApplication>true</ClientManagedApplication>"}.items():
    cfg.put("CommonModule", name, where)

# ---- the printed sheet: a heading, a row, totals
words["ПечатныйДокумент"] = "Печатный документ|Çop hujjati|Printed document"
cfg.put("CommonTemplate", "ПечатныйДокумент", "<TemplateType>SpreadsheetDocument</TemplateType>")
cfg.write("CommonTemplates/ПечатныйДокумент/Ext/Template.xml", printed_sheet())
for name, sheet in (("ШаблонЧека", receipt_sheet), ("ШаблонЭтикетки", label_sheet)):
    cfg.put("CommonTemplate", name, "<TemplateType>SpreadsheetDocument</TemplateType>")
    cfg.write(f"CommonTemplates/{name}/Ext/Template.xml", sheet())

# ---- reports
def field(name, format="", summed=False):
    return name, words[name], format, summed


REPORTS = {
    "ОстаткиТоваров": dict(period=False, filters=["Склад", "Номенклатура"], fields=[field("Склад"), field("Номенклатура"), ("Остаток", "Остаток|Qoldiq|In stock", "", True), ("Резерв", "В резерве|Zaxirada|Reserved", "", True),
                                                                                  ("Стоимость", words["Стоимость"], MONEY, True)],
                           calculated=[("Свободно", "Остаток - Резерв", "Свободно|Boş|Free", "")], query="""
ВЫБРАТЬ
	ТоварыОстатки.Склад КАК Склад,
	ТоварыОстатки.Номенклатура КАК Номенклатура,
	ТоварыОстатки.КоличествоОстаток КАК Остаток,
	ЕСТЬNULL(РезервыОстатки.КоличествоОстаток, 0) КАК Резерв,
	ТоварыОстатки.СтоимостьОстаток КАК Стоимость
ИЗ
	(ВЫБРАТЬ
		ТоварыНаСкладах.Склад КАК Склад,
		ТоварыНаСкладах.Номенклатура КАК Номенклатура,
		СУММА(ТоварыНаСкладах.КоличествоОстаток) КАК КоличествоОстаток,
		СУММА(ТоварыНаСкладах.СтоимостьОстаток) КАК СтоимостьОстаток
	ИЗ
		РегистрНакопления.ТоварыНаСкладах.Остатки КАК ТоварыНаСкладах
	СГРУППИРОВАТЬ ПО
		ТоварыНаСкладах.Склад,
		ТоварыНаСкладах.Номенклатура) КАК ТоварыОстатки
		ЛЕВОЕ ВНЕШНЕЕ СОЕДИНЕНИЕ (ВЫБРАТЬ
			РезервыТоваров.Склад КАК Склад,
			РезервыТоваров.Номенклатура КАК Номенклатура,
			СУММА(РезервыТоваров.КоличествоОстаток) КАК КоличествоОстаток
		ИЗ
			РегистрНакопления.РезервыТоваров.Остатки КАК РезервыТоваров
		СГРУППИРОВАТЬ ПО
			РезервыТоваров.Склад,
			РезервыТоваров.Номенклатура) КАК РезервыОстатки
		ПО ТоварыОстатки.Склад = РезервыОстатки.Склад
			И ТоварыОстатки.Номенклатура = РезервыОстатки.Номенклатура
""", variants=[("ПоСкладам", "По складам|Omborlar böyiça|By warehouses", ["Склад", "Номенклатура", "Остаток", "Резерв", "Свободно", "Стоимость"], ["Склад", "Номенклатура"], "Номенклатура"),
               ("ПоТоварам", "По товарам|Tovarlar böyiça|By goods", ["Номенклатура", "Склад", "Остаток", "Резерв", "Свободно", "Стоимость"], ["Номенклатура", "Склад"], "Номенклатура")]),
    "ПродажиИПрибыль": dict(filters=["Номенклатура", "Контрагент", "Ответственный"], fields=[("Месяц", "Месяц|Oy|Month", "ДФ='MMMM yyyy'", False), field("Номенклатура"), field("Контрагент"), field("Ответственный"),
                            ("Количество", words["Количество"], "", True), ("Выручка", "Выручка, без НДС|Savdo, QQSsiz|Sales, no VAT", MONEY, True), ("Себестоимость", words["Себестоимость"], MONEY, True)],
                            calculated=[("Прибыль", "Выручка - Себестоимость", "Прибыль|Foyda|Profit", MONEY)], query="""
ВЫБРАТЬ
	ПродажиОбороты.Период КАК Месяц,
	ПродажиОбороты.Номенклатура КАК Номенклатура,
	ПродажиОбороты.Контрагент КАК Контрагент,
	ПродажиОбороты.Ответственный КАК Ответственный,
	ПродажиОбороты.КоличествоОборот КАК Количество,
	ПродажиОбороты.СуммаОборот КАК Выручка,
	ПродажиОбороты.СебестоимостьОборот КАК Себестоимость
ИЗ
	РегистрНакопления.Продажи.Обороты(&НачалоПериода, &КонецПериода, Месяц) КАК ПродажиОбороты
""", variants=[("По" + name, title, [side, "Количество", "Выручка", "Себестоимость", "Прибыль"], [side], order) for name, title, side, order in (
        ("Товарам", "По товарам|Tovarlar böyiça|By goods", "Номенклатура", "Прибыль Desc"), ("Покупателям", "По покупателям|Xaridorlar böyiça|By customers", "Контрагент", "Прибыль Desc"),
        ("Сотрудникам", "По сотрудникам|Xodimlar böyiça|By employees", "Ответственный", "Прибыль Desc"), ("Месяцам", "По месяцам|Oylar böyiça|By months", "Месяц", "Месяц"))]),
    "ПрибыльКомпании": dict(filters=["Организация"], fields=[field("Организация"), ("Раздел", "Раздел|Bölim|Section", "", False), field("Статья"), ("Сумма", words["Сумма"], MONEY, True)], query="""
ВЫБРАТЬ
	ПродажиОбороты.Организация КАК Организация,
	ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.Выручка) КАК Раздел,
	ЗНАЧЕНИЕ(Справочник.СтатьиДоходовИРасходов.ПустаяСсылка) КАК Статья,
	ПродажиОбороты.СуммаОборот КАК Сумма
ИЗ
	РегистрНакопления.Продажи.Обороты(&НачалоПериода, &КонецПериода) КАК ПродажиОбороты

ОБЪЕДИНИТЬ ВСЕ

ВЫБРАТЬ
	ПродажиОбороты.Организация,
	ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.СебестоимостьПродаж),
	ЗНАЧЕНИЕ(Справочник.СтатьиДоходовИРасходов.ПустаяСсылка),
	-ПродажиОбороты.СебестоимостьОборот
ИЗ
	РегистрНакопления.Продажи.Обороты(&НачалоПериода, &КонецПериода) КАК ПродажиОбороты

ОБЪЕДИНИТЬ ВСЕ

ВЫБРАТЬ
	ПрочиеОбороты.Организация,
	ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.ПрочиеДоходы),
	ПрочиеОбороты.Статья,
	ПрочиеОбороты.ДоходОборот
ИЗ
	РегистрНакопления.ПрочиеДоходыИРасходы.Обороты(&НачалоПериода, &КонецПериода) КАК ПрочиеОбороты
ГДЕ
	ПрочиеОбороты.ДоходОборот <> 0

ОБЪЕДИНИТЬ ВСЕ

ВЫБРАТЬ
	ПрочиеОбороты.Организация,
	ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.ПрочиеРасходы),
	ПрочиеОбороты.Статья,
	-ПрочиеОбороты.РасходОборот
ИЗ
	РегистрНакопления.ПрочиеДоходыИРасходы.Обороты(&НачалоПериода, &КонецПериода) КАК ПрочиеОбороты
ГДЕ
	ПрочиеОбороты.РасходОборот <> 0
""", variants=[("Основной", "Прибыль|Foyda|Profit", ["Раздел", "Статья", "Сумма"], ["Раздел", "Статья"], "Раздел")]),
    "Долги": dict(filters=["Контрагент", "ВидРасчетов"], fields=[field("ВидРасчетов"), field("Контрагент"), ("НаНачало", "Долг на начало|Davr boşidagi qarz|Debt at the start", MONEY, True), ("Увеличение", "Увеличение|Köpaydi|Increase", MONEY, True),
                                                               ("Уменьшение", "Уменьшение|Kamaydi|Decrease", MONEY, True), ("НаКонец", "Долг на конец|Davr oxiridagi qarz|Debt at the end", MONEY, True)], query="""
ВЫБРАТЬ
	РасчетыОстаткиИОбороты.ВидРасчетов КАК ВидРасчетов,
	РасчетыОстаткиИОбороты.Контрагент КАК Контрагент,
	РасчетыОстаткиИОбороты.СуммаНачальныйОстаток КАК НаНачало,
	РасчетыОстаткиИОбороты.СуммаПриход КАК Увеличение,
	РасчетыОстаткиИОбороты.СуммаРасход КАК Уменьшение,
	РасчетыОстаткиИОбороты.СуммаКонечныйОстаток КАК НаКонец
ИЗ
	РегистрНакопления.Взаиморасчеты.ОстаткиИОбороты(&НачалоПериода, &КонецПериода) КАК РасчетыОстаткиИОбороты
""", variants=[("Основной", "Долги|Qarzlar|Debts", ["ВидРасчетов", "Контрагент", "НаНачало", "Увеличение", "Уменьшение", "НаКонец"], ["ВидРасчетов", "Контрагент"], "НаКонец Desc")]),
    "ДвижениеДенег": dict(filters=["ДенежныйСчет"], fields=[field("ДенежныйСчет"), ("НаНачало", "На начало|Davr boşida|At the start", MONEY, True), ("Пришло", "Пришло|Kirdi|In", MONEY, True), ("Ушло", "Ушло|Çiqdi|Out", MONEY, True),
                                                           ("НаКонец", "На конец|Davr oxirida|At the end", MONEY, True)], query="""
ВЫБРАТЬ
	ДеньгиОстаткиИОбороты.ДенежныйСчет КАК ДенежныйСчет,
	ДеньгиОстаткиИОбороты.СуммаНачальныйОстаток КАК НаНачало,
	ДеньгиОстаткиИОбороты.СуммаПриход КАК Пришло,
	ДеньгиОстаткиИОбороты.СуммаРасход КАК Ушло,
	ДеньгиОстаткиИОбороты.СуммаКонечныйОстаток КАК НаКонец
ИЗ
	РегистрНакопления.ДеньгиНаСчетах.ОстаткиИОбороты(&НачалоПериода, &КонецПериода) КАК ДеньгиОстаткиИОбороты
""", variants=[("Основной", "Движение денег|Pul harakati|Money flow", ["ДенежныйСчет", "НаНачало", "Пришло", "Ушло", "НаКонец"], ["ДенежныйСчет"], "ДенежныйСчет")]),
    "ЗаказыКВыполнению": dict(period=False, filters=["Контрагент", "Номенклатура"], fields=[field("Заказ"), field("Контрагент"), ("ДатаОтгрузки", words["ДатаОтгрузки"], "ДЛФ=D", False), field("Номенклатура"),
                                                                                         ("Отгрузить", "Осталось отгрузить|Jönatilmagani|To ship", "", True), ("Резерв", "В резерве|Zaxirada|Reserved", "", True)],
                              calculated=[("НеХватает", "Отгрузить - Резерв", "Не хватает|Yetişmaydi|Missing", "")], query="""
ВЫБРАТЬ
	ЗаказыОстатки.Заказ КАК Заказ,
	ЗаказыОстатки.Заказ.Контрагент КАК Контрагент,
	ЗаказыОстатки.Заказ.ДатаОтгрузки КАК ДатаОтгрузки,
	ЗаказыОстатки.Номенклатура КАК Номенклатура,
	ЗаказыОстатки.КоличествоОстаток КАК Отгрузить,
	ЕСТЬNULL(РезервыОстатки.КоличествоОстаток, 0) КАК Резерв
ИЗ
	РегистрНакопления.ЗаказыПокупателей.Остатки КАК ЗаказыОстатки
		ЛЕВОЕ ВНЕШНЕЕ СОЕДИНЕНИЕ РегистрНакопления.РезервыТоваров.Остатки КАК РезервыОстатки
		ПО ЗаказыОстатки.Заказ = РезервыОстатки.Заказ
			И ЗаказыОстатки.Номенклатура = РезервыОстатки.Номенклатура
ГДЕ
	ЗаказыОстатки.КоличествоОстаток > 0
""", variants=[("ПоЗаказам", "По заказам|Buyurtmalar böyiça|By orders", ["Заказ", "ДатаОтгрузки", "Номенклатура", "Отгрузить", "Резерв", "НеХватает"], ["Заказ", "Номенклатура"], "ДатаОтгрузки"),
               ("ПоТоварам", "По товарам|Tovarlar böyiça|By goods", ["Номенклатура", "Заказ", "Отгрузить", "Резерв", "НеХватает"], ["Номенклатура", "Заказ"], "Номенклатура")]),
    "ВоронкаПродаж": dict(orders={"Стадия": "Стадия.Порядок"}, filters=["Ответственный", "Источник"], fields=[field("Стадия"), field("Источник"), field("Ответственный"), field("Контрагент"), ("Сделок", "Сделок|Bitimlar soni|Deals", "ЧДЦ=0", True),
                                                                      ("Сумма", words["Сумма"], MONEY, True)], query="""
ВЫБРАТЬ
	Сделка.Стадия КАК Стадия,
	Сделка.Источник КАК Источник,
	Сделка.Ответственный КАК Ответственный,
	Сделка.Контрагент КАК Контрагент,
	1 КАК Сделок,
	Сделка.СуммаДокумента КАК Сумма
ИЗ
	Документ.Сделка КАК Сделка
ГДЕ
	Сделка.Дата МЕЖДУ &НачалоПериода И &КонецПериода
	И НЕ Сделка.ПометкаУдаления
""", variants=[("ПоСтадиям", "По стадиям|Bosqiçlar böyiça|By stages", ["Стадия", "Сделок", "Сумма"], ["Стадия"], "Стадия"),
               ("ПоИсточникам", "По источникам|Manbalar böyiça|By sources", ["Источник", "Стадия", "Сделок", "Сумма"], ["Источник", "Стадия"], "Сумма Desc"),
               ("ПоСотрудникам", "По сотрудникам|Xodimlar böyiça|By employees", ["Ответственный", "Стадия", "Сделок", "Сумма"], ["Ответственный", "Стадия"], "Сумма Desc")]),
}
REPORTS["ПродажиМагазина"] = dict(filters=["КассовоеМесто", "Кассир", "Номенклатура"], fields=[("День", "День|Kun|Day", "ДЛФ=D", False), field("Смена"), field("КассовоеМесто"), field("Кассир"), field("Номенклатура"), field("СпособОплаты"),
        ("Количество", words["Количество"], "", True), ("Продано", "Продано|Sotildi|Sold", MONEY, True), ("Возвращено", "Возвращено|Qaytarildi|Returned", MONEY, True), ("Скидка", "Скидки и бонусы|Çegirma va bonus|Discounts and bonuses", MONEY, True)], calculated=[("Выручка", "Продано - Возвращено", "Выручка с НДС|Tuşum, QQS bilan|Takings, VAT included", MONEY)], query="""
ВЫБРАТЬ
	НАЧАЛОПЕРИОДА(Чеки.Ссылка.Дата, ДЕНЬ) КАК День,
	Чеки.Ссылка.Смена КАК Смена,
	Чеки.Ссылка.Смена.КассовоеМесто КАК КассовоеМесто,
	Чеки.Ссылка.Ответственный КАК Кассир,
	Чеки.Номенклатура КАК Номенклатура,
	Чеки.Ссылка.СпособОплаты КАК СпособОплаты,
	ВЫБОР КОГДА Чеки.Ссылка.ВидЧека = ЗНАЧЕНИЕ(Перечисление.ВидыЧеков.ЧекВозврата) ТОГДА -Чеки.Количество ИНАЧЕ Чеки.Количество КОНЕЦ КАК Количество,
	ВЫБОР КОГДА Чеки.Ссылка.ВидЧека = ЗНАЧЕНИЕ(Перечисление.ВидыЧеков.ЧекВозврата) ТОГДА 0 ИНАЧЕ Чеки.Всего КОНЕЦ КАК Продано,
	ВЫБОР КОГДА Чеки.Ссылка.ВидЧека = ЗНАЧЕНИЕ(Перечисление.ВидыЧеков.ЧекВозврата) ТОГДА Чеки.Всего ИНАЧЕ 0 КОНЕЦ КАК Возвращено,
	ВЫБОР КОГДА Чеки.Ссылка.ВидЧека = ЗНАЧЕНИЕ(Перечисление.ВидыЧеков.ЧекВозврата) ТОГДА -1 ИНАЧЕ 1 КОНЕЦ * (Чеки.СуммаСкидки + Чеки.СуммаБонусов) КАК Скидка
ИЗ
	Документ.ЧекПокупателя.Товары КАК Чеки
ГДЕ
	Чеки.Ссылка.Дата МЕЖДУ &НачалоПериода И &КонецПериода
	И НЕ Чеки.Ссылка.ПометкаУдаления
""", variants=[("ПоДням", "По дням|Kunlar böyiça|By days", ["День", "СпособОплаты", "Продано", "Возвращено", "Выручка", "Скидка"], ["День", "СпособОплаты"], "День"),
               ("ПоТоварам", "По товарам|Tovarlar böyiça|By goods", ["Номенклатура", "Количество", "Продано", "Возвращено", "Выручка", "Скидка"], ["Номенклатура"], "Выручка Desc"),
               ("ПоКассирам", "По кассирам|Kassirlar böyiça|By cashiers", ["Кассир", "КассовоеМесто", "Продано", "Возвращено", "Выручка", "Скидка"], ["Кассир", "КассовоеМесто"], "Кассир")])
REPORTS["ВыпускПродукции"] = dict(filters=["Изделие", "Склад"], fields=[("Дата", "Дата|Sana|Date", "ДЛФ=D", False), ("Документ", "Документ|Hujjat|Document", "", False), field("Изделие"), field("Склад"), ("Сотрудник", "Исполнитель|Bajaruvçi|Worker", "", False),
        ("Выпущено", "Выпущено|Çiqarildi|Made", "", True), ("Стоимость", "Себестоимость|Tannarxi|Cost", MONEY, True), ("Единица", "В среднем за одну|Örtaça bittasi|Average for one", MONEY, False)],
    totals={"Единица": "ВЫБОР КОГДА Сумма(Выпущено) = 0 ТОГДА 0 ИНАЧЕ Сумма(Стоимость) / Сумма(Выпущено) КОНЕЦ"}, query="""
ВЫБРАТЬ
	Товары.Период КАК Дата,
	Товары.Регистратор КАК Документ,
	Товары.Номенклатура КАК Изделие,
	Товары.Склад КАК Склад,
	ВЫРАЗИТЬ(Товары.Регистратор КАК Документ.Производство).Исполнитель КАК Сотрудник,
	Товары.Количество КАК Выпущено,
	Товары.Стоимость КАК Стоимость,
	ВЫБОР КОГДА Товары.Количество = 0 ТОГДА 0 ИНАЧЕ Товары.Стоимость / Товары.Количество КОНЕЦ КАК Единица
ИЗ
	РегистрНакопления.ТоварыНаСкладах КАК Товары
ГДЕ
	Товары.Период МЕЖДУ &НачалоПериода И &КонецПериода
	И Товары.Регистратор ССЫЛКА Документ.Производство
	И Товары.ВидДвижения = ЗНАЧЕНИЕ(ВидДвиженияНакопления.Приход)
""", variants=[("Основной", "По изделиям|Mahsulotlar böyiça|By products", ["Изделие", "Выпущено", "Стоимость", "Единица"], ["Изделие"], "Стоимость Desc"),
               ("ПоИсполнителям", "По исполнителям|Bajaruvçilar böyiça|By workers", ["Сотрудник", "Изделие", "Выпущено", "Стоимость"], ["Сотрудник", "Изделие"], "Сотрудник"),
               ("ПоДокументам", "По документам|Hujjatlar böyiça|By documents", ["Дата", "Документ", "Изделие", "Выпущено", "Стоимость", "Единица"], ["*"], "Дата")])
# what the tasks in work need against what there is and what is on its way
REPORTS["ПотребностьВМатериалах"] = dict(period=False, filters=["Номенклатура"], fields=[field("Номенклатура"), ("Нужно", "Нужно|Kerak|Needed", "ЧН=0", False), ("Остаток", "Остаток|Qoldiq|In stock", "ЧН=0", False), ("ВПути", "Заказано поставщикам|Yetkazuvçilardan kutilyapti|Ordered", "ЧН=0", False),
                                                                                       ("Купить", "Купить|Sotib oliş kerak|To buy", "ЧН=0", False)], query="""
ВЫБРАТЬ
	Итоги.Номенклатура КАК Номенклатура,
	СУММА(Итоги.Нужно) КАК Нужно,
	СУММА(Итоги.Остаток) КАК Остаток,
	СУММА(Итоги.ВПути) КАК ВПути,
	ВЫБОР КОГДА СУММА(Итоги.Нужно - Итоги.Остаток - Итоги.ВПути) > 0 ТОГДА СУММА(Итоги.Нужно - Итоги.Остаток - Итоги.ВПути) ИНАЧЕ 0 КОНЕЦ КАК Купить
ИЗ
	(ВЫБРАТЬ
		Расход.Номенклатура КАК Номенклатура,
		Расход.Количество КАК Нужно,
		0 КАК Остаток,
		0 КАК ВПути
	ИЗ
		Документ.Производство.Товары КАК Расход
	ГДЕ
		Расход.Ссылка.Проведен
		И НЕ Расход.Ссылка.Готово
		И Расход.Номенклатура.ВидНоменклатуры <> ЗНАЧЕНИЕ(Перечисление.ВидыНоменклатуры.Услуга)
	ОБЪЕДИНИТЬ ВСЕ
	ВЫБРАТЬ
		Товары.Номенклатура,
		0,
		Товары.КоличествоОстаток,
		0
	ИЗ
		РегистрНакопления.ТоварыНаСкладах.Остатки КАК Товары
	ОБЪЕДИНИТЬ ВСЕ
	ВЫБРАТЬ
		Заказы.Номенклатура,
		0,
		0,
		Заказы.КоличествоОстаток
	ИЗ
		РегистрНакопления.ЗаказыПоставщикам.Остатки КАК Заказы) КАК Итоги
СГРУППИРОВАТЬ ПО
	Итоги.Номенклатура
ИМЕЮЩИЕ
	СУММА(Итоги.Нужно) > 0
""", variants=[("Основной", "Материалы|Materiallar|Materials", ["Номенклатура", "Нужно", "Остаток", "ВПути", "Купить"], ["*"], "Купить Desc")])
PLANNED, SHARE = [("План", "План|Reja|Planned", "ЧН=0", True), ("Факт", "Фактически|Haqiqatda|Actual", "ЧН=0", True)], "ВЫБОР КОГДА Сумма(План) * Сумма(Факт) <= 0 ТОГДА 0 ИНАЧЕ 100 * Сумма(Факт) / Сумма(План) КОНЕЦ"
DONE = ("Исполнение", "Исполнение, %|Bajarilişi, %|Done, %", "ЧДЦ=0", False)
REPORTS["ИсполнениеПлана"] = dict(filters=["Организация", "Номенклатура"], fields=[field("Организация"), ("Месяц", "Месяц|Oy|Month", "ДФ='MMMM yyyy'", False), field("Номенклатура"), *PLANNED, DONE], totals={"Исполнение": SHARE}, query="""
ВЫБРАТЬ
	Итоги.Организация КАК Организация,
	Итоги.Месяц КАК Месяц,
	Итоги.Номенклатура КАК Номенклатура,
	СУММА(Итоги.План) КАК План,
	СУММА(Итоги.Факт) КАК Факт,
	ВЫБОР КОГДА СУММА(Итоги.План) = 0 ТОГДА 0 ИНАЧЕ 100 * СУММА(Итоги.Факт) / СУММА(Итоги.План) КОНЕЦ КАК Исполнение
ИЗ
	(ВЫБРАТЬ
		Товары.Ссылка.Организация КАК Организация,
		НАЧАЛОПЕРИОДА(Товары.Ссылка.Дата, МЕСЯЦ) КАК Месяц,
		Товары.Номенклатура КАК Номенклатура,
		Товары.Количество КАК План,
		0 КАК Факт
	ИЗ
		Документ.ПланПродаж.Товары КАК Товары
	ГДЕ
		Товары.Ссылка.Дата МЕЖДУ &НачалоПериода И &КонецПериода
		И НЕ Товары.Ссылка.ПометкаУдаления
	ОБЪЕДИНИТЬ ВСЕ
	ВЫБРАТЬ
		Продажи.Организация,
		Продажи.Период,
		Продажи.Номенклатура,
		0,
		Продажи.КоличествоОборот
	ИЗ
		РегистрНакопления.Продажи.Обороты(&НачалоПериода, &КонецПериода, Месяц) КАК Продажи) КАК Итоги
СГРУППИРОВАТЬ ПО
	Итоги.Организация,
	Итоги.Месяц,
	Итоги.Номенклатура
""", variants=[("Основной", "По товарам|Tovarlar böyiça|By goods", ["Номенклатура", "План", "Факт", "Исполнение"], ["Номенклатура"], "Номенклатура"),
               ("ПоМесяцам", "По месяцам|Oylar böyiça|By months", ["Номенклатура", "Месяц", "План", "Факт", "Исполнение"], ["Номенклатура", "Месяц"], "Месяц")])
FACTS_OF_PROFIT = "".join(f"""
	ОБЪЕДИНИТЬ ВСЕ
	ВЫБРАТЬ
		Обороты.Организация,
		ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.{section}),
		{item},
		0,
		Обороты.{figure}Оборот
	ИЗ
		РегистрНакопления.{register}.Обороты(&НачалоПериода, &КонецПериода) КАК Обороты
	ГДЕ
		Обороты.{figure}Оборот <> 0""" for section, item, figure, register in (
    ("Выручка", "ЗНАЧЕНИЕ(Справочник.СтатьиДоходовИРасходов.ПустаяСсылка)", "Сумма", "Продажи"), ("СебестоимостьПродаж", "ЗНАЧЕНИЕ(Справочник.СтатьиДоходовИРасходов.ПустаяСсылка)", "Себестоимость", "Продажи"),
    ("ПрочиеДоходы", "Обороты.Статья", "Доход", "ПрочиеДоходыИРасходы"), ("ПрочиеРасходы", "Обороты.Статья", "Расход", "ПрочиеДоходыИРасходы")))
SIGN = "ВЫБОР КОГДА Итоги.Раздел В (ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.Выручка), ЗНАЧЕНИЕ(Перечисление.РазделыПрибыли.ПрочиеДоходы)) ТОГДА 1 ИНАЧЕ -1 КОНЕЦ"
REPORTS["ИсполнениеБюджета"] = dict(filters=["Организация", "Статья"], fields=[field("Организация"), ("Раздел", "Раздел|Bölim|Section", "", False), field("Статья"), ("План", "План|Reja|Planned", MONEY, True), ("Факт", "Фактически|Haqiqatda|Actual", MONEY, True), DONE],
                                    calculated=[("Отклонение", "Факт - План", "Отклонение|Farqi|Difference", MONEY)], totals={"Исполнение": SHARE}, query=f"""
ВЫБРАТЬ
	Итоги.Организация КАК Организация,
	Итоги.Раздел КАК Раздел,
	Итоги.Статья КАК Статья,
	{SIGN} * СУММА(Итоги.План) КАК План,
	{SIGN} * СУММА(Итоги.Факт) КАК Факт,
	ВЫБОР КОГДА СУММА(Итоги.План) = 0 ТОГДА 0 ИНАЧЕ 100 * СУММА(Итоги.Факт) / СУММА(Итоги.План) КОНЕЦ КАК Исполнение
ИЗ
	(ВЫБРАТЬ
		Статьи.Ссылка.Организация КАК Организация,
		Статьи.Раздел КАК Раздел,
		Статьи.Статья КАК Статья,
		Статьи.Сумма КАК План,
		0 КАК Факт
	ИЗ
		Документ.Бюджет.Статьи КАК Статьи
	ГДЕ
		Статьи.Ссылка.Дата МЕЖДУ &НачалоПериода И &КонецПериода
		И НЕ Статьи.Ссылка.ПометкаУдаления{FACTS_OF_PROFIT}) КАК Итоги
СГРУППИРОВАТЬ ПО
	Итоги.Организация,
	Итоги.Раздел,
	Итоги.Статья
""", variants=[("Основной", "План и факт|Reja va haqiqat|Plan and fact", ["Раздел", "Статья", "План", "Факт", "Отклонение", "Исполнение"], ["Раздел", "Статья"], "Раздел")])
BALANCE = [("НачалоДт", "На начало, дебет|Boşida debet|At the start, debit"), ("НачалоКт", "На начало, кредит|Boşida kredit|At the start, credit"), ("ОборотДт", "Дебет|Debet|Debit"), ("ОборотКт", "Кредит|Kredit|Credit"),
           ("КонецДт", "На конец, дебет|Oxirida debet|At the end, debit"), ("КонецКт", "На конец, кредит|Oxirida kredit|At the end, credit")]
BALANCE_FIELDS = "".join(f",\n\tОстатки.{one} КАК {name}" for name, one in zip((one[0] for one in BALANCE), ("СуммаНачальныйОстатокДт", "СуммаНачальныйОстатокКт", "СуммаОборотДт", "СуммаОборотКт", "СуммаКонечныйОстатокДт", "СуммаКонечныйОстатокКт")))
NAMED = ("НазваниеСчета", "Название|Nomi|Name", "", False)
for name, title, side in (("ОборотноСальдоваяВедомость", "Ведомость|Qaydnoma|Trial balance", ""), ("СальдоПоАналитике", "По аналитике|Analitika böyiça|By details", "Аналитика")):
    REPORTS[name] = dict(filters=["Организация", "Счет"], fields=[field("Организация"), field("Счет"), NAMED, *([field(side)] if side else []), *((one, told, MONEY, True) for one, told in BALANCE)], query=f"""
ВЫБРАТЬ
	Остатки.Организация КАК Организация,
	Остатки.Счет КАК Счет,
	Остатки.Счет.Наименование КАК НазваниеСчета{f",{chr(10)}{chr(9)}Остатки.Субконто1 КАК {side}" if side else ""}{BALANCE_FIELDS}
ИЗ
	РегистрБухгалтерии.Бухгалтерия.ОстаткиИОбороты(&НачалоПериода, &КонецПериода) КАК Остатки
""", variants=[("Основной", title, ["Счет", "НазваниеСчета", *([side] if side else []), *(one[0] for one in BALANCE)], ["Счет+НазваниеСчета", *([side] if side else [])], "Счет")])
ENTRY = [("Дата", "Дата|Sana|Date", "ДЛФ=D", False), ("Документ", "Документ|Hujjat|Document", "", False), field("Содержание"), ("Дебет", "Дебет|Debet|Debit", "", False), ("Кредит", "Кредит|Kredit|Credit", "", False)]
REPORTS["ЖурналПроводок"] = dict(filters=["Организация", "Дебет", "Кредит"], fields=[field("Организация"), *ENTRY, ("Сумма", words["Сумма"], MONEY, True)], query="""
ВЫБРАТЬ
	Проводки.Организация КАК Организация,
	Проводки.Период КАК Дата,
	Проводки.Регистратор КАК Документ,
	Проводки.Содержание КАК Содержание,
	Проводки.СчетДт КАК Дебет,
	Проводки.СчетКт КАК Кредит,
	Проводки.Сумма КАК Сумма
ИЗ
	РегистрБухгалтерии.Бухгалтерия КАК Проводки
ГДЕ
	Проводки.Период МЕЖДУ &НачалоПериода И &КонецПериода
""", variants=[("Основной", "Проводки|Yozuvlar|Entries", ["Дата", "Документ", "Содержание", "Дебет", "Кредит", "Сумма"], ["*"], "Дата")])
REPORTS["КарточкаСчета"] = dict(filters=["Организация", "Счет", "Аналитика"], fields=[field("Организация"), field("Счет"), field("Аналитика"), *ENTRY[:3], ("КорСчет", "Другой счёт|Boşqa sçyot|Other account", "", False), ("Дебет", "Дебет|Debet|Debit", MONEY, True),
                                ("Кредит", "Кредит|Kredit|Credit", MONEY, True)], query="\n\nОБЪЕДИНИТЬ ВСЕ\n".join(f"""
ВЫБРАТЬ
	Проводки.Организация КАК Организация,
	Проводки.Счет{side} КАК Счет,
	Проводки.Субконто{side}1 КАК Аналитика,
	Проводки.Период КАК Дата,
	Проводки.Регистратор КАК Документ,
	Проводки.Содержание КАК Содержание,
	Проводки.Счет{other} КАК КорСчет,
	{debit} КАК Дебет,
	{credit} КАК Кредит
ИЗ
	РегистрБухгалтерии.Бухгалтерия.ДвиженияССубконто(&НачалоПериода, &КонецПериода) КАК Проводки""" for side, other, debit, credit in (("Дт", "Кт", "Проводки.Сумма", "0"), ("Кт", "Дт", "0", "Проводки.Сумма"))),
                                variants=[("Основной", "Карточка|Karta|Card", ["Счет", "Дата", "Документ", "Содержание", "Аналитика", "КорСчет", "Дебет", "Кредит"], ["Счет", "*"], "Дата")])


def rule(*names, side):
    """The accounts a rule has ever had: a new chart of accounts does not hide the old entries."""
    return f"(ВЫБРАТЬ Правила.Счет{side} ИЗ РегистрСведений.СчетаПроводок КАК Правила ГДЕ Правила.ВидПроводки В (" + ", ".join(f"ЗНАЧЕНИЕ(Перечисление.ВидыПроводок.{one})" for one in names) + "))"


def compared(section, source, ours, theirs):
    return f"""
ВЫБРАТЬ
	ЗНАЧЕНИЕ(Перечисление.РазделыСверки.{section}) КАК Раздел,
	{ours} КАК Учет,
	{theirs} КАК Проводки
ИЗ
	{source}"""


def balances(*names, side="Дт"):
    return f"РегистрБухгалтерии.Бухгалтерия.ОстаткиИОбороты(&НачалоПериода, &КонецПериода, , , Счет В {rule(*names, side=side)}) КАК Остатки"


def flows(debit=None, credit=None):
    conditions = " И ".join(one for one in (debit and f"СчетДт В {debit}", credit and f"СчетКт В {credit}") if one)
    return f"РегистрБухгалтерии.Бухгалтерия.ДвиженияССубконто(&НачалоПериода, &КонецПериода, {conditions}) КАК Обороты"


PERIOD, CLOSED = "(&НачалоПериода, &КонецПериода)", "\nГДЕ\n\tНЕ Обороты.Регистратор ССЫЛКА Документ.ЗакрытиеМесяца\n\tИ НЕ Обороты.Регистратор ССЫЛКА Документ.Операция"
OTHER = "(ВЫБРАТЬ Счета.Ссылка ИЗ ПланСчетов.СчетаУчета КАК Счета ГДЕ Счета.ЗакрыватьЕжемесячно И НЕ Счета.Ссылка В " + rule("ПродажаТоваров", "ПродажаПродукции", "ПродажаУслуг", "ВозвратСебестоимости", "ВозвратПродукции", side="Кт") + " И НЕ Счета.Ссылка В " + rule("ВозвратПродажи", side="Дт") + ")"
CLOSING, ENTERED = "Остатки.СуммаКонечныйОстаток", "Остатки.СуммаКонечныйОстатокДт - Остатки.СуммаКонечныйОстатокКт"
REPORTS["СверкаСУчетом"] = dict(fields=[("Раздел", "Раздел|Bölim|Section", "", False), ("Учет", "По учёту|Hisobda|In the records", MONEY, True), ("Проводки", "По проводкам|Yozuvlarda|In the entries", MONEY, True)],
    calculated=[("Разница", "Учет - Проводки", "Разница|Farqi|Difference", MONEY)], query="\n\nОБЪЕДИНИТЬ ВСЕ\n".join((
        compared("СверкаТовары", f"РегистрНакопления.ТоварыНаСкладах.ОстаткиИОбороты{PERIOD} КАК Остатки", "Остатки.СтоимостьКонечныйОстаток", "0"),
        compared("СверкаТовары", balances("УчетТоваров", "УчетМатериалов", "УчетПродукции"), "0", ENTERED),
        compared("СверкаПокупатели", f"РегистрНакопления.Взаиморасчеты.ОстаткиИОбороты(&НачалоПериода, &КонецПериода, , , ВидРасчетов = ЗНАЧЕНИЕ(Перечисление.ВидыРасчетов.СПокупателем)) КАК Остатки", CLOSING, "0"),
        compared("СверкаПокупатели", balances("РасчетыСПокупателями"), "0", ENTERED),
        compared("СверкаПоставщики", f"РегистрНакопления.Взаиморасчеты.ОстаткиИОбороты(&НачалоПериода, &КонецПериода, , , ВидРасчетов = ЗНАЧЕНИЕ(Перечисление.ВидыРасчетов.СПоставщиком)) КАК Остатки", CLOSING, "0"),
        compared("СверкаПоставщики", balances("РасчетыСПоставщиками"), "0", "-(" + ENTERED + ")"),
        compared("СверкаДеньги", f"РегистрНакопления.ДеньгиНаСчетах.ОстаткиИОбороты{PERIOD} КАК Остатки", CLOSING, "0"),
        compared("СверкаДеньги", balances("НаличныеДеньги", "ДеньгиВБанке"), "0", ENTERED),
        compared("СверкаСотрудники", f"РегистрНакопления.РасчетыССотрудниками.ОстаткиИОбороты{PERIOD} КАК Остатки", CLOSING, "0"),
        compared("СверкаСотрудники", balances("РаботаВПроизводстве", side="Кт"), "0", "-(" + ENTERED + ")"),
        compared("СверкаВыручка", f"РегистрНакопления.Продажи.Обороты{PERIOD} КАК Обороты", "Обороты.СуммаОборот", "0"),
        compared("СверкаВыручка", flows(credit=rule("ПродажаТоваров", "ПродажаПродукции", "ПродажаУслуг", side="Кт")), "0", "Обороты.Сумма") + CLOSED,
        compared("СверкаВыручка", flows(debit=rule("ВозвратПродажи", side="Дт")), "0", "-Обороты.Сумма") + CLOSED,
        compared("СверкаСебестоимость", f"РегистрНакопления.Продажи.Обороты{PERIOD} КАК Обороты", "Обороты.СебестоимостьОборот", "0"),
        compared("СверкаСебестоимость", flows(debit=rule("СписаниеСебестоимости", "СписаниеПродукции", side="Дт")), "0", "Обороты.Сумма") + CLOSED,
        compared("СверкаСебестоимость", flows(credit=rule("ВозвратСебестоимости", "ВозвратПродукции", side="Кт")), "0", "-Обороты.Сумма") + CLOSED,
        compared("СверкаПрочее", f"РегистрНакопления.ПрочиеДоходыИРасходы.Обороты{PERIOD} КАК Обороты", "Обороты.ДоходОборот - Обороты.РасходОборот", "0"),
        compared("СверкаПрочее", flows(credit=OTHER), "0", "Обороты.Сумма") + CLOSED,
        compared("СверкаПрочее", flows(debit=OTHER), "0", "-Обороты.Сумма") + CLOSED)),
    variants=[("Основной", "Сверка|Soliştiriş|Comparison", ["Раздел", "Учет", "Проводки", "Разница"], ["Раздел"], "Раздел")])
for name, told in REPORTS.items():
    cfg.put("Report", name, f"<MainDataCompositionSchema>Report.{name}.Template.Основная</MainDataCompositionSchema>", ["<Template>Основная</Template>"])
    cfg.write(f"Reports/{name}/Templates/Основная.xml", f'{HEAD}\t<Template uuid="{cfg.ident("Report", name, "Основная")}"><Properties><Name>Основная</Name><Synonym>{text("Основная|Asosiy|Main")}</Synonym>'
              "<TemplateType>DataCompositionSchema</TemplateType></Properties></Template>\n</MetaDataObject>\n")
    cfg.write(f"Reports/{name}/Templates/Основная/Ext/Template.xml", scheme(cfg.ident, words[name], **told))

# ---- sections
D, C, R, A, I = ("Document.{}", "Catalog.{}", "Report.{}", "AccumulationRegister.{}", "InformationRegister.{}")
SECTIONS = {
    "CRM": ["CommonCommand.ДоскаСделок"] + [D.format(x) for x in ("Сделка", "Событие")] + [R.format("ВоронкаПродаж")],
    "Продажи": [D.format(x) for x in ("ЗаказПокупателя", "РеализацияТоваров", "ВозвратОтПокупателя", "УстановкаЦен")] + [C.format("Контрагенты")] + [R.format(x) for x in ("ЗаказыКВыполнению", "ПродажиИПрибыль", "Долги")],
    "Магазин": SHOP + [D.format("УстановкаЦен")],
    "Закупки": [D.format(x) for x in ("ЗаказПоставщику", "ПоступлениеТоваров", "ВозвратПоставщику")] + [C.format("Контрагенты"), R.format("Долги")],
    "Склад": [D.format(x) for x in ("ПеремещениеТоваров", "Инвентаризация")] + [C.format("Номенклатура"), I.format("ЦеныНоменклатуры"), R.format("ОстаткиТоваров")],
    "Производство": [D.format("Производство"), C.format("Рецепты")] + [R.format(x) for x in PRODUCTION_REPORTS],
    "Планирование": PLANNING,
    "Деньги": [D.format(x) for x in ("ПоступлениеДенег", "РасходДенег", "ПеремещениеДенег", "НачислениеЗарплаты")] + [I.format("ОкладыСотрудников")] + [C.format("ДенежныеСчета"), C.format("СтатьиДоходовИРасходов")] + [R.format(x) for x in ("ДвижениеДенег", "Долги", "ПрибыльКомпании")],
    "Бухгалтерия": [f"Report.{x}" for x in ACCOUNTING_REPORTS] + [D.format(x) for x in LEDGER.split()] + ["ChartOfAccounts.СчетаУчета", I.format("СчетаПроводок")],
    "Налоги": TAXES + [I.format("СтавкиНДС")],
    "Настройки": ["CommonCommand.Модули", "CommonCommand.РедакторШаблонов"] + [C.format(x) for x in ("Организации", "Сотрудники", "Склады", "Единицы", "ВидыЦен", "СтадииСделок")] + [I.format("СтавкиНДС"), I.format("СтавкиНалогов"), D.format("ВводОстатков")] + [f"Constant.{x}" for x in CONSTANTS if not x.startswith("Использовать")],
}
for name, content in SECTIONS.items():
    cfg.put("Subsystem", name, "<IncludeInCommandInterface>true</IncludeInCommandInterface>" + refs("Content", *content), [])

# ---- roles: what each one changes, only reads and which reports it sees; `*` is everything
LOOK = "Read View InputByString".split()
CHANGE = LOOK + "Insert Update Edit InteractiveInsert InteractiveSetDeletionMark InteractiveClearDeletionMark".split()
POST = "Posting UndoPosting InteractivePosting InteractivePostingRegular InteractiveUndoPosting InteractiveChangeOfPosted".split()
DELETE = ["Delete", "InteractiveDelete"]
# receipts and shifts are made and changed by the till, a person only looks at them and posts a shift that had to wait
MADE_BY_TILL = [one for one in CHANGE + POST if one not in ("Edit", "InteractiveInsert", "InteractiveSetDeletionMark")]
RELATIONS, STOCK, CASH = "Сделка Событие", "ПеремещениеТоваров Инвентаризация", "ПоступлениеДенег РасходДенег ПеремещениеДенег"
ROLES = {
    "Администратор": ("Все разделы, пользователи и копии базы", "*", "*", "*"),
    "Руководитель": ("Видит всё, меняет цены, людей и заказы", f"{RELATIONS} {TRADE} {BUY} {STOCK} Производство {CASH} НачислениеЗарплаты ВводОстатков ПланПродаж Бюджет УстановкаЦен ЧекПокупателя КассоваяСмена СчетФактура {LEDGER}", " ".join(CATALOGS) + " СтавкиНДС СтавкиНалогов ОкладыСотрудников", "*"),
    "Продавец": ("Сделки, заказы, продажи и оплата от покупателя", f"{RELATIONS} {TRADE} ПоступлениеДенег", "Контрагенты", "ЗаказыКВыполнению ОстаткиТоваров ВоронкаПродаж"),
    "Кассир": ("Касса магазина: смена, продажа, возврат", "ЧекПокупателя КассоваяСмена", "", "ПродажиМагазина"),
    "Кладовщик": ("Приём, отгрузка, перемещение и пересчёт", f"{BUY} {STOCK} РеализацияТоваров", "Номенклатура Единицы", "ЗаказыКВыполнению ОстаткиТоваров"),
    "Мастер": ("Производство: рецепты, выпуск, материалы", "Производство", "Рецепты Номенклатура Единицы", "ВыпускПродукции ПотребностьВМатериалах ОстаткиТоваров"),
    "Бухгалтер": ("Деньги, долги, проводки, счета-фактуры и прибыль", f"{CASH} СчетФактура НачислениеЗарплаты ВводОстатков Бюджет ВозвратОтПокупателя ВозвратПоставщику {LEDGER}", "Контрагенты Организации ДенежныеСчета СтатьиДоходовИРасходов СтавкиНДС СтавкиНалогов ОкладыСотрудников СчетаУчета СчетаПроводок", "*"),
    "ОформительПечати": ("Вид чеков, этикеток и документов", "", "ШаблоныПечати", ""),
}


def right(name, rights):
    return f"<object><name>{name}</name>" + "".join(f"<right><name>{one}</name><value>true</value></right>" for one in rights) + "</object>\n"


for role, (comment, documents, catalogs, reports) in ROLES.items():
    boss = documents == "*"
    cfg.put("Role", role, f"<Comment>{comment}</Comment>")
    rows = right("Configuration.РегистрБизнес", (["Administration", "DataAdministration"] if boss else []) + "MainWindowModeNormal ThinClient WebClient SaveUserData Output".split())
    for name in CATALOGS:
        rows += right(f"Catalog.{name}", CHANGE + DELETE if boss else CHANGE if name in catalogs.split() else LOOK)
    for name in DOCUMENTS:
        rows += right(f"Document.{name}", MADE_BY_TILL if name in ("ЧекПокупателя", "КассоваяСмена", "СчетФактура") and (boss or name in documents.split()) else CHANGE + POST + DELETE if boss else CHANGE + POST if name in documents.split() else LOOK) if boss or name in documents.split() or reports == "*" or name in f"{TRADE} {BUY} Производство" or name == "ЧекПокупателя" and "ШаблоныПечати" in catalogs.split() else ""
    hidden = [] if reports == "*" else ["РасчетыССотрудниками", "РасчетыПоНалогам", "Продажи", "ПрочиеДоходыИРасходы", "ДеньгиНаСчетах"]
    for name in REGISTERS:
        rows += right(f"AccumulationRegister.{name}", ["Read", "Update"] + ([] if name in hidden else ["View"]) + (["TotalsControl"] if boss else []))
    keeper = boss or "СчетаУчета" in catalogs.split()
    # entries are made for everybody who posts a document, they are seen by those who see all reports
    rows += right("ChartOfAccounts.СчетаУчета", CHANGE + DELETE * boss if keeper else LOOK if reports == "*" else ["Read"]) + right("ChartOfCharacteristicTypes.ВидыСубконто", LOOK if reports == "*" else ["Read"])
    rows += right("AccountingRegister.Бухгалтерия", ["Read", "Update"] + (["View"] if reports == "*" else []) + (["TotalsControl"] if boss else []))
    rows += right("InformationRegister.СчетаПроводок", ["Read"] + (["View"] if reports == "*" else []) + (["Update", "Edit"] if keeper else []))
    rows += right("CommonCommand.ПроводкиДокумента", ["View"]) if reports == "*" else ""
    for name in ("ЦеныНоменклатуры", "СтавкиНДС"):
        rows += right(f"InformationRegister.{name}", ["Read", "View"] + (["Update"] if boss or "УстановкаЦен" in documents.split() else []) if name == "ЦеныНоменклатуры" else ["Read", "View"] + (["Update", "Edit"] if boss or name in catalogs.split() else []))
    rows += right("InformationRegister.ФискальныеЧеки", ["Read", "View", "Update"])
    # wages are seen by those who see all reports
    for name in ("СтавкиНалогов", "ОкладыСотрудников"):
        rows += right(f"InformationRegister.{name}", ["Read", "View"] + (["Update", "Edit"] if boss or name in catalogs.split() else [])) if reports == "*" else ""
    invoices = boss or "СчетФактура" in documents.split()
    for name in CONSTANTS:
        # the keys of the company are seen by nobody but the administrator, the program reads them itself
        rows += right(f"Constant.{name}", ["Read", "View"] + (["Update", "Edit"] if boss else [])) if boss or not name.startswith("Ключ") else ""
    for name in REPORTS:
        rows += right(f"Report.{name}", ["Use", "View"]) if reports == "*" or name in reports.split() else ""
    deals = boss or reports == "*" or "Сделка" in documents.split()
    shop = boss or "ЧекПокупателя" in documents.split()
    for name in ["ДоскаСделок"] * deals + ["Модули"] * boss + ["РабочееМестоКассира", "БонусыПокупателя"] * shop + ["РедакторШаблонов"] * (boss or "ШаблоныПечати" in catalogs.split()) \
            + ["ПечатьЭтикеток"] * (shop or any(one in documents.split() + catalogs.split() for one in ("ПоступлениеТоваров", "Номенклатура", "ШаблоныПечати"))) + ["ПечатьСписком"] * (boss or any(one in documents.split() for one in ("ЗаказПокупателя", "РеализацияТоваров"))) + ["КодыТоваров"] * invoices + ["НастройкиНалогов"] * boss:
        rows += right(f"CommonForm.{name}", ["View"]) + right(f"CommonCommand.{name}", ["View"])
    rows += (right("CommonForm.ВыборКлючаПодписи", ["View"]) + right("CommonForm.ПоискИКПУ", ["View"])) * invoices
    rows += right("CommonForm.ГлавнаяСтраница", ["View"]) + "".join(right(f"Subsystem.{name}", ["View"]) for name in SECTIONS if (name == "Магазин" if role == "Кассир" else name == "Настройки" if role == "ОформительПечати" else shop if name == "Магазин" else deals if name == "CRM" else reports == "*" or role == "Мастер" if name == "Производство" else invoices if name == "Налоги" else reports == "*" or name not in ("Настройки", "Деньги", "Планирование", "Бухгалтерия") or (role == "Продавец" and name == "Деньги")))
    cfg.write(f"Roles/{role}/Ext/Rights.xml", '<?xml version="1.0" encoding="UTF-8"?>\n<Rights xmlns="http://v8.1c.ru/8.2/roles" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" '
              'xsi:type="Rights" version="2.18">\n<setForNewObjects>false</setForNewObjects>\n<setForAttributesByDefault>true</setForAttributesByDefault>\n'
              f"<independentRightsOfChildObjects>false</independentRightsOfChildObjects>\n{rows}</Rights>\n")

cfg.root_file(f"<Name>РегистрБизнес</Name><Synonym>{text('Регистр Бизнес|Registr Biznes|Registr Business')}</Synonym><ConfigurationExtensionCompatibilityMode>Version8_3_24</ConfigurationExtensionCompatibilityMode>"
              "<DefaultRunMode>ManagedApplication</DefaultRunMode><ScriptVariant>Russian</ScriptVariant>" + refs("DefaultRoles", "Role.Администратор")
              + "<Vendor>Registr</Vendor><Version>0.5.0</Version><DefaultLanguage>Language.Русский</DefaultLanguage><DataLockControlMode>Managed</DataLockControlMode><ObjectAutonumerationMode>NotAutoFree</ObjectAutonumerationMode>"
              "<ModalityUseMode>DontUse</ModalityUseMode><InterfaceCompatibilityMode>Taxi</InterfaceCompatibilityMode><CompatibilityMode>Version8_3_24</CompatibilityMode>")
print(len(cfg.made), "files written")
