<p align="center"><img src="docs/logo/registr.svg" width="96" alt="Registr"></p>

<h1 align="center">Registr</h1>

<p align="center">Открытая среда для прикладных решений на BSL: выполняет конфигурации 1С без платформы 1С.</p>

<p align="center">
<a href="https://github.com/adxamjon97/registr/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/registr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/registr/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/registr" alt="Release"></a>
<a href="#лицензия"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Русский</b> · <a href="README.uz.md">Oʻzbekcha</a></p>

> **Прототип.** Настоящий учёт в нём пока не вести. С настоящей платформой 1С результаты не сверялись.

Registr читает XML-выгрузку конфигурации 1С:Предприятия и выполняет её: модули, запросы, документы, регистры, формы и отчёты.
Это одна программа на Rust с файлом SQLite или с PostgreSQL. Написана с нуля: код 1С не копировался и не декомпилировался.

<p align="center"><img src="docs/screens/module.png" width="49%" alt="Модуль конфигурации"> <img src="docs/screens/object.png" width="49%" alt="Страница документа"></p>

## Возможности

- **Язык:** BSL с русскими и английскими ключевыми словами, `Выполнить` и `Вычислить`, фоновые и регламентные задания.
- **Данные:** справочники, документы, перечисления, константы, планы обмена; регистры накопления, сведений, бухгалтерии и расчёта.
- **Запросы:** язык запросов 1С с виртуальными таблицами, переводится в SQL.
- **Формы и отчёты:** управляемые формы из `Form.xml`, отчёты СКД, диаграммы, табличные документы в PDF, XLSX, HTML и PNG.
- **Права:** пользователи, роли, ограничения на уровне записей.
- **Студия:** окно со списком баз, конфигуратор с отладчиком и рабочее место пользователя.

Что работает у каждого вида объектов, а чего ещё нет, — в [руководстве](docs/uz/qollanma.md) (на узбекском) и в
[сравнении с платформой](docs/1C-ANALIZ.md).

## Установка

Готовые программы — на [странице выпусков](https://github.com/adxamjon97/registr/releases): Windows (x64, ARM64), macOS
(Apple silicon, Intel), Linux (`.deb`, `.tar.gz`, статическая командная строка). Они пока не подписаны, поэтому Windows и macOS
предупреждают при первом запуске.

Из исходников, нужен [Rust](https://rustup.rs):

```sh
git clone https://github.com/adxamjon97/registr && cd registr
cargo build --release                      # target/release/registr
cd studio && cargo run --release           # окно
```

## Быстрый старт

В репозитории есть небольшая торговая конфигурация, [examples/savdo](examples/savdo):

```sh
registr meta  examples/savdo               # что прочитано
registr forms examples/savdo shop.db       # открыть каждую форму, показать ошибки
registr-studio --enterprise examples/savdo shop.db      # работа в окне
```

Подходит своя XML-выгрузка или проект EDT. Файл `.cf` читается через `1C_Studio_cli` из
[onec-studio](https://github.com/adxamjon97/onec-studio/releases): переименуйте её в `edtconv` и положите рядом с программой.

## Участие

Разработка идёт открыто, в этом репозитории: [CONTRIBUTING.md](CONTRIBUTING.md), [план](TODO.md), [изменения](CHANGELOG.md).
Об уязвимостях — по [SECURITY.md](SECURITY.md).

## Лицензия

[MIT](LICENSE-MIT) или [Apache-2.0](LICENSE-APACHE) на выбор. У шрифтов в `studio/fonts` свои [лицензии](studio/fonts/README.md).

«1С» и «1С:Предприятие» — товарные знаки ООО «1С». Проект независимый и с фирмой «1С» не связан.
