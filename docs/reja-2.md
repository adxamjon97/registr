# Reja, ikkinçi qism: dasturçi, administrator, integratsiya va örnatiş

Bu yerda 1C'ning konfigurator, EDT, administratsiya, server, integratsiya, mobil va paketlar qismi körilgan. Til, sörovlar, registrlar, formalar, hisobotlar va foydalanuvçi oynalari `docs/reja-1.md` da.

## Qanday öqiladi

- **bor**: işlaydi. **qisman**: bir qismi işlaydi, yetişmagani şu yerda yozilgan. **yöq**: kodda topilmadi. Holat 2026-12-25 da kodni öqib va qidirib aniqlandi, fayl va qator şu kundagi nusxaniki (`cc4efc6`).
- Haqiqiy УТ yoki haqiqiy 1C bilan sinov bu işda ötkazilmadi. «Yaxşiroq yeçim»dagi tezlik haqidagi gaplar loyiha ğoyasi, ölçov emas (ölçangan joyi alohida aytilgan).
- Muhimligi: 1 kiçik konfiguratsiya, ma'lumot xavfsizligi yoki УТ ga ötiş uçun zarur, 2 УТ va jamoa uçun kerak, 3 keyinroq.
- Hajmi: S bir neça kun, M bir neça hafta, L bir oydan köp (bitta odam işi böyiça taxmin).
- **[M]** avval maket kerak, **[E]** loyiha qarori kerak (litsenziya, naşr, sertifikat), **[T]** 1C haqidagi gap yoki sinalmagan joy manbada tekşirilmadi, xotiradan yozilgan. [s1] kabi belgilar manbalar röyxatiga qaraydi.
- 1C dasturlari oçib körilmagan, hujjatlardan matn köçirilmagan.

## Umumiy holat

| Guruh | bor | qisman | yöq | jami |
| --- | ---: | ---: | ---: | ---: |
| A. Konfigurator: metama'lumot bilan işlaş | 0 | 4 | 7 | 11 |
| B. Modul muharriri | 2 | 4 | 4 | 10 |
| C. Körinişli muharrirlar | 0 | 0 | 7 | 7 |
| D. Özgarişlar, jamoa, kengaytma | 0 | 1 | 7 | 8 |
| E. Otladka, tezlik ölçaş, sinov | 1 | 3 | 7 | 11 |
| F. Yetkaziş va fayllar | 3 | 1 | 5 | 9 |
| G. Işga tuşiriş va bazalar röyxati | 1 | 3 | 2 | 6 |
| H. Foydalanuvçilar, kiriş, xavfsizlik | 2 | 1 | 12 | 15 |
| I. Bazani boşqariş | 0 | 5 | 9 | 14 |
| J. Server va kengayiş | 0 | 5 | 10 | 15 |
| K. Integratsiya | 0 | 1 | 22 | 23 |
| L. Savdo uskunasi | 0 | 0 | 6 | 6 |
| M. Mobil | 0 | 0 | 4 | 4 |
| N. Platformalar va paketlar | 0 | 3 | 4 | 7 |
| **Jami** | **9** | **31** | **106** | **146** |

## Eng muhim önta böşliq

1. Huquq mijoz tomonida: har oyna PostgreSQL ga özi ulanadi, СУБД parolini bilgan odam rollarni çetlab ötadi. Ilova serveri yöq (J1, H11), ulaniş TLS bilan şifrlanadi (H13 tayyor).
2. Konfigurator faqat modul matnini tahrirlaydi: obyekt, xossa, forma va rolni özgartirib bölmaydi (A2, A3, C1, C4).
3. Baza tuzilişini yangilaş faqat qöşadi: tur, nom özgarişi va öçiriş yöq (I1), baza qaysi konfiguratsiyaniki ekani yozilmaydi (I3).
4. Forma modullari studiyada körinmaydi, ularda töxtaş nuqtasi ham yöq (B5).
5. Kengaytma, taşqi hisobot va obrabotkalar oçilmaydi, holbuki `edtconv` ularni ögira oladi (D5, D7).
6. Kodda fayl, JSON, XML va HTTP yöq, demak heç qanday almaşinuv yozib bölmaydi (K1, K2, K3, K5, K6). Undan oldin ruxsatlar çegarasi kerak (H12).
7. Ma'lumotni köçiriş va saqlaş yöli yöq: zaxira nusxa, öz formati, 1C bazasidan köçiriş (I8, F6, F7).
8. Administratorga heç narsa körinmaydi: foydalanuvçilar oynasi, faol seanslar, jurnal, tekşiriş va tuzatiş (H1, H8, I6, I4).
9. Soliştiriş, birlaştiriş va поставщик yangilanişi yöq: УТ ni özgartirib yangilab bölmaydi (D3, D4).
10. Konfiguratsiya sifatini tekşiradigan vosita yöq: sinov yurgizuvçi, tezlik ölçaş, 157 qoidali tekşiruv ulanmagan (E9, E6, E8).

## Işga solinmagan tayyor narsa: edtconv

`src/source.rs:44` dasturni topadi, `src/source.rs:131` atrofida `edt2xml` va `cf2xml`, `src/source.rs:165` da `edt2cf` va `xml2cf` çaqiriladi. 0.7.12 yordamida yana bular bor (şu işda faqat yordam matni, `rules list` va `check` işga tuşirib körildi):

- `cfe2xml`, `epf2xml`, `erf2xml` va teskarisi: D5, D7 uçun asos.
- `check` va 157 qoida: E8.
- `object new` va `object adopt`: A2 va D6 ning birinçi qadami.
- `detect`: fayl versiyasini aniqlaş.

Çeklovlar: `.dt` va `.cfu` böyiça buyruq yöq, ketma-ketliklar `.cf` ga yozilmaydi (README). `edtconv` alohida dastur, uni Registr bilan birga tarqatiş va litsenziyasi [E].

## Jadvallar

### A. Konfigurator: metama'lumot bilan işlaş

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| A1 | Metama'lumot daraxti | Hamma turdagi obyektlar daraxti, qidiruv va podsistema böyiça filtr [s1] | **qisman**. `studio/src/project.rs:86`, `studio/src/view.rs:170`: 18 tur va umumiy modullar, faqat köriş. Podsistema, rol, umumiy forma, maket, rasm, reglament vazifasi, HTTP servis, forma körinmaydi | Bitta umumiy obyekt modeli: har `*.xml` uçun yozuv (tur, nom, uuid, yöl). Daraxt faqat körinadigan qatorlarni çizadi (hozir ham şunday), şuning uçun 35 ming faylda ham silliq. Qidiruv maydoni daraxtning özida, filtr: podsistema, özgarganlar, rol | 1 | M |
| A2 | Obyekt yaratiş, öçiriş, nomini almaştiriş | Daraxt menyusi, xossalar oynasi va yordamçi oynalar [s1] | **yöq**. Yoziş joyi yöq: `src/meta.rs:276` faqat öqiydi. `edtconv object new` 9 turni yarata oladi, studiyaga ulanmagan | XML ni butunlay qayta yozmasdan, faqat özgargan tugunni almaştiradigan yozuvçi (tugunning bayt oraliği `roxmltree` dan olinadi). Git'da farq bir neça qator böladi. Avval `edtconv object new` ni çaqiriş kifoya | 1 | L |
| A3 | Xossalar palitrasi | Har obyekt uçun yuzlab xossa, toifalar böyiça [s1] | **qisman**. `studio/src/view.rs:273`: rekvizit, tur, harakatlar va modullar körsatiladi, özgartirib bölmaydi | [M] Bitta oyna: tepada köp işlatiladigan 5-8 xossa, qolgani qidiruv bilan. Standart qiymatdan farq qilgani ajralib turadi. Ta'rif bitta jadvalda (nom, tur, standart qiymat), oyna şundan çiziladi | 1 | L |
| A4 | Tur tanlaş oynasi (tarkibiy tur) | Belgilar daraxti, uzunlik va aniqlik [T] | **yöq**. Turlar faqat matn bölib çiqadi: `studio/src/project.rs:113` | [M] Bitta qidiruv qatori: "сп тов" yozilsa `СправочникСсылка.Товары` çiqadi, tanlanganlar yorliq bölib turadi | 1 | M |
| A5 | Obyektni qaerda işlatilganini topiş | Konfiguratsiya böyiça havola qidiriş; 8.3.27 da indeks fonda quriladi va tezlaşdi [s2] | **qisman**. `studio/src/project.rs:148`: faqat modullar matni, 500 qatorgaça. XML içidagi havolalar (tur, harakat, huquq, forma) yöq | Teskari indeks: nom -> (fayl, joy) röyxati, bir marta fonda, keyin faqat özgargan fayl. Tekşiruv, nom almaştiriş va öçiriş şu bitta indeksdan foydalanadi | 1 | M |
| A6 | Refaktoring: nom almaştiriş, metodni ajratiş | Konfigurator va EDT da bor, EDT da kengroq [T] | **yöq**. Buyruqlar röyxatida yöq: `studio/src/app.rs:50` | Sintaksis daraxti va A5 indeksi bilan: hamma özgariş avval farq körinişida, bitta "qöllaş" va bitta "qaytariş". Sörov matni içidagi nomlar ham kiradi (yadroda sörov tahlilçisi bor) | 2 | L |
| A7 | Podsistemalar | Tarkib daraxti, bölimlar oynadagi menyuni beradi [s1] | **yöq**. `src/metadata.rs:12` da faqat nomi bor, oynalar bölimni turlar böyiça yasaydi: `src/ui.rs:59` | `Subsystems/*.xml` ni öqib, iş oynasidagi bölimlarni şundan yasaş. Tarkibni obyekt oynasidagi yorliqlar bilan ham özgartiriş | 1 | M |
| A8 | Rasm, stil, XDTO paket, matn va HTML maket muharrirlari | Har biri alohida muharrir [s1] | **yöq**. Rasm va stil nomlari `src/builtins.rs:67` da qabul qilinadi, oçadigan oyna yöq | Rasm: köriş va almaştiriş yetadi. Stil: nom, yoruğ va qoronği rang yonma-yon. XDTO: matn körinişi yetadi, grafik muharrir kerak emas | 3 | M |
| A9 | Umumiy buyruqlar, buyruq interfeysi muharriri | Podsistema böyiça buyruqlarning joyi, körinişi, rollar [s1] | **yöq**. `src/metadata.rs:12` da `ОбщиеКоманды` nomi bor, bajarilmaydi | [M] Jonli köriniş: iş oynasi qanday bölsa şunday, sudrab köçiriladi, rol almaştirilsa öşa rol köradigani çiqadi | 2 | M |
| A10 | Konfiguratsiya haqida hisobot | Matn yoki jadval hisobot [s1] | **yöq**. `src/main.rs:37` `registr meta` faqat sonlarni beradi | Matnli çiqarma (Markdown va JSON) buyruq qatoridan. Sun'iy intellekt yordamçisi va hujjat uçun ham yaraydi | 3 | S |
| A11 | Global qidiriş va almaştiriş | Hamma matnlar, filtr, almaştiriş [s1] | **qisman**. `studio/src/project.rs:142`: qidiriş bor, faqat modullarda, 500 qatorgaça. Almaştiriş yöq (joriy modulda ham) | Barça fayllarni oqimlarga bölib qidiriş (УТ hajmida ham bir neça soniyadan kam bölişi kerak, ölçaş zarur), regex, almaştirişdan oldin farq körinişi | 1 | S |

