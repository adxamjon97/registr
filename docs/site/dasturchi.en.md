From an empty folder to a configuration that works. Each chapter has only what you need, and code that runs.

Qoldiqlar The first configuration

Registr has no format of its own. A configuration is a plain folder: objects in XML, code in `.bsl` files. 1C, Git and any editor read it.

1. Open `registr-studio` and add a configuration and a base to the list.
2. Open the designer. The tree of objects is on the left, code or a form in the middle, errors below.
3. Add an object, save and open the base: the tables are made by themselves.

The sample is `examples/savdo`: catalogs, documents, registers, reports, an HTTP service and roles. A copy of it is an easier start than nothing.

```sh
registr meta  examples/savdo              # what was read
registr check examples/savdo              # errors of code and queries
registr check examples/savdo --standards  # places that do not keep the standards
```

Qoldiqlar# A configuration from 1C

Both a `.cf` file and a folder of XML open. Open only what you have the right to use. What works the same and what is missing: [differences from 1C](/diff.html).

Qoldiqlar Which object to choose

First the question, then the object.

| Question | Object | Example |
|---|---|---|
| Who, what, where? | Catalog | Goods, a customer, a store |
| What happened, and when? | Document | A sale, a receipt, a payment |
| How much is there, how much has passed? | Accumulation register | Stock, sales, debt |
| What was the value on that day? | Information register | A price, a rate |
| A short list that does not change? | Enumeration | The kind of payment |
| One value for the whole base? | Constant | The name of the company |

Qoldiqlar# Three rules

- Take quantities and money from a register, not from documents: [M-2](/standards/m-2.html).
- Do not keep what can be counted. The exception is the sum of a document, lists show it all the time.
- Index an attribute people search by: an article, a barcode, an outer number.

Qoldiqlar Posting a document

A document says what has happened, a register keeps the outcome. `ОбработкаПроведения` stands between them.

1. Lock the goods and the store, then read the stock.
2. When there is too little, say in which row and how much, and set `Отказ = Истина`.
3. When there is enough, add the records: the platform writes them by itself.

```bsl
Процедура ОбработкаПроведения(Отказ, РежимПроведения)

  Движения.ОстаткиТоваров.Записывать = Истина;
  Для Каждого СтрокаТовара Из Товары Цикл
    Движение = Движения.ОстаткиТоваров.ДобавитьПриход();
    Движение.Период = Дата;
    Движение.Товар = СтрокаТовара.Товар;
    Движение.Склад = Склад;
    Движение.Количество = СтрокаТовара.Количество;
    Движение.Стоимость = СтрокаТовара.Сумма;
  КонецЦикла;

КонецПроцедуры
```

The whole example, with the lock and the cost: `examples/savdo/Documents/Реализация`. Why the lock comes first: [M-3](/standards/m-3.html).

> !Do not mend a base by hand. `registr check <configuration> <base>` shows whether the totals agree with the records, `--repair` counts them anew.

Qoldiqlar Queries

The language of queries is that of 1C. The text stands inside `Новый Запрос("`, one step to the right, and the editor gives it the colours of a query.

```bsl
Запрос = Новый Запрос("
  |ВЫБРАТЬ
  |  Остатки.Товар КАК Товар,
  |  Остатки.КоличествоОстаток КАК Количество
  |ИЗ
  |  РегистрНакопления.ОстаткиТоваров.Остатки(, Склад = &Склад) КАК Остатки
  |");
Запрос.УстановитьПараметр("Склад", Склад);
Выборка = Запрос.Выполнить().Выбрать();
```

Qoldiqlar# To keep it fast

- No query in a loop: [S-1](/standards/s-1.html).
- The filter of a virtual table stands in its brackets: [S-2](/standards/s-2.html).
- Only the fields you need: [S-4](/standards/s-4.html).

Qoldiqlar# Measure it

```sh
registr fill    examples/savdo trial.db --rows 100000   # made-up data
registr measure examples/savdo trial.db                 # time of lists, search, reports
```

Everything is fast in an empty base. A query that was not measured on much data is not ready.

Qoldiqlar Forms

A form has two parts: the window at the client and the data at the server. Each procedure says where it works.

```bsl
&НаКлиенте
Процедура ТоварыКоличествоПриИзменении(Элемент)

  СтрокаТовара = Элементы.Товары.ТекущиеДанные;
  СтрокаТовара.Сумма = СтрокаТовара.Количество * СтрокаТовара.Цена;

КонецПроцедуры
```

- Do sums and looks at the client: the server is not needed for them.
- Go to the server once, with all you need: [O-1](/standards/o-1.html).
- Work longer than a second goes in the background: [O-2](/standards/o-2.html).

Forms are checked without a window:

```sh
registr forms --press examples/savdo trial.db   # opens each form and presses its buttons
```

Qoldiqlar Rights

A role says what is allowed. A user may have several, and their rights add up.

1. Make a role for each post: a seller, a storekeeper, an accountant.
2. Close everything first, then open what is needed.
3. Sign in with each role and look.

```sh
registr user examples/savdo savdo.db Лола Продавец
REGISTR_USER=Лола registr forms examples/savdo savdo.db
```

Rights hold in `НаСервереБезКонтекста` and in an HTTP service, too: code does not see a row that its user may not see, unless it turned on `УстановитьПривилегированныйРежим`. Turn it on for a short while and write why.

Qoldiqlar Tests

A test is a plain exported procedure. Each runs in a transaction that is rolled back at the end, so the base keeps no trace.

```bsl
// @Тест
Процедура ПустойСкладНеПродает() Экспорт

  Продажа = Документы.Реализация.СоздатьДокумент();
  Продажа.Дата = ТекущаяДата();
  СтрокаПродажи = Продажа.Товары.Добавить();
  СтрокаПродажи.Количество = 1;

  Попытка
    Продажа.Записать(РежимЗаписиДокумента.Проведение);
  Исключение
    // K-3: the refusal is expected
    Возврат;
  КонецПопытки;
  ВызватьИсключение "Продали то, чего нет";

КонецПроцедуры
```

```sh
registr test examples/savdo                      # in a base of its own that is thrown away
registr test examples/savdo --junit result.xml   # for CI
```

Four commands are enough for each push: `check`, `check --standards`, `test`, `forms --press`. After an error the exit code is 1.

Qoldiqlar Code in Uzbek

Code may be written in Uzbek from the start: nothing has to be turned on, Registr understands Russian, English and Uzbek words alike. Modules in three languages may lie in one folder.

```bsl
Funksiya OmbordagiQoldiq(Tovar, Ombor) Eksport
  Sorov = Yangi Sörov("
    |TANLA
    |  Qoldiqlar.КоличествоОстаток DEB Qoldiq
    |MANBA
    |  JamğarmaRegistri.ОстаткиТоваров.Qoldiqlar(, Товар = &Tovar VA Склад = &Ombor) DEB Qoldiqlar");
  Sorov.ParametrQöy("Tovar", Tovar);
  Sorov.ParametrQöy("Ombor", Ombor);
  Tanlov = Sorov.Bajar().Tanla();
  Agar Tanlov.Keyingi() Unda
    Natija = Tanlov.Qoldiq;
  AksHolda
    Natija = 0;
  AgarTamom;

  Qaytar Natija;
FunksiyaTamom
```

| Uzbek | English |
|---|---|
| `Agar … Unda … AksHolda … AgarTamom` | `If … Then … Else … EndIf` |
| `Uçun Har … Içida … Sikl … SiklTamom` | `For Each … In … Do … EndDo` |
| `Amal … AmalTamom`, `Funksiya … FunksiyaTamom` | `Procedure … EndProcedure`, `Function … EndFunction` |
| `Qaytar`, `Eksport`, `Yangi` | `Return`, `Export`, `New` |
| `TANLA … MANBA … QAYERDA` | `SELECT … FROM … WHERE` |
| `GURUHLA BÖYIÇA`, `TARTIBLA BÖYIÇA` | `GROUP BY`, `ORDER BY` |

Names, strings and remarks are not translated. If a name of yours is the same as a word of the language, put `@` before it: `@Agar`.

1C does not know the Uzbek words, so translate before you give it a configuration: «More», «Export for 1C» in the designer, or a command:

```sh
registr translate savdo ru savdo-1c   # a copy in Russian, your folder stays as it is
registr translate savdo uz            # the modules themselves become Uzbek
```

When a piece of a query stands in a string of its own (`" QAYERDA …"`), the command names the place: you translate it yourself.

Qoldiqlar A team and Git

A configuration is a folder of text, so Git works with it as it is.

1. A branch for each task.
2. The designer shows changes by objects, not by lines.
3. When two people have changed one object:

```sh
registr merge . --branch new-prices
registr compare savdo-old savdo --report difference.html
```

You are asked only when both have changed the same place. A link to an object that will not be there stops the merge.

Qoldiqlar An AI helper

A program with a language model (Claude and others) reads a base through MCP with the rights of a user you choose.

```sh
REGISTR_USER=AI registr mcp /srv/conf /srv/registr.db
```

- It sees the metadata, answers of queries and the reference of the language. It cannot write.
- Check the code a model has written with `registr check` and `--standards`: the rules are the same for it.
- Make a separate user with few rights.

> !What a model sees may go to its provider. When data must not leave, choose a model on your own computer: `registr ask <configuration> <base> --set here <model>`.
