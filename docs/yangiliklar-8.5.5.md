# 1C 8.5.1, 8.5.4, 8.5.5, 8.5.6 yangiliklari va Registr uçun taklif

Sana: 2026-12-26. Kod shu kundagi holatda `src` va `studio/src` böyiça qidirildi, dastur işga tuşirilmadi.

## 0. Qisqa xulosa
1. 8.5.1 çiqqan. 8.5.4 ham çiqqan (2026-12-01). **8.5.5 va 8.5.6 hali çiqqani topilmadi**, faqat e'lon qilingan.
2. 8.5.5 ning eng katta yangiligi gRPC. OAuth 8.5.5 dan 8.5.6 ga köçgan.
3. 1C blogida MCP, Kafka, CBOR, Parquet, foydalanişdan kelib çiqib interfeys taklif qiliş haqida e'lon topilmadi. Bu yerda oldinga çiqiş mumkin.
4. Eng foydali birinçi uç iş: token bilan kiriş (JWT, OIDC), MCP server (faqat öqiş), kartoçkalar (erkin sahifaning birinçi qadami).

Belgilar. **Hozir / keyin / yöq**: muhimligi. **S** bitta joyda kiçik iş, **M** bir neça fayl, **L** yangi katta qism. **tekşirilmagan**: manbadan yoki sinovdan tasdiq yöq. Havolasiz "Taklif" ustunlari bizning fikrimiz.

## 1. Versiyalar holati
| Versiya | Holati | Manba |
|---|---|---|
| 8.5.1 | Çiqqan: yakuniy reliz e'loni 2025-12-25. Yangi interfeys "Версия 8.5" | [blog röyxati][list], [özgarişlar][upd851] |
| 8.5.2, 8.5.3 | Çiqmagan, rejasi 8.5.4 ga qöşilgan | [infostart][r854] |
| 8.5.4 | Sinov relizi 2026-05-04 (yiğma 8.5.4.1306). Yangi versiya e'loni 2026-12-01. Yakuniy reliz 2026-11-25, 8.5.4.2072 (7-bölim) | [sinov][t854], [versiya][r854] |
| 8.5.5 | Faqat e'lon. 26 vazifadan 16 tasi tayyor, 7 tasi keyingi versiyaga köçgan, 3 tasi rejada (2026-02-26 holati) | [reja][plan855] |
| 8.5.6 | Faqat e'lon. Röyxatda 22 vazifa, 21 tasi "выполнена". Bu iş bitgani, reliz çiqqani emas | [reja][plan856] |

**Oçilmagan yoki töliq öqilmagan:** `dl03.1c.ru` da 8.5.5 sahifasi; ITS'dagi 8.5.4 hujjati; ITS'dagi "Новый интерфейс 8.5" kitobining mundarijadan boşqa matni; БСП "Центр мониторинга" matni; infostart'ning ayrim xabarlari. 8.5.1 özgarişlar sahifasining oxirgi qismi öqilmadi. Şuning uçun kartoçka xossalarining aniq nomlari **tekşirilmagan**.

8.5.5 va 8.5.6 dagi nomlar e'londan olindi, relizda özgarişi mumkin: 1C maqolalarda töliq tavsif relizda böladi deydi. Blog havolasi ba'zan maqola örniga umumiy röyxatni oçadi; unda manzil oxiriga `?sphrase_id=819089` qöşilsa, maqola çiqadi.