### B. Modul muharriri

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| B1 | Matn muharriri va rang | Rang, guruhlaş, formatlaş, şablon [s1] | **bor**. `studio/src/text.rs:17`, `studio/src/edit.rs:45`, `studio/src/bsl.rs:47`: rang, bekor qiliş, izohga oliş, satrlarni köçiriş. Guruhlaş (yiğiş) va avtomatik formatlaş yöq | Yiğiş va formatlaş qöşiladi, qolgani 1C'nikidan kam emas. Köp kursor foydali | 2 | M |
| B2 | Kontekstli yordam (töldiriş) | Platforma va konfiguratsiya obyektlari böyiça; EDT turlarni ham hisoblaydi [T] | **qisman**. `studio/src/app.rs:498`: metama'lumot, umumiy modul, menejer metodlari, moduldagi sözlar. Özgaruvçi turini bilmaydi | Turlarni oddiy oqim böyiça hisoblaş (`Новый`, menejer metodlari, sörov ustunlari): har özgaruvçiga turlar töplami, metod özgarganda faqat öşa metod qayta hisoblanadi. Metodlar jadvali yadro bilan bitta bölsin, şunda bajarilmaydigan narsa taklif qilinmaydi | 1 | L |
| B3 | Metod parametrlari yordamçisi | Qavs oçilganda parametrlar röyxati [T] | **yöq**. Metodlar parametri `studio/src/bsl.rs:104` da yiğiladi, lekin körsatilmaydi | Tayyor ma'lumotdan bitta qator çiqariş: S hajm, foydasi katta | 1 | S |
| B4 | Ta'rifga ötiş, işlatilgan joylar, metodlar röyxati | F12, çaqiruvlar daraxti, metodlar röyxati [T] | **bor**. `studio/src/app.rs:454`, `studio/src/app.rs:467`, `studio/src/app.rs:403`. Ctrl+P bitta oynada obyekt, metod, buyruq, qator | Bizniki qulayroq: bitta palitra. Qöşimça: çaqiruvlar daraxti A5 indeksidan | 3 | S |
| B5 | Hamma modullarni köriş | Forma, buyruq, ilova va seans modullari ham [s1] | **qisman**. `studio/src/project.rs:53`: faqat obyekt, menejer, töplam va umumiy modullar. Forma modullari yöq, holbuki yadro ularni bajaradi: `src/form.rs:218` | Fayl röyxatiga `Forms/*/Ext/Form/Module.bsl`, `CommonForms`, `CommonCommands`, `Ext/*Module.bsl` ni qöşiş. Şu bilan töxtaş nuqtasi ham işlaydi | 1 | S |
| B6 | Sintaksis tekşiruvi | Modul va konfiguratsiya tekşiruvi, mijoz va server rejimlari [s1] | **qisman**. `studio/src/bsl.rs:179`: parser xatosi, takror metod, umumiy modulda yöq eksport. Yozişda 300 ms dan keyin | Aniqlanmagan özgaruvçi, notöğri parametr soni, mijoz kodida server çaqiruvi, sörov matnidagi xato (sörovni bazasiz tekşiriş yadroda bor: `Db.dry`) | 1 | M |
| B7 | Sintaksis yordamçisi (hujjat) | Platforma obyektlari hujjati, matnga boğlangan [s1] | **yöq**. Içki funksiyalar nomi `studio/src/bsl.rs:26` da, izohsiz | 1C matnini köçirib bölmaydi. Öz qisqa tavsiflarimiz (özbek, rus): nom, parametr, qaytadigan tur, misol, "Registr'da bor yoki yöq" belgisi. Manba bitta jadval, B2 ham şundan oladi | 1 | L |
| B8 | Matn şablonlari | Tayyor kod bölaklari [s1] | **yöq**. Yöq (qidiruv: `studio/src/app.rs:50` buyruqlarida ham yöq) | Töldiriş röyxatida şablon qatorlari, foydalanuvçi fayli TOML | 3 | S |
| B9 | Sörov tuzuvçi | Jadval, boğlaniş, şart, jamlar sahifalari; matn va oyna orasida ikki tomonga [s1] | **yöq**. Sörov tahlilçisi bor (`src/query.rs`), oynasi yöq | [M] Çapda jadvallar, öngda matn, pastda jonli natija (birinçi 100 qator) va hosil bölgan SQL. Izohlar saqlanadi: daraxtda izoh joyi turadi (1C bu işni 8.5.6 uçun e'lon qilgan [s3]) | 1 | L |
| B10 | Sörov konsoli | Taşqi obrabotka [s1] | **qisman**. `src/main.rs:75` `registr query`, oynada yöq | Studiyada yorliq: parametrlar, vaqt, SQL, `EXPLAIN` rejasi, qaysi oylik jam jadvali işlatilgani | 1 | M |

### C. Körinişli muharrirlar

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| C1 | Forma muharriri | Elementlar daraxti, rekvizit, buyruq, oldindan köriş [s1] | **yöq**. Forma bajariladi (`src/form.rs:202` atrofida öqiş), tahrirlaş yöq | [M] Muharrir iş oynasini çizuvçi kodning özini işlatadi: köriniş bilan natija doim bir xil. Bosilgan element daraxtda tanlanadi, matn (XML) özgarişi darhol körinadi. Telefon, planşet, qoronği köriniş yonma-yon | 1 | L |
| C2 | СКД sxemasi muharriri | Töplam, boğlaniş, maydon, resurs, parametr, variant sahifalari [s1] | **yöq**. Sxemani öqiş: `src/dcs.rs`, tuziş: `src/dcs_run.rs`, tahrirlaş yöq | [M] Uç ustun: sörov, maydonlar, jonli natija. Maydonlar sörovdan özi töladi, faqat farqlari saqlanadi | 2 | L |
| C3 | Tabloviy hujjat (maket) muharriri | Kataklar, sohalar, parametrlar, çop etiş sozlamasi [s1] | **yöq**. Çiziş: `studio/src/sheets.rs`, öqiş va hisob: `src/sheet.rs`. MXL ga yoziş yöq | [M] Mavjud çizuvçiga tahrir qöşiş: soha nomlari çetda, parametr rangi, misol ma'lumot bilan köriş. Excel'dan nusxalab qöyiş | 2 | L |
| C4 | Rollar va huquqlar muharriri | Har rol uçun obyekt va huquqlar jadvali, RLS şablonlari [s1]; 8.5 da qulaylaştiriş e'lon qilingan [s4] | **yöq**. Öqiş va qöllaş bor: `src/rights.rs:41`, tahrirlaş yöq | [M] Matritsa: qatorda obyekt, ustunda rol. "Kim nimani köradi" savoliga javob: foydalanuvçi tanlanadi, qaysi rol nimani bergani yoziladi. Amalga yetadigan eng kam huquqni topiş (1C ham şuni e'lon qilgan [s4]) | 1 | M |
| C5 | Dastlabki qiymatlar (predefined) muharriri | Daraxt, kod, nom [s1] | **yöq**. Körsatiladi: `studio/src/view.rs:273` | A2 yozuvçisi ustida jadval | 2 | S |
| C6 | Reglament vazifasi jadvali muharriri | Kun, hafta, oy, takror sahifalari [T] | **yöq**. Jadval öqiladi va yoziladi: `src/schedule.rs:33`, `src/schedule.rs:57`, oynasi yöq | [M] Bitta satr va keyingi 5 işga tuşiş vaqti körsatiladi: xato darhol körinadi | 2 | S |
| C7 | Xarita, geografik sxema, marşrut kartasi muharriri | Bor [T] | Xarita va marşrut kartasi **bor**, geografik sxema maydoni yöq | Hozirça kerak emas. УТ da marşrut kartasi kam, geografik sxemaga ehtiyoj deyarli yöq | 3 | L |

### D. Özgarişlar, jamoa, kengaytma

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| D1 | Git | EDT da asosiy vosita, konfiguratorda yöq; EDT 2025.1 da LFS yaxşilandi [s5] | **qisman**. `studio/src/git.rs:19`, `studio/src/git.rs:28`, `studio/src/view.rs:200`: tarmoq nomi, özgargan fayllar, commit. Farq köriş, tarix, tarmoq almaştiriş, push yöq | Farq körinişi, qatorni qaytariş, "kim yozgan", metod tarixi. `git` dasturining özi çaqiriladi, parol va kalit bizda saqlanmaydi | 1 | M |
| D2 | Konfiguratsiya xranilişçesi | Obyektni bir kişi egallaydi, versiyalar, TCP va HTTP orqali [s6] | **yöq**. Yöq (reja ham yöq) | Git bilan almaştiriladi: egallaş örniga birlaştiriş. Xranilişçedan ötiş uçun tarixni git'ga köçiriş kerak bölsa, taşqi vosita (gitsync va boşqalar) yetadi [T]. Özimizniki qilinmaydi | 3 | S |
| D3 | Soliştiriş va birlaştiriş | Ikki konfiguratsiya, obyekt va xossa böyiça, birlaştiriş rejimlari, taşqi vositalar [s7] | **yöq**. Yöq | [M] Uç tomonlama: umumiy ota, bizniki, ularniki. Obyekt uuid böyiça moslanadi (nom özgargan bölsa ham topiladi), modul metod böyiça birlaştiriladi, faqat haqiqiy töqnaşuv söraladi. Tarkib xeşi bir xil bölgan şoxlar oçilmaydi: vaqt özgargan fayllar soniga boğliq | 1 | L |
| D4 | Qöllab-quvvatlaş (поставщик konfiguratsiyasi) | Obyektga "özgartirib bölmaydi" qoidasi, yangi versiya bilan birlaştiriş [s8] | **yöq**. Yöq. `.cf` dagi qöllab-quvvatlaş holati saqlanib qolişi tekşirilmagan | Поставщик versiyasi git'da alohida tarmoq: yangilaş = D3 birlaştirişi. Qulf örniga "özgartirilgan" belgisi. Eski `.cf` dagi holatni öqib, qaysi obyekt tegilmaganini körsatiş | 2 | L |
| D5 | Kengaytmalar (.cfe): yuklaş va qöllaş | Asosiy konfiguratsiyaga tegmasdan qöşimça: `&Перед`, `&После`, `&Вместо`, `&ИзменениеИКонтроль` [T], tartib: tuzatiş, moslaş, qöşimça [s9] | **yöq**. `src/source.rs:9` faqat XML, EDT, .cf. `edtconv cfe2xml` tayyor turadi. Parser yöriqnomalarni ajratmaydi | Yuklaşda bitta konfiguratsiyaga birlaştiriladi va keş qilinadi: bajariş paytida qöşimça narx yöq. Har metod qaysi kengaytmadan kelgani otladçikda körinadi. `&ИзменениеИКонтроль` da asosiy matn xeşi soliştiriladi | 1 | L |
| D6 | Kengaytma yaratiş oynasi | Obyektni "oliş" (заимствование), alohida daraxt [s9] | **yöq**. `edtconv object adopt` bor, studiyada yöq | [M] Asosiy modulda metod ustida "Kengaytmada özgartiriş" buyruği: kerakli obyekt va şablon özi yaratiladi | 2 | M |
| D7 | Taşqi hisobot va obrabotka (.epf, .erf) | Fayldan oçiladi, xavfsizlik ogohlantirişi [s1] | **bor** (`src/outer.rs`): birinçi oçilişda söraydi, keyin eslab qoladi. .epf va .erf uçun edtconv kerak | Oçişda bir marta XML keşga (kalit: fayl xeşi), keyin oddiy obrabotka kabi. Ruxsatlar H12 dagi röyxatdan söraladi | 1 | M |
| D8 | Bir neçta konfiguratsiya bilan işlaş | EDT iş maydoni [T] | **yöq**. Bitta loyiha: `studio/src/app.rs:78` | Har baza alohida oyna, 1C'nikidan sodda va yetarli | 3 | S |

