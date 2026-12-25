# Reja, ikkinchi qism: dasturchi, administrator, integratsiya va o'rnatish

Bu yerda 1C'ning konfigurator, EDT, administratsiya, server, integratsiya, mobil va paketlar qismi ko'rilgan. Til, so'rovlar, registrlar, formalar, hisobotlar va foydalanuvchi oynalari `docs/reja-1.md` da.

## Qanday o'qiladi

- **bor**: ishlaydi. **qisman**: bir qismi ishlaydi, yetishmagani shu yerda yozilgan. **yo'q**: kodda topilmadi. Holat 2026-12-25 da kodni o'qib va qidirib aniqlandi, fayl va qator shu kundagi nusxaniki (`cc4efc6`).
- Haqiqiy УТ yoki haqiqiy 1C bilan sinov bu ishda o'tkazilmadi. «Yaxshiroq yechim»dagi tezlik haqidagi gaplar loyiha g'oyasi, o'lchov emas (o'lchangan joyi alohida aytilgan).
- Muhimligi: 1 kichik konfiguratsiya, ma'lumot xavfsizligi yoki УТ ga o'tish uchun zarur, 2 УТ va jamoa uchun kerak, 3 keyinroq.
- Hajmi: S bir necha kun, M bir necha hafta, L bir oydan ko'p (bitta odam ishi bo'yicha taxmin).
- **[M]** avval maket kerak, **[E]** loyiha qarori kerak (litsenziya, nashr, sertifikat), **[T]** 1C haqidagi gap yoki sinalmagan joy manbada tekshirilmadi, xotiradan yozilgan. [s1] kabi belgilar manbalar ro'yxatiga qaraydi.
- 1C dasturlari ochib ko'rilmagan, hujjatlardan matn ko'chirilmagan.

## Umumiy holat

| Guruh | bor | qisman | yo'q | jami |
| --- | ---: | ---: | ---: | ---: |
| A. Konfigurator: metama'lumot bilan ishlash | 0 | 4 | 7 | 11 |
| B. Modul muharriri | 2 | 4 | 4 | 10 |
| C. Ko'rinishli muharrirlar | 0 | 0 | 7 | 7 |
| D. O'zgarishlar, jamoa, kengaytma | 0 | 1 | 7 | 8 |
| E. Otladka, tezlik o'lchash, sinov | 1 | 3 | 7 | 11 |
| F. Yetkazish va fayllar | 3 | 1 | 5 | 9 |
| G. Ishga tushirish va bazalar ro'yxati | 1 | 3 | 2 | 6 |
| H. Foydalanuvchilar, kirish, xavfsizlik | 2 | 1 | 12 | 15 |
| I. Bazani boshqarish | 0 | 5 | 9 | 14 |
| J. Server va kengayish | 0 | 5 | 10 | 15 |
| K. Integratsiya | 0 | 1 | 22 | 23 |
| L. Savdo uskunasi | 0 | 0 | 6 | 6 |
| M. Mobil | 0 | 0 | 4 | 4 |
| N. Platformalar va paketlar | 0 | 3 | 4 | 7 |
| **Jami** | **9** | **31** | **106** | **146** |

## Eng muhim o'nta bo'shliq

1. Huquq mijoz tomonida: har oyna PostgreSQL ga o'zi ulanadi, СУБД parolini bilgan odam rollarni chetlab o'tadi. Ilova serveri yo'q (J1, H11), ulanish shifrlanmaydi (H13).
2. Konfigurator faqat modul matnini tahrirlaydi: obyekt, xossa, forma va rolni o'zgartirib bo'lmaydi (A2, A3, C1, C4).
3. Baza tuzilishini yangilash faqat qo'shadi: tur, nom o'zgarishi va o'chirish yo'q (I1), baza qaysi konfiguratsiyaniki ekani yozilmaydi (I3).
4. Forma modullari studiyada ko'rinmaydi, ularda to'xtash nuqtasi ham yo'q (B5).
5. Kengaytma, tashqi hisobot va obrabotkalar ochilmaydi, holbuki `edtconv` ularni o'gira oladi (D5, D7).
6. Kodda fayl, JSON, XML va HTTP yo'q, demak hech qanday almashinuv yozib bo'lmaydi (K1, K2, K3, K5, K6). Undan oldin ruxsatlar chegarasi kerak (H12).
7. Ma'lumotni ko'chirish va saqlash yo'li yo'q: zaxira nusxa, o'z formati, 1C bazasidan ko'chirish (I8, F6, F7).
8. Administratorga hech narsa ko'rinmaydi: foydalanuvchilar oynasi, faol seanslar, jurnal, tekshirish va tuzatish (H1, H8, I6, I4).
9. Solishtirish, birlashtirish va поставщик yangilanishi yo'q: УТ ni o'zgartirib yangilab bo'lmaydi (D3, D4).
10. Konfiguratsiya sifatini tekshiradigan vosita yo'q: sinov yurgizuvchi, tezlik o'lchash, 157 qoidali tekshiruv ulanmagan (E9, E6, E8).

## Ishga solinmagan tayyor narsa: edtconv

