<p align="center"><img src="docs/logo/registr.svg" width="96" alt="Registr"></p>

<h1 align="center">Registr</h1>

<p align="center"><b>Open enterprise system</b></p>

<p align="center">An open-source alternative to 1C:Enterprise: runs configurations written in BSL without the 1C platform.</p>

<p align="center">
<a href="https://github.com/adxamjon97/registr/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/registr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/registr/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/registr" alt="Release"></a>
<a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center"><a href="https://ochiqregistr.uz/en/"><b>ochiqregistr.uz</b></a> · <a href="https://github.com/adxamjon97/registr/releases/latest">Download</a> · <a href="https://ochiqregistr.uz/docs/en/index.html">Documentation</a> · <a href="https://ochiqregistr.uz/docs/en/standards/index.html">Standards</a> · <a href="https://ochiqregistr.uz/docs/en/solutions/index.html">Ready solutions</a></p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a> · <a href="README.uz.md">Özbekça</a></p>

> **Early version.** Do not keep real accounting in it yet. Of our 202 questions on arithmetic, dates, sorting, balances and sums, 186 get
> the same answer as in 1C:Enterprise 8.5.4.2072. Eight were refused by 1C itself, six differ in the last digits of long fractions, two in
> the order of words that differ only by a capital letter ([bench](bench/README.md)). A real company has not worked in it yet.

Registr reads the XML dump of a 1C:Enterprise configuration and runs it: modules, queries, documents, registers, forms and
reports. It is one Rust program with an SQLite file, or PostgreSQL. It is written from scratch: no 1C code is copied or decompiled.

<p align="center"><img src="docs/screens/module.png" width="49%" alt="A module of the configuration"> <img src="docs/screens/object.png" width="49%" alt="A page of a document"></p>

## Features

- **Language:** BSL with Russian and English keywords, `Execute` and `Eval`, background and scheduled jobs.
- **Data:** catalogs, documents, enums, constants, exchange plans; accumulation, information, accounting and calculation registers.
- **Queries:** the 1C query language with virtual tables, translated to SQL.
- **Forms and reports:** managed forms from `Form.xml`, data composition reports, charts, spreadsheets saved as PDF, XLSX, HTML and PNG.
- **Rights:** users, roles and row-level restrictions.
- **Studio:** a window with the list of bases, a configurator with a debugger, and the user's workplace.

What works for each kind of object, and what does not, is in the [guide](docs/uz/qollanma.md) (in Uzbek).

## Install

Ready programs are on the [releases page](https://github.com/adxamjon97/registr/releases):

| System | File |
|---|---|
| Windows 10/11, x64 | `registr-<version>-windows-<arch>-setup.exe` or `.zip` |
| Debian, Ubuntu | `registr_<version>_<arch>.deb` |
| Fedora, openSUSE | `registr-<version>.<arch>.rpm` |
| Other Linux | `registr-<version>-linux-<arch>.tar.gz` |

The same files are on [ochiqregistr.uz](https://ochiqregistr.uz/en/). They have no certificate yet, so Windows warns at the first start;
check them with `SHA256SUMS`. There is no package for macOS yet: build from source.

From source, with [Rust](https://rustup.rs):

```sh
git clone https://github.com/adxamjon97/registr && cd registr
cargo build --release                      # target/release/registr
cd studio && cargo run --release           # the window
```

## Quick start

The repository has a small trading configuration, [examples/savdo](examples/savdo):

```sh
registr meta  examples/savdo               # what was read
registr forms examples/savdo shop.db       # open every form, show errors
registr-studio --enterprise examples/savdo shop.db      # work in the window
```

Your own configuration can be an XML dump or an EDT project. A `.cf` file is read too, with the command
line program of [1Studio](https://github.com/adxamjon97/1studio/releases), renamed to `edtconv` and put next to `registr`.

## Documentation

| | |
|---|---|
| [Site](https://ochiqregistr.uz/docs/en/index.html) | reference of the language, guide for developers, standards, ready solutions, installation (English, Russian, Uzbek) |
| [Guide](docs/uz/qollanma.md) | commands, files of the source, every kind of object, limits (Uzbek) |
| [1C platform and Registr](docs/1C-ANALIZ.md) | feature by feature: done, partly, not yet (Russian) |
| [Roadmap](TODO.md) | tasks by stages (Russian, Uzbek) |
| [Changelog](CHANGELOG.md) | what changed |

## Contributing

Work goes on in the open, in this repository. Start with [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities as
[SECURITY.md](SECURITY.md) says.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice. The fonts in `studio/fonts` have their own
[licences](studio/fonts/README.md).

1C and 1C:Enterprise are trademarks of 1C LLC. This project is independent and is not affiliated with or endorsed by 1C.