### E. Otladka, tezlik ölçaş, sinov

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| E1 | Töxtaş nuqtalari, qadamlar, stek, özgaruvçilar | F9, F10, F11, tablo, stek [s10] | **bor**. `studio/src/app.rs:550`, `src/debug.rs:104`, `studio/src/view.rs:366`. Protokol: mahalliy port va bir martalik kalit `src/debug.rs:217` | 1C'niki yetarli, bizniki ham şunday. Kamçilik: forma modulida nuqta qöyib bölmaydi (B5) | 1 | S |
| E2 | Şartli nuqta, urinişlar soni, jurnalga yozadigan nuqta | Şart, stekdagi metod, neça marta (8.3.24) [s11] | **yöq**. `src/debug.rs:104`: faqat modul va qator soliştiriladi | Şart ifodasi oldindan bir marta tahlil qilinadi (ifoda hisoblaş tayyor: `src/debug.rs:144`). Töxtamasdan yozadigan nuqta alohida tur. Qatorda nuqta bor-yöqligi bit töplamda: nuqtasiz modulda narx nolga yaqin | 1 | S |
| E3 | Xatoda töxtaş | Har xatoda, matn böyiça yoki nolga bölişda [s11] | **yöq**. Yöq | Xato tuğilgan joyda (`Попытка` içida ham) töxtaş, matn filtri. `Exc` yaratiladigan bitta joyga ilgak | 1 | S |
| E4 | Qiymatni özgartiriş, tablo | Oddiy qiymatlar özgartiriladi, 4 betli tablo [s11] | **qisman**. `studio/src/app.rs:641` ifoda hisoblaydi. Özgartiriş va doimiy tablo yöq, tarkib faqat bir daraja va 100 qator: `src/debug.rs:189` | Ifoda röyxati saqlanadi. Jadval qiymati alohida oynada saralanadigan jadval bölib oçiladi. Bölaklar söralganda yuklanadi | 2 | M |
| E5 | Fon vazifalari, server va masofaviy otladka | HTTP orqali `dbgs`, filtr, avtoulaniş [s12] | **qisman**. `src/interp.rs:69` da dastur özi studiyaga ulanadi, faqat `127.0.0.1`. Fon vazifasida nuqta işlamaydi (README) | J1 serveri orqali: studiya bitta şifrlangan ulanişda seanslar röyxatini köradi, tanlaganiga ulanadi. Boşqa seanslar töxtamaydi. Huquq: `Администрирование` | 2 | L |
| E6 | Tezlikni ölçaş | Qatorlar böyiça soni va vaqti [s1] | yadrosi **tayyor** (27.12.2026): `src/profile.rs`, `src/profile/data.rs`, `registr profile`; oynasi **tayyor** (28.12.2026, `studio/src/tempo.rs`) | Qator hisoblagiçlari massivda (hash emas) va sörov vaqti alohida. Natija alanga grafigi (flame graph) va "bir xil sörov 300 marta ketdi" (N+1) ogohlantirişi, modulda qator yonida vaqt | 1 | M |
| E7 | Kodning sinov bilan qoplanişi | 1C blogida e'lon bor (2026-05-19) [s4], undan oldin taşqi Coverage41C [s13] | **tayyor** (27.12.2026), buyruq qatorida: `registr profile a.json --lcov`; muharrir çetidagi rang oynadan keyin | E6 hisoblagiçining özi: bajarilgan qatorlar biti. Muharrir çetida rang, `lcov` fayli CI uçun | 2 | S |
| E8 | Kod tekşiruvlari | 1C: АПК, EDT da 1С:Стандарты, jamoa BSL Language Server [s13] | **qisman**. Studiyada 3 tekşiruv: `studio/src/bsl.rs:179`. `edtconv check` da 157 qoida bor (ölçandi: 0.7.12), ulanmagan | `edtconv check --json` ni fonda çaqirib, `Problems` paneliga qöşiş. Faqat özgargan fayllar. Qoida izohi va öçiriş belgisi şu yerda | 1 | S |
| E9 | Sinov yurgizuvçi | YAxUnit, Vanessa va boşqalar kengaytma sifatida [s13] | **tayyor** (27.12.2026): `registr test`, `src/bsl_test.rs`, `src/bsl_assert.rs` | `registr test`: `&Тест` belgili eksport metodlar, har biri tranzaksiyada va oxirida qaytariladi, yadrolar soni böyiça parallel (SQLite nusxasi). Natija JUnit. Ma'lumotni qaytariş 1C'dagidan arzon, çunki ulaniş yengil | 1 | M |
| E10 | Oyna stsenariysi sinovi | Sinov menejeri va mijozi, Vanessa [T] | **qisman** (27.12.2026): ekransiz sinov tayyor (`src/form_steps.rs`); qadamlarni yozib oliş va Vanessa qadamlari yöq | Oynasiz model ustida: "maydonga yoz, tugmani bos" ekransiz soniyada yuzlab. Yozib oliş tugmasi. Keyin Vanessa qadamlarining bir qismi | 2 | M |
| E11 | Server çaqiruvidagi keçikişni taqlid qiliş | Konfiguratorda bor [s1] | **yöq**. Mijoz va server bitta jarayon | J1 dan keyin: çaqiruvlar soni va hajmini körsatiş foydaliroq | 3 | S |

### F. Yetkaziş va fayllar

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| F1 | Konfiguratsiyani faylga saqlaş (.cf) | Saqlaş, yuklaş, bazaniki bilan soliştiriş [s1] | **bor**. `src/source.rs:165` (edtconv orqali), `studio/src/launch.rs:81`. Ketma-ketliklar (Последовательность) hali yozilmaydi (README) | 1C kerak emasligi özi afzallik. Qolgan turlarni edtconv tomonida yopiş | 2 | S |
| F2 | XML ga çiqariş va yuklaş | Töliq va qisman [s1], format 2.20 (8.3.27) [s2] | **bor**. `src/source.rs:133`: EDT va .cf dan XML ga, faqat özgargan modullar köçiriladi. XML özi iş formati | Bizda çiqariş bosqiçi yöq: fayllar özi manba. 1C'nikidan sodda | 3 | S |
| F3 | EDT loyihasi bilan töğridan-töğri işlaş | EDT | **bor**. `src/source.rs:62`, `src/source.rs:76`: tahrir loyihaning öziga yoziladi | Obyekt XML özgarsa hozir hammasi qayta ögiriladi (`src/source.rs:114`). Faqat özgargan obyektni ögiriş kerak | 2 | M |
| F4 | Yetkaziş va yangilaş fayllari (.cf, .cfu) | Töliq va faqat özgarganlar, bir neçta eski versiyadan [s8] | **yöq**. .cf bor, .cfu yöq | Git farqi yoki tarkib xeşi böyiça paket: faqat özgargan obyektlar, imzo bilan. `.cfu` ni öqiş kerakligi aniq emas, avval sörab biliş kerak [T] | 2 | M |
| F5 | Yetkaziş töplami (örnatiş şablonlari) | Şablon va demo baza, örnatuvçi [s1] | **yöq**. Yöq | [E] Bitta arxiv: konfiguratsiya va demo ma'lumot, launcher içida "Namunadan yaratiş". Naşr alohida qaror | 2 | M |
| F6 | Baza nusxasi: .dt çiqariş va yuklaş | Bir fayl, istalgan СУБД ga yuklanadi; zaxira nusxa örnini bosmaydi [T] | **yöq**. `src/main.rs:35` buyruqlarida yöq | Öz formati: jadvalma-jadval oqim, siqilgan, blokli xeş. SQLite va PostgreSQL orasida köçiradi. Parallel öqiş, uzilsa davom etadi | 1 | M |
| F7 | Haqiqiy 1C bazasidan ma'lumot oliş | .dt faqat 1C'ning özida oçiladi [T] | **yöq**. Yöq. `edtconv` da ham `.dt` yöq | [E] Yopiq `.dt` ni oçişga urinmaymiz. 1C'da işlaydigan oçiq obrabotka hamma obyektni XML ga çiqaradi, Registr bir martada yuklaydi (uuid, raqam, harakatlar saqlanadi, triggersiz, bitta tranzaksiyada) | 1 | L |
| F8 | Interfeys matnlarini tarjima qiliş | Hamma sinonim va matnlar oynasi, tillar ustunlari [s1] | **yöq**. `НСтр` bor (`src/form.rs:1271`), sinonim bitta tilda olinadi: `src/meta.rs:201` | [M] Jadval: qatorda matn, ustunda til, tarjima qilinmagani tepada, takrorlar birlaştirilgan. CSV va XLIFF. Seans tili tanlanişi kerak | 2 | M |
| F9 | Nusxani yiğiş va tekşiriş (CI) | Paket rejimi, agent, `ibcmd` [s14] | **qisman**. `src/main.rs:35`: parse, forms, reports, jobs, query. Tekşiruv va yiğiş buyruği yöq | `registr check`, `registr test`, `registr build` bitta kiçik fayl: konteynerda 1C litsenziyasi kerak emas. JSON çiqişi va aniq qaytiş kodi | 1 | S |

