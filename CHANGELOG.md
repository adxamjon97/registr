# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com), versions follow [SemVer](https://semver.org).

## Unreleased

- Regular expressions and time zones in the language.
- Objects keep a version: a change made by somebody else in the meantime is not overwritten. References are found before objects are deleted.
- The window compares two changes of one object and puts them together, shows where an object is used, and deletes marked objects that nothing needs.
- `Заблокировать` and `ЗаблокироватьДанныеДляРедактирования`; a pause after wrong passwords; `ПолучитьОбъект` of a selection.

## 0.1.0

First public version, a prototype.

- Runs configurations from an XML dump or an EDT project: BSL modules, queries, documents, all four kinds of registers, managed forms,
  data composition reports, exchange plans, background and scheduled jobs, users and rights.
- Bases in SQLite files or in PostgreSQL.
- `registr`, the command line, and `registr-studio`, the window with a configurator, a debugger and the user's workplace.
- A window of users and roles, and of those who work in the base now.
- `examples/savdo`, a small trading configuration.