`src/source.rs:44` dasturni topadi, `src/source.rs:131` atrofida `edt2xml` va `cf2xml`, `src/source.rs:165` da `edt2cf` va `xml2cf` chaqiriladi. 0.7.12 yordamida yana bular bor (shu ishda faqat yordam matni, `rules list` va `check` ishga tushirib ko'rildi):

- `cfe2xml`, `epf2xml`, `erf2xml` va teskarisi: D5, D7 uchun asos.
- `check` va 157 qoida: E8.
- `object new` va `object adopt`: A2 va D6 ning birinchi qadami.
- `detect`: fayl versiyasini aniqlash.

Cheklovlar: `.dt` va `.cfu` bo'yicha buyruq yo'q, ketma-ketliklar `.cf` ga yozilmaydi (README). `edtconv` alohida dastur, uni Registr bilan birga tarqatish va litsenziyasi [E].

## Jadvallar

### A. Konfigurator: metama'lumot bilan ishlash

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| A1 | Metama'lumot daraxti | Hamma turdagi obyektlar daraxti, qidiruv va podsistema bo'yicha filtr [s1] | **qisman**. `studio/src/project.rs:86`, `studio/src/view.rs:170`: 18 tur va umumiy modullar, faqat ko'rish. Podsistema, rol, umumiy forma, maket, rasm, reglament vazifasi, HTTP servis, forma ko'rinmaydi | Bitta umumiy obyekt modeli: har `*.xml` uchun yozuv (tur, nom, uuid, yo'l). Daraxt faqat ko'rinadigan qatorlarni chizadi (hozir ham shunday), shuning uchun 35 ming faylda ham silliq. Qidiruv maydoni daraxtning o'zida, filtr: podsistema, o'zgarganlar, rol | 1 | M |
| A2 | Obyekt yaratish, o'chirish, nomini almashtirish | Daraxt menyusi, xossalar oynasi va yordamchi oynalar [s1] | **yo'q**. Yozish joyi yo'q: `src/meta.rs:276` faqat o'qiydi. `edtconv object new` 9 turni yarata oladi, studiyaga ulanmagan | XML ni butunlay qayta yozmasdan, faqat o'zgargan tugunni almashtiradigan yozuvchi (tugunning bayt oralig'i `roxmltree` dan olinadi). Git'da farq bir necha qator bo'ladi. Avval `edtconv object new` ni chaqirish kifoya | 1 | L |
| A3 | Xossalar palitrasi | Har obyekt uchun yuzlab xossa, toifalar bo'yicha [s1] | **qisman**. `studio/src/view.rs:273`: rekvizit, tur, harakatlar va modullar ko'rsatiladi, o'zgartirib bo'lmaydi | [M] Bitta oyna: tepada ko'p ishlatiladigan 5-8 xossa, qolgani qidiruv bilan. Standart qiymatdan farq qilgani ajralib turadi. Ta'rif bitta jadvalda (nom, tur, standart qiymat), oyna shundan chiziladi | 1 | L |
| A4 | Tur tanlash oynasi (tarkibiy tur) | Belgilar daraxti, uzunlik va aniqlik [T] | **yo'q**. Turlar faqat matn bo'lib chiqadi: `studio/src/project.rs:113` | [M] Bitta qidiruv qatori: "сп тов" yozilsa `СправочникСсылка.Товары` chiqadi, tanlanganlar yorliq bo'lib turadi | 1 | M |
| A5 | Obyektni qaerda ishlatilganini topish | Konfiguratsiya bo'yicha havola qidirish; 8.3.27 da indeks fonda quriladi va tezlashdi [s2] | **qisman**. `studio/src/project.rs:148`: faqat modullar matni, 500 qatorgacha. XML ichidagi havolalar (tur, harakat, huquq, forma) yo'q | Teskari indeks: nom -> (fayl, joy) ro'yxati, bir marta fonda, keyin faqat o'zgargan fayl. Tekshiruv, nom almashtirish va o'chirish shu bitta indeksdan foydalanadi | 1 | M |
| A6 | Refaktoring: nom almashtirish, metodni ajratish | Konfigurator va EDT da bor, EDT da kengroq [T] | **yo'q**. Buyruqlar ro'yxatida yo'q: `studio/src/app.rs:50` | Sintaksis daraxti va A5 indeksi bilan: hamma o'zgarish avval farq ko'rinishida, bitta "qo'llash" va bitta "qaytarish". So'rov matni ichidagi nomlar ham kiradi (yadroda so'rov tahlilchisi bor) | 2 | L |
| A7 | Podsistemalar | Tarkib daraxti, bo'limlar oynadagi menyuni beradi [s1] | **yo'q**. `src/metadata.rs:12` da faqat nomi bor, oynalar bo'limni turlar bo'yicha yasaydi: `src/ui.rs:59` | `Subsystems/*.xml` ni o'qib, ish oynasidagi bo'limlarni shundan yasash. Tarkibni obyekt oynasidagi yorliqlar bilan ham o'zgartirish | 1 | M |
| A8 | Rasm, stil, XDTO paket, matn va HTML maket muharrirlari | Har biri alohida muharrir [s1] | **yo'q**. Rasm va stil nomlari `src/builtins.rs:67` da qabul qilinadi, ochadigan oyna yo'q | Rasm: ko'rish va almashtirish yetadi. Stil: nom, yorug' va qorong'i rang yonma-yon. XDTO: matn ko'rinishi yetadi, grafik muharrir kerak emas | 3 | M |
| A9 | Umumiy buyruqlar, buyruq interfeysi muharriri | Podsistema bo'yicha buyruqlarning joyi, ko'rinishi, rollar [s1] | **yo'q**. `src/metadata.rs:12` da `ОбщиеКоманды` nomi bor, bajarilmaydi | [M] Jonli ko'rinish: ish oynasi qanday bo'lsa shunday, sudrab ko'chiriladi, rol almashtirilsa o'sha rol ko'radigani chiqadi | 2 | M |
| A10 | Konfiguratsiya haqida hisobot | Matn yoki jadval hisobot [s1] | **yo'q**. `src/main.rs:37` `registr meta` faqat sonlarni beradi | Matnli chiqarma (Markdown va JSON) buyruq qatoridan. Sun'iy intellekt yordamchisi va hujjat uchun ham yaraydi | 3 | S |
| A11 | Global qidirish va almashtirish | Hamma matnlar, filtr, almashtirish [s1] | **qisman**. `studio/src/project.rs:142`: qidirish bor, faqat modullarda, 500 qatorgacha. Almashtirish yo'q (joriy modulda ham) | Barcha fayllarni oqimlarga bo'lib qidirish (УТ hajmida ham bir necha soniyadan kam bo'lishi kerak, o'lchash zarur), regex, almashtirishdan oldin farq ko'rinishi | 1 | S |

### B. Modul muharriri

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| B1 | Matn muharriri va rang | Rang, guruhlash, formatlash, shablon [s1] | **bor**. `studio/src/text.rs:17`, `studio/src/edit.rs:45`, `studio/src/bsl.rs:47`: rang, bekor qilish, izohga olish, satrlarni ko'chirish. Guruhlash (yig'ish) va avtomatik formatlash yo'q | Yig'ish va formatlash qo'shiladi, qolgani 1C'nikidan kam emas. Ko'p kursor foydali | 2 | M |
| B2 | Kontekstli yordam (to'ldirish) | Platforma va konfiguratsiya obyektlari bo'yicha; EDT turlarni ham hisoblaydi [T] | **qisman**. `studio/src/app.rs:498`: metama'lumot, umumiy modul, menejer metodlari, moduldagi so'zlar. O'zgaruvchi turini bilmaydi | Turlarni oddiy oqim bo'yicha hisoblash (`Новый`, menejer metodlari, so'rov ustunlari): har o'zgaruvchiga turlar to'plami, metod o'zgarganda faqat o'sha metod qayta hisoblanadi. Metodlar jadvali yadro bilan bitta bo'lsin, shunda bajarilmaydigan narsa taklif qilinmaydi | 1 | L |
| B3 | Metod parametrlari yordamchisi | Qavs ochilganda parametrlar ro'yxati [T] | **yo'q**. Metodlar parametri `studio/src/bsl.rs:104` da yig'iladi, lekin ko'rsatilmaydi | Tayyor ma'lumotdan bitta qator chiqarish: S hajm, foydasi katta | 1 | S |
| B4 | Ta'rifga o'tish, ishlatilgan joylar, metodlar ro'yxati | F12, chaqiruvlar daraxti, metodlar ro'yxati [T] | **bor**. `studio/src/app.rs:454`, `studio/src/app.rs:467`, `studio/src/app.rs:403`. Ctrl+P bitta oynada obyekt, metod, buyruq, qator | Bizniki qulayroq: bitta palitra. Qo'shimcha: chaqiruvlar daraxti A5 indeksidan | 3 | S |
| B5 | Hamma modullarni ko'rish | Forma, buyruq, ilova va seans modullari ham [s1] | **qisman**. `studio/src/project.rs:53`: faqat obyekt, menejer, to'plam va umumiy modullar. Forma modullari yo'q, holbuki yadro ularni bajaradi: `src/form.rs:218` | Fayl ro'yxatiga `Forms/*/Ext/Form/Module.bsl`, `CommonForms`, `CommonCommands`, `Ext/*Module.bsl` ni qo'shish. Shu bilan to'xtash nuqtasi ham ishlaydi | 1 | S |
| B6 | Sintaksis tekshiruvi | Modul va konfiguratsiya tekshiruvi, mijoz va server rejimlari [s1] | **qisman**. `studio/src/bsl.rs:179`: parser xatosi, takror metod, umumiy modulda yo'q eksport. Yozishda 300 ms dan keyin | Aniqlanmagan o'zgaruvchi, noto'g'ri parametr soni, mijoz kodida server chaqiruvi, so'rov matnidagi xato (so'rovni bazasiz tekshirish yadroda bor: `Db.dry`) | 1 | M |
| B7 | Sintaksis yordamchisi (hujjat) | Platforma obyektlari hujjati, matnga bog'langan [s1] | **yo'q**. Ichki funksiyalar nomi `studio/src/bsl.rs:26` da, izohsiz | 1C matnini ko'chirib bo'lmaydi. O'z qisqa tavsiflarimiz (o'zbek, rus): nom, parametr, qaytadigan tur, misol, "Registr'da bor yoki yo'q" belgisi. Manba bitta jadval, B2 ham shundan oladi | 1 | L |
| B8 | Matn shablonlari | Tayyor kod bo'laklari [s1] | **yo'q**. Yo'q (qidiruv: `studio/src/app.rs:50` buyruqlarida ham yo'q) | To'ldirish ro'yxatida shablon qatorlari, foydalanuvchi fayli TOML | 3 | S |
| B9 | So'rov tuzuvchi | Jadval, bog'lanish, shart, jamlar sahifalari; matn va oyna orasida ikki tomonga [s1] | **yo'q**. So'rov tahlilchisi bor (`src/query.rs`), oynasi yo'q | [M] Chapda jadvallar, o'ngda matn, pastda jonli natija (birinchi 100 qator) va hosil bo'lgan SQL. Izohlar saqlanadi: daraxtda izoh joyi turadi (1C bu ishni 8.5.6 uchun e'lon qilgan [s3]) | 1 | L |
| B10 | So'rov konsoli | Tashqi obrabotka [s1] | **qisman**. `src/main.rs:75` `registr query`, oynada yo'q | Studiyada yorliq: parametrlar, vaqt, SQL, `EXPLAIN` rejasi, qaysi oylik jam jadvali ishlatilgani | 1 | M |