### G. Işga tuşiriş va bazalar röyxati

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| G1 | Bazalar röyxati | Guruhlar, papkalar, qidiruv [T] | **bor**. `studio/src/launch.rs:157`, `studio/src/bases.rs:14`: qidiruv, oxirgisi tepada, taşlab qöşiş. Guruh yöq | Oxirgi işlatilgani tepada turişi papkadan qulay. 20 dan köp baza bölsa yorliq (teg) qöşiş | 3 | S |
| G2 | Yangi baza yaratiş | Böş, şablondan, faylda yoki serverda [T] | **qisman**. `studio/src/launch.rs:224`: mavjud konfiguratsiya qöşiladi, baza birinçi oçilişda yasaladi: `src/db.rs:415`. Böş konfiguratsiya yaratib bölmaydi | "Böş konfiguratsiya" va "Namuna savdo" tugmasi: eng kiçik XML papka özi yoziladi va git oçiladi | 1 | S |
| G3 | Umumiy röyxat (kompaniya uçun) | Umumiy fayl yoki internet servis [s14] | **yöq**. Röyxat mahalliy fayl: `studio/src/bases.rs:31` | J1 serveri foydalanuvçiga tegişli bazalarni özi beradi. Parol röyxatda turmaydi | 2 | S |
| G4 | Bir neçta platforma versiyasi, avtomatik yangilaş | Har versiya alohida örnatiladi, mijoz serverdan yangilanadi [T] | **yöq**. Yöq | [E] Bitta fayl, orqaga mos format. Yangilaniş imzolangan fayl bilan, eski versiya yonida qoladi. Tarqatiş joyi va imzo kaliti egasining qarori | 2 | M |
| G5 | Buyruq qatori kalitlari | Köp kalit, paket rejimi [T] | **qisman**. `studio/src/main.rs:28`, `src/main.rs:7` | 1C kalitlarini takrorlaş şart emas. `/C` (işga tuşiriş parametri) va `ПараметрЗапуска` kerak | 3 | S |
| G6 | Parolni serverda saqlaş | Launcher oçiq saqlamaydi [T] | **qisman**. PostgreSQL paroli `bases.txt` da oçiq turadi, faqat fayl huquqi 0600: `studio/src/bases.rs:52`. Windows'da huquq qöyilmaydi | Tizim kaliti ombori (Secret Service, Credential Manager, Keychain). J1 dan keyin mijozga СУБД paroli umuman berilmaydi | 1 | M |

### H. Foydalanuvçilar, kiriş, xavfsizlik

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| H1 | Foydalanuvçilar röyxati oynasi | Konfiguratorda va iş oynasida [s14] | **bor**. `studio/src/access.rs`: röyxat, kartoçka, birinçi administrator, kirgan vaqti. `registr user add` buyruği yöq | [M] Iş oynasida "Foydalanuvçilar": ism, rollar, kirgan vaqti, bloklaş. `registr user add`, birinçi foydalanuvçi administrator böladi | 1 | S |
| H2 | Parol bilan kiriş | Xeş SHA-1 standart, 8.3.26 dan SHA-256, SHA-512, PBKDF2 tanlanadi [s2] | **bor**. `src/users.rs:39`: PBKDF2-HMAC-SHA256, 600 000 aylaniş. Oyna: `studio/src/login.rs` | 1C'ning standartidan kuçliroq. Argon2id ga ötiş mumkin, format tayyor (xeş içida usul nomi bor) | 3 | S |
| H3 | Parol talablari va muddati | Uzunlik, murakkablik, sizdirilgan parollar röyxati (8.3.26) [s2] | **yöq**. `src/users.rs:202` har qanday parolni qabul qiladi | Uzunlik va sizdirilganlar röyxati (Bloom filtri, internetsiz işlaydi). Majburiy oylik almaştiriş standart holatda öçiq | 2 | S |
| H4 | Parol terişdan himoya, vaqtinça bloklaş | Bor, blok röyxati alohida [s4] | **yöq**. Sekin xeş bor, uriniş soni sanalmaydi: `src/users.rs:98` | Urinişlar bazada: nom va manzil böyiça ösuvçi kutiş. Fayl bazada foydasi çeklangan (faylni köçirib oliş mumkin), haqiqiy himoya J1 da | 1 | S |
| H5 | Tizim foydalanuvçisi bilan kiriş (OS) | Windows va Linux Kerberos [T] | **yöq**. Yöq | J1 da Kerberos (Negotiate). Mahalliy bazada kerak emas | 3 | M |
| H6 | OpenID Connect, JWT, OpenID | Bor, 8.3.22 da moslaştiriş kalitlari [s15][s16] | **bor**: `src/{jwt,bearer,oauth}.rs`: imzosi tekşirilgan JWT (`registr tokens`), `КлиентOAuth` (kod va PKCE). Kiriş oynasida «Provayder bilan kiriş» tugmasi yöq | Server faqat OIDC (kod va PKCE) va imzosi tekşirilgan JWT qabul qiladi. Eski OpenID 2.0 qilinmaydi | 2 | M |
| H7 | Ikki bosqiçli kiriş | Bor [s16]; QR va poçta orqali kiriş 8.3.26-27 [s2] | **yöq**. Yöq | TOTP (RFC 6238) va passkey (WebAuthn): taşqi SMS xizmati kerak emas. PIN bilan qisqa kiriş keyin | 2 | M |
| H8 | Faol seanslar | Röyxat, uziş; 8.5 da foydalanuvçining özi ham boşqaradi [s4] | **bor**. `src/sessions.rs`: röyxat va uziş, bazadagi jadval orqali. Foydalanuvçi öz seanslarini hali boşqarmaydi | J1 xotirasida jadval: kim, qayerdan, nima işlayapti, neça ms. Yangilaniş oqim bilan keladi, "Yangilaş" tugmasi kerak emas | 1 | M |
| H9 | Seanslarni bloklaş, monopol rejim | Boşlaniş va tugaş vaqti, ruxsat kodi, xabar [T] | **yöq**. `МонопольныйРежим` faqat huquq nomi: `src/rights.rs:21` | Bazada bitta yozuv: vaqt, matn, kod. PostgreSQL da maslahat qulfi bilan. Foydalanuvçiga qolgan vaqt sanoği | 2 | S |
| H10 | Rollar va qatorlarni çeklaş (RLS) | Rollar, şablon, `РАЗРЕШЕННЫЕ` [s16] | **bor**. `src/rights.rs`, `src/access.rs:66`: içki sörov, virtual jadval va hisobotda ham | 1C'nikidan qat'iyroq: tuşunilmagan çeklov taqiqlaydi. Sekin joyi: `РАЗРЕШЕННЫЕ` siz sörov ikki marta bajariladi. Bitta sörovga birlaştiriş mumkin | 2 | M |
| H11 | Huquq haqiqatan serverda tekşirilişi | Klaster orqali, mijoz СУБД ni körmaydi [s17] | **yöq**. Studiya PostgreSQL ga özi ulanadi (`src/pg.rs:143`), huquq mijoz jarayonida. СУБД parolini bilgan odam hammasini köradi | J1 dagi server. Undan oldin README da oçiq ogohlantiriş. Bu işonçli tarmoqdan taşqarida işlatişga tösiq | 1 | L |
| H12 | Xavfsizlik profillari, xavfsiz rejim | Fayl, tarmoq, COM, taşqi kodni çeklaş [T] | **qisman** (`src/allow.rs`): `БезопасныйРежим`, papka va manzillar ruxsati, `registr allow`. Profil muharriri yöq | Ruxsatlar röyxati (papka, manzil, dastur) har manba uçun: konfiguratsiya, kengaytma, taşqi obrabotka. Standart: hammasi yopiq. K guruhi boşlanişidan oldin qilinişi şart, keyin qöşiş qiyin | 1 | M |
| H13 | Şifrlangan ulaniş | HTTPS, mijoz va server orasida, СУБД bilan TLS [T] | **tayyor** (27.12.2026): `src/pg_tls.rs`, `sslmode`, `sslrootcert`; mijoz sertifikati yöq | rustls bilan TLS, sertifikat tekşiruvi standart yoqiq. Manzilda `sslmode` hozir hisobga olinmaydi | 1 | S |
| H14 | Fayl bazani şifrlaş | 1C fayl bazasida ham yöq [T] | **yöq**. Baza oçiq SQLite fayli: `src/db.rs:340` | [E] SQLCipher yoki diskni şifrlaş. Avval hujjatda ogohlantiriş, keyin kerak bölsa | 3 | M |
| H15 | Windows'da tasodifiy son | Platformaning özi beradi | **bor**: `BCryptGenRandom` (`src/db.rs`) | `getrandom` kutubxonasi yoki `BCryptGenRandom`. Bir kunlik iş, tezda tuzatiş kerak | 1 | S |

