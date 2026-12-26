# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com), versions follow [SemVer](https://semver.org).

## Unreleased

- Regular expressions and time zones in the language.
- Objects keep a version: a change made by somebody else in the meantime is not overwritten. References are found before objects are deleted.
- The window compares two changes of one object and puts them together, shows where an object is used, and deletes marked objects that nothing needs.
- `Заблокировать` and `ЗаблокироватьДанныеДляРедактирования`; a pause after wrong passwords; `ПолучитьОбъект` of a selection.
- The window of a user has tabs, the way back in the heading of a page, what was opened lately, settings below on the left, and a frame of its own (`REGISTR_FRAME=system` brings back that of the system).
- Lists of any length are read by pages; fields find, choose, open and make things on the way; dates have a calendar, numbers are counted (`3*4`).
- Modules ask for text, a number, a date or any value (`ПоказатьВводСтроки`, `ПоказатьВводЧисла`, `ПоказатьВводДаты`, `ПоказатьВводЗначения`).
- Manager modules decide how things are called and which form opens; the texts of a page are asked for at once.
- Documents and catalog items are made on the basis of others, from a form or a row of a list; the menu «Ещё» of forms.
- `БлокировкаДанных` locks only the given values and ranges; in PostgreSQL postings of different goods and the numbering of new documents do not wait for each other.
- Page setup of spreadsheet documents; PDF; printing without a browser (CUPS; the spooler of Windows is not tried yet).
- Unsaved modules are offered back after a fall of the window; a fault in the background is reported.
- Settings of users live in the base: `ХранилищеОбщихНастроек` and the four others, `ОписаниеНастроек`, variants of reports, forms that keep their attributes.
- Common commands and commands of objects stand in the panel of sections and in the menus of lists and forms.
- `ЧтениеJSON`, `ЗаписьJSON`, `ПрочитатьJSON`, `ЗаписатьJSON`; streaming XML, `СериализаторXDTO`, `XMLСтрока`, `XMLЗначение`.
- `ИЗ &Таблица` in queries; exceptions with a category, a code and a cause; numbers in words, periods and formats in Russian, Uzbek and English.
- `НарисоватьШтрихкод`: EAN, Code 128, Code 39, ITF-14, QR and Data Matrix, sharp in the window, in PDF and on paper.
- `ВнешнееСобытие` of forms from bar code scanners; `ПринтерЧеков` for ESC/POS receipt printers. Neither is tried with a real device yet.
- `Лево`, `Верх`, `Ширина`, `Высота` of a drawing in a spreadsheet document are millimetres, as in 1C. They were pixels.
- The event journal: `ЗаписьЖурналаРегистрации`, `ВыгрузитьЖурналРегистрации`, events of the platform, kept apart from the data.
- Any property of a metadata object; `СистемнаяИнформация`, sessions, the title of the window.
- Search in large tables goes by an index of three letters (`REGISTR_FIND=0` switches it off).
- Rows and columns are pasted from Excel into tables; masks, limits and formats of fields; menus of the right button; the keys of 1C (F1 shows them); `e1cib` links open.
- Operative posting; `ГРУППИРУЮЩИМ НАБОРАМ`, mathematics and the rest of the query language.
- `КОЛИЧЕСТВО(*) = 2` and `ДЛИНАСТРОКИ(x) = 2` were always false in SQLite.
- The content of an exchange plan is read from `Ext/Content.xml`, too.
- The window speaks Uzbek, Russian and English; texts of a configuration follow the language of the user.
- `HTTPСоединение` with TLS, `registr http` serves the HTTP services of a configuration, `ИнтернетПочта` sends mail.
- ZIP files, hashes, streams and buffers of bytes.
- The open library БСП 3.1.12 starts on an empty base: safe and exclusive modes, `БлокировкаСеансов`, reuse of values, `registr start`, many properties of forms and lists.
- Packages: `.deb` and a portable archive for Linux, an installer without administrator rights and `.zip` for Windows. A `.cf` file or a folder opens in Registr from the file manager.
- DOM, XPath, XSL and HTML documents; `ФабрикаXDTO`; `СхемаЗапроса`; `ФорматированныйДокумент`; `ЗадачиПоИсполнителю`.
- `Асинх` and `Ждать` wait without blocking the window; the `…Асинх` and `Начать…` functions.
- Speed: БСП starts four times faster on an empty base, loops run about three times faster, value tables find rows by an index.
- `REGISTR_PROFILE=file` measures methods, queries and commands of the database.
- The window runs the events of the application module: the start, the end, its idle handlers and `ЗавершитьРаботуСистемы`. Before, only `registr start` did.
- Lists ordered by a field of a reference begin with empty values in PostgreSQL, as in SQLite.
- Lists have filters above them: the period, posted or not, yes/no fields, values of references. While a filter is on, a row of totals stands below, and the printed list carries it too.
- A list can get a column counted from two others (`×`, `÷`, `+`, `−`): it is sorted, totalled and printed.
- Icons in headers of lists and in fields; every row says whether its document is posted, not posted or marked for deletion; the card has switches and a badge.
- The printer window: printer, copies, pages, paper, scale, PDF. A stopped or missing printer is told at once. Not tried on a real printer yet.
- The window of the event journal and the first page (`HomePageWorkArea.xml`).
- External reports and data processors from XML folders, and from `.epf` and `.erf` through edtconv; safe mode and permissions (`registr allow`).
- `registr http` for servers: `/healthz`, trusted proxies, a gentle stop, passwords from files, reconnection to PostgreSQL. `Dockerfile`, `compose.yaml`, nginx, Caddy, systemd, a Kubernetes example, a `Jenkinsfile`; `.rpm` packages. See `docs/ornatish.md`.
- Documents are posted twice as fast, strings and tables are quicker, and БСП takes about 40 % less memory.
- The mark of a check box stands in its middle.
- The trial windows on iced and Win32 are gone: the window is egui.

## 0.1.0

First public version, a prototype.

- Runs configurations from an XML dump or an EDT project: BSL modules, queries, documents, all four kinds of registers, managed forms,
  data composition reports, exchange plans, background and scheduled jobs, users and rights.
- Bases in SQLite files or in PostgreSQL.
- `registr`, the command line, and `registr-studio`, the window with a configurator, a debugger and the user's workplace.
- A window of users and roles, and of those who work in the base now.
- `examples/savdo`, a small trading configuration.
