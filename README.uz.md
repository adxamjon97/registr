<p align="center"><img src="docs/logo/registr.svg" width="96" alt="Registr"></p>

<h1 align="center">Registr</h1>

<p align="center">BSL tilida yozilgan biznes dasturlari uchun ochiq muhit: 1C konfiguratsiyalarini 1C platformasisiz ishlatadi.</p>

<p align="center">
<a href="https://github.com/adxamjon97/registr/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/registr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/registr/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/registr" alt="Release"></a>
<a href="#litsenziya"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Oʻzbekcha</b></p>

> **Prototip.** Hozircha haqiqiy hisobni unda yuritmang. Natijalar haqiqiy 1C platformasi bilan solishtirilmagan.

Registr 1C:Enterprise konfiguratsiyasining XML chiqarmasini o'qiydi va ishlatadi: modullar, so'rovlar, hujjatlar, registrlar,
formalar va hisobotlar. U Rust'da yozilgan bitta dastur, baza SQLite fayli yoki PostgreSQL. Noldan yozilgan: 1C kodi
ko'chirilmagan va dekompilyatsiya qilinmagan.

<p align="center"><img src="docs/screens/module.png" width="49%" alt="Konfiguratsiya moduli"> <img src="docs/screens/object.png" width="49%" alt="Hujjat sahifasi"></p>

## O'rnatish

Tayyor dasturlar [relizlar sahifasida](https://github.com/adxamjon97/registr/releases): Windows (x64, ARM64), macOS
(Apple silicon, Intel), Linux (`.deb`, `.tar.gz`). Ular hali imzolanmagan, shuning uchun Windows va macOS birinchi ochilishda ogohlantiradi.

Manbadan yig'ish uchun [Rust](https://rustup.rs) kerak:

```sh
git clone https://github.com/adxamjon97/registr && cd registr
cargo build --release                      # target/release/registr
cd studio && cargo run --release           # oyna
```

## Tez boshlash

Repoda kichik savdo konfiguratsiyasi bor, [examples/savdo](examples/savdo):

```sh
registr meta  examples/savdo               # nima o'qilgani
registr forms examples/savdo shop.db       # har formani ochib, xatolarni ko'rsatadi
registr-studio --enterprise examples/savdo shop.db      # oynada ishlash
```

## Hujjatlar

- [Batafsil qo'llanma](docs/uz/qollanma.md): buyruqlar, fayllar, har obyekt turi va cheklovlar
- [1C platformasi bilan taqqoslash](docs/1C-ANALIZ.md) (ruscha)
- [Reja](TODO.md), [o'zgarishlar](CHANGELOG.md), [hissa qo'shish](CONTRIBUTING.md)

## Litsenziya

[MIT](LICENSE-MIT) yoki [Apache-2.0](LICENSE-APACHE), tanlash sizdan. `studio/fonts` dagi shriftlarning o'z [litsenziyalari](studio/fonts/README.md) bor.

«1С» va «1С:Предприятие» ООО «1С» kompaniyasining tovar belgilari. Loyiha mustaqil, 1C bilan bog'liq emas.