### I. Bazani boşqariş

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| I1 | Baza tuzilişini yangilaş (реструктуризация) | Eski usulda jadval nusxasi yasaladi, yangi v2 usuli serverda işlaydi [T], 36 TB bazada sinalgani haqida maqola bor [s18][s19] | **qisman**. `src/db.rs:415`: yöq ustun va jadval qöşiladi, heç narsa öçmaydi. Tur özgarişi, nom özgarişi (uuid böyiça), ustun öçiriş yöq. Har oçilişda hammasi tekşiriladi | Reja oldindan körsatiladi: nima, qança qator, qança vaqt. PostgreSQL da ustun qöşiş va öçiriş bir zumda (katalogda), tur almaştiriş uçun yangi ustun, bölaklab töldiriş, almaştiriş. Oxirgi tuziliş xeşi saqlansa oçiliş tezlaşadi | 1 | L |
| I2 | Yangilaşni işlab turgan bazada qiliş | Dinamik yangilaş, fonda yangilaş [T]; 8.5 da töxtovsiz yangilaş e'loni [s4] | **yöq**. Yöq | Kengaytiriş va toraytiriş usuli: avval yangi ustun, kod almaşadi, eski ustun keyin öçadi. Eski seans eski konfiguratsiya xeşi bilan işlab turadi | 2 | L |
| I3 | Bazaning özida konfiguratsiya | Konfiguratsiya va bazaniki ikki nusxa bölib saqlanadi [T] | **yöq**. Konfiguratsiya taşqi papka, bazada izi yöq. Notöğri papka bilan oçilsa bilinmaydi | Bazada konfiguratsiya xeşi, versiyasi va siqilgan nusxasi. Mos kelmasa oçişda söraladi | 1 | M |
| I4 | Testlaş va tuzatiş | Indeks, mantiqiy va havola yaxlitligi, jamlarni qayta hisoblaş, siqiş [T] | **qisman**. Faqat kodda jamlarni qayta hisoblaş: `src/db.rs:449`, `src/write.rs:179`. Havola yaxlitligi yöq (README) | `registr doctor`: iş töxtamasdan, faqat öqib topadi, keyin tuzatiş rejasi. Osilgan havolalar bitta `ANTI JOIN` bilan. Öçirişdan oldin nusxa | 1 | M |
| I5 | Belgilanganlarni öçiriş, havolalarni topiş | `НайтиПоСсылкам`, `УдалитьОбъекты` [T] | **yöq**. Yöq | Havola ustunlari röyxati metama'lumotdan ma'lum, indeks bölsa bitta sörovda hamma jadval. Katta röyxat bir yurişda: grafik böyiça kuçli boğlangan guruhlar | 1 | M |
| I6 | Jurnal (Журнал регистрации) | Fayl bölaklari `.lgp` yoki SQLite `.lgd`, 8.3.12 dan standart yana ketma-ket fayl [s20] | **bor** (`src/journal.rs`, `studio/src/journal.rs`): alohida `baza.events` faylida yoki PostgreSQL jadvalida; oynasi, filtr, XML va CSV ga saqlaş. 1 000 000 hodisada 2 ms da oçiladi | [M] Kunlik bölaklar, ustunli va siqilgan, vaqt va foydalanuvçi böyiça kiçik indeks. Baza tranzaksiyasidan alohida yoziladi. Kunni öçiriş = faylni öçiriş, `vacuum` kerak emas. JSON çiqişi SIEM uçun | 1 | M |
| I7 | Texnologik jurnal | `logcfg.xml`, matn fayllari [s21] | **qisman**. `REGISTR_SQL=1`: `src/query.rs:1649`. Boşqa hodisa yöq | Doim yoqiq halqa bufer (oxirgi 5 daqiqa xotirada), xato yoki sekin sörovda faylga tuşadi. OpenTelemetry formatida çiqariş. XML yoziş şart emas | 2 | M |
| I8 | Zaxira nusxa | .dt yoki СУБД vositasi [T] | **yöq**. Yöq | SQLite: Online Backup API, işni töxtatmaydi. PostgreSQL: `pg_dump` ni çaqiriş. Jadval, soni, va eng muhimi: nusxani avtomatik oçib tekşiriş | 1 | S |
| I9 | Buyruqlar utilitasi (ibcmd, rac) | Konfiguratsiya, baza, nusxa, server [s14][s22] | **qisman**. `src/main.rs:7`: bajariş va tekşiriş bor, boşqariş yöq | Bitta `registr` fayli: `user`, `backup`, `migrate`, `doctor`, `serve`. JSON çiqişi | 1 | S |
| I10 | Bazani boşqa СУБД ga köçiriş | .dt orqali [T] | **yöq**. SQLite va PostgreSQL ikkalasi bor, köçiriş yöq | F6 oqimi: töğridan-töğri quvur, fayl yozmasdan | 2 | S |
| I11 | Ma'lumotlar tarixi (История данных) | Obyekt versiyalari platformada [s16] | **yöq**. Yöq | Faqat özgargan maydonlar va ustunma-ustun siqiş. Yozuv öşa tranzaksiyada | 3 | M |
| I12 | Töliq matnli qidiruv | Alohida indeks fayllari [T] | **yöq**. Yöq | SQLite FTS5 va PostgreSQL `tsvector`: indeks tranzaksiya içida yangilanadi, eskirmaydi. Rus va özbek özak ajratiş kerak | 3 | M |
| I13 | Boşqa СУБД (MS SQL, Oracle, Db2) | MS SQL, Oracle, PostgreSQL [s24], Db2 [T] | **qisman**. SQLite va PostgreSQL: `src/db.rs:67` | Ikkisi yetadi. MS SQL mijoz sörasa. Kam СУБД = har birida çuqurroq tezlik | 3 | L |
| I14 | Qöşimça indekslar | 8.3.26 dan, faqat КОРП litsenziyasida [s2] | **qisman**. `Indexing` öqiladi, har belgilangan maydonga indeks yasaladi: `src/db.rs`. Indeks taklifi yöq | XML dagi `Индексировать` ni bajariş. Keyin sekin sörovlardan indeks taklifi: "bu indeks 4 sörovni tezlatadi" | 2 | S |

### J. Server va kengayiş

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| J1 | Ilova serveri | Klaster: `ragent`, `rmngr`, `rphost` [s17]; kiçik iş uçun avtonom server [s22] | **yöq**. README "Hozirça yöq": har oyna bazaga özi ulanadi | Bitta dastur `registr serve`: HTTPS, tokio, har seansga yengil holat, bajariş alohida oqimlarda. Konfiguratsiya xotirada bitta nusxa (`Arc<Config>` tayyor: `src/interp.rs:69`), seans qiymatlari `Rc` da, şuning uçun bitta seans bitta oqimda bajariladi. Alohida menejer jarayoni kerak emas, seans holati va qulflar PostgreSQL da | 1 | L |
| J2 | Mijoz va server protokoli | Asosiy mijoz TCP, yupqa va veb mijoz HTTP(S) [s17] | **bor**: oyna serverda çiziladi, brauzerga faqat özgargan qismi boradi (`src/relay.rs`, `studio/src/remote.rs`) | WebSocket yoki HTTP/2 ustida ikkilik xabar: forma holatining faqat farqi. Bir bosiş = bitta borib keliş. Röyxat oqim bilan keladi. Eski versiya bilan moslik raqami | 1 | L |
| J3 | `&НаКлиенте`, `&НаСервере` ajratiş | Kompilyatsiyada tekşiriladi, kontekst uzatiladi [T] | **qisman**. `src/parser.rs:93` server şoxlari olinadi, hammasi bitta jarayonda | Mijoz kodi ham serverda bajariladi, mijoz faqat çizadi: tarmoqqa qiymat emas, oyna farqi ketadi. Sekin aloqada: `ПодключитьОбработчикОжидания` va oddiy hisoblar mijozda WASM bilan, keyinroq | 1 | L |
| J4 | Yupqa mijoz | Alohida örnatiladigan dastur [s17] | **bor**: brauzer va Android ilovasi şu oynani server orqali oçadi | Şu oynaning özi J2 bilan. Örnatilgan fayl kiçikligi hisobga olinib, launcher içida | 1 | M |
| J5 | Veb mijoz | Brauzer, örnatmasdan, PWA; server uçun Apache yoki IIS [s23] | **bor**: `registr-studio --serve`, telefon körinişi bilan | [M] Ikki yöl: egui WASM (tez tayyor, katta fayl, matn tanlaş va ekran öquvçisi zaif) yoki HTML ga J2 farqini qöyuvçi yengil mijoz. Qaror (31.12.2026): birinçisi, çunki client hamma qurilmada bitta kod bölişi kerak; ikkinçisi egui'ning ekran öquvçisi yetmasa. Alohida veb server kerak emas | 2 | L |
| J6 | Yuk taqsimlaş | Yangi seans tezroq serverga, 2 barobar farq bölsa köçadi [s17] | **yöq**. Yöq | Bir server yetgunça qilinmaydi. Keyin holatsiz nusxalar va oldida oddiy proksi, seans holati bazada | 3 | L |
| J7 | Nosozlikka çidamlilik | Nosozlik darajasi, seans nusxalari [s17] | **yöq**. Yöq | PostgreSQL replikasi va ikkinçi `registr serve`. Özimiz konsensus yozmaymiz | 3 | L |
| J8 | Qulflar boşqaruvi | Klaster menejerida [s17] | **qisman**. `src/locks.rs`, `src/db.rs:166`: PostgreSQL maslahat qulflari, registr butunligiça qulflanadi | Ölçov qiymatlari xeşi böyiça qulf, doim bir xil tartibda olinadi (özaro kutiş bölmaydi). Parallel ötkazişda asosiy tösiq şu | 1 | M |
| J9 | Fon va reglament vazifalari serverda | Klaster taqsimlaydi [T] | **qisman**. `src/schedule.rs:291`: alohida jarayon, bazada bitta. Fon vazifalari faqat öz dasturida körinadi | J1 içiga oliş: navbat bazada (`FOR UPDATE SKIP LOCKED`), hamma seans köradi. Oynada: keyingi vaqt, oxirgi xato, hozir işga tuşiriş | 1 | M |
| J10 | Baza nusxasi (hisobotlar uçun) | Faqat öqiladigan nusxa, КОРП litsenziyasi [s24] | **yöq**. Yöq | PostgreSQL ning tayyor replikasi: hisobot ulanişi alohida manzilda. SQLite da WAL tufayli öqiş yozişga xalal bermaydi (`src/db.rs:342`) | 2 | S |
| J11 | Дата акселератор | Jadvallar xotirada, katta xotira va litsenziya [s24], 8.3.27 dan diskda ham [s2] | **qisman**. Jamğarma registrlarining ustunli nusxasi xotirada: `src/columns.rs`, oylik jamlar: `src/totals.rs` | Avval jamlar va indeks. Yetmasa DuckDB ga ustunli nusxa, alohida server şart emas. Ölçamasdan boşlanmaydi | 3 | L |
| J12 | Resurs çeklovlari | Seans böyiça xotira, vaqt [T] | **qisman**. Sörovni uziş: `src/db.rs:76`, vazifani bekor qiliş: `src/jobs.rs:244` | Seansga vaqt va xotira çegarasi, qatorlar soni çegarasi. Sabab foydalanuvçiga oddiy söz bilan | 2 | M |
| J13 | Server boşqaruv oynasi | Windows konsoli, `Управление серверами` obrabotkasi, buyruq qatori [s25] | **yöq**. Yöq | [M] `registr serve` içida bitta sahifa: seanslar, sekin sörovlar, vazifalar, xotira. Prometheus manzili | 2 | M |
| J14 | Litsenziyalaş | HASP va dasturiy kalit; 8.5.4 dan yangi menejer [s4] | **yöq**. Kalit umuman yöq | [E] Kalit kerak emas: MIT yoki Apache-2.0. Bu 1C'dan eng katta amaliy farq | 1 | S |
| J15 | Ma'lumotni ajratiş (bitta bazada köp mijoz) | Ajratgiçli umumiy rekvizit [T] | **yöq**. README "ma'lumot ajratiş" yöq | Har mijozga alohida baza yoki PostgreSQL sxemasi: ajratiş kafolati kuçliroq, nusxa va öçiriş oson. Ajratgiçni öqiş faqat УТ uçun | 3 | M |

