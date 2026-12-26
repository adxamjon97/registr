<p align="center"><img src="docs/logo/registr.svg" width="96" alt="Registr"></p>

<h1 align="center">Registr</h1>

<p align="center">BSL tilida yozilgan biznes dasturlari uçun oçiq muhit: 1C konfiguratsiyalarini 1C platformasisiz işlatadi.</p>

<p align="center">
<a href="https://github.com/adxamjon97/registr/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/registr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/registr/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/registr" alt="Release"></a>
<a href="#litsenziya"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Özbekça</b></p>

> **Prototip.** Hozirça haqiqiy hisobni unda yuritmang. Natijalar haqiqiy 1C platformasi bilan soliştirilmagan.

Registr 1C:Enterprise konfiguratsiyasining XML çiqarmasini öqiydi va işlatadi: modullar, sörovlar, hujjatlar, registrlar,
formalar va hisobotlar. U Rust'da yozilgan bitta dastur, baza SQLite fayli yoki PostgreSQL. Noldan yozilgan: 1C kodi
köçirilmagan va dekompilyatsiya qilinmagan.

<p align="center"><img src="docs/screens/module.png" width="49%" alt="Konfiguratsiya moduli"> <img src="docs/screens/object.png" width="49%" alt="Hujjat sahifasi"></p>

## Örnatiş

Tayyor dasturlar [relizlar sahifasida](https://github.com/adxamjon97/registr/releases): Windows (x64, ARM64), macOS
(Apple silicon, Intel), Linux (`.deb`, `.tar.gz`). Ular hali imzolanmagan, şuning uçun Windows va macOS birinçi oçilişda ogohlantiradi.

Hamma tizimlar, konteyner, nginx va nusxa oliş: [docs/ornatish.md](docs/ornatish.md).

Manbadan yiğiş uçun [Rust](https://rustup.rs) kerak:

```sh
git clone https://github.com/adxamjon97/registr && cd registr
cargo build --release                      # target/release/registr
cd studio && cargo run --release           # oyna
```

## Tez boşlaş

Repoda kiçik savdo konfiguratsiyasi bor, [examples/savdo](examples/savdo):

```sh
registr meta  examples/savdo               # nima öqilgani
registr forms examples/savdo shop.db       # har formani oçib, xatolarni körsatadi
registr-studio --enterprise examples/savdo shop.db      # oynada işlaş
```

## Hujjatlar

- [Batafsil qöllanma](docs/uz/qollanma.md): buyruqlar, fayllar, har obyekt turi va çeklovlar
- [1C platformasi bilan taqqoslaş](docs/1C-ANALIZ.md) (rusça)
- [Reja](TODO.md), [özgarişlar](CHANGELOG.md), [hissa qöşiş](CONTRIBUTING.md)

## Litsenziya

[MIT](LICENSE-MIT) yoki [Apache-2.0](LICENSE-APACHE), tanlaş sizdan. `studio/fonts` dagi şriftlarning öz [litsenziyalari](studio/fonts/README.md) bor.

«1С» va «1С:Предприятие» ООО «1С» kompaniyasining tovar belgilari. Loyiha mustaqil, 1C bilan boğliq emas.
