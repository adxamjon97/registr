<p align="center"><img src="docs/logo/registr.svg" width="96" alt="Registr"></p>

<h1 align="center">Registr</h1>

<p align="center"><b>Открытая система предприятия</b></p>

<p align="center">Альтернатива «1С:Предприятию» с открытым кодом: выполняет конфигурации 1С на BSL без платформы 1С.</p>

<p align="center">
<a href="https://github.com/adxamjon97/registr/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/registr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/registr/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/registr" alt="Release"></a>
<a href="#лицензия"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center"><a href="https://ochiqregistr.uz/ru/"><b>ochiqregistr.uz</b></a> · <a href="https://github.com/adxamjon97/registr/releases/latest">Скачать</a> · <a href="https://ochiqregistr.uz/docs/ru/index.html">Документация</a> · <a href="https://ochiqregistr.uz/docs/ru/standards/index.html">Стандарты</a> · <a href="https://ochiqregistr.uz/docs/ru/solutions/index.html">Готовые решения</a></p>

<p align="center"><a href="README.md">English</a> · <b>Русский</b> · <a href="README.uz.md">Özbekça</a></p>

> **Ранняя версия.** Настоящий учёт в ней пока не вести. Из наших 202 вопросов об арифметике, датах, порядке, остатках и суммах 186 получают
> тот же ответ, что в 1С:Предприятии 8.5.4.2072. На восемь отказалась ответить сама 1С, шесть расходятся в последних цифрах длинных дробей,
> два в порядке слов, которые различаются только заглавной буквой ([bench](bench/README.md)). Настоящая фирма в ней ещё не работала.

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

Готовые программы есть на [странице выпусков](https://github.com/adxamjon97/registr/releases) и на [ochiqregistr.uz](https://ochiqregistr.uz/ru/): Windows x64
(установщик, `.zip`), Linux x86_64 (`.deb`, `.rpm`, `.tar.gz`). Сертификата у них пока нет, поэтому Windows предупреждает при первом
запуске; проверьте файлы по `SHA256SUMS`. Для macOS пакета пока нет, соберите из исходников.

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

Подходит своя XML-выгрузка или проект EDT. Файл `.cf` читается программой командной строки
из [1Studio](https://github.com/adxamjon97/1studio/releases): переименуйте её в `edtconv` и положите рядом с `registr`.

## Участие

Разработка идёт открыто, в этом репозитории: [CONTRIBUTING.md](CONTRIBUTING.md), [план](TODO.md), [изменения](CHANGELOG.md).
Об уязвимостях — по [SECURITY.md](SECURITY.md).

## Лицензия

[MIT](LICENSE-MIT) или [Apache-2.0](LICENSE-APACHE) на выбор. У шрифтов в `studio/fonts` свои [лицензии](studio/fonts/README.md).

«1С» и «1С:Предприятие» — товарные знаки ООО «1С». Проект независимый и с фирмой «1С» не связан.