### K. Integratsiya

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| K1 | Fayllar, vaqtinçalik fayl, ZIP | `Файл`, `КопироватьФайл`, `ЧтениеТекста`, ZIP; 8.3.26 dan 7z va tar öqiş [s2] | **bor**: `src/files.rs`, `src/zip.rs`, oqimlar `src/raw.rs`. Ruxsat berilgan papkalar röyxati (H12) hali yöq | Oqim bilan öqiş, H12 papkalari tekşiruvi. Yöl töğridan-töğri OS'ga berilmaydi | 1 | M |
| K2 | JSON | Oqimli va obyektli öqiş, yoziş [s26] | **bor**: oqimli va obyektli (`tests/texts.rs`) | Oqimli tahlilçi, töğridan-töğri `Структура`. Son `Decimal` bölib qoladi, `f64` orqali ötmaydi (summa buzilmaydi) | 1 | S |
| K3 | XML öqiş, yoziş, DOM, XSLT | Bor [s26], XSLT [T] | **bor**: DOM, XPath va XSL qöşildi (`src/dom.rs`, `src/xpath.rs`), HTML öqiş (`src/html.rs`). Taşqi entity öqilmaydi | `ЧтениеXML`, `ЗаписьXML`, `XMLСтрока`, `XMLЗначение` birinçi. XSLT kerak bölsa keyin. Taşqi entity öqilmaydi | 1 | M |
| K4 | XDTO | Tur paketlari, obyekt fabrikasi [s26] | **bor**: paketlar, obyekt fabrikasi, tekşiriş; БСП ning 59 paketi (21716 tur) 0,77 s da yuklanadi. `ЭкспортСхемыXML` yöq | Paketdan içki tur jadvali yasaladi, `СериализаторXDTO` K3 ustida. EnterpriseData şusiz işlamaydi | 2 | L |
| K5 | HTTP mijoz | `HTTPСоединение`, `HTTPЗапрос`, proksi, sertifikat [s26] | **bor** (`src/http_client.rs`, rustls): sertifikat doim tekşiriladi, vaqt çegarasi bor, ulaniş qayta işlatiladi | rustls bilan, sertifikat tekşiruvi har doim. Vaqt çegarasi standart bor, ulaniş qayta işlatiladi, H12 manzil röyxati | 1 | M |
| K6 | HTTP servislar | Ildiz URL, şablon, metod, modul [s26] | **bor** (`src/service.rs`, `src/host.rs`): `registr http`, `/healthz`, işonçli proksi, SIGTERM da işni tugatib töxtaydi. TLS nginx yoki Caddy da: `docs/ornatish.md` | J1 içida: `HTTPServices/*.xml` marşrutga aylanadi, alohida Apache yoki IIS naşri kerak emas. OpenAPI hujjati özi yasaladi | 1 | M |
| K7 | SOAP servis va mijoz | `WSПрокси`, veb servislar [s26] | **yöq**. `src/metadata.rs:14` da nomi | Faqat mijoz tomoni (WSDL dan) va eski almaşinuv uçun zarur servislar. Yangi işga HTTP va JSON | 3 | L |
| K8 | OData | 3.0, Atom va JSON, avtomatik, huquq bilan [s27] | **yöq**. Yöq | Metama'lumotdan yasaladi, OData 3 JSON qismi (eski mijozlar uçun). Yonida sodda JSON API: `$filter` sörov daraxtiga ögiriladi, RLS özi işlaydi | 2 | M |
| K9 | WebSocket | 8.3.27 dan mijoz sifatida [s2] | **qisman**: oyna uçun server tomoni bor (`src/relay.rs`), BSL dagi mijoz yöq | Mijoz ham, server ham (J1): xabar kelganda BSL hodisasi. Server tomoni 1C'da körsatilmagan [T] | 3 | M |
| K10 | Integratsiya servislari, xabarlar navbati | 1С:Шина bilan [s28]; gRPC e'loni 2026 [s4] | **yöq**. Yöq | "Çiqiş qutisi" jadvali: xabar hujjat bilan bir tranzaksiyada yoziladi, alohida işçi yuboradi (kamida bir marta, takror kaliti bilan). Ulagiçlar: HTTP, keyin RabbitMQ yoki Kafka | 2 | M |
| K11 | Almaşinuv rejalari | Özgarişni röyxatga oliş, raqamli xabar, tasdiq [s29] | **qisman**. Tugunlar bor: `src/write.rs:61`. Röyxatga oliş va xabar yöq (README) | Bitta umumiy jurnal jadvali (obyekt, versiya raqami), tugunda "qayergaça oldi" soni. 1C'dagi har tugunga alohida yozuv örniga: N tugunda yoziş N marta emas, 1 marta. Tugunga xos filtr tanlaşda | 1 | L |
| K12 | Taqsimlangan baza (РИБ) | Bir xil konfiguratsiya, xabar orqali [s29] | **yöq**. Yöq | K11 dan keyin. Konfiguratsiya xabarda emas, xeş bilan alohida keladi | 3 | L |
| K13 | Universal almaşinuv, EnterpriseData | XML format, Конвертация данных [s30] | **yöq**. Yöq | K3, K4, K11 dan keyin 1C bilan almaşiş uçun zarur. Format oçiq hujjatlari böyiça, öz sinov fayllari bilan | 2 | L |
| K14 | Poçta | SMTP, POP3, IMAP [s30] | **bor**: SMTP, IMAP, POP3 (`src/mail.rs`, `src/mailin.rs`), haqiqiy serverda sinalmagan | Papka yaratiş va köçiriş keyin | 2 | M |
| K15 | FTP | `FTPСоединение` [s26] | **yöq**. Yöq | Eski almaşinuv uçun oddiy mijoz. SFTP foydaliroq | 3 | S |
| K16 | SMS, messenjer | Platforma va kutubxona orqali; WhatsApp hamkorlik tizimida [s2] | **yöq**. Yöq | Alohida obyekt kerak emas: K5 va tayyor modul. Mahalliy provayder va Telegram bot namunasi | 3 | S |
| K17 | COM, taşqi ulaniş, OLE | Faqat Windows [s30] | **yöq**. Yöq | Qilinmaydi. Excel uçun fayl öqiş va yoziş (XLSX yoziş bor: `src/sheet_out.rs:140`), boşqasiga HTTP | 3 | L |
| K18 | Taşqi komponentalar (Native API) | C++ kutubxona, Windows, Linux, macOS, mobil [s31] | **yöq**. `ПодключитьВнешнююКомпоненту` yöq, kutubxona yuklaş yöq | Alohida jarayonda yuklaş: komponenta yiqilsa dastur yiqilmaydi, H12 ruxsati söraladi. Yangi komponentalar uçun WASM: har platformaga bitta fayl. ABI faqat oçiq hujjat böyiça | 2 | L |
| K19 | Taşqi ma'lumot manbalari | ODBC, jadval va funksiyalar [s30] | **yöq**. Yöq | PostgreSQL, SQLite, CSV avval. PostgreSQL da `postgres_fdw`: şartlar manbada bajariladi | 3 | L |
| K20 | Excel va CSV dan yuklaş | Tabloviy hujjat öqiş [T] | **yöq**. Öqiş yöq, yoziş bor: `src/sheet_out.rs:8` | [M] Ustunlarni özi moslaydigan yuklaş oynasi: xato qator belgilanadi, qolgani yuklanadi. Narxlar va qoldiqlar uçun birinçi kunda kerak | 1 | M |
| K21 | 1С:Аналитика | Alohida mahsulot, baza nusxasi ustida [s24] | **yöq**. Yöq | Qilinmaydi: oçiq BI (Metabase, Superset) uçun PostgreSQL da öqiş körinişlari, tuşunarli nomlar bilan, RLS ga ehtiyot | 3 | M |
| K22 | Kriptografiya, elektron imzo | `МенеджерКриптографии`, taşqi modullar, CMS [s32] | **yöq**. Yadroda faqat SHA-256 va HMAC (parol) | [E] Avval `ХешированиеДанных`, Base64, CMS öqiş. Imzo: mahalliy provayder (Özbekistonda E-IMZO) orqali, kalit bizning jarayonga kirmaydi. Qaysi bozor birinçi ekani egasining qarori | 2 | L |
| K23 | Hamkorlik tizimi (çat, video) | Alohida server [s26] | **yöq**. Yöq | Qilinmaydi. Hujjatga izoh va bildirişnoma yetadi | 3 | M |

### L. Savdo uskunasi

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| L1 | Ştrix-kod skaneri | Драйвер yoki klaviatura rejimi, БПО kutubxonasi [s33] | **bor**, haqiqiy skanerda sinalmagan. `ВнешнееСобытие` formada: klaviatura skaneri va COM-port (`studio/src/work/`, `src/port.rs`) | Klaviatura rejimini drayversiz ajratiş: belgilar orasi 30 ms dan kam va Enter bilan tugasa, bu skaner. Fokus qayerda bölsa ham hodisa boradi. Kassa va ombor uçun birinçi iş | 1 | S |
| L2 | Ştrix-kod va QR çiziş | Komponenta orqali [T] | **bor**. `НарисоватьШтрихкод`: EAN13, EAN8, Code128, GS1-128, Code39, ITF14, QR, DataMatrix, GS1DataMatrix; oyna va PDF da vektor | EAN-13, Code 128, QR, DataMatrix yadroning özida, PDF va oynaga vektor | 1 | S |
| L3 | Fiskal kassa (ККТ), çek | БПО drayverlari [s33] | **yöq**. Yöq | [E] Drayver oddiy HTTP yoki alohida jarayon. Özbekistonda virtual kassa va soliq talabi: hujjat va sertifikat kerakligi aniqlanadi [T] | 2 | L |
| L4 | Tarozi, narx körsatgiç, tölov terminali, çek printeri | БПО [s33] | **qisman**. Çek printeri bor: `ПринтерЧеков` (ESC/POS), haqiqiy printerda sinalmagan. Yorliq printeri, tarozi, xaridor ekrani va «Qurilmalar» oynasi bor (31.12.2026, `src/devices.rs`), haqiqiy qurilmada sinalmagan. Terminal yöq | Boğlaniş tayyor: `ПоследовательныйПорт` (`src/port.rs`, COM-port va tarmoq). Qoldi: ESC/POS töğridan-töğri (USB, tarmoq): 1 soniyadan kam, brauzersiz. Terminal: bank protokoli böyiça alohida | 2 | M |
| L5 | Yorliq va narx yorliği çop etiş | Maket va printer drayveri [T] | **yöq**. A4 sahifalaş: `src/pages.rs` | Yorliq ölçami va ZPL yoki TSPL çiqişi | 2 | S |
| L6 | Telefoniya | Hamkorlik tizimi yoki taşqi yeçim [T] | **yöq**. Yöq | K6 ga kelgan sörov (webhook) mijoz kartasini oçadi. Alohida mexanizm kerak emas | 3 | S |