### C. Ko'rinishli muharrirlar

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| C1 | Forma muharriri | Elementlar daraxti, rekvizit, buyruq, oldindan ko'rish [s1] | **yo'q**. Forma bajariladi (`src/form.rs:202` atrofida o'qish), tahrirlash yo'q | [M] Muharrir ish oynasini chizuvchi kodning o'zini ishlatadi: ko'rinish bilan natija doim bir xil. Bosilgan element daraxtda tanlanadi, matn (XML) o'zgarishi darhol ko'rinadi. Telefon, planshet, qorong'i ko'rinish yonma-yon | 1 | L |
| C2 | СКД sxemasi muharriri | To'plam, bog'lanish, maydon, resurs, parametr, variant sahifalari [s1] | **yo'q**. Sxemani o'qish: `src/dcs.rs`, tuzish: `src/dcs_run.rs`, tahrirlash yo'q | [M] Uch ustun: so'rov, maydonlar, jonli natija. Maydonlar so'rovdan o'zi to'ladi, faqat farqlari saqlanadi | 2 | L |
| C3 | Tabloviy hujjat (maket) muharriri | Kataklar, sohalar, parametrlar, chop etish sozlamasi [s1] | **yo'q**. Chizish: `studio/src/sheets.rs`, o'qish va hisob: `src/sheet.rs`. MXL ga yozish yo'q | [M] Mavjud chizuvchiga tahrir qo'shish: soha nomlari chetda, parametr rangi, misol ma'lumot bilan ko'rish. Excel'dan nusxalab qo'yish | 2 | L |
| C4 | Rollar va huquqlar muharriri | Har rol uchun obyekt va huquqlar jadvali, RLS shablonlari [s1]; 8.5 da qulaylashtirish e'lon qilingan [s4] | **yo'q**. O'qish va qo'llash bor: `src/rights.rs:41`, tahrirlash yo'q | [M] Matritsa: qatorda obyekt, ustunda rol. "Kim nimani ko'radi" savoliga javob: foydalanuvchi tanlanadi, qaysi rol nimani bergani yoziladi. Amalga yetadigan eng kam huquqni topish (1C ham shuni e'lon qilgan [s4]) | 1 | M |
| C5 | Dastlabki qiymatlar (predefined) muharriri | Daraxt, kod, nom [s1] | **yo'q**. Ko'rsatiladi: `studio/src/view.rs:273` | A2 yozuvchisi ustida jadval | 2 | S |
| C6 | Reglament vazifasi jadvali muharriri | Kun, hafta, oy, takror sahifalari [T] | **yo'q**. Jadval o'qiladi va yoziladi: `src/schedule.rs:33`, `src/schedule.rs:57`, oynasi yo'q | [M] Bitta satr va keyingi 5 ishga tushish vaqti ko'rsatiladi: xato darhol ko'rinadi | 2 | S |
| C7 | Xarita, geografik sxema, marshrut kartasi muharriri | Bor [T] | **yo'q**. Marshrut kartasi ham yo'q (README, "Obyekt turlari") | Hozircha kerak emas. УТ da marshrut kartasi kam, geografik sxemaga ehtiyoj deyarli yo'q | 3 | L |

### D. O'zgarishlar, jamoa, kengaytma

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| D1 | Git | EDT da asosiy vosita, konfiguratorda yo'q; EDT 2025.1 da LFS yaxshilandi [s5] | **qisman**. `studio/src/git.rs:19`, `studio/src/git.rs:28`, `studio/src/view.rs:200`: tarmoq nomi, o'zgargan fayllar, commit. Farq ko'rish, tarix, tarmoq almashtirish, push yo'q | Farq ko'rinishi, qatorni qaytarish, "kim yozgan", metod tarixi. `git` dasturining o'zi chaqiriladi, parol va kalit bizda saqlanmaydi | 1 | M |
| D2 | Konfiguratsiya xranilishchesi | Obyektni bir kishi egallaydi, versiyalar, TCP va HTTP orqali [s6] | **yo'q**. Yo'q (reja ham yo'q) | Git bilan almashtiriladi: egallash o'rniga birlashtirish. Xranilishchedan o'tish uchun tarixni git'ga ko'chirish kerak bo'lsa, tashqi vosita (gitsync va boshqalar) yetadi [T]. O'zimizniki qilinmaydi | 3 | S |
| D3 | Solishtirish va birlashtirish | Ikki konfiguratsiya, obyekt va xossa bo'yicha, birlashtirish rejimlari, tashqi vositalar [s7] | **yo'q**. Yo'q | [M] Uch tomonlama: umumiy ota, bizniki, ularniki. Obyekt uuid bo'yicha moslanadi (nom o'zgargan bo'lsa ham topiladi), modul metod bo'yicha birlashtiriladi, faqat haqiqiy to'qnashuv so'raladi. Tarkib xeshi bir xil bo'lgan shoxlar ochilmaydi: vaqt o'zgargan fayllar soniga bog'liq | 1 | L |
| D4 | Qo'llab-quvvatlash (поставщик konfiguratsiyasi) | Obyektga "o'zgartirib bo'lmaydi" qoidasi, yangi versiya bilan birlashtirish [s8] | **yo'q**. Yo'q. `.cf` dagi qo'llab-quvvatlash holati saqlanib qolishi tekshirilmagan | Поставщик versiyasi git'da alohida tarmoq: yangilash = D3 birlashtirishi. Qulf o'rniga "o'zgartirilgan" belgisi. Eski `.cf` dagi holatni o'qib, qaysi obyekt tegilmaganini ko'rsatish | 2 | L |
| D5 | Kengaytmalar (.cfe): yuklash va qo'llash | Asosiy konfiguratsiyaga tegmasdan qo'shimcha: `&Перед`, `&После`, `&Вместо`, `&ИзменениеИКонтроль` [T], tartib: tuzatish, moslash, qo'shimcha [s9] | **yo'q**. `src/source.rs:9` faqat XML, EDT, .cf. `edtconv cfe2xml` tayyor turadi. Parser yo'riqnomalarni ajratmaydi | Yuklashda bitta konfiguratsiyaga birlashtiriladi va kesh qilinadi: bajarish paytida qo'shimcha narx yo'q. Har metod qaysi kengaytmadan kelgani otladchikda ko'rinadi. `&ИзменениеИКонтроль` da asosiy matn xeshi solishtiriladi | 1 | L |
| D6 | Kengaytma yaratish oynasi | Obyektni "olish" (заимствование), alohida daraxt [s9] | **yo'q**. `edtconv object adopt` bor, studiyada yo'q | [M] Asosiy modulda metod ustida "Kengaytmada o'zgartirish" buyrug'i: kerakli obyekt va shablon o'zi yaratiladi | 2 | M |
| D7 | Tashqi hisobot va obrabotka (.epf, .erf) | Fayldan ochiladi, xavfsizlik ogohlantirishi [s1] | **yo'q**. `edtconv epf2xml`, `erf2xml` tayyor, `src/source.rs:62` fayl turini tanimaydi. `ВнешниеОбработки` yo'q | Ochishda bir marta XML keshga (kalit: fayl xeshi), keyin oddiy obrabotka kabi. Ruxsatlar H12 dagi ro'yxatdan so'raladi | 1 | M |
| D8 | Bir nechta konfiguratsiya bilan ishlash | EDT ish maydoni [T] | **yo'q**. Bitta loyiha: `studio/src/app.rs:78` | Har baza alohida oyna, 1C'nikidan sodda va yetarli | 3 | S |

### E. Otladka, tezlik o'lchash, sinov

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| E1 | To'xtash nuqtalari, qadamlar, stek, o'zgaruvchilar | F9, F10, F11, tablo, stek [s10] | **bor**. `studio/src/app.rs:550`, `src/debug.rs:104`, `studio/src/view.rs:366`. Protokol: mahalliy port va bir martalik kalit `src/debug.rs:217` | 1C'niki yetarli, bizniki ham shunday. Kamchilik: forma modulida nuqta qo'yib bo'lmaydi (B5) | 1 | S |
| E2 | Shartli nuqta, urinishlar soni, jurnalga yozadigan nuqta | Shart, stekdagi metod, necha marta (8.3.24) [s11] | **yo'q**. `src/debug.rs:104`: faqat modul va qator solishtiriladi | Shart ifodasi oldindan bir marta tahlil qilinadi (ifoda hisoblash tayyor: `src/debug.rs:144`). To'xtamasdan yozadigan nuqta alohida tur. Qatorda nuqta bor-yo'qligi bit to'plamda: nuqtasiz modulda narx nolga yaqin | 1 | S |
| E3 | Xatoda to'xtash | Har xatoda, matn bo'yicha yoki nolga bo'lishda [s11] | **yo'q**. Yo'q | Xato tug'ilgan joyda (`Попытка` ichida ham) to'xtash, matn filtri. `Exc` yaratiladigan bitta joyga ilgak | 1 | S |
| E4 | Qiymatni o'zgartirish, tablo | Oddiy qiymatlar o'zgartiriladi, 4 betli tablo [s11] | **qisman**. `studio/src/app.rs:641` ifoda hisoblaydi. O'zgartirish va doimiy tablo yo'q, tarkib faqat bir daraja va 100 qator: `src/debug.rs:189` | Ifoda ro'yxati saqlanadi. Jadval qiymati alohida oynada saralanadigan jadval bo'lib ochiladi. Bo'laklar so'ralganda yuklanadi | 2 | M |
| E5 | Fon vazifalari, server va masofaviy otladka | HTTP orqali `dbgs`, filtr, avtoulanish [s12] | **qisman**. `src/interp.rs:69` da dastur o'zi studiyaga ulanadi, faqat `127.0.0.1`. Fon vazifasida nuqta ishlamaydi (README) | J1 serveri orqali: studiya bitta shifrlangan ulanishda seanslar ro'yxatini ko'radi, tanlaganiga ulanadi. Boshqa seanslar to'xtamaydi. Huquq: `Администрирование` | 2 | L |
| E6 | Tezlikni o'lchash | Qatorlar bo'yicha soni va vaqti [s1] | **yo'q**. Yo'q | Qator hisoblagichlari massivda (hash emas) va so'rov vaqti alohida. Natija alanga grafigi (flame graph) va "bir xil so'rov 300 marta ketdi" (N+1) ogohlantirishi, modulda qator yonida vaqt | 1 | M |
| E7 | Kodning sinov bilan qoplanishi | 1C blogida e'lon bor (2026-05-19) [s4], undan oldin tashqi Coverage41C [s13] | **yo'q**. Yo'q | E6 hisoblagichining o'zi: bajarilgan qatorlar biti. Muharrir chetida rang, `lcov` fayli CI uchun | 2 | S |
| E8 | Kod tekshiruvlari | 1C: АПК, EDT da 1С:Стандарты, jamoa BSL Language Server [s13] | **qisman**. Studiyada 3 tekshiruv: `studio/src/bsl.rs:179`. `edtconv check` da 157 qoida bor (o'lchandi: 0.7.12), ulanmagan | `edtconv check --json` ni fonda chaqirib, `Problems` paneliga qo'shish. Faqat o'zgargan fayllar. Qoida izohi va o'chirish belgisi shu yerda | 1 | S |
| E9 | Sinov yurgizuvchi | YAxUnit, Vanessa va boshqalar kengaytma sifatida [s13] | **yo'q**. O'z sinovlarimiz Rust'da: `tests/`. Konfiguratsiya uchun yurgizuvchi yo'q | `registr test`: `&Тест` belgili eksport metodlar, har biri tranzaksiyada va oxirida qaytariladi, yadrolar soni bo'yicha parallel (SQLite nusxasi). Natija JUnit. Ma'lumotni qaytarish 1C'dagidan arzon, chunki ulanish yengil | 1 | M |
| E10 | Oyna stsenariysi sinovi | Sinov menejeri va mijozi, Vanessa [T] | **yo'q**. Oynasiz forma ochish bor: `src/main.rs:55` va `src/form.rs:295` | Oynasiz model ustida: "maydonga yoz, tugmani bos" ekransiz soniyada yuzlab. Yozib olish tugmasi. Keyin Vanessa qadamlarining bir qismi | 2 | M |
| E11 | Server chaqiruvidagi kechikishni taqlid qilish | Konfiguratorda bor [s1] | **yo'q**. Mijoz va server bitta jarayon | J1 dan keyin: chaqiruvlar soni va hajmini ko'rsatish foydaliroq | 3 | S |

### F. Yetkazish va fayllar

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| F1 | Konfiguratsiyani faylga saqlash (.cf) | Saqlash, yuklash, bazaniki bilan solishtirish [s1] | **bor**. `src/source.rs:165` (edtconv orqali), `studio/src/launch.rs:81`. Ketma-ketliklar (Последовательность) hali yozilmaydi (README) | 1C kerak emasligi o'zi afzallik. Qolgan turlarni edtconv tomonida yopish | 2 | S |
| F2 | XML ga chiqarish va yuklash | To'liq va qisman [s1], format 2.20 (8.3.27) [s2] | **bor**. `src/source.rs:133`: EDT va .cf dan XML ga, faqat o'zgargan modullar ko'chiriladi. XML o'zi ish formati | Bizda chiqarish bosqichi yo'q: fayllar o'zi manba. 1C'nikidan sodda | 3 | S |
| F3 | EDT loyihasi bilan to'g'ridan-to'g'ri ishlash | EDT | **bor**. `src/source.rs:62`, `src/source.rs:76`: tahrir loyihaning o'ziga yoziladi | Obyekt XML o'zgarsa hozir hammasi qayta o'giriladi (`src/source.rs:114`). Faqat o'zgargan obyektni o'girish kerak | 2 | M |
| F4 | Yetkazish va yangilash fayllari (.cf, .cfu) | To'liq va faqat o'zgarganlar, bir nechta eski versiyadan [s8] | **yo'q**. .cf bor, .cfu yo'q | Git farqi yoki tarkib xeshi bo'yicha paket: faqat o'zgargan obyektlar, imzo bilan. `.cfu` ni o'qish kerakligi aniq emas, avval so'rab bilish kerak [T] | 2 | M |
| F5 | Yetkazish to'plami (o'rnatish shablonlari) | Shablon va demo baza, o'rnatuvchi [s1] | **yo'q**. Yo'q | [E] Bitta arxiv: konfiguratsiya va demo ma'lumot, launcher ichida "Namunadan yaratish". Nashr alohida qaror | 2 | M |
| F6 | Baza nusxasi: .dt chiqarish va yuklash | Bir fayl, istalgan СУБД ga yuklanadi; zaxira nusxa o'rnini bosmaydi [T] | **yo'q**. `src/main.rs:35` buyruqlarida yo'q | O'z formati: jadvalma-jadval oqim, siqilgan, blokli xesh. SQLite va PostgreSQL orasida ko'chiradi. Parallel o'qish, uzilsa davom etadi | 1 | M |
| F7 | Haqiqiy 1C bazasidan ma'lumot olish | .dt faqat 1C'ning o'zida ochiladi [T] | **yo'q**. Yo'q. `edtconv` da ham `.dt` yo'q | [E] Yopiq `.dt` ni ochishga urinmaymiz. 1C'da ishlaydigan ochiq obrabotka hamma obyektni XML ga chiqaradi, Registr bir martada yuklaydi (uuid, raqam, harakatlar saqlanadi, triggersiz, bitta tranzaksiyada) | 1 | L |
| F8 | Interfeys matnlarini tarjima qilish | Hamma sinonim va matnlar oynasi, tillar ustunlari [s1] | **yo'q**. `НСтр` bor (`src/form.rs:1271`), sinonim bitta tilda olinadi: `src/meta.rs:201` | [M] Jadval: qatorda matn, ustunda til, tarjima qilinmagani tepada, takrorlar birlashtirilgan. CSV va XLIFF. Seans tili tanlanishi kerak | 2 | M |
| F9 | Nusxani yig'ish va tekshirish (CI) | Paket rejimi, agent, `ibcmd` [s14] | **qisman**. `src/main.rs:35`: parse, forms, reports, jobs, query. Tekshiruv va yig'ish buyrug'i yo'q | `registr check`, `registr test`, `registr build` bitta kichik fayl: konteynerda 1C litsenziyasi kerak emas. JSON chiqishi va aniq qaytish kodi | 1 | S |

### G. Ishga tushirish va bazalar ro'yxati

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| G1 | Bazalar ro'yxati | Guruhlar, papkalar, qidiruv [T] | **bor**. `studio/src/launch.rs:157`, `studio/src/bases.rs:14`: qidiruv, oxirgisi tepada, tashlab qo'shish. Guruh yo'q | Oxirgi ishlatilgani tepada turishi papkadan qulay. 20 dan ko'p baza bo'lsa yorliq (teg) qo'shish | 3 | S |
| G2 | Yangi baza yaratish | Bo'sh, shablondan, faylda yoki serverda [T] | **qisman**. `studio/src/launch.rs:224`: mavjud konfiguratsiya qo'shiladi, baza birinchi ochilishda yasaladi: `src/db.rs:415`. Bo'sh konfiguratsiya yaratib bo'lmaydi | "Bo'sh konfiguratsiya" va "Namuna savdo" tugmasi: eng kichik XML papka o'zi yoziladi va git ochiladi | 1 | S |
| G3 | Umumiy ro'yxat (kompaniya uchun) | Umumiy fayl yoki internet servis [s14] | **yo'q**. Ro'yxat mahalliy fayl: `studio/src/bases.rs:31` | J1 serveri foydalanuvchiga tegishli bazalarni o'zi beradi. Parol ro'yxatda turmaydi | 2 | S |
| G4 | Bir nechta platforma versiyasi, avtomatik yangilash | Har versiya alohida o'rnatiladi, mijoz serverdan yangilanadi [T] | **yo'q**. Yo'q | [E] Bitta fayl, orqaga mos format. Yangilanish imzolangan fayl bilan, eski versiya yonida qoladi. Tarqatish joyi va imzo kaliti egasining qarori | 2 | M |
| G5 | Buyruq qatori kalitlari | Ko'p kalit, paket rejimi [T] | **qisman**. `studio/src/main.rs:28`, `src/main.rs:7` | 1C kalitlarini takrorlash shart emas. `/C` (ishga tushirish parametri) va `ПараметрЗапуска` kerak | 3 | S |
| G6 | Parolni serverda saqlash | Launcher ochiq saqlamaydi [T] | **qisman**. PostgreSQL paroli `bases.txt` da ochiq turadi, faqat fayl huquqi 0600: `studio/src/bases.rs:52`. Windows'da huquq qo'yilmaydi | Tizim kaliti ombori (Secret Service, Credential Manager, Keychain). J1 dan keyin mijozga СУБД paroli umuman berilmaydi | 1 | M |

### H. Foydalanuvchilar, kirish, xavfsizlik

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| H1 | Foydalanuvchilar ro'yxati oynasi | Konfiguratorda va ish oynasida [s14] | **bor**. `studio/src/access.rs`: ro'yxat, kartochka, birinchi administrator, kirgan vaqti. `registr user add` buyrug'i yo'q | [M] Ish oynasida "Foydalanuvchilar": ism, rollar, kirgan vaqti, bloklash. `registr user add`, birinchi foydalanuvchi administrator bo'ladi | 1 | S |
| H2 | Parol bilan kirish | Xesh SHA-1 standart, 8.3.26 dan SHA-256, SHA-512, PBKDF2 tanlanadi [s2] | **bor**. `src/users.rs:39`: PBKDF2-HMAC-SHA256, 600 000 aylanish. Oyna: `studio/src/login.rs` | 1C'ning standartidan kuchliroq. Argon2id ga o'tish mumkin, format tayyor (xesh ichida usul nomi bor) | 3 | S |
| H3 | Parol talablari va muddati | Uzunlik, murakkablik, sizdirilgan parollar ro'yxati (8.3.26) [s2] | **yo'q**. `src/users.rs:202` har qanday parolni qabul qiladi | Uzunlik va sizdirilganlar ro'yxati (Bloom filtri, internetsiz ishlaydi). Majburiy oylik almashtirish standart holatda o'chiq | 2 | S |
| H4 | Parol terishdan himoya, vaqtincha bloklash | Bor, blok ro'yxati alohida [s4] | **yo'q**. Sekin xesh bor, urinish soni sanalmaydi: `src/users.rs:98` | Urinishlar bazada: nom va manzil bo'yicha o'suvchi kutish. Fayl bazada foydasi cheklangan (faylni ko'chirib olish mumkin), haqiqiy himoya J1 da | 1 | S |
| H5 | Tizim foydalanuvchisi bilan kirish (OS) | Windows va Linux Kerberos [T] | **yo'q**. Yo'q | J1 da Kerberos (Negotiate). Mahalliy bazada kerak emas | 3 | M |
| H6 | OpenID Connect, JWT, OpenID | Bor, 8.3.22 da moslashtirish kalitlari [s15][s16] | **yo'q**. Yo'q | Server faqat OIDC (kod va PKCE) va imzosi tekshirilgan JWT qabul qiladi. Eski OpenID 2.0 qilinmaydi | 2 | M |
| H7 | Ikki bosqichli kirish | Bor [s16]; QR va pochta orqali kirish 8.3.26-27 [s2] | **yo'q**. Yo'q | TOTP (RFC 6238) va passkey (WebAuthn): tashqi SMS xizmati kerak emas. PIN bilan qisqa kirish keyin | 2 | M |
| H8 | Faol seanslar | Ro'yxat, uzish; 8.5 da foydalanuvchining o'zi ham boshqaradi [s4] | **bor**. `src/sessions.rs`: ro'yxat va uzish, bazadagi jadval orqali. Foydalanuvchi o'z seanslarini hali boshqarmaydi | J1 xotirasida jadval: kim, qayerdan, nima ishlayapti, necha ms. Yangilanish oqim bilan keladi, "Yangilash" tugmasi kerak emas | 1 | M |
| H9 | Seanslarni bloklash, monopol rejim | Boshlanish va tugash vaqti, ruxsat kodi, xabar [T] | **yo'q**. `МонопольныйРежим` faqat huquq nomi: `src/rights.rs:21` | Bazada bitta yozuv: vaqt, matn, kod. PostgreSQL da maslahat qulfi bilan. Foydalanuvchiga qolgan vaqt sanog'i | 2 | S |
| H10 | Rollar va qatorlarni cheklash (RLS) | Rollar, shablon, `РАЗРЕШЕННЫЕ` [s16] | **bor**. `src/rights.rs`, `src/access.rs:66`: ichki so'rov, virtual jadval va hisobotda ham | 1C'nikidan qat'iyroq: tushunilmagan cheklov taqiqlaydi. Sekin joyi: `РАЗРЕШЕННЫЕ` siz so'rov ikki marta bajariladi. Bitta so'rovga birlashtirish mumkin | 2 | M |
| H11 | Huquq haqiqatan serverda tekshirilishi | Klaster orqali, mijoz СУБД ni ko'rmaydi [s17] | **yo'q**. Studiya PostgreSQL ga o'zi ulanadi (`src/pg.rs:143`), huquq mijoz jarayonida. СУБД parolini bilgan odam hammasini ko'radi | J1 dagi server. Undan oldin README da ochiq ogohlantirish. Bu ishonchli tarmoqdan tashqarida ishlatishga to'siq | 1 | L |
| H12 | Xavfsizlik profillari, xavfsiz rejim | Fayl, tarmoq, COM, tashqi kodni cheklash [T] | **yo'q**. `БезопасныйРежим` yo'q. Hozir kodda fayl va tarmoq vositalari deyarli yo'q, `Записать` bundan mustasno: `src/sheet.rs:571` | Ruxsatlar ro'yxati (papka, manzil, dastur) har manba uchun: konfiguratsiya, kengaytma, tashqi obrabotka. Standart: hammasi yopiq. K guruhi boshlanishidan oldin qilinishi shart, keyin qo'shish qiyin | 1 | M |
| H13 | Shifrlangan ulanish | HTTPS, mijoz va server orasida, СУБД bilan TLS [T] | **yo'q**. `src/pg.rs:4` `NoTls`, README da yozilgan | rustls bilan TLS, sertifikat tekshiruvi standart yoqiq. Manzilda `sslmode` hozir hisobga olinmaydi | 1 | S |
| H14 | Fayl bazani shifrlash | 1C fayl bazasida ham yo'q [T] | **yo'q**. Baza ochiq SQLite fayli: `src/db.rs:340` | [E] SQLCipher yoki diskni shifrlash. Avval hujjatda ogohlantirish, keyin kerak bo'lsa | 3 | M |
| H15 | Windows'da tasodifiy son | Platformaning o'zi beradi | **qisman**. `src/users.rs:56`: Windows'da tuz va `src/debug.rs:217` kaliti `RandomState` dan olinadi (`src/db.rs:471`), bu kriptografik kafolat emas | `getrandom` kutubxonasi yoki `BCryptGenRandom`. Bir kunlik ish, tezda tuzatish kerak | 1 | S |

### I. Bazani boshqarish

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| I1 | Baza tuzilishini yangilash (реструктуризация) | Eski usulda jadval nusxasi yasaladi, yangi v2 usuli serverda ishlaydi [T], 36 TB bazada sinalgani haqida maqola bor [s18][s19] | **qisman**. `src/db.rs:415`: yo'q ustun va jadval qo'shiladi, hech narsa o'chmaydi. Tur o'zgarishi, nom o'zgarishi (uuid bo'yicha), ustun o'chirish yo'q. Har ochilishda hammasi tekshiriladi | Reja oldindan ko'rsatiladi: nima, qancha qator, qancha vaqt. PostgreSQL da ustun qo'shish va o'chirish bir zumda (katalogda), tur almashtirish uchun yangi ustun, bo'laklab to'ldirish, almashtirish. Oxirgi tuzilish xeshi saqlansa ochilish tezlashadi | 1 | L |
| I2 | Yangilashni ishlab turgan bazada qilish | Dinamik yangilash, fonda yangilash [T]; 8.5 da to'xtovsiz yangilash e'loni [s4] | **yo'q**. Yo'q | Kengaytirish va toraytirish usuli: avval yangi ustun, kod almashadi, eski ustun keyin o'chadi. Eski seans eski konfiguratsiya xeshi bilan ishlab turadi | 2 | L |
| I3 | Bazaning o'zida konfiguratsiya | Konfiguratsiya va bazaniki ikki nusxa bo'lib saqlanadi [T] | **yo'q**. Konfiguratsiya tashqi papka, bazada izi yo'q. Noto'g'ri papka bilan ochilsa bilinmaydi | Bazada konfiguratsiya xeshi, versiyasi va siqilgan nusxasi. Mos kelmasa ochishda so'raladi | 1 | M |
| I4 | Testlash va tuzatish | Indeks, mantiqiy va havola yaxlitligi, jamlarni qayta hisoblash, siqish [T] | **qisman**. Faqat kodda jamlarni qayta hisoblash: `src/db.rs:449`, `src/write.rs:179`. Havola yaxlitligi yo'q (README) | `registr doctor`: ish to'xtamasdan, faqat o'qib topadi, keyin tuzatish rejasi. Osilgan havolalar bitta `ANTI JOIN` bilan. O'chirishdan oldin nusxa | 1 | M |
| I5 | Belgilanganlarni o'chirish, havolalarni topish | `НайтиПоСсылкам`, `УдалитьОбъекты` [T] | **yo'q**. Yo'q | Havola ustunlari ro'yxati metama'lumotdan ma'lum, indeks bo'lsa bitta so'rovda hamma jadval. Katta ro'yxat bir yurishda: grafik bo'yicha kuchli bog'langan guruhlar | 1 | M |
| I6 | Jurnal (Журнал регистрации) | Fayl bo'laklari `.lgp` yoki SQLite `.lgd`, 8.3.12 dan standart yana ketma-ket fayl [s20] | **yo'q**. `ЗаписьЖурналаРегистрации` yo'q, daraja nomlari bor: `src/builtins.rs:22` | [M] Kunlik bo'laklar, ustunli va siqilgan, vaqt va foydalanuvchi bo'yicha kichik indeks. Baza tranzaksiyasidan alohida yoziladi. Kunni o'chirish = faylni o'chirish, `vacuum` kerak emas. JSON chiqishi SIEM uchun | 1 | M |
| I7 | Texnologik jurnal | `logcfg.xml`, matn fayllari [s21] | **qisman**. `REGISTR_SQL=1`: `src/query.rs:1649`. Boshqa hodisa yo'q | Doim yoqiq halqa bufer (oxirgi 5 daqiqa xotirada), xato yoki sekin so'rovda faylga tushadi. OpenTelemetry formatida chiqarish. XML yozish shart emas | 2 | M |
| I8 | Zaxira nusxa | .dt yoki СУБД vositasi [T] | **yo'q**. Yo'q | SQLite: Online Backup API, ishni to'xtatmaydi. PostgreSQL: `pg_dump` ni chaqirish. Jadval, soni, va eng muhimi: nusxani avtomatik ochib tekshirish | 1 | S |
| I9 | Buyruqlar utilitasi (ibcmd, rac) | Konfiguratsiya, baza, nusxa, server [s14][s22] | **qisman**. `src/main.rs:7`: bajarish va tekshirish bor, boshqarish yo'q | Bitta `registr` fayli: `user`, `backup`, `migrate`, `doctor`, `serve`. JSON chiqishi | 1 | S |
| I10 | Bazani boshqa СУБД ga ko'chirish | .dt orqali [T] | **yo'q**. SQLite va PostgreSQL ikkalasi bor, ko'chirish yo'q | F6 oqimi: to'g'ridan-to'g'ri quvur, fayl yozmasdan | 2 | S |
| I11 | Ma'lumotlar tarixi (История данных) | Obyekt versiyalari platformada [s16] | **yo'q**. Yo'q | Faqat o'zgargan maydonlar va ustunma-ustun siqish. Yozuv o'sha tranzaksiyada | 3 | M |
| I12 | To'liq matnli qidiruv | Alohida indeks fayllari [T] | **yo'q**. Yo'q | SQLite FTS5 va PostgreSQL `tsvector`: indeks tranzaksiya ichida yangilanadi, eskirmaydi. Rus va o'zbek o'zak ajratish kerak | 3 | M |
| I13 | Boshqa СУБД (MS SQL, Oracle, Db2) | MS SQL, Oracle, PostgreSQL [s24], Db2 [T] | **qisman**. SQLite va PostgreSQL: `src/db.rs:67` | Ikkisi yetadi. MS SQL mijoz so'rasa. Kam СУБД = har birida chuqurroq tezlik | 3 | L |
| I14 | Qo'shimcha indekslar | 8.3.26 dan, faqat КОРП litsenziyasida [s2] | **qisman**. `Indexing` o'qiladi, har belgilangan maydonga indeks yasaladi: `src/db.rs`. Indeks taklifi yo'q | XML dagi `Индексировать` ni bajarish. Keyin sekin so'rovlardan indeks taklifi: "bu indeks 4 so'rovni tezlatadi" | 2 | S |

### J. Server va kengayish

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| J1 | Ilova serveri | Klaster: `ragent`, `rmngr`, `rphost` [s17]; kichik ish uchun avtonom server [s22] | **yo'q**. README "Hozircha yo'q": har oyna bazaga o'zi ulanadi | Bitta dastur `registr serve`: HTTPS, tokio, har seansga yengil holat, bajarish alohida oqimlarda. Konfiguratsiya xotirada bitta nusxa (`Arc<Config>` tayyor: `src/interp.rs:69`), seans qiymatlari `Rc` da, shuning uchun bitta seans bitta oqimda bajariladi. Alohida menejer jarayoni kerak emas, seans holati va qulflar PostgreSQL da | 1 | L |
| J2 | Mijoz va server protokoli | Asosiy mijoz TCP, yupqa va veb mijoz HTTP(S) [s17] | **yo'q**. Forma modeli interfeysdan ajratilgan: `src/form.rs:1` | WebSocket yoki HTTP/2 ustida ikkilik xabar: forma holatining faqat farqi. Bir bosish = bitta borib kelish. Ro'yxat oqim bilan keladi. Eski versiya bilan moslik raqami | 1 | L |
| J3 | `&НаКлиенте`, `&НаСервере` ajratish | Kompilyatsiyada tekshiriladi, kontekst uzatiladi [T] | **qisman**. `src/parser.rs:93` server shoxlari olinadi, hammasi bitta jarayonda | Mijoz kodi ham serverda bajariladi, mijoz faqat chizadi: tarmoqqa qiymat emas, oyna farqi ketadi. Sekin aloqada: `ПодключитьОбработчикОжидания` va oddiy hisoblar mijozda WASM bilan, keyinroq | 1 | L |
| J4 | Yupqa mijoz | Alohida o'rnatiladigan dastur [s17] | **qisman**. egui oynasi bor, tarmoq orqali ishlamaydi: `studio/src/work.rs:26` | Shu oynaning o'zi J2 bilan. O'rnatilgan fayl kichikligi hisobga olinib, launcher ichida | 1 | M |
| J5 | Veb mijoz | Brauzer, o'rnatmasdan, PWA; server uchun Apache yoki IIS [s23] | **yo'q**. Yo'q | [M] Ikki yo'l: egui WASM (tez tayyor, katta fayl, matn tanlash va ekran o'quvchisi zaif) yoki HTML ga J2 farqini qo'yuvchi yengil mijoz. Tavsiya: ikkinchisi. Alohida veb server kerak emas | 2 | L |
| J6 | Yuk taqsimlash | Yangi seans tezroq serverga, 2 barobar farq bo'lsa ko'chadi [s17] | **yo'q**. Yo'q | Bir server yetguncha qilinmaydi. Keyin holatsiz nusxalar va oldida oddiy proksi, seans holati bazada | 3 | L |
| J7 | Nosozlikka chidamlilik | Nosozlik darajasi, seans nusxalari [s17] | **yo'q**. Yo'q | PostgreSQL replikasi va ikkinchi `registr serve`. O'zimiz konsensus yozmaymiz | 3 | L |
| J8 | Qulflar boshqaruvi | Klaster menejerida [s17] | **qisman**. `src/locks.rs`, `src/db.rs:166`: PostgreSQL maslahat qulflari, registr butunligicha qulflanadi | O'lchov qiymatlari xeshi bo'yicha qulf, doim bir xil tartibda olinadi (o'zaro kutish bo'lmaydi). Parallel o'tkazishda asosiy to'siq shu | 1 | M |
| J9 | Fon va reglament vazifalari serverda | Klaster taqsimlaydi [T] | **qisman**. `src/schedule.rs:291`: alohida jarayon, bazada bitta. Fon vazifalari faqat o'z dasturida ko'rinadi | J1 ichiga olish: navbat bazada (`FOR UPDATE SKIP LOCKED`), hamma seans ko'radi. Oynada: keyingi vaqt, oxirgi xato, hozir ishga tushirish | 1 | M |
| J10 | Baza nusxasi (hisobotlar uchun) | Faqat o'qiladigan nusxa, КОРП litsenziyasi [s24] | **yo'q**. Yo'q | PostgreSQL ning tayyor replikasi: hisobot ulanishi alohida manzilda. SQLite da WAL tufayli o'qish yozishga xalal bermaydi (`src/db.rs:342`) | 2 | S |
| J11 | Дата акселератор | Jadvallar xotirada, katta xotira va litsenziya [s24], 8.3.27 dan diskda ham [s2] | **qisman**. Jamg'arma registrlarining ustunli nusxasi xotirada: `src/columns.rs`, oylik jamlar: `src/totals.rs` | Avval jamlar va indeks. Yetmasa DuckDB ga ustunli nusxa, alohida server shart emas. O'lchamasdan boshlanmaydi | 3 | L |
| J12 | Resurs cheklovlari | Seans bo'yicha xotira, vaqt [T] | **qisman**. So'rovni uzish: `src/db.rs:76`, vazifani bekor qilish: `src/jobs.rs:244` | Seansga vaqt va xotira chegarasi, qatorlar soni chegarasi. Sabab foydalanuvchiga oddiy so'z bilan | 2 | M |
| J13 | Server boshqaruv oynasi | Windows konsoli, `Управление серверами` obrabotkasi, buyruq qatori [s25] | **yo'q**. Yo'q | [M] `registr serve` ichida bitta sahifa: seanslar, sekin so'rovlar, vazifalar, xotira. Prometheus manzili | 2 | M |
| J14 | Litsenziyalash | HASP va dasturiy kalit; 8.5.4 dan yangi menejer [s4] | **yo'q**. Kalit umuman yo'q | [E] Kalit kerak emas: MIT yoki Apache-2.0. Bu 1C'dan eng katta amaliy farq | 1 | S |
| J15 | Ma'lumotni ajratish (bitta bazada ko'p mijoz) | Ajratgichli umumiy rekvizit [T] | **yo'q**. README "ma'lumot ajratish" yo'q | Har mijozga alohida baza yoki PostgreSQL sxemasi: ajratish kafolati kuchliroq, nusxa va o'chirish oson. Ajratgichni o'qish faqat УТ uchun | 3 | M |

### K. Integratsiya

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| K1 | Fayllar, vaqtinchalik fayl, ZIP | `Файл`, `КопироватьФайл`, `ЧтениеТекста`, ZIP; 8.3.26 dan 7z va tar o'qish [s2] | **yo'q**. `src/builtins.rs:101` konstruktorlarida yo'q. Faqat matn va hujjatni yozish: `src/sheet.rs:403` | Oqim bilan o'qish, H12 papkalari tekshiruvi. Yo'l to'g'ridan-to'g'ri OS'ga berilmaydi | 1 | M |
| K2 | JSON | Oqimli va obyektli o'qish, yozish [s26] | **yo'q**. `src/builtins.rs:101` da yo'q | Oqimli tahlilchi, to'g'ridan-to'g'ri `Структура`. Son `Decimal` bo'lib qoladi, `f64` orqali o'tmaydi (summa buzilmaydi) | 1 | S |
| K3 | XML o'qish, yozish, DOM, XSLT | Bor [s26], XSLT [T] | **yo'q**. Yadro o'zi `roxmltree` ishlatadi, kodga berilmagan | `ЧтениеXML`, `ЗаписьXML`, `XMLСтрока`, `XMLЗначение` birinchi. XSLT kerak bo'lsa keyin. Tashqi entity o'qilmaydi | 1 | M |
| K4 | XDTO | Tur paketlari, obyekt fabrikasi [s26] | **yo'q**. Yo'q | Paketdan ichki tur jadvali yasaladi, `СериализаторXDTO` K3 ustida. EnterpriseData shusiz ishlamaydi | 2 | L |
| K5 | HTTP mijoz | `HTTPСоединение`, `HTTPЗапрос`, proksi, sertifikat [s26] | **yo'q**. Yo'q | rustls bilan, sertifikat tekshiruvi har doim. Vaqt chegarasi standart bor, ulanish qayta ishlatiladi, H12 manzil ro'yxati | 1 | M |
| K6 | HTTP servislar | Ildiz URL, shablon, metod, modul [s26] | **yo'q**. `src/metadata.rs:14` da faqat nomi, bajarilmaydi | J1 ichida: `HTTPServices/*.xml` marshrutga aylanadi, alohida Apache yoki IIS nashri kerak emas. OpenAPI hujjati o'zi yasaladi | 1 | M |
| K7 | SOAP servis va mijoz | `WSПрокси`, veb servislar [s26] | **yo'q**. `src/metadata.rs:14` da nomi | Faqat mijoz tomoni (WSDL dan) va eski almashinuv uchun zarur servislar. Yangi ishga HTTP va JSON | 3 | L |
| K8 | OData | 3.0, Atom va JSON, avtomatik, huquq bilan [s27] | **yo'q**. Yo'q | Metama'lumotdan yasaladi, OData 3 JSON qismi (eski mijozlar uchun). Yonida sodda JSON API: `$filter` so'rov daraxtiga o'giriladi, RLS o'zi ishlaydi | 2 | M |
| K9 | WebSocket | 8.3.27 dan mijoz sifatida [s2] | **yo'q**. Yo'q | Mijoz ham, server ham (J1): xabar kelganda BSL hodisasi. Server tomoni 1C'da ko'rsatilmagan [T] | 3 | M |
| K10 | Integratsiya servislari, xabarlar navbati | 1С:Шина bilan [s28]; gRPC e'loni 2026 [s4] | **yo'q**. Yo'q | "Chiqish qutisi" jadvali: xabar hujjat bilan bir tranzaksiyada yoziladi, alohida ishchi yuboradi (kamida bir marta, takror kaliti bilan). Ulagichlar: HTTP, keyin RabbitMQ yoki Kafka | 2 | M |
| K11 | Almashinuv rejalari | O'zgarishni ro'yxatga olish, raqamli xabar, tasdiq [s29] | **qisman**. Tugunlar bor: `src/write.rs:61`. Ro'yxatga olish va xabar yo'q (README) | Bitta umumiy jurnal jadvali (obyekt, versiya raqami), tugunda "qayergacha oldi" soni. 1C'dagi har tugunga alohida yozuv o'rniga: N tugunda yozish N marta emas, 1 marta. Tugunga xos filtr tanlashda | 1 | L |
| K12 | Taqsimlangan baza (РИБ) | Bir xil konfiguratsiya, xabar orqali [s29] | **yo'q**. Yo'q | K11 dan keyin. Konfiguratsiya xabarda emas, xesh bilan alohida keladi | 3 | L |
| K13 | Universal almashinuv, EnterpriseData | XML format, Конвертация данных [s30] | **yo'q**. Yo'q | K3, K4, K11 dan keyin 1C bilan almashish uchun zarur. Format ochiq hujjatlari bo'yicha, o'z sinov fayllari bilan | 2 | L |
| K14 | Pochta | SMTP, POP3, IMAP [s30] | **yo'q**. Yo'q | Jo'natish navbati (K10) va SMTP. IMAP keyin, POP3 qilinmaydi | 2 | M |
| K15 | FTP | `FTPСоединение` [s26] | **yo'q**. Yo'q | Eski almashinuv uchun oddiy mijoz. SFTP foydaliroq | 3 | S |
| K16 | SMS, messenjer | Platforma va kutubxona orqali; WhatsApp hamkorlik tizimida [s2] | **yo'q**. Yo'q | Alohida obyekt kerak emas: K5 va tayyor modul. Mahalliy provayder va Telegram bot namunasi | 3 | S |
| K17 | COM, tashqi ulanish, OLE | Faqat Windows [s30] | **yo'q**. Yo'q | Qilinmaydi. Excel uchun fayl o'qish va yozish (XLSX yozish bor: `src/sheet_out.rs:140`), boshqasiga HTTP | 3 | L |
| K18 | Tashqi komponentalar (Native API) | C++ kutubxona, Windows, Linux, macOS, mobil [s31] | **yo'q**. `ПодключитьВнешнююКомпоненту` yo'q, kutubxona yuklash yo'q | Alohida jarayonda yuklash: komponenta yiqilsa dastur yiqilmaydi, H12 ruxsati so'raladi. Yangi komponentalar uchun WASM: har platformaga bitta fayl. ABI faqat ochiq hujjat bo'yicha | 2 | L |
| K19 | Tashqi ma'lumot manbalari | ODBC, jadval va funksiyalar [s30] | **yo'q**. Yo'q | PostgreSQL, SQLite, CSV avval. PostgreSQL da `postgres_fdw`: shartlar manbada bajariladi | 3 | L |
| K20 | Excel va CSV dan yuklash | Tabloviy hujjat o'qish [T] | **yo'q**. O'qish yo'q, yozish bor: `src/sheet_out.rs:8` | [M] Ustunlarni o'zi moslaydigan yuklash oynasi: xato qator belgilanadi, qolgani yuklanadi. Narxlar va qoldiqlar uchun birinchi kunda kerak | 1 | M |
| K21 | 1С:Аналитика | Alohida mahsulot, baza nusxasi ustida [s24] | **yo'q**. Yo'q | Qilinmaydi: ochiq BI (Metabase, Superset) uchun PostgreSQL da o'qish ko'rinishlari, tushunarli nomlar bilan, RLS ga ehtiyot | 3 | M |
| K22 | Kriptografiya, elektron imzo | `МенеджерКриптографии`, tashqi modullar, CMS [s32] | **yo'q**. Yadroda faqat SHA-256 va HMAC (parol) | [E] Avval `ХешированиеДанных`, Base64, CMS o'qish. Imzo: mahalliy provayder (O'zbekistonda E-IMZO) orqali, kalit bizning jarayonga kirmaydi. Qaysi bozor birinchi ekani egasining qarori | 2 | L |
| K23 | Hamkorlik tizimi (chat, video) | Alohida server [s26] | **yo'q**. Yo'q | Qilinmaydi. Hujjatga izoh va bildirishnoma yetadi | 3 | M |

### L. Savdo uskunasi

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| L1 | Shtrix-kod skaneri | Драйвер yoki klaviatura rejimi, БПО kutubxonasi [s33] | **yo'q**. `ВнешнееСобытие` yo'q: `src/form.rs:180` hodisalar ro'yxatida ham | Klaviatura rejimini drayversiz ajratish: belgilar orasi 30 ms dan kam va Enter bilan tugasa, bu skaner. Fokus qayerda bo'lsa ham hodisa boradi. Kassa va ombor uchun birinchi ish | 1 | S |
| L2 | Shtrix-kod va QR chizish | Komponenta orqali [T] | **yo'q**. Yo'q | EAN-13, Code 128, QR, DataMatrix yadroning o'zida, PDF va oynaga vektor | 1 | S |
| L3 | Fiskal kassa (ККТ), chek | БПО drayverlari [s33] | **yo'q**. Yo'q | [E] Drayver oddiy HTTP yoki alohida jarayon. O'zbekistonda virtual kassa va soliq talabi: hujjat va sertifikat kerakligi aniqlanadi [T] | 2 | L |
| L4 | Tarozi, narx ko'rsatgich, to'lov terminali, chek printeri | БПО [s33] | **yo'q**. Chek PDF bilan: `src/pdf.rs` | Bog'lanish tayyor: `ПоследовательныйПорт` (`src/port.rs`, COM-port va tarmoq). Qoldi: ESC/POS to'g'ridan-to'g'ri (USB, tarmoq): 1 soniyadan kam, brauzersiz. Terminal: bank protokoli bo'yicha alohida | 2 | M |
| L5 | Yorliq va narx yorlig'i chop etish | Maket va printer drayveri [T] | **yo'q**. A4 sahifalash: `src/pages.rs` | Yorliq o'lchami va ZPL yoki TSPL chiqishi | 2 | S |
| L6 | Telefoniya | Hamkorlik tizimi yoki tashqi yechim [T] | **yo'q**. Yo'q | K6 ga kelgan so'rov (webhook) mijoz kartasini ochadi. Alohida mexanizm kerak emas | 3 | S |

### M. Mobil

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| M1 | Mobil mijoz (serverga ulanadi) | Android, iOS; avtonom rejimli turi ham [s34] | **yo'q**. Yo'q | J2 protokoli ustida. Avval J5 ning telefon ko'rinishi (o'rnatmasdan), keyin alohida ilova. Do'konga qo'yish [E] | 2 | L |
| M2 | Mobil platforma (telefondagi baza) | Mahalliy baza, almashinuv bilan [s34] | **yo'q**. Yadro SQLite bilan ishlaydi, Android uchun yig'ish sinalmagan [T] | Bir xil yadro telefonda, K11 bilan sinxron. Ombor uchun: skaner, internetsiz sanash | 3 | L |
| M3 | Ilova yig'ish xizmati | Bulut xizmati yoki yig'uvchi [s34] | **yo'q**. Yo'q | [E] Bitta umumiy ilova, konfiguratsiya serverdan keladi: har mijozga alohida yig'ish shart emas. Do'kon akkaunti alohida qaror | 3 | M |
| M4 | Kamera bilan kod o'qish, geojoy, push | Bor [T] | **yo'q**. Yo'q | Brauzer `BarcodeDetector` hamma joyda yo'q, WASM o'quvchi zaxira. M1 bilan birga | 3 | M |

### N. Platformalar va paketlar

| № | Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi | Hajmi |
| --- | --- | --- | --- | --- | :-: | :-: |
| N1 | Linux | deb, rpm, server va mijoz [T] | **qisman**. `studio/Cargo.toml:12` X11 va Wayland. Paket yo'q | Bitta bog'liqliksiz fayl, AppImage yoki Flatpak, deb. Nashr joyi [E] | 1 | S |
| N2 | Windows | O'rnatuvchi, tarmoq orqali [T] | **qisman**. `ui-win32/` alohida soddaroq oyna; studio Windows'da ishlashi shu ishda sinalmagan [T] | Bitta oyna: studio. `ui-win32` va `ui-iced` ni saqlash uch barobar mehnat, to'xtatish kerakligi [E]. Kod imzosi [E] | 1 | M |
| N3 | macOS | Mijoz bor [T] | **qisman**. Shartli kod bor: `studio/src/launch.rs:272`, sinalmagan [T] | Universal fayl, notarizatsiya [E] | 3 | M |
| N4 | Avtomatik yig'ish va sinov (CI) | 1C'ning ichki jarayoni ochiq emas | **yo'q**. `.github` papkasi yo'q | Har o'zgarishda: SQLite, PostgreSQL, uch OS. Nashr SBOM va imzo bilan. Hisobot joyi [E] | 1 | S |
| N5 | Konteyner | Rasmiy tayyor rasm borligi aniqlanmadi [T] | **yo'q**. Yo'q | `registr serve` uchun kichik rasm, oddiy foydalanuvchi nomidan | 2 | S |
| N6 | Interfeys tillari | Ko'p til [T] | **yo'q**. Studiya matnlari kodda ruscha: `studio/src/app.rs:52` | Matnlar jadvali: o'zbek lotin, rus, ingliz. Qatorlar ko'paygani sari qiyinlashadi, erta boshlash kerak | 2 | M |
| N7 | Qulash hisoboti va matnni tiklash | Dump va texnologik jurnal [s21] | **yo'q**. `panic = "abort"`: `studio/Cargo.toml:18`, shuning uchun `src/jobs.rs:347` dagi `catch_unwind` studiyada ishlamaydi va fon vazifasidagi ichki xato butun oynani yopadi | Studiyada `panic = "unwind"`, fon vazifasi yiqilsa oyna qoladi. Panikada tahrirlanayotgan matn vaqtinchalik faylga (har 10 soniyada ham), keyingi ochilishda tiklash. Hech narsa tarmoqqa yuborilmaydi | 1 | S |

## TODO: tartib bilan

Har qatorda jadvaldagi raqamlar turadi. «Avval» dan keyingi raqamlar tugamasdan boshlab bo'lmaydi yoki ikki marta ish bo'ladi.

### 1-bosqich. Tez tuzatishlar (har biri S)

Yangi oyna deyarli kerak emas, foydasi darhol seziladi.

- [x] **H15** Windows'da tuz va kalitlar uchun kriptografik tasodifiy son
- [ ] **H13** PostgreSQL ga TLS, `sslmode` ni hisobga olish
- [ ] **N7** Studiyada ichki xato oynani yopmasin, saqlanmagan matn tiklansin
- [ ] **B5, E1** Forma, buyruq, ilova va seans modullarini daraxtga qo'shish, ularda to'xtash nuqtasi
- [ ] **E8** `edtconv check --json` natijasini muammolar paneliga chiqarish
- [ ] **B3** Metod parametrlarini ko'rsatish
- [ ] **E2, E3** Shartli nuqta, jurnalga yozadigan nuqta, xatoda to'xtash
- [ ] **H1** `registr user add` va foydalanuvchilar oynasi [M]
- [ ] **H4** Noto'g'ri parol uchun o'suvchi kutish
- [ ] **I8** `registr backup`: nusxa va uni ochib tekshirish
- [ ] **I9, F9** `registr check`, `build`, JSON chiqishi, aniq qaytish kodlari. Avval: E8
- [ ] **N4** CI: SQLite, PostgreSQL, uch OS [E: qayerda]

### 2-bosqich. Kichik konfiguratsiyani yaratish va yuritish

Maqsad: noldan kichik savdo konfiguratsiyasini faqat Registr'da yozish, ishga tushirish va yangilash.

- [ ] **A1, A7** Umumiy obyekt modeli, to'liq daraxt, podsistemalar va ish oynasidagi bo'limlar
- [ ] **A2, A3, A4** XML yozuvchi (faqat o'zgargan tugun), xossalar palitrasi [M], tur tanlash [M]. Avval: A1
- [ ] **G2** Bo'sh konfiguratsiya va namuna. Avval: A2
- [ ] **I3** Bazada konfiguratsiya xeshi va nusxasi
- [ ] **I1** Tuzilishni yangilash rejasi: tur va nom o'zgarishi, o'chirish. Avval: I3
- [ ] **A5, A11** Teskari indeks, tez qidirish va almashtirish. Avval: A1
- [ ] **B6** Chuqurroq sintaksis tekshiruvi. Avval: A5
- [ ] **C1** Forma muharriri [M]. Avval: A2, A3
- [ ] **C4** Rollar matritsasi [M]. Avval: A2
- [ ] **B2, B7** Turlarni biladigan to'ldirish va o'z yordam matnlarimiz. Avval: A5
- [ ] **B10, B9** So'rov konsoli, keyin so'rov tuzuvchi [M]
- [ ] **D1** Git: farq, tarix, tarmoq
- [ ] **E9** `registr test`. Avval: I9
- [ ] **E6** Tezlikni o'lchash va N+1 ogohlantirishi
- [ ] **H12** Ruxsatlar ro'yxati va xavfsiz rejim
- [ ] **K1, K2, K3** Fayl, JSON, XML. Avval: H12
- [ ] **K20** Excel va CSV dan yuklash [M]. Avval: K1
- [ ] **L1, L2** Skaner va shtrix-kod chizish
- [ ] **I6** Jurnal [M]
- [ ] **I4, I5** `registr doctor`, belgilanganlarni o'chirish, havolalar
- [ ] **F6, I10** O'z baza formati, SQLite va PostgreSQL orasida ko'chirish
- [ ] **N1, N2** Linux va Windows paketlari [E]. Avval: N4
- [ ] **G6** Parolni tizim omborida saqlash

### 3-bosqich. Server va ko'p foydalanuvchi

Ishonchsiz tarmoqda ishlashning sharti. Forma modeli tayyorligi yordam beradi.

- [ ] **J2, J3** Forma farqi protokoli, kod serverda bajariladi
- [ ] **J1, H11** `registr serve`: seanslar, huquq serverda. Avval: J2, H13
- [ ] **J4** Studiyaning ish oynasi yupqa mijoz sifatida. Avval: J1
- [ ] **J8** Registr qulflarini o'lchov bo'yicha toraytirish
- [ ] **J9** Fon va reglament vazifalari umumiy navbatda. Avval: J1
- [ ] **H8, H9** Faol seanslar, bloklash va ogohlantirish. Avval: J1
- [ ] **K5, K6** HTTP mijoz va HTTP servislar. Avval: H12, J1
- [ ] **E5** Fon va masofaviy otladka. Avval: J1
- [ ] **H6, H7, H3** OIDC, JWT, TOTP va passkey, parol talablari. Avval: J1
- [ ] **J5** Veb mijoz [M]. Avval: J2
- [ ] **J13, G3, J12** Boshqaruv sahifasi [M], umumiy bazalar, cheklovlar. Avval: J1
- [ ] **I7** Halqa buferli texnologik jurnal
- [ ] **N5** Konteyner. Avval: J1

### 4-bosqich. УТ ning qismlari

Avval alohida qismlar (ma'lumotnomalar, savdo hujjati, bitta hisobot), butun УТ emas. Yadro qismlari `docs/reja-1.md` da.

- [ ] **D7** Tashqi hisobot va obrabotkalar. Avval: H12
- [ ] **D5, D6** Kengaytmalarni qo'llash, keyin yaratish [M]. Avval: A5
- [ ] **D3, D4** Uch tomonlama birlashtirish [M], поставщик tarmog'i. Avval: A1, D1
- [ ] **F7** 1C bazasidan ma'lumot ko'chirish obrabotkasi [E]. Avval: K3
- [ ] **K11** O'zgarishlar jurnali va almashinuv xabarlari
- [ ] **K4, K13** XDTO, keyin EnterpriseData. Avval: K3, K11
- [ ] **K22** Xesh, Base64, imzo [E]. Avval: H12
- [ ] **K18** Tashqi komponentalar alohida jarayonda. Avval: H12
- [ ] **L3, L4, L5** Kassa [E], tarozi, terminal, yorliq. Avval: K18 yoki K5
- [ ] **I14** `Индексировать` va indeks taklifi. Avval: I1
- [ ] **H10** RLS so'rovini bitta bajarishga keltirish
- [ ] **C2, C3** СКД va maket muharrirlari [M]. Avval: A2
- [ ] **A6, A9, C5, C6, F8, E4** Refaktoring, buyruq interfeysi [M], predefined, jadval, tarjima [M], tablo. Avval: A2, A5
- [ ] **K14, K10, K8** Pochta, xabarlar navbati, OData. Avval: J1, K5
- [ ] **I2** To'xtamasdan yangilash. Avval: I1, J1
- [ ] **J10** Hisobotlar uchun replika. Avval: J1
- [ ] **F3, F1, F4, F5, G4** EDT ni qisman o'girish, .cf kamchiliklari, yangilash paketlari, namuna to'plami [E], avtomatik yangilanish [E]. Avval: N4
- [ ] **E7, E10** Qoplanish, forma stsenariysi sinovlari. Avval: E6, E9
- [ ] **N6, B1** Interfeys tillari, yig'ish va formatlash

### 5-bosqich. Keyin, talab bo'lsa

O'lchov yoki mijoz so'rovi bo'lmasa boshlanmaydi.

- [ ] **M1, M3, M2, M4** Telefon: avval veb mijoz ko'rinishi, keyin ilova [E], keyin mahalliy baza. Avval: J2, J5, K11
- [ ] **J11, J6, J7, J15** Ustunli nusxa, yuk taqsimlash, chidamlilik, mijozlarni ajratish. Avval: J1
- [ ] **K12, K9, K7, K15, K16, K19, L6** РИБ, WebSocket, SOAP, FTP, SMS, tashqi manbalar, telefoniya. Avval: K5, K11
- [ ] **I11, I12, I13, H5, H14, H2** Ma'lumot tarixi, to'liq matnli qidiruv, boshqa СУБД, OS bilan kirish, shifrlash, Argon2id
- [ ] **A8, A10, B4, B8, F2, G1, G5, D8, E11, N3** Kichik muharrirlar, hisobot, shablonlar, kalitlar, macOS

### Qilinmaydigan yoki almashtiriladigan ishlar (kelishilgandan keyin)

- [ ] **D2** Xranilishche o'rniga git
- [ ] **K17** COM va OLE o'rniga fayl va HTTP
- [ ] **K21, K23** 1С:Аналитика o'rniga ochiq BI, chat va video qilinmaydi
- [ ] **C7** Geografik sxema muharriri
- [ ] **J14** Litsenziya kaliti bo'lmasligini README da tasdiqlash [E]

## Maket kerak bo'lgan oynalar

Tasdiqlanmaguncha kod yozilmaydi: A3 (xossalar palitrasi), A4 (tur tanlash oynasi (tarkibiy tur)), A9 (umumiy buyruqlar, buyruq interfeysi muharriri), B9 (so'rov tuzuvchi), C1 (forma muharriri), C2 (СКД sxemasi muharriri), C3 (tabloviy hujjat (maket) muharriri), C4 (rollar va huquqlar muharriri), C6 (reglament vazifasi jadvali muharriri), D3 (solishtirish va birlashtirish), D6 (kengaytma yaratish oynasi), F8 (interfeys matnlarini tarjima qilish), H1 (foydalanuvchilar ro'yxati oynasi), I6 (jurnal (журнал регистрации)), J5 (veb mijoz), J13 (server boshqaruv oynasi), K20 (excel va csv dan yuklash).

## Qaror kerak

- `edtconv` ni birga tarqatish.
- N1, N2, N3, N4, G4: qayerda nashr qilinadi, yangilanish va imzo kaliti kimda. `ui-win32` va `ui-iced` ni to'xtatish.
- F5: namuna konfiguratsiya va demo ma'lumot.
- F7: 1C bazasidan ko'chirish obrabotkasini chiqarish va УТ kabi konfiguratsiyalarning o'z litsenziya shartlari: ularni kim qanday ishlatishi mumkinligini huquqiy tekshirish.
- K22, L3: qaysi davlat bozori birinchi, soliq va imzo talablari, sertifikat. Bu bandlar qonun hujjatlari bo'yicha tekshirilmagan.
- H14: fayl bazani shifrlash kerakmi.
- M1, M3: ilova do'konlari akkaunti.
- D2, K17, K21, K23: bu qismlarni umuman qilmaslik.

## Tekshirilmagan joylar

- its.1c.ru sahifalari va infostart maqolalarining ko'pi ochilmadi, 1c-dn.com sahifalari 404 berdi, veb so'rovlar chegarasi ham tugab qoldi. Shuning uchun [T] belgili qatorlar xotiradan.
- wonderland blogida ayrim havolalar maqola o'rniga umumiy ro'yxatni berdi. 8.5.x haqidagi [s3] va [s4] gaplar faqat sarlavha va qisqa matnga tayanadi.
- `.cf` ichidagi qo'llab-quvvatlash holati `edtconv` dan o'tganda saqlanishi, studio ning Windows va macOS da ishlashi, yadroning Android'da yig'ilishi sinalmadi.

## Manbalar

- [s1] [Konfigurator vositalari ro'yxati](https://v8.1c.ru/platforma/sreda-bystroy-razrabotki/): o'qildi (faqat nomlar ro'yxati, tafsilot xotiradan).
- [s2] [8.5.1, 8.3.27 va 8.3.26 o'zgarishlari](https://dl03.1c.ru/content/Platform/8_5_1_189/1cv8upd_8_5_1_189.htm): o'qildi, oxirgi qismi emas.
- [s2] [8.3.27 o'zgarishlari](https://dl04.1c.ru/content/Platform/8_3_27_1508/1cv8upd_8_3_27_1508.htm): o'qildi, oxirgi qismi emas.
- [s3] [8.5.5 va 8.5.6 bo'yicha e'lonlar](https://wonderland.v8.1c.ru/blog/obnovlen-plan-zadach-na-versiyu-8-5-5-platformy-1s-predpriyatie-2/): blog ro'yxatining qisqa matnlari o'qildi.
- [s4] [1C texnologik blogi ro'yxati](https://wonderland.v8.1c.ru/?SHOWALL_1=1): sarlavhalar o'qildi, maqolalar o'zi ochilmadi.
- [s4] [Blog, 3-sahifa (qoplanish, gRPC, rollar, eng kam huquq)](https://wonderland.v8.1c.ru/?PAGEN_1=3): sarlavhalar o'qildi.
- [s4] [Blog, 7-sahifa (litsenziya, to'xtovsiz yangilash)](https://wonderland.v8.1c.ru/?PAGEN_1=7): sarlavhalar o'qildi.
- [s5] [EDT 2025.1 RC](https://infostart.ru/journal/news/mir-1s/vyshel-1s-edt-2025-1-rc-s-podderzhkoy-8-5-i-git-lfs_2447759/): o'qildi.
- [s6] [Guruhli ishlab chiqish (xranilishche)](https://v8.1c.ru/platforma/gruppovaya-razrabotka/): o'qildi.
- [s7] [Solishtirish va birlashtirish](https://v8.1c.ru/platforma/sravnenie-i-obedinenie-konfiguraciy/): o'qildi.
- [s8] [Yetkazish va qo'llab-quvvatlash](https://v8.1c.ru/platforma/postavka-i-podderzhka/): o'qildi.
- [s9] [Kengaytmalar](https://v8.1c.ru/platforma/rasshireniya/): o'qildi.
- [s10] [Otladka amaliyoti](https://1c-only.ru/baza-znaniy/otladka-1c-129/): o'qildi.
- [s11] [Otladchik](https://v8.1c.ru/platforma/otladchik/): o'qildi.
- [s12] [Serverda otladka](https://1c-only.ru/baza-znaniy/otladka-na-servere-1c-142/): o'qildi.
- [s13] [Sinov, qoplanish, tekshiruvlar](https://infostart.ru/1c/articles/1445790/): faqat qidiruv natijasida ko'rildi.
- [s13] [YAxUnit](https://infostart.ru/1c/articles/1976659/): faqat qidiruv natijasida ko'rildi.
- [s14] [Administrator vositalari](https://v8.1c.ru/platforma/instrumenty-administratora/): o'qildi.
- [s15] [Autentifikatsiya rivoji (8.3.22)](https://wonderland.v8.1c.ru/blog/razvitie-mekhanizmov-autentifikatsii/?sphrase_id=819089): o'qildi.
- [s16] [Xavfsizlik](https://v8.1c.ru/platforma/bezopasnost/): o'qildi.
- [s16] [Autentifikatsiya mexanizmlari](https://v8.1c.ru/platforma/mehanizmy-autentifikacii/): o'qildi.
- [s17] [Serverlar klasteri haqida (1C, Habr)](https://habr.com/ru/companies/1c/articles/493008/): o'qildi.
- [s18] [Реструктуризация v2](https://infostart.ru/1c/articles/934237/): faqat qidiruv natijasida ko'rildi.
- [s19] [v2, 36 TB baza](https://infostart.ru/1c/articles/2270273/): ochilmadi, faqat sarlavha.
- [s20] [Jurnal formatlari](https://rg-soft.ru/articles/nastroyka-zhurnala-registratsii-1s/): o'qildi.
- [s21] [Texnologik jurnal](https://v8.1c.ru/platforma/tehnologicheskiy-zhurnal/): o'qildi.
- [s22] [ibcmd va avtonom server](https://infostart.ru/1c/articles/2500569/): faqat qidiruv natijasida ko'rildi.
- [s23] [Veb mijoz](https://v8.1c.ru/platforma/web-klient/): o'qildi.
- [s24] [Baza nusxalari va Дата акселератор](https://infostart.ru/1c/articles/1053895/): o'qildi (8.3.14 davridagi maqola).
- [s25] [Klasterni boshqarish](https://v8.1c.ru/platforma/administrirovanie-klastera-serverov/): o'qildi.
- [s26] [Integratsiya mexanizmlari](https://v8.1c.ru/platforma/integraciya/): o'qildi (faqat nomlar ro'yxati, tafsilot xotiradan).
- [s27] [REST va OData](https://v8.1c.ru/platforma/rest-interfeys/): o'qildi.
- [s28] [Integratsiya servislari](https://infostart.ru/1c/articles/2042916/): faqat qidiruv natijasida ko'rildi.
- [s29] [Ma'lumot almashinuvi](https://v8.1c.ru/platforma/obmen-dannymi/): o'qildi.
- [s30] [1C integratsiya vositalari (1C, Habr)](https://habr.com/en/companies/1c/articles/308420/): o'qildi.
- [s31] [Tashqi komponentalar](https://kvant-c.ru/faq/1c-external-components/): o'qildi.
- [s32] [Kriptografiya (xavfsizlik sahifasidan)](https://v8.1c.ru/platforma/kriptografiya/): ochilmadi, faqat s16 dagi tavsif.
- [s33] [Ulanadigan uskunalar kutubxonasi](https://its.1c.ru/db/bpodoc): faqat qidiruv natijasida ko'rildi.
- [s34] [Mobil platforma](https://v8.1c.ru/platforma/mobilnaya-platforma-1s-predpriyatiya/): o'qildi.
