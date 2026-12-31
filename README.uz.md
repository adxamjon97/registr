<p align="center"><img src="docs/logo/registr.svg" width="96" alt="Registr"></p>

<h1 align="center">Registr</h1>

<p align="center"><b>Oçiq korxona tizimi</b></p>

<p align="center">«1С:Предприятие» ga oçiq kodli muqobil: BSL tilida yozilgan 1C konfiguratsiyalarini 1C platformasisiz işlatadi.</p>

<p align="center">
<a href="https://github.com/adxamjon97/registr/actions/workflows/ci.yml"><img src="https://github.com/adxamjon97/registr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
<a href="https://github.com/adxamjon97/registr/releases"><img src="https://img.shields.io/github/v/release/adxamjon97/registr" alt="Release"></a>
<a href="#litsenziya"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
</p>

<p align="center"><a href="https://ochiqregistr.uz/uz/"><b>ochiqregistr.uz</b></a> · <a href="https://github.com/adxamjon97/registr/releases/latest">Yuklab oliş</a> · <a href="https://ochiqregistr.uz/docs/uz/index.html">Hujjatlar</a> · <a href="https://ochiqregistr.uz/docs/uz/standards/index.html">Standartlar</a> · <a href="https://ochiqregistr.uz/docs/uz/solutions/index.html">Tayyor yeçimlar</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <b>Özbekça</b></p>

> **Ilk versiya.** Hozirça haqiqiy hisobni unda yuritmang. Arifmetika, sana, tartib, qoldiq va summalar böyiça 202 savolimizdan 186 tasida
> javob 1C:Enterprise 8.5.4.2072 bilan bir xil. 8 tasiga 1C'ning özi javob bermadi, 6 tasida uzun kasrning oxirgi raqamlari, 2 tasida faqat
> boş harfi bilan farq qiladigan sözlar tartibi boşqa ([bench](bench/README.md)). Haqiqiy firma unda hali işlamagan.

Registr 1C:Enterprise konfiguratsiyasining XML çiqarmasini öqiydi va işlatadi: modullar, sörovlar, hujjatlar, registrlar,
formalar va hisobotlar. U Rust'da yozilgan bitta dastur, baza SQLite fayli yoki PostgreSQL. Noldan yozilgan: 1C kodi
köçirilmagan va dekompilyatsiya qilinmagan.

<p align="center"><img src="docs/screens/module.png" width="49%" alt="Konfiguratsiya moduli"> <img src="docs/screens/object.png" width="49%" alt="Hujjat sahifasi"></p>

## Örnatiş

Tayyor dasturlar [relizlar sahifasida](https://github.com/adxamjon97/registr/releases) va [ochiqregistr.uz](https://ochiqregistr.uz/uz/) saytida: Windows x64 (örnatuvçi,
`.zip`), Linux x86_64 (`.deb`, `.rpm`, `.tar.gz`). Ularda hali sertifikat yöq, şuning uçun Windows birinçi oçilişda ogohlantiradi; fayllarni
`SHA256SUMS` bilan tekşiring. macOS uçun paket hali yöq, manbadan yiğing.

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

- [Saytdagi hujjatlar](https://ochiqregistr.uz/docs/uz/index.html): til spravoçnigi, dasturçi yöriqnomasi, standartlar, tayyor yeçimlar, örnatiş
- [Batafsil qöllanma](docs/uz/qollanma.md): buyruqlar, fayllar, har obyekt turi va çeklovlar
- [1C platformasi bilan taqqoslaş](docs/1C-ANALIZ.md) (rusça)
- [Reja](TODO.md), [özgarişlar](CHANGELOG.md), [hissa qöşiş](CONTRIBUTING.md)

## Litsenziya

[MIT](LICENSE-MIT) yoki [Apache-2.0](LICENSE-APACHE), tanlaş sizdan. `studio/fonts` dagi şriftlarning öz [litsenziyalari](studio/fonts/README.md) bor.

«1С» va «1С:Предприятие» ООО «1С» kompaniyasining tovar belgilari. Loyiha mustaqil, 1C bilan boğliq emas.