### M. Mobil

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| M1 | Mobil mijoz (serverga ulanadi) | Android, iOS; avtonom rejimli turi ham [s34] | **qisman**: Android ilovasi bor (`android/`), telefonda sinalmagan; iOS yöq | J2 protokoli ustida. Avval J5 ning telefon körinişi (örnatmasdan), keyin alohida ilova. Dökonga qöyiş [E] | 2 | L |
| M2 | Mobil platforma (telefondagi baza) | Mahalliy baza, almaşinuv bilan [s34] | **yöq**. Yadro SQLite bilan işlaydi, Android (ARM64, API 26) uçun özgarişsiz yiğiladi, telefonda işga tuşirilmagan [T] | Bir xil yadro telefonda, K11 bilan sinxron. Ombor uçun: skaner, internetsiz sanaş | 3 | L |
| M3 | Ilova yiğiş xizmati | Bulut xizmati yoki yiğuvçi [s34] | **yöq**. Yöq | [E] Bitta umumiy ilova, konfiguratsiya serverdan keladi: har mijozga alohida yiğiş şart emas. Dökon akkaunti alohida qaror | 3 | M |
| M4 | Kamera bilan kod öqiş, geojoy, push | Bor [T] | **yöq**. Yöq | Brauzer `BarcodeDetector` hamma joyda yöq, WASM öquvçi zaxira. M1 bilan birga | 3 | M |

### N. Platformalar va paketlar

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| N1 | Linux | deb, rpm, server va mijoz [T] | **bor** (`packaging/make.sh`): deb, rpm, tar.gz va kutubxonasiz buyruq dasturi | Bitta boğliqliksiz fayl, AppImage yoki Flatpak, deb. Naşr joyi [E] | 1 | S |
| N2 | Windows | Örnatuvçi, tarmoq orqali [T] | **bor** (`packaging/registr.nsi`): zip va administrator huquqisiz örnatuvçi, uç tilda. Faqat wine da sinaldi, imzo yöq | Bitta oyna: studio. `ui-win32` va `ui-iced` ni saqlaş uç barobar mehnat, töxtatiş kerakligi [E]. Kod imzosi [E] | 1 | M |
| N3 | macOS | Mijoz bor [T] | **qisman**. Şartli kod bor: `studio/src/launch.rs:272`, sinalmagan [T] | Universal fayl, notarizatsiya [E] | 3 | M |
| N4 | Avtomatik yiğiş va sinov (CI) | 1C'ning içki jarayoni oçiq emas | **bor**: `.github/workflows`, `packaging/Jenkinsfile`. GitHub dagi naşr yöli hali bir marta ham yurgizilmagan | Har özgarişda: SQLite, PostgreSQL, uç OS. Naşr SBOM va imzo bilan. Hisobot joyi [E] | 1 | S |
| N5 | Konteyner | Rasmiy tayyor rasm borligi aniqlanmadi [T] | **bor**: `Dockerfile`, `compose.yaml`, `deploy/`. amd64 da sinaldi, arm64 hali yurgizilmagan | `registr serve` uçun kiçik rasm, oddiy foydalanuvçi nomidan | 2 | S |
| N6 | Interfeys tillari | Köp til [T] | **yöq**. Studiya matnlari kodda rusça: `studio/src/app.rs:52` | Matnlar jadvali: özbek lotin, rus, ingliz. Qatorlar köpaygani sari qiyinlaşadi, erta boşlaş kerak | 2 | M |
| N7 | Qulaş hisoboti va matnni tiklaş | Dump va texnologik jurnal [s21] | **tayyor**. Fon vazifasidagi içki xato aytiladi, oyna qoladi; qulaş hisoboti sozlamalar yonidagi faylda, saqlanmagan modul matni keyingi oçilişda taklif qilinadi (`studio/src/crash.rs`) | Studiyada `panic = "unwind"`, fon vazifasi yiqilsa oyna qoladi. Panikada tahrirlanayotgan matn vaqtinçalik faylga (har 10 soniyada ham), keyingi oçilişda tiklaş. Heç narsa tarmoqqa yuborilmaydi | 1 | S |

## TODO: tartib bilan

Har qatorda jadvaldagi raqamlar turadi. «Avval» dan keyingi raqamlar tugamasdan boşlab bölmaydi yoki ikki marta iş böladi.

### 1-bosqiç. Tez tuzatişlar (har biri S)

Yangi oyna deyarli kerak emas, foydasi darhol seziladi.

- [x] **H15** Windows'da tuz va kalitlar uçun kriptografik tasodifiy son
- [x] **H13** PostgreSQL ga TLS, `sslmode` ni hisobga oliş
- [ ] **N7** Studiyada içki xato oynani yopmasin, saqlanmagan matn tiklansin
- [x] **B5, E1** Forma, buyruq, ilova va seans modullarini daraxtga qöşiş, ularda töxtaş nuqtasi
- [ ] **E8** `edtconv check --json` natijasini muammolar paneliga çiqariş
- [x] **B3** Metod parametrlarini körsatiş
- [x] **E2, E3** Şartli nuqta, jurnalga yozadigan nuqta, xatoda töxtaş
- [ ] **H1** `registr user add` va foydalanuvçilar oynasi [M]
- [ ] **H4** Notöğri parol uçun ösuvçi kutiş
- [ ] **I8** `registr backup`: nusxa va uni oçib tekşiriş
- [ ] **I9, F9** `registr check`, `build`, JSON çiqişi, aniq qaytiş kodlari. Avval: E8
- [ ] **N4** CI: SQLite, PostgreSQL, uç OS [E: qayerda]

### 2-bosqiç. Kiçik konfiguratsiyani yaratiş va yuritiş

Maqsad: noldan kiçik savdo konfiguratsiyasini faqat Registr'da yoziş, işga tuşiriş va yangilaş.

- [ ] **A1, A7** Umumiy obyekt modeli, töliq daraxt, podsistemalar va iş oynasidagi bölimlar
- [ ] **A2, A3, A4** XML yozuvçi (faqat özgargan tugun), xossalar palitrasi [M], tur tanlaş [M]. Avval: A1
- [ ] **G2** Böş konfiguratsiya va namuna. Avval: A2
- [ ] **I3** Bazada konfiguratsiya xeşi va nusxasi
- [ ] **I1** Tuzilişni yangilaş rejasi: tur va nom özgarişi, öçiriş. Avval: I3
- [ ] **A5, A11** Teskari indeks, tez qidiriş va almaştiriş. Avval: A1
- [x] **B6** _(sörov matnidagi nomlar; özgaruvçi va parametr soni hali yöq)_ Çuqurroq sintaksis tekşiruvi. Avval: A5
- [ ] **C1** Forma muharriri [M]. Avval: A2, A3
- [ ] **C4** Rollar matritsasi [M]. Avval: A2
- [x] **B2, B7** Turlarni biladigan töldiriş va öz yordam matnlarimiz. Avval: A5
- [ ] **B10, B9** Sörov konsoli, keyin sörov tuzuvçi [M]
- [ ] **D1** Git: farq, tarix, tarmoq
- [x] **E9** `registr test`. Avval: I9
- [ ] **E6** (yadrosi tayyor) Tezlikni ölçaş va N+1 ogohlantirişi
- [ ] **H12** Ruxsatlar röyxati va xavfsiz rejim
- [x] **K1, K2, K3** Fayl, JSON, XML. Avval: H12
- [ ] **K20** Excel va CSV dan yuklaş [M]. Avval: K1
- [x] **L1, L2** Skaner va ştrix-kod çiziş
- [ ] **I6** Jurnal [M]
- [ ] **I4, I5** `registr doctor`, belgilanganlarni öçiriş, havolalar
- [ ] **F6, I10** Öz baza formati, SQLite va PostgreSQL orasida köçiriş
- [x] **N1, N2** Linux va Windows paketlari [E]. Avval: N4
- [ ] **G6** Parolni tizim omborida saqlaş

### 3-bosqiç. Server va köp foydalanuvçi

Işonçsiz tarmoqda işlaşning şarti. Forma modeli tayyorligi yordam beradi.

- [ ] **J2, J3** Forma farqi protokoli, kod serverda bajariladi
- [ ] **J1, H11** `registr serve`: seanslar, huquq serverda. Avval: J2, H13
- [ ] **J4** Studiyaning iş oynasi yupqa mijoz sifatida. Avval: J1
- [ ] **J8** Registr qulflarini ölçov böyiça toraytiriş
- [ ] **J9** Fon va reglament vazifalari umumiy navbatda. Avval: J1
- [ ] **H8, H9** Faol seanslar, bloklaş va ogohlantiriş. Avval: J1
- [ ] **K5, K6** HTTP mijoz va HTTP servislar. Avval: H12, J1
- [ ] **E5** Fon va masofaviy otladka. Avval: J1
- [ ] **H6, H7, H3** OIDC, JWT, TOTP va passkey, parol talablari. Avval: J1
- [ ] **J5** Veb mijoz [M]. Avval: J2
- [ ] **J13, G3, J12** Boşqaruv sahifasi [M], umumiy bazalar, çeklovlar. Avval: J1
- [ ] **I7** Halqa buferli texnologik jurnal
- [ ] **N5** Konteyner. Avval: J1

### 4-bosqiç. УТ ning qismlari