## 2. Nima yangi, bizda bormi, nima qilamiz
### 2.1. Til va tekşiriş
| Yangilik | Holat | Bizda | Taklif | Qaçon, hajm |
|---|---|---|---|---|
| `Новый Обещание`, `Завершить(Значение)`, `ЗавершитьСОшибкой(ИнформацияОбОшибке)`: ikkalasi Булево qaytaradi. [Manba](https://wonderland.v8.1c.ru/blog/razvitie-tipa-obeshchanie/) | 8.5.6 e'lon | Qisman: `src/wait.rs` da `Обещание` bor (`open`, `settle`), lekin `Новый` va ikki metod tilga oçilmagan | Tayyor mexanizmga konstruktor va ikki metod | hozir, S |
| `ИСтр(<ИсходнаяСтрока>, <КодЯзыка>, <ДополнительныйКлюч>)`, `Язык.Словарь`, `Конфигурация.РежимТекстовИнтерфейсаНаРазныхЯзыках`. [Manba](https://wonderland.v8.1c.ru/blog/razvitie-mekhanizmov-lokalizatsii/) | 8.5.6 e'lon | Yöq. `НСтр` bor, öz tarjimamiz `src/tr.rs` | Luğat XML ini öqiş, `ИСтр`. Luğat formati relizdan keyin aniq böladi | keyin, M |
| Platformani özbek tiliga ögiriş. [Manba][plan856] | 8.5.6 rejada, "выполнена" | Bor: oyna özbek, rus, ingliz (`src/tr.rs`, `src/langs.rs`) | Bizda hozirdan işlaydi | tayyor |
| `Очередь`: hujjat ötkazişning bir qismi darhol, qolgani fonda. FIFO va tranzaksiya bilan. [Manba 1][r854], [manba 2][t854] | 8.5.4 çiqqan | Yöq. Fon işlari bor: `src/jobs.rs` | Bazada navbat jadvali: hujjat bilan bitta tranzaksiyada yoziladi, işçi oladi. Metodlar nomi tekşirilmagan | hozir, M |
| `АВТОНОМЕРЗАПИСИ()` hamma СУБД uçun. [Manba][t854] | 8.5.4 çiqqan | Bor: `src/query.rs` (`ROW_NUMBER`) | — | tayyor |
| Test qamrovi: «Анализ покрытия кода», `.ccf` va SonarQube uçun XML. [Manba](https://infostart.ru/journal/news/mir-1s/novye-vozmozhnosti-dlya-testirovaniya-v-1s-8-5-5-analiz-pokrytiya-koda_2696648/) | 8.5.5 e'lon | Yöq. Asos bor: `src/debug.rs`, `src/profile.rs` | Bajarilgan qatorlarni belgilab, SonarQube XML va muharrirda rang | keyin, S |
| Avtotest: `ТестируемаяФорма.ПолучитьПредставлениеМеню`, `ОтображаетсяСообщениеПользователю`, `ПолучитьТекстСообщенияПользователю`, `ТестируемоеОкноКлиентскогоПриложения.ПолучитьБлокирующееОкно`. [Manba](https://wonderland.v8.1c.ru/blog/razvitie-avtomatizirovannogo-testirovaniya-v-versii-8-5-5/) | 8.5.5 e'lon | Yöq. Rust tomonda oyna testlari bor | Avval `ТестируемоеПриложение` asosi kerak | keyin, L |

### 2.2. Forma, röyxat, interfeys
| Yangilik | Holat | Bizda | Taklif | Qaçon, hajm |
|---|---|---|---|---|
| Kartoçka: forma guruhi va tugma kartoçka körinişida. [Mundarija][ui85], [özgarişlar][upd851] | 8.5.1 çiqqan | Yöq (`studio/src/forms.rs`) | Guruhni ramka va fon bilan çiziş. XML dagi xossa nomini haqiqiy dump'dan oliş | hozir, S |
| Mobil jadvalning uç körinişi: jadval, röyxat, kartoçkalar. [Manba][upd851] | 8.5.1 çiqqan | Yöq (`studio/src/list.rs` faqat jadval) | Kompyuterda ham: jadval / kartoçka tugmasi, tor oynada özi ötadi | hozir, M |
| Dialog oynada yoki tabda oçiş, tabni mahkamlaş. [Manba][ui851], [mundarija][ui85] | 8.5.1 çiqqan | Tablar bor: `studio/src/work/tabs.rs`. Mahkamlaş alohida körilmadi: tekşirilmagan | Mahkamlaşni qöşiş | hozir, S |
| Ixçam rejim va forma masştabi: "обычный, компактный, обычный если возможно". [Manba][ui851] | 8.5.1 çiqqan | Ziçlik sozlamasi yöq, tema bor: `studio/src/look.rs` | Uç ziçlik, foydalanuvçi sozlamasida | hozir, S |
| `ВажностьПриОтображении` (tugma), `РежимВыделения=Одиночный`, `АвтоШиринаВТаблице=ПоДанным`, `ПолучитьСтрокиДляОбработки()`. [Manba][ui851] | 8.5.1 çiqqan | Kod böyiça ayrim nomlar bor (`src/enums.rs`, `src/aspects.rs`), işlaşi tekşirilmagan; oxirgi metod yöq | Muhimligi past tugma tor oynada «Ещё» ga tuşadi | hozir, S |
| Yiğilgan guruh örnida tanlangan element. [Manba][ui851] | 8.5.1 çiqqan | Töliq tekşirilmagan | Yiğilganda "Yetkaziş: Toşkent, 26.12" kabi bir qator | hozir, S |
| Köp sozlamali hisobot: `СоздатьЭлементыФормыПользовательскихНастроек` ga `КоличествоНесворачиваемыхСтрок` (standart 2). [Manba](https://wonderland.v8.1c.ru/blog/vyvod-bolshogo-kolichestva-polzovatelskikh-nastroek-v-formakh/) | 8.5.5 e'lon, 8.5.1 dan boşlab ham beriladi | Yöq | Ikki qatordan ortiği yiğiladi, holati saqlanadi | keyin, S |
| Kiritiş maydonida imlo tekşiriş. [Manba][plan856] | 8.5.6 e'lon | Yöq | OS luğati; özbek yangi alifbosi uçun luğat alohida iş | keyin, M |
| Word, Excel, OpenDocument köriş: 8.5.4 da LibreOffice orqali. [Manba][t854]. МойОфис 8.5.5, MS Office 8.5.6. [Manba][plan855], [manba][plan856] | aralaş | Yöq | Örnatilgan dasturda oçiş yetadi | keyin, S |
| Dinamik röyxat uçun yangi til yoki sörov imkoniyati | Öqilgan sahifalarda topilmadi | Sahifalaş: `src/feed.rs`, qidiruv: `src/find.rs` | — | — |

### 2.3. Integratsiya
| Yangilik | Holat | Bizda | Taklif | Qaçon, hajm |
|---|---|---|---|---|
| gRPC: `GRPCКлиент`, `GRPCГруппаСервисов`, `ПакетProtobuf`; tur modeli XDTO'ga öxşaş. Oqim haqida gap yöq. [Manba](https://wonderland.v8.1c.ru/blog/podderzhka-protokola-grpc/) | 8.5.5 e'lon | Yöq. XDTO bor: `src/xdto.rs` | 3.3 bölim | keyin, L |
| Mijozda OAuth autentifikatsiyasini yaxşilaş. Tafsilot e'lon qilinmagan. [Manba][plan856] | 8.5.6 rejada, "выполнена" | Yöq (`src/login.rs`, `src/users.rs` faqat parol) | 3.1 bölim | hozir, M |
| JWT: `ТокенДоступа` (`Подписать`, 8.3.21 dan). [Misol][jwtforum]. 8.5 da yangi JWT e'loni topilmadi | eski | Yöq. `src/mail.rs` da faqat poçta uçun tayyor token | 3.2 bölim | hozir, S |
| WebSocket mijozi: `WebSocketКлиентСоединения`, `WebSocketКлиенты` 8.3.27 dan. [Manba][upd851]. Kengaytmada ham işlaşi 8.5.5 da. [Manba][ext855] | aralaş | Faqat tur nomi: `src/metadata.rs` | `tungstenite` 0.30.0 (MIT/Apache) yoki `src/http.rs` ustida özimiz. `Обещание` bilan birga | keyin, M |
| Xavfsizlik hodisalarini SIEM ga: CEF yoki JSON; fayl, TCP, UDP, HTTP(S). [Manba](https://wonderland.v8.1c.ru/blog/integratsiya-platformy-s-vneshnimi-siem-sistemami/) | 8.5.6 e'lon | Jurnal bor: `src/journal.rs`, taşqariga yuboriş yöq | JSON qatorlar fayli va HTTP yuboriş | keyin, S |
| Hamkorlik tizimi: qonğiroq matni va konspekti, botlar kengaytmada. [Manba][plan855], [manba][ext855] | 8.5.5 e'lon | Yöq | Alohida server kerak. Örniga Telegram bot namunasi (HTTP tayyor) | yöq |
| Kafka | 8.5.x röyxatlarida topilmadi | Yöq | Navbatga HTTP ulagiç yetadi | yöq |

### 2.4. Sun'iy intellekt
| Yangilik | Holat | Bizda | Taklif | Qaçon, hajm |
|---|---|---|---|---|
| 1С:Напарник 1C:EDT içida: kod töldiriş, izohdan funksiya, xatoni tuşuntiriş va tuzatiş, buyruq böyiça özgartiriş. [Manba](https://wonderland.v8.1c.ru/blog/1s-naparnik-v-1s-edt-menshe-rutiny-bolshe-produktivnosti/) | EDT da işlaydi | Yöq | 4.2 bölim | hozir, M |
| Konfiguratorda yordamçi | DevCon 2026 qatnaşçisi "bölmaydi" deb yozgan. [Manba][devcon] (rasmiy bayonot emas) | Studiya özimizniki | Biz konfiguratorda beramiz | hozir, M |
| Oddiy foydalanuvçi uçun yordamçi: hisobot tuziş, hujjat kiritiş | Rejada, öşa eslatma. [Manba][devcon] | Yöq | 4.3 bölim | keyin, M |
| MCP | Rasmiy 1C server topilmadi, begona vositalar köp. [Şarh](https://infostart.ru/public/2829869/) | Yöq | 4.1 bölim | hozir, M |
| Nutqni taniş va öqiş mahalliy tarmoqda. [Manba][t854] | 8.5.4 çiqqan | Yöq | Mahalliy model katta, özbekça sifati tekşirilmagan | keyin, L |

### 2.5. Xavfsizlik, administrator, tezlik, mobil
| Yangilik | Holat | Bizda | Taklif | Qaçon, hajm |
|---|---|---|---|---|
| PIN bilan kiriş: umri va xato urinişlar soni sozlanadi. [Manba](https://wonderland.v8.1c.ru/blog/vkhod-po-pin-kodu/) | 8.5.5 e'lon | Yöq | Kassa uçun qulay. PIN kalitni OS omborida oçadi, bazaga yozilmaydi | keyin, M |
| Faol seanslar: foydalanuvçi boşqa qurilmalardagi seanslarini uzadi. [Manba](https://wonderland.v8.1c.ru/blog/administrirovanie-aktivnykh-sessiy/) | 8.5.5 e'lon | Administrator uçun bor: `src/sessions.rs` | Profil oynasiga "Boşqa seanslarni uz" | hozir, S |
| «Анализ использования прав доступа»: kerakli eng kam huquq va «Подбор ролей». [Manba](https://infostart.ru/journal/news/mir-1s/v-1s-predpriyatii-8-5-5-planiruyut-dobavit-analiz-ispolzovaniya-prav-dostupa_2710955/) | 8.5.5 e'lon | Yöq. Tekşiruv bitta joyda: `src/rights.rs`, `src/access.rs` | Yozib boriş rejimi: qaysi huquq söraldi, qaysi yetmadi, qaysi rol beradi | hozir, M |
| Taxmin qilib kirişdan himoya, sizgan parollar tekşiruvi. [Manba][r854] | 8.5.4 çiqqan | Kutiş bor: `src/users.rs`, `src/service.rs` (429). Parol röyxati yöq | Kiçik mahalliy röyxat | keyin, S |
| Bazani töxtovsiz yangilaş: faqat özgargan jadval vaqtinça yopiladi. 1C da КОРП litsenziya kerak. [Manba](https://wonderland.v8.1c.ru/blog/obnovlenie-informatsionnoy-bazy-bez-prostoev-i-drugie-dorabotki/) | 8.5.4 çiqqan | Yöq (`src/schema.rs`) | Yangi ustun, keyin kod, keyin eski ustun öçadi | keyin, L |
| Konfiguratsiya özgarişini nazorat; kengaytma nimani özgartirişini oldindan köriş: `ПолучитьИнформациюОбИзменениях`. [Manba](https://wonderland.v8.1c.ru/blog/razvitie-tekhnologii-rasshireniy/) | 8.5.6 e'lon | Kengaytma yöq (`src/own.rs` "yöq" deb javob beradi) | Kengaytma bilan birga | keyin, S |
| Konfigurator qidiruvi 8–15 marta, fayldan töliq yuklaş 8 marta, qisman 3,5 marta tez (1C ölçovi). [Manba](https://wonderland.v8.1c.ru/blog/optimizatsii-v-versii-8-5-5-uskorenie-poiska-v-konfiguratore-po-bolshim-konfiguratsiyam-optimizatsiya/) | 8.5.5 e'lon | Studiya yuklaş va qidiruvida parallel iş topilmadi (`thread::scope` faqat `src/fast.rs`, `src/columns.rs` da) | `std::thread::scope` bilan fayllarni bölib öqiş | hozir, S |
| Mobil: Аврора uçun komponenta, NFC, kriptografiya; `СредстваМультимедиа.ПоддерживаетсяФорматАудиозаписи`. [Manba](https://wonderland.v8.1c.ru/blog/razvitie-mobilnykh-tekhnologiy/) | 8.5.5 e'lon | Mobil yöq | Avval kompyuter | yöq |

Mayda yangiliklar, hammasi bizda yöq: ГОСТ Р 34.11-2012 xeşi ([8.5.4](https://wonderland.v8.1c.ru/blog/podderzhka-funktsiy-kheshirovaniya-gost-r-34-11-2012-vo-vstroennom-yazyke-informatsiya-o-platforme-k/), keyin, S); sörov konstruktori izohni saqlaydi va modullar köp oqimda tekşiriladi, `-JobsCount <N>` ([8.5.6](https://wonderland.v8.1c.ru/blog/uluchsheniya-dlya-razrabotchikov-vosstanovlenie-otkrytykh-okon-posle-perezapuska-konfiguratora-sokhr/); ikkinçisi hozir, S); rollar oynasida filtr ([8.5.5](https://wonderland.v8.1c.ru/blog/povyshenie-udobstva-raboty-s-rolyami-v-konfiguratore/), muharrir bilan birga); PostgreSQL xizmat işlari ([blog][list], keyin, S); 1С:Аналитика hisobotlari platformadan oçiladi ([8.5.4][t854], bizda 5.3 dagi sahifa); `ras` özi yurişi ([8.5.6](https://wonderland.v8.1c.ru/blog/povyshenie-udobstva-administrirovaniya-sistemy/), bizda klaster yöq).

## 3. Protokollar va formatlar
### 3.0. Qanday tanladik
Hozir yadroda (qöşimça imkoniyatlarsiz) 51 paket, özi bilan. Jadvaldagi son: kutubxonaning özi va hamma boğliqliklari, `cargo tree` bilan sanaldi, bir qismi bizda allaqaçon bölişi mumkin (Linux, 2026-12-26). Versiya va litsenziya crates.io dan.

| Kutubxona | Versiya | Litsenziya | Paketlar soni | Xulosa |
|---|---|---|---:|---|
| [ring](https://crates.io/crates/ring) | 0.17.14 | Apache-2.0 AND ISC | 0 yangi, allaqaçon bor | JWT imzosi uçun olamiz |
| [jsonwebtoken](https://crates.io/crates/jsonwebtoken) | 12.0.0 | MIT | 72 (`rust_crypto`), 34 (`aws_lc_rs`) | Zaxira yöl |
| [openidconnect](https://crates.io/crates/openidconnect) | 4.1.0 | MIT | 120 | Juda katta |
| [oauth2](https://crates.io/crates/oauth2) | 5.0.0 | MIT / Apache-2.0 | 66 (HTTP siz) | Kerak emas |
| [tonic](https://crates.io/crates/tonic) | 0.14.11 | MIT | 57 | Yetuk, lekin kodi kompilyatsiyada yasaladi |
| [connectrpc](https://crates.io/crates/connectrpc) | 0.10.0 | Apache-2.0 | 74 | Hali 1.0 emas |
| [h2](https://crates.io/crates/h2) | 0.4.21 | MIT | 19 | gRPC uçun yetarli asos |
| [protox](https://crates.io/crates/protox) + [prost-reflect](https://crates.io/crates/prost-reflect) | 0.10.0, 0.16.5 | MIT / Apache-2.0 | 29 | `.proto` ni işlaş vaqtida öqiş |
| [ciborium](https://crates.io/crates/ciborium) | 0.2.2 (2024-01) | Apache-2.0 | 15 | Sekin rivojlanadi |
| [minicbor](https://crates.io/crates/minicbor) | 2.3.1 | BlueOak-1.0.0 | — | Litsenziyasi röyxatimizda yöq |
| [rmp](https://crates.io/crates/rmp) | 0.8.15 | MIT | 3 | Kiçik |
| [parquet](https://crates.io/crates/parquet) | 60.3.0 | Apache-2.0 | 26 (`arrow` siz), 39 | Faqat ixtiyoriy imkoniyat |
| [arrow-ipc](https://crates.io/crates/arrow-ipc) | 60.3.0 | Apache-2.0 | 35 | Hozir kerak emas |
| [zstd](https://crates.io/crates/zstd) | 0.14.6 | BSD-3-Clause | 4 | Olamiz (C kodi, SQLite kabi yiğiladi) |
| [ruzstd](https://crates.io/crates/ruzstd) | 0.9.1 | MIT | 3 | Sof Rust, C siz yiğiş kerak bölsa |
| [rmcp](https://crates.io/crates/rmcp) | 3.17.0 | Apache-2.0 | 72 (stdio), 80 (HTTP) | Sinovda soliştiriş uçun |

### 3.1. OAuth2 va OpenID Connect
Taklif: tayyor `src/http_client.rs` ustida kiçik öz mijozimiz. Qoidalar [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) dan:

- Kompyuterdagi dastur ommaviy mijoz: PKCE şart, usuli `S256`.
- `password` turi taqiqlangan, implicit tavsiya qilinmaydi.
- Qaytiş manzili aniq soliştiriladi; faqat `localhost` da port özgarişi mumkin.
- Kiriş tizim brauzerida oçiladi, parol bizning oynaga yozilmaydi. `state` va `nonce` tekşiriladi.
- Özaro server işi uçun `client_credentials`.

Server tomoni: `registr http` avval **resurs server** böladi, ya'ni begona provayder (Keycloak, Entra, Google) tokenini tekşiradi. Öz avtorizatsiya serverini yoziş hozir kerak emas, bu katta xavfsizlik işi.

Tasodifiy son tayyor: `src/db.rs` tizimnikini oladi, Windows'da `BCryptGenRandom` (`docs/reja-2.md` H15 dagi "yöq" degan yozuv eskirgan). PKCE va kalit uçun faqat şu olinadi, `RandomState` ga qaytadigan zaxira yöli emas. TLS esa yöq: `src/service.rs` özi HTTP, oldida proksi bölişi şart.

1C da `Аутентификация…` xossalari foydalanuvçida turadi: `АутентификацияТокеномДоступа`, `АутентификацияOpenIDConnect`, naşr sozlamasi `default.vrd` dagi `accessTokenAuthentication`. [Misol](https://infostart.ru/public/2866664/)

```bsl
// Bizning taklif: 1C da bunday obyekt nomi topilmadi
Клиент = Новый КлиентOAuth("https://id.example.com", ИдентификаторКлиента);
Клиент.Области.Добавить("openid");
Ответ = Ждать Клиент.ВойтиАсинх();          // brauzer, PKCE
Запрос.ДобавитьТокенДоступа(Ответ.ТокенДоступа);
```

### 3.2. JWT
| Algoritm | Qaror |
|---|---|
| RS256, ES256, EdDSA | Tekşiriş va imzolaş. OIDC provayderlari uçun |
| HS256 | Faqat öz tokenimiz va 1C bilan moslik; kalit kamida 32 bayt |
| `none` | Heç qaçon. Kodda bunday tur umuman yöq |
| RS384/512, PS256, HS384/512 | Söralganda |

Xatolar röyxati ([RFC 8725](https://www.rfc-editor.org/rfc/rfc8725.html); yangi tahriri [RFC navbatida](https://datatracker.ietf.org/doc/draft-ietf-oauth-rfc8725bis/)):

1. `alg` tokendan olinmaydi. Ruxsat etilgan algoritm **kalitda** yoziladi, bitta kalit bitta algoritm uçun.
2. RS256 ni HS256 ga almaştiriş hujumi: oçiq kalit HMAC siri bölib qoladi. Kalit turi algoritmga mos kelmasa rad etiladi.
3. `iss`, `aud`, `exp` doim tekşiriladi, `nbf` bölsa u ham. Soat farqi 60 soniyagaça.
4. `kid` faqat kalitlar röyxatidan izlanadi, fayl yöli yoki SQL ga berilmaydi. `jku` va `x5u` manziliga borilmaydi.
5. JWT şifr emas: içiga sir yozilmaydi.
6. Kutubxona olinsa ham standartlari kam: `jsonwebtoken` da [`nbf` standart holatda tekşirilmaydi](https://docs.rs/jsonwebtoken/latest/jsonwebtoken/struct.Validation.html). Unda [`None` algoritmi yöq](https://docs.rs/jsonwebtoken/latest/jsonwebtoken/enum.Algorithm.html).
7. `rsa` paketi faqat 0.10.0 dan: eskisida [vaqt orqali kalit sizişi](https://rustsec.org/advisories/RUSTSEC-2023-0071) bor.

```bsl
// 1C nomlari: ТокенДоступа, Подписать, ДобавитьТокенДоступа
Токен = Новый ТокенДоступа;
Токен.Заголовки.Вставить("alg", "HS256");
Токен.Эмитент = "registr"; Токен.КлючСопоставленияПользователя = "Kassir";
Токен.ВремяСоздания = Сейчас; Токен.ВремяЖизни = 900;
Токен.Подписать(АлгоритмПодписиТокенаДоступа.HS256, Ключ);
// Bizniki: begona tokenni tekşiriş, algoritm röyxati majburiy
Данные = ПроверитьТокенДоступа(Текст, Ключи, "RS256,ES256", Эмитент, Получатель);
```

Xossalar [forum misolidan][jwtforum] olindi. `ВремяСоздания` ning ölçov birligi (UTC soniya) haqiqiy 1C da **tekşirilmagan**.

### 3.3. gRPC
| Yöl | Foydasi | Kamçiligi | Qaror |
|---|---|---|---|
| tonic | Eng keng tarqalgan | tokio, hyper, tower; konfiguratsiyadagi turlar esa faqat işlaş vaqtida ma'lum | yöq |
| connectrpc paketi | gRPC, gRPC-Web, Connect birga | 0.x, 74 paket | kuzatamiz |
| Connect protokoli, özimiz | Oddiy POST, HTTP/1.1 da ham işlaydi, tanasi JSON yoki protobuf. [Tavsif](https://connectrpc.com/docs/protocol) | Faqat Connect biladigan tomon bilan; oddiy gRPC server tuşunmaydi | **1-qadam**, M |
| h2 ustida öz gRPC mijoz va server | 1C, Go, Java bilan haqiqiy moslik | HTTP/2 va treylerlar kerak, sinovi köp | **2-qadam**, ixtiyoriy imkoniyat, L |

[gRPC](https://raw.githubusercontent.com/grpc/grpc/v1.6.5/doc/PROTOCOL-HTTP2.md) xabari 1 bayt siqiş belgisi, 4 bayt uzunlik va tanadan iborat, holati `grpc-status` treylerida keladi. Yozişning özi kiçik, qiyini HTTP/2. `tokio` PostgreSQL imkoniyati bilan allaqaçon yiğiladi (`Cargo.lock`).

Taklif: 1C nomlari `GRPCКлиент`, `GRPCГруппаСервисов`, `ПакетProtobuf` saqlanadi. Metod nomlari hujjat çiqmaguniça qotirilmaydi. Avval faqat oddiy sörov-javob, oqim keyin.

### 3.4. Almaşinuv formati: CBOR, MessagePack, Protobuf
| | CBOR | MessagePack | Protobuf |
|---|---|---|---|
| Standart | [RFC 8949](https://www.rfc-editor.org/rfc/rfc8949.html) | [oçiq tavsif](https://github.com/msgpack/msgpack/blob/master/spec.md) | Google tavsifi |
| Aniq önlik son | Bor: teg 4 | Yöq, öz kengaytma turi kerak | Yöq, satr yoki butun son |
| Sana | Bor: teg 0 va 1 | Bor: timestamp turi | Alohida tayyor xabar |
| Sxemasiz öqiş | Ha | Ha | Yöq |

**Qaror: CBOR.** Sababi önlik son: summa `f64` ga aylanmaydi. Kerakli qismi kiçik, `src/json.rs` yonida özimiz yozamiz (S). Protobuf faqat gRPC içida. JSON taşqi API uçun qoladi. MessagePack faqat kimdir sörasa.

```bsl
// 1C da CBOR yöq, nomlar ПрочитатьJSON / ЗаписатьJSON ga öxşatildi
ЗаписатьCBOR(Поток, Данные);
Данные = ПрочитатьCBOR(Поток);
Сжатые = СжатьДанные(ДвоичныеДанные, "zstd");
```

Yoyişda hajm çegarasi majburiy: kiçik fayl gigabaytga yoyilişi mumkin.

### 3.5. Katta jadval: CSV örniga nima
Öz ölçovimiz: 1 000 000 yasama savdo qatori, 6 ustun (kun, hujjat, tovar, ombor, miqdor, narx), bitta oqim, `zstd` 3-daraja, Linux. Haqiqiy bazada nisbat boşqaça böladi.

| Format | Hajmi, MB | CSV ga nisbatan |
|---|---:|---:|
| JSON | 178,0 | 200% |
| CSV | 89,0 | 100% |
| MessagePack, qatorma-qator | 78,1 | 88% |
| Arrow IPC + zstd | 16,4 | 18% |
| JSON + zstd | 15,8 | 18% |
| MessagePack + zstd | 14,6 | 16% |
| CSV + zstd | 13,6 | 15% |
| **Parquet + zstd** | **5,9** | **7%** |

Yoziş vaqti Parquet'da 0,15 s, CSV + zstd da 0,39 s. Faqat bir marta ölçandi. Arrow'da luğat kodlaş yoqilmagan edi, yoqilsa kiçrayadi (ölçanmagan).

**Qaror:**

- Taşqariga: **Parquet**, `parquet` imkoniyati ortida (standart yiğmada yöq). Power BI va DuckDB kabi tahlil dasturlari uçun (ularda oçib körilmagan). Apache özi uni [uzoq saqlaş uçun](https://arrow.apache.org/faq/) deydi, Arrow faylini esa bunday maqsadga emas.
- Hamma joyda kerak yengil yöl: CSV + zstd.
- Öz ustunli format taşqariga çiqarilmaydi: uni heç kim oça olmaydi. Içkarida `src/columns.rs` qoladi.
- Bitta sinov dasturi (Parquet, Arrow, zstd, MessagePack birga) 6,3 MB çiqdi, demak standart paketni sezilarli kattalaştiradi.

```bsl
Таблица.Записать("sotuv.parquet", "PARQUET");   // XLSX, PDF yönida: src/sheet_out.rs usuli
Запись = Новый ЗаписьТаблицыДанных("sotuv.csv.zst"); Запись.Записать(Выборка); // oqim bilan
```

## 4. Sun'iy intellekt
### 4.0. Umumiy qoidalar
1. **Standart holatda öçiq.** Administrator yoqadi, provayder va manzilni özi yozadi.
2. Birinçi yuborişdan oldin oyna: qayerga, nima ketadi, matnning özi. Rozilik provayder böyiça saqlanadi, istalgan payt qaytarib olinadi.
3. Model foydalanuvçidan köp narsa köra olmaydi: har sörov uning seansida, uning rollari va RLS bilan.
4. Model yozmaydi. U taklif beradi, odam körib tasdiqlaydi.
5. Kalitlar bazaga oçiq yozilmaydi: OS ombori ([keyring](https://crates.io/crates/keyring) 4.2.0, MIT/Apache) yoki serverda.
6. Bazadagi matn buyruq emas. Tovar nomiga "hammasini öçir" deb yozilgan bölsa ham, vosita çeklovi kodda turadi, modelga işonilmaydi.

### 4.1. MCP server: `registr mcp`
Joriy versiya **2026-07-28**, oldingisi 2025-11-25. [Özgarişlar](https://modelcontextprotocol.io/specification/2026-07-28/changelog):

- `initialize` va seanslar olib taşlangan: har sörov mustaqil. `server/discover` majburiy.
- Tasdiq söraş yangi usulda: server `input_required` qaytaradi, mijoz sörovni javob bilan takrorlaydi.
- Roots, Sampling, Logging eskirgan deb belgilangan; yangi serverga qöşilmaydi. HTTP+SSE ham eski.

[rmcp](https://github.com/modelcontextprotocol/rust-sdk/) rasmiy Rust SDK: 3.17.0 (2026-12-22), Apache-2.0, tokio ustida, 2026-07-28 va eski versiyalarni biladi. **Taklif:** protokol endi seanssiz va sodda, `src/service.rs` da işçilar, çegaralar va kiriş tayyor. Şuning uçun server tomonini özimiz yozamiz, rmcp mijozi bilan sinaymiz. Bu qimmatga tuşsa, rmcp `mcp` imkoniyati ortida olinadi. Eski mijozlar uçun 2025-11-25 `initialize` ham qoladi.

| Vosita | Nima beradi | Huquq |
|---|---|---|
| `metadata_search`, `metadata_get` | Obyekt, rekvizit, tur | Rol köradigan obyektlar |
| `query_check` | Sörov xatosi va ustun turlari, qatorsiz | Öqiş |
| `query_run` | Sörov, qator çegarasi (masalan 200) va vaqt çegarasi | Öqiş, RLS bilan |
| `report_run` | Tayyor hisobot varianti | Hisobot huquqi |
| `object_get` | Bitta obyekt | Öqiş |
| `code_search`, `code_check` | Modul matni, diagnostika | Faqat konfigurator rejimi |
| `object_propose` | **Yozmaydi**, qoralama yaratadi | Alohida yoqiladi |

- Yoziş: qoralama Registr oynasida farqi bilan çiqadi, tugmani odam bosadi. Mijoz dasturdagi "ha" yetarli hisoblanmaydi.
- Sörov matni faqat 1C sörov tili; SQL qabul qilinmaydi. Uni [bizning parser](../src/query.rs) tekşiradi.
- Kiriş: `stdio` da joriy foydalanuvçi va muhitdagi kalit; HTTP da OAuth tokeni, `aud` şu serverniki bölişi şart, metama'lumot RFC 9728 böyiça. [Talablar](https://modelcontextprotocol.io/specification/latest/basic/authorization)
- Jurnal (`src/journal.rs`): kim, qaysi vosita, sörov matni, neça qator, qança vaqt. Natija qiymatlari yozilmaydi.
- "Şaxsiy" deb belgilangan rekvizitlar (telefon, passport, maoş) standart holatda yaşiriladi.

### 4.2. Konfigurator paneli
- Tuşuntir, yoz, xatoni tuzat, sörovni tezlaştir, hujjat izohi yoz.
- Kontekst: joriy metod, xato matni, kerakli obyektlar tavsifi. Butun konfiguratsiya yuborilmaydi. Ma'lumot bazasi umuman kirmaydi.
- Halqa: model farq (diff) beradi → `src/form_check.rs` va studiyadagi tekşiruv (`studio/src/bsl.rs`) yuritiladi → xato bölsa modelga qaytadi, köpi bilan uç marta → odam qabul qiladi, bitta Ctrl+Z qaytaradi.
- Birinçi versiya: "Tuşuntir" va "Xatoni tuzat" (S–M).

### 4.3. Mijozdagi yordamçi: savol → sörov → jadval
1. "Dekabrda qaysi tovar kam sotildi?"
2. Model faqat metama'lumotni köradi va **sörov matnini** yozadi.
3. Registr uni tekşiradi, foydalanuvçi huquqi bilan **özi** bajaradi va jadvalni özi çizadi.
4. Sörov va davr doim körinadi, "hisobot qilib saqla" tugmasi bor.

Şu tartibda ma'lumot qatorlari kompyuterdan çiqmaydi: provayderga faqat savol va obyekt nomlari ketadi. "Natijani izohla" bosilsa, qatorlar yuborilişi alohida söraladi.

### 4.4. Provayderlar
| Provayder | Ulaniş | Eslatma |
|---|---|---|
| Claude API | Messages API, `/v1/messages` | Saqlangan ma'lumot ruxsatsiz [öqitişga işlatilmaydi](https://platform.claude.com/docs/en/manage-claude/api-and-data-retention). Tayyor [MCP connector](https://platform.claude.com/docs/en/agents-and-tools/mcp-connector) ga oçiq HTTPS kerak va u nol saqlaş (ZDR) şartiga kirmaydi. Şuning uçun vositalarni Registr özi bajaradi, server internetga oçilmaydi |
| OpenAI ga mos har qanday server | `/v1/chat/completions` | Manzil va model nomini egasi yozadi |
| Mahalliy: Ollama | `http://localhost:11434/v1/`, tools va JSON bor, `tool_choice` [yöq](https://docs.ollama.com/api/openai-compatibility) | Hammasi kompyuterda qoladi |

Ikki kiçik adapter yetadi (Messages va chat/completions), alohida SDK kerak emas: HTTP va JSON bor. Oqimli javob (SSE) ham kerak. Mahalliy modelning BSL va özbek tilidagi sifati **tekşirilmagan**: 30 savollik sinov töplami bilan ölçaş kerak.

## 5. Foydalaniş tahlili va qulay interfeys taklifi
### 5.1. Nima sanaladi
1C tomonida БСП "Центр мониторинга" bor, `ЗаписатьОперациюБизнесСтатистики` metodi bilan. [Manba](https://its.1c.ru/db/bsp321doc/content/2806/hdoc). Nima yiğişi matni oçilmadi: tekşirilmagan. 8.5.x rejalarida foydalanişga qarab interfeys taklif qiliş topilmadi.

Bizda mos jadval yöq; oxirgi oçilganlar va sozlamalar bor (`src/settings.rs`). Yangi jadval: foydalanuvçi, kun, joy (forma yoki röyxat), element, hodisa, soni. Har bosişga qator emas, kunlik yiğindi. Yoziş jurnal kabi navbat orqali, foydalanuvçini kutdirmaydi.

| Nima | Hodisa | Taklif | Qoida (boşlanğiç, sinovda sozlanadi) |
|---|---|---|---|
| Bölim, röyxat, hisobot | oçildi | "Sevimlilarga qöşaymi?" | 14 kunda 8 kun oçilgan |
| Ustun | kengaytirildi, tartiblandi, filtrlandi | "Bu 5 ustunni yaşiraymi?" | 30 kun teğilmagan va köpi boş |
| Filtr | bir xil şart qöyildi | "Şuni doimiy filtr qilaymi?" | ketma-ket 5 marta |
| Maydon | töldirildi, özgartirildi | "Ombor: Asosiy, standart bölsinmi?" | oxirgi 20 hujjatning 18 tasida bir xil |
| Maydon | heç qaçon töldirilmagan | "«Qöşimça» guruhiga yiğaymi?" | 50 hujjatda 0 |
| Buyruq | «Ещё» dan bosildi | "Tepaga çiqaraymi?" | haftada 5 marta |
| Oyna | oçildi va 3 soniyada yopildi | Faqat dasturçiga hisobot | 20% dan köp |

- Standart qiymat uçun qiymatlar statistikaga yozilmaydi: taklif vaqtida foydalanuvçining öz oxirgi hujjatlaridan sörov bilan hisoblanadi.
- Ustunga qaraşni bilib bölmaydi, faqat harakatni sanaymiz. Şuning uçun "yaşiriş" doim taklif, özi bajarilmaydi.
- Bir kunda bitta taklif, joyida kiçik qator: **Ha / Yöq / Boşqa sörama**. "Ha" bitta bosişda qaytariladi. Majburiy maydon yaşirilmaydi.
- Buning uçun sun'iy intellekt kerak emas, oddiy qoida yetadi. AI keyin faqat matnni yaxşiroq yozişi mumkin.

### 5.2. Maxfiylik
1. Faqat şu bazada turadi, taşqariga heç narsa ketmaydi. Ijobiy rozilik bilan ham faqat umumiy sonlar.
2. Qiymat, matn, qidiruv sözi, mijoz ismi yozilmaydi. Element nomi va son yetadi.
3. Foydalanuvçi özi haqidagini köradi, öçiradi, töxtatadi.
4. Administrator rol böyiça yiğindini köradi, kamida 5 kişi bölsa. Alohida xodimning işini nazorat qilişga berilmaydi.
5. 90 kundan keyin öçadi. Standart holatda yoqiqmi, yöqmi: egasining qarori. Taklif: takliflar yoqiq, umumiy hisobot öçiq.

### 5.3. Erkin sahifa: kartoçka, tör, diagramma
1C da bor narsa: guruh-kartoçka, tugma-kartoçka, mobil jadval kartoçkada, boşlanğiç sahifa sozlaş ([mundarija][ui85]). Elementni ixtiyoriy nuqtaga sudrab qöyiş 8.5 manbalarida topilmadi.

Taklif: piksel emas, **12 ustunli tör**. Şunda telefon va katta ekranda buzilmaydi.

| Bölak | Nima körsatadi | Asos |
|---|---|---|
| Raqam kartoçkasi | "Bugungi savdo 12,4 mln, +8%" | sörov |
| Diagramma | ustun, çiziq, ulaş | `src/chart.rs`, `studio/src/plot.rs` |
| Röyxat / plitka | rasm, nom, narx, rangli belgi | `src/feed.rs`, `studio/src/list.rs` |
| Matn va rasm | sarlavha, eslatma | `src/rich.rs` |
| Tugma-kartoçka | "Yangi buyurtma" | `src/commands.rs` |
| Oddiy forma elementi | maydon, jadval | `studio/src/forms.rs` |

Har bölakda uçta sozlama: joyi (ustun, kenglik, qator), içi, bosilganda nima böladi. Tahrirda sudraladi, tarmoqqa yopişadi, oldin/keyin tugmasi. Tör sodda bölgani uçun öz kodimiz yetadi; murakkablaşsa [egui_taffy](https://crates.io/crates/egui_taffy) 0.17.0 (MIT, grid va flexbox, egui 0.38 ga mos).

**1C XML da qanday saqlaymiz.** Yangi XML tegi qöymaymiz: 1C uni rad etişi mumkin (tekşirilmagan).

1. Formada oddiy guruh (`UsualGroup`) turadi, içida oddiy elementlar. 1C uni tuşunadi va oddiy guruh qilib çizadi.
2. Joylaşuv öşa obyektning **matn maketida** JSON bölib saqlanadi: masalan `Registr_Sahifa_ФормаЭлемента`. Maket 1C uçun oddiy obyekt, `.cf` va XML dump uni olib yuradi.
3. Element nomi böyiça boğlanadi. JSON yöq yoki eski bölsa, oddiy forma çiqadi: heç narsa yöqolmaydi.
4. Faqat Registr'da bor bölaklar 1C da yaşirin guruh yoki bezak yozuvi bilan qoladi.
5. **Birinçi sinov:** şunday konfiguratsiyani haqiqiy 1C ga yuklab, qayta çiqarib, farqini köriş. Bu hali qilinmagan.

## 6. Tartib
| № | İş | Qaçon | Hajm | Nega |
|---:|---|---|---|---|
| 1 | `ring` ustida JWT, `ТокенДоступа` | hozir | S | OAuth, MCP va API ning asosi |
| 2 | OIDC bilan kiriş, `registr http` da token | hozir | M | Bitta hisob hamma dasturga |
| 3 | Kartoçka guruhi, tugma-kartoçka, uç ziçlik | hozir | S | Çiroyli körinişga eng arzon yöl |
| 4 | Röyxatning kartoçka körinişi | hozir | M | 1C da mobilda, bizda hamma joyda |
| 5 | MCP server, faqat öqiş | hozir | M | 1C da rasmiysi topilmadi |
| 6 | `Очередь` va çiqiş navbati | hozir | M | Tez ötkaziş, işonçli almaşinuv |
| 7 | Huquq tahlili: eng kam huquq | hozir | M | Rol sozlaş osonlaşadi |
| 8 | `Новый Обещание`, parallel yuklaş va qidiruv, öz seanslarini uziş | hozir | S | Uçta kiçik iş |
| 9 | Studiya yordamçisi: tuşuntir, tuzat | hozir | M | Konfiguratorda 1C bermaydi, degan ma'lumot bor |
| 10 | Foydalaniş hisobi va takliflar | hozir | M | 1C rejalarida topilmadi |
| 11 | Erkin sahifa (12 ustunli tör) | keyin | L | Avval 1C ga yuklaş sinovi va maket |
| 12 | CBOR, zstd, CSV + zstd | keyin | S | Navbat va katta çiqarma |
| 13 | Savol → sörov → jadval | keyin | M | 5 va 9 dan keyin |
| 14 | Parquet (ixtiyoriy) | keyin | M | BI uçun |
| 15 | Connect, keyin gRPC | keyin | L | 8.5.5 hujjati çiqişini kutgan ma'qul |

**Egasi hal qiladigan savollar:** (1) statistika standart holatda yoqiqmi; (2) AI uçun birinçi provayder; (3) erkin sahifa uçun maketni tasdiqlaş.

## 7. Oxirgi versiyalar bilan soliştiriş (2026-12-30)
Oxirgi çiqqanlar: platforma **8.5.4.2072** (2026-11-25, yakuniy, [manba][r854f]), EDT **2026.2.2** (2026-10-23, [manba][edtblog], [özgarişlar][edt262]), EDT **2027.1.0** esa hali reliz-nomzod (2026-12-21; uning özgarişlar sahifasi oçilmadi, mazmuni **noma'lum**). 8.5.5 va 8.5.6 çiqqani topilmadi.

| Yangilik | Versiya | Bizda | Navbat |
|---|---|---|---|
| `Очередь`: ötkazişning bir qismi keyin, tranzaksiya bilan | 8.5.4 | yöq (`src/queue.rs` boşqa narsa: tizimlararo xabarlar) | 1 |
| Kengaytma xatosida ham işga tuşiş; seans uçun kengaytmani öçiriş | 8.5.4 | xavfsiz rejim bor (`src/ext_safe.rs`), buyruq qatori bilan öçiriş tekşirilmagan | 2 |
| Konfiguratsiya va kengaytma nazorat yiğindisi | 8.5.4 | **bor**: `ПолучитьКонтрольнуюСуммуКонфигурации`, `registr checksum`; yiğindini özimiz hisoblaymiz, 1C'niki bilan teng emas | tayyor |
| `ЧтениеФайлаАрхива`: `ИзвлечьВДвоичныеДанные()`, `ЭтоКаталог()`, `ЭтоФайл()` | 8.5.4 | **bor**, faqat ZIP; `УстановитьПараметры` va nomlar kodirovkasi yöq | tayyor |
| Parolni taxmin qilişdan himoya, sizgan parollar | 8.5.4 | kutiş bor, röyxat yöq | 3 |
| PDF sahifani rasm qiliş, Office hujjatlarini köriş | 8.5.4 | koddan **bor** (`src/pdf_doc.rs`, `src/office.rs`), 1C'dagi metod nomi noma'lum, oynasi hali yöq | oynasi 2 |
| Birlaştirişda avval konfiguratsiya, keyin kengaytmalar | EDT 2026.2 | **bor**: `registr merge <papka> --branch <şox>` (`src/merge_branch.rs`), oynasi hali yöq | tayyor |
| Işga tuşirişda interfeys va mavzu tanlaş | EDT 2026.2 | mavzu bor, interfeys bitta | kerak emas |
| Bir xil UUID li obyektlarni topiş va tuzatiş | EDT 2026.1 | tekşirilmagan | 2 |
| Şoxlar va teglar uçun tez filtr | EDT 2026.2 | git oynasi oddiy (R-57) | 3 |

**`Очередь` haqida nima ma'lum (30.12.2026).** E'londa: obyekt metama'lumotda turadi, ölçovlari bor, elementlar bazada saqlanadi va kelgan tartibda olinadi, tranzaksiya bekor bölsa element ham yöqoladi, işlov özi yoki talab bilan boşlanadi, navbat jadvaliga sörov beriş mumkin, kengaytma menejer modulini özgartira oladi, global xossa `Очереди`, fon işlari `BackgroundJob.QueueCollector` va `BackgroundJob.QueueProcessor.<nom>`. **Ma'lum emas:** XML teglari, menejer metodlari, işlov hodisasining nomi va parametrlari, xatodan keyingi tartib. Bularni taxmin qilsak, öz formatimiz paydo böladi va UT kodi işlamaydi. Kerak: 8.5.4 dan bitta navbatli böş konfiguratsiyaning XML dump'i va hujjatdagi şu bölim.

**Litsenziya çegarasi.** Işlatiladi: oçiq hujjatlar, e'lonlar, özimizning konfiguratsiyalarimiz. Işlatilmaydi: 1C dasturini dekompilyatsiya qiliş, uning kodi, rasmlari, logotipi, hujjat matnini köçiriş. Bepul "Community" litsenziyasi 1C ni faqat amaliy yeçimlar işlab çiqiş va sozlaş uçun beradi, dekompilyatsiyani taqiqlaydi ([matni][comm], eski nusxa). U bilan platformalarni soliştiriş mumkinligi yozilmagan: buni huquqşunos aytadi.

[list]: https://wonderland.v8.1c.ru/?SHOWALL_1=1
[upd851]: https://dl03.1c.ru/content/Platform/8_5_1_189/1cv8upd_8_5_1_189.htm
[t854]: https://infostart.ru/journal/news/mir-1s/opublikovan-testovyy-reliz-tekhnologicheskoy-platformy-1s-predpriyatie-8-5-4_2683946/
[r854]: https://infostart.ru/journal/news/mir-1s/opublikovana-novaya-versiya-tekhnologicheskoy-platformy-1s-predpriyatie-8-5-4_2861907/
[plan855]: https://wonderland.v8.1c.ru/blog/obnovlen-plan-zadach-na-versiyu-8-5-5-platformy-1s-predpriyatie-2/
[plan856]: https://wonderland.v8.1c.ru/blog/plan-zadach-na-versiyu-8-5-6-platformy-1s-predpriyatie/
[ui85]: https://its.1c.ru/db/pubnewui85/content/2/hdoc
[ui851]: https://wonderland.v8.1c.ru/blog/razvitie-novogo-polzovatelskogo-interfeysa-v-versii-1s-predpriyatie-8-5-1/
[jwtforum]: https://forum.infostart.ru/forum15/topic281102/
[ext855]: https://infostart.ru/journal/news/mir-1s/rasshireniya-v-8-5-5-boty-v-sisteme-vzaimodeystviya-i-podderzhka-websocket-klientov_2714278/
[devcon]: https://infostart.ru/public/2667264/
[r854f]: https://consulting.1c.ru/news/440979.html
[edtblog]: https://edt.1c.ru/blog/
[edt262]: https://its.1c.ru/db/content/edtdoc/src/topics/i156.html
[comm]: https://interface31.ru/tech_it/files/1c/1cv83-community-license.pdf