Avval alohida qismlar (ma'lumotnomalar, savdo hujjati, bitta hisobot), butun УТ emas. Yadro qismlari `docs/reja-1.md` da.

- [ ] **D7** Taşqi hisobot va obrabotkalar. Avval: H12
- [x] **D5** Kengaytmalarni qöllaş
- [ ] **D6** Kengaytma yaratiş [M]. Avval: A5
- [ ] **D3, D4** Uç tomonlama birlaştiriş [M], поставщик tarmoği. Avval: A1, D1
- [ ] **F7** 1C bazasidan ma'lumot köçiriş obrabotkasi [E]. Avval: K3
- [ ] **K11** Özgarişlar jurnali va almaşinuv xabarlari
- [x] **K4** XDTO
- [ ] **K13** EnterpriseData. Avval: K11
- [ ] **K22** Xeş, Base64, imzo [E]. Avval: H12
- [ ] **K18** Taşqi komponentalar alohida jarayonda. Avval: H12
- [ ] **L3, L4, L5** Kassa [E], tarozi, terminal, yorliq. Avval: K18 yoki K5
- [ ] **I14** `Индексировать` va indeks taklifi. Avval: I1
- [ ] **H10** RLS sörovini bitta bajarişga keltiriş
- [ ] **C2, C3** СКД va maket muharrirlari [M]. Avval: A2
- [ ] **A6, A9, C5, C6, F8, E4** Refaktoring, buyruq interfeysi [M], predefined, jadval, tarjima [M], tablo. Avval: A2, A5
- [ ] **K14, K10, K8** Poçta, xabarlar navbati, OData. Avval: J1, K5
- [ ] **I2** Töxtamasdan yangilaş. Avval: I1, J1
- [ ] **J10** Hisobotlar uçun replika. Avval: J1
- [ ] **F3, F1, F4, F5, G4** EDT ni qisman ögiriş, .cf kamçiliklari, yangilaş paketlari, namuna töplami [E], avtomatik yangilaniş [E]. Avval: N4
- [ ] **E7, E10** Qoplaniş, forma stsenariysi sinovlari. Avval: E6, E9
- [ ] **N6, B1** Interfeys tillari, yiğiş va formatlaş

### 5-bosqiç. Keyin, talab bölsa

Ölçov yoki mijoz sörovi bölmasa boşlanmaydi.

- [ ] **M1, M3, M2, M4** Telefon: avval veb mijoz körinişi, keyin ilova [E], keyin mahalliy baza. Avval: J2, J5, K11
- [ ] **J11, J6, J7, J15** Ustunli nusxa, yuk taqsimlaş, çidamlilik, mijozlarni ajratiş. Avval: J1
- [ ] **K12, K9, K7, K15, K16, K19, L6** РИБ, WebSocket, SOAP, FTP, SMS, taşqi manbalar, telefoniya. Avval: K5, K11
- [ ] **I11, I12, I13, H5, H14, H2** Ma'lumot tarixi, töliq matnli qidiruv, boşqa СУБД, OS bilan kiriş, şifrlaş, Argon2id
- [ ] **A8, A10, B4, B8, F2, G1, G5, D8, E11, N3** Kiçik muharrirlar, hisobot, şablonlar, kalitlar, macOS

### Qilinmaydigan yoki almaştiriladigan işlar (kelişilgandan keyin)

- [ ] **D2** Xranilişçe örniga git
- [ ] **K17** COM va OLE örniga fayl va HTTP
- [ ] **K21, K23** 1С:Аналитика örniga oçiq BI, çat va video qilinmaydi
- [ ] **C7** Geografik sxema muharriri
- [ ] **J14** Litsenziya kaliti bölmasligini README da tasdiqlaş [E]

## Maket kerak bölgan oynalar

Tasdiqlanmagunça kod yozilmaydi: A3 (xossalar palitrasi), A4 (tur tanlaş oynasi (tarkibiy tur)), A9 (umumiy buyruqlar, buyruq interfeysi muharriri), B9 (sörov tuzuvçi), C1 (forma muharriri), C2 (СКД sxemasi muharriri), C3 (tabloviy hujjat (maket) muharriri), C4 (rollar va huquqlar muharriri), C6 (reglament vazifasi jadvali muharriri), D3 (soliştiriş va birlaştiriş), D6 (kengaytma yaratiş oynasi), F8 (interfeys matnlarini tarjima qiliş), H1 (foydalanuvçilar röyxati oynasi), I6 (jurnal (журнал регистрации)), J5 (veb mijoz), J13 (server boşqaruv oynasi), K20 (excel va csv dan yuklaş).

## Qaror kerak

- `edtconv` ni birga tarqatiş.
- N1, N2, N3, N4, G4: qayerda naşr qilinadi, yangilaniş va imzo kaliti kimda. `ui-win32` va `ui-iced` 26.12.2026 da olib taşlandi (git tarixida bor).
- F5: namuna konfiguratsiya va demo ma'lumot.
- F7: 1C bazasidan köçiriş obrabotkasini çiqariş va УТ kabi konfiguratsiyalarning öz litsenziya şartlari: ularni kim qanday işlatişi mumkinligini huquqiy tekşiriş.
- K22, L3: qaysi davlat bozori birinçi, soliq va imzo talablari, sertifikat. Bu bandlar qonun hujjatlari böyiça tekşirilmagan.
- H14: fayl bazani şifrlaş kerakmi.
- M1, M3: ilova dökonlari akkaunti.
- D2, K17, K21, K23: bu qismlarni umuman qilmaslik.

## Tekşirilmagan joylar

- its.1c.ru sahifalari va infostart maqolalarining köpi oçilmadi, 1c-dn.com sahifalari 404 berdi, veb sörovlar çegarasi ham tugab qoldi. Şuning uçun [T] belgili qatorlar xotiradan.
- wonderland blogida ayrim havolalar maqola örniga umumiy röyxatni berdi. 8.5.x haqidagi [s3] va [s4] gaplar faqat sarlavha va qisqa matnga tayanadi.
- `.cf` içidagi qöllab-quvvatlaş holati `edtconv` dan ötganda saqlanişi, studio ning Windows va macOS da işlaşi sinalmadi.

## Manbalar

- [s1] [Konfigurator vositalari röyxati](https://v8.1c.ru/platforma/sreda-bystroy-razrabotki/): öqildi (faqat nomlar röyxati, tafsilot xotiradan).
- [s2] [8.5.1, 8.3.27 va 8.3.26 özgarişlari](https://dl03.1c.ru/content/Platform/8_5_1_189/1cv8upd_8_5_1_189.htm): öqildi, oxirgi qismi emas.
- [s2] [8.3.27 özgarişlari](https://dl04.1c.ru/content/Platform/8_3_27_1508/1cv8upd_8_3_27_1508.htm): öqildi, oxirgi qismi emas.
- [s3] [8.5.5 va 8.5.6 böyiça e'lonlar](https://wonderland.v8.1c.ru/blog/obnovlen-plan-zadach-na-versiyu-8-5-5-platformy-1s-predpriyatie-2/): blog röyxatining qisqa matnlari öqildi.
- [s4] [1C texnologik blogi röyxati](https://wonderland.v8.1c.ru/?SHOWALL_1=1): sarlavhalar öqildi, maqolalar özi oçilmadi.
- [s4] [Blog, 3-sahifa (qoplaniş, gRPC, rollar, eng kam huquq)](https://wonderland.v8.1c.ru/?PAGEN_1=3): sarlavhalar öqildi.
- [s4] [Blog, 7-sahifa (litsenziya, töxtovsiz yangilaş)](https://wonderland.v8.1c.ru/?PAGEN_1=7): sarlavhalar öqildi.
- [s5] [EDT 2025.1 RC](https://infostart.ru/journal/news/mir-1s/vyshel-1s-edt-2025-1-rc-s-podderzhkoy-8-5-i-git-lfs_2447759/): öqildi.
- [s6] [Guruhli işlab çiqiş (xranilişçe)](https://v8.1c.ru/platforma/gruppovaya-razrabotka/): öqildi.
- [s7] [Soliştiriş va birlaştiriş](https://v8.1c.ru/platforma/sravnenie-i-obedinenie-konfiguraciy/): öqildi.
- [s8] [Yetkaziş va qöllab-quvvatlaş](https://v8.1c.ru/platforma/postavka-i-podderzhka/): öqildi.
- [s9] [Kengaytmalar](https://v8.1c.ru/platforma/rasshireniya/): öqildi.
- [s10] [Otladka amaliyoti](https://1c-only.ru/baza-znaniy/otladka-1c-129/): öqildi.
- [s11] [Otladçik](https://v8.1c.ru/platforma/otladchik/): öqildi.
- [s12] [Serverda otladka](https://1c-only.ru/baza-znaniy/otladka-na-servere-1c-142/): öqildi.
- [s13] [Sinov, qoplaniş, tekşiruvlar](https://infostart.ru/1c/articles/1445790/): faqat qidiruv natijasida körildi.
- [s13] [YAxUnit](https://infostart.ru/1c/articles/1976659/): faqat qidiruv natijasida körildi.
- [s14] [Administrator vositalari](https://v8.1c.ru/platforma/instrumenty-administratora/): öqildi.
- [s15] [Autentifikatsiya rivoji (8.3.22)](https://wonderland.v8.1c.ru/blog/razvitie-mekhanizmov-autentifikatsii/?sphrase_id=819089): öqildi.
- [s16] [Xavfsizlik](https://v8.1c.ru/platforma/bezopasnost/): öqildi.
- [s16] [Autentifikatsiya mexanizmlari](https://v8.1c.ru/platforma/mehanizmy-autentifikacii/): öqildi.
- [s17] [Serverlar klasteri haqida (1C, Habr)](https://habr.com/ru/companies/1c/articles/493008/): öqildi.
- [s18] [Реструктуризация v2](https://infostart.ru/1c/articles/934237/): faqat qidiruv natijasida körildi.
- [s19] [v2, 36 TB baza](https://infostart.ru/1c/articles/2270273/): oçilmadi, faqat sarlavha.
- [s20] [Jurnal formatlari](https://rg-soft.ru/articles/nastroyka-zhurnala-registratsii-1s/): öqildi.
- [s21] [Texnologik jurnal](https://v8.1c.ru/platforma/tehnologicheskiy-zhurnal/): öqildi.
- [s22] [ibcmd va avtonom server](https://infostart.ru/1c/articles/2500569/): faqat qidiruv natijasida körildi.
- [s23] [Veb mijoz](https://v8.1c.ru/platforma/web-klient/): öqildi.
- [s24] [Baza nusxalari va Дата акселератор](https://infostart.ru/1c/articles/1053895/): öqildi (8.3.14 davridagi maqola).
- [s25] [Klasterni boşqariş](https://v8.1c.ru/platforma/administrirovanie-klastera-serverov/): öqildi.
- [s26] [Integratsiya mexanizmlari](https://v8.1c.ru/platforma/integraciya/): öqildi (faqat nomlar röyxati, tafsilot xotiradan).
- [s27] [REST va OData](https://v8.1c.ru/platforma/rest-interfeys/): öqildi.
- [s28] [Integratsiya servislari](https://infostart.ru/1c/articles/2042916/): faqat qidiruv natijasida körildi.
- [s29] [Ma'lumot almaşinuvi](https://v8.1c.ru/platforma/obmen-dannymi/): öqildi.
- [s30] [1C integratsiya vositalari (1C, Habr)](https://habr.com/en/companies/1c/articles/308420/): öqildi.
- [s31] [Taşqi komponentalar](https://kvant-c.ru/faq/1c-external-components/): öqildi.
- [s32] [Kriptografiya (xavfsizlik sahifasidan)](https://v8.1c.ru/platforma/kriptografiya/): oçilmadi, faqat s16 dagi tavsif.
- [s33] [Ulanadigan uskunalar kutubxonasi](https://its.1c.ru/db/bpodoc): faqat qidiruv natijasida körildi.
- [s34] [Mobil platforma](https://v8.1c.ru/platforma/mobilnaya-platforma-1s-predpriyatiya/): öqildi.
