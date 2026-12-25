# Reja, 1-qism: platformaning ishlash tomoni va foydalanuvchi oynasi

Bu yerda 1C:Enterprise nima qila olishi, bizda nima borligi va nimani qanday tartibda yozish kerakligi turibdi.
Konfigurator, EDT, administrator ishi, integratsiya, mobil va o'rnatish ikkinchi qismda (docs/reja-2.md).

## Qanday o'qiladi

- **Bizda** ustuni kodni o'qib tekshirilgan (commit cc4efc6, 2026-12-25). `form.rs:15` degani `src/form.rs`, 15-qator. `studio/work.rs:163` degani `studio/src/work.rs`. "yo'q" yonida fayl bo'lmasa, `src` va `studio/src` bo'yicha qidiruv hech narsa topmagan.
- Dastur ishga tushirilmagan, faqat kod o'qilgan. "bor" degani kod bor degani, haqiqiy 1C bilan bir xil natija berishi alohida solishtiriladi.
- `[?]`: 1C tomoni haqidagi gap umumiy bilimdan yozilgan, ochiq hujjatdan ochib tekshirilmagan. Ishni boshlashdan oldin hujjatga qarash kerak.
- `[maket]`: ekran ko'rinishi o'zgaradi, avval maket chiziladi va kelishiladi.
- **Muhimligi**: 1 = usiz kichik konfiguratsiya ishlamaydi, 2 = UT darajasidagi konfiguratsiyaga kerak, 3 = keyinroq.
- **Hajmi**: S = bitta joyda kichik ish, M = bir necha fayl, L = yangi katta qism.
- "Yaxshiroq yechim" ustunidagi tezlik haqidagi gaplar taxmin. Har biri yozilganda o'lchanadi.

## 1. Metadata obyektlari

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| M1. Obyekt turlari | Spravochnik, hujjat, registrlar, reja va boshqalar | bor: 19 tur, meta.rs:6 | 1C'niki yetarli | 1 | S |
| M2. Rekvizitni to'ldirish xossalari (FillValue, Mask, MinValue, MaxValue, EditFormat) | Rekvizitda yoziladi, forma va obyekt o'zi qo'llaydi [?] | qisman: faqat FillChecking o'qiladi, meta.rs:259 | Xossalarni bitta "qoida" ro'yxatiga o'qish; forma, obyekt va import shu bitta tekshiruvdan o'tadi. 1C'da Min/Max faqat formada tekshiriladi [?], bizda modul yozganda ogohlantirish ham mumkin | 1 | M |
| M3. Tanlash parametrlari va bog'lanishlari (ChoiceParameters, ChoiceParameterLinks) | "Договор" faqat tanlangan "Контрагент" bo'yicha chiqadi [?] | yo'q: nomi saqlanadi, ishlatilmaydi, form.rs:1278 | Bog'lanishni so'rov filtriga aylantirish; egasi o'zgarsa mos kelmay qolgan qiymatni jim o'chirmasdan belgilab ko'rsatish | 1 | M |
| M4. Satr bo'yicha kiritish (InputByString) va tez tanlash | Maydonga kod yoki nom yoziladi, ro'yxat chiqadi | qisman: yuklangan 500 ta ichida qidiradi, ui.rs:99, studio/work.rs:475 | Indeks bo'yicha bazadan qidirish (U4 bilan bitta), so'z o'rtasidan ham topadi | 1 | M |
| M5. Nomlar (ObjectPresentation, ListPresentation) | Forma sarlavhasi va buyruqlarda | yo'q | 1C'niki yetarli, faqat meta.rs ga o'qish | 2 | S |
| M6. Asosida kiritish (BasedOn, Generate) | "Ввод на основании" tugmasi, ОбработкаЗаполнения | qisman: to'ldirish hodisasi bor, form.rs:259; buyruq yo'q | Tugma bosilganda nima ko'chishini oldindan ko'rsatib, keraksiz qatorni olib tashlash | 1 | S |
| M7. Quyi tizimlar (Подсистемы) | Bo'limlar daraxti shundan quriladi | qisman: faqat nomlari ma'lum, metadata.rs:12 | 1C'niki yetarli, V1 ga asos | 1 | S |
| M8. Umumiy buyruqlar va obyekt buyruqlari | Bo'limlarda va formalarda o'zi chiqadi | qisman: forma ichidan chaqirilsa ishlaydi, form.rs:670; menyuga chiqmaydi | 1C'niki yetarli, V1 ichida | 1 | M |
| M9. Umumiy rekvizitlar | Hamma obyektga bitta rekvizit, ma'lumotni ajratish | qisman: o'qiladi, meta.rs:331, ajratish yo'q | Ajratish uchun RLS mexanizmini (access.rs:66) qayta ishlatish, PostgreSQL'da bo'lim (partition) qo'yish | 3 | L |
| M10. Kriteriy otbora | Bir qiymat uchraydigan hujjatlar ro'yxati | yo'q | Havola indeksi (Z6) borida deyarli tekin: hech narsa sozlamasdan "qayerda ishlatilgan" | 2 | M |
| M11. Sozlama omborlari | O'z ombori yozilishi mumkin [?] | yo'q | V6 dagi bitta jadval, modul hodisalari ustiga qo'yiladi | 2 | M |
| M12. Hujjat jurnali | Bir necha turdagi hujjat bitta ro'yxatda | qisman: tur bor, oyna faqat konfiguratsiyaning o'z formasi bo'lsa, ui.rs:62 | Formasi yo'q jurnalga umumiy ro'yxat, tur filtri bilan [maket] | 2 | M |
| M13. Funksional opsiyalar | Konstanta, spravochnik yoki registrdan, parametr bilan | qisman: faqat konstantadan, meta.rs:372 | Natijani keshlab, manba yozilganda o'sha opsiyani tozalash | 2 | M |
| M14. Obyekt taqdimoti hodisalari (ОбработкаПолученияПредставления, ДанныхВыбора, Формы) | Menejer moduli taqdimot, tanlov va formani o'zgartiradi [?] | yo'q | Taqdimotni ro'yxat uchun to'plam bilan bitta chaqiruvda so'rash, qatorma-qator emas | 1 | M |
| M15. Ierarxiya chegaralari, egalik turlari | Daraja soni, guruhga bo'ysunish | qisman: ierarxiya bor, daraja cheklovi o'qilmaydi, meta.rs | 1C'niki yetarli | 3 | S |
| M16. Obyekt va rekvizit xossalarini koddan so'rash (Метаданные) | Hamma xossa ochiq | qisman: ko'p xossa xato beradi, metadata.rs | XML xossasini nomi bilan umumiy o'qish: har xossa uchun qo'lda kod yozilmaydi | 2 | M |

## 2. Til va global kontekst

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| T1. Tilning asosi (sikl, Попытка, Выполнить, Вычислить, #Если) | Bor | bor: parser.rs, interp.rs:220 | 1C'niki yetarli | 1 | S |
| T2. Перейти, ДобавитьОбработчик | Bor | yo'q: o'qiladi, bajarilsa xato, parser.rs:392 va :399 | 1C'niki yetarli | 2 | S |
| T3. Асинх va Ждать | Mijozda fon chaqiruvi, 8.5 da Обещание kengaymoqda | qisman: ketma-ket bajariladi, parser.rs:234 va :456 | Avval natijasi to'g'ri ketma-ket ish, keyin faqat haqiqiy kutish joylari (oyna, fayl, tarmoq) fonda | 2 | L |
| T4. Interpretator tezligi | Baytkod [?] | qisman: daraxt bo'ylab yuradi, interp.rs:247 | O'zgaruvchi nomini oldindan raqamga almashtirish (slot), metod manzilini keshlash, keyin registrli baytkod. Avval o'lchash uchun namuna: sikl, satr yig'ish, ТаблицаЗначений | 2 | L |
| T5. Satr funksiyalari | СтрНайти yo'nalish bilan, СтрЧислоВхождений, СтрЧислоСтрок, СтрПолучитьСтроку, СтрСравнить, ТРег, СтрНайтиПоРегулярномуВыражению | **bor** (`src/regex.rs`, `src/words.rs`) | Regex uchun chiziqli vaqtli kutubxona (`regex`): yomon ifoda dasturni qotirmaydi | 1 | S |
| T6. Matematika (Log, Exp, Pow, Sqrt, Sin...) | Global funksiya | yo'q: faqat СКД ifodasida, dcs_run.rs:1031 | O'sha funksiyalarni tilga ham ochish | 1 | S |
| T7. Sana funksiyalari (ДеньГода, НеделяГода, НачалоМинуты, КонецЧаса, vaqt zonalari) | Bor | **bor** (`src/zones.rs`) | Zonalar uchun tizim bazasi (tzdata) | 1 | S |
| T8. Формат to'liq (ЧФ, ЧС va boshqalar) | Bor, ЧФ 8.3.11 dan | **bor**, ЧС va ЧФ ham | Format satrini bir marta ajratib keshlash | 1 | S |
| T9. ЧислоПрописью, ПредставлениеПериода | Ko'p tilda | yo'q | O'zbek va rus tili qoidasi jadval ko'rinishida, til qo'shish oson | 1 | S |
| T10. СклоненияСтроки, СтрокаСЧислом | 8.3.10 va 8.3.13 dan | yo'q | СтрокаСЧислом uchun CLDR qoidasi, sklonenie keyin | 3 | M |
| T11. Doimiy kolleksiyalar (ФиксированныйМассив, Структура, Соответствие) | Serverda kesh va parametr uchun | yo'q | Oddiy kolleksiyaga "muzlagan" belgisi, nusxasiz (Rc) | 1 | S |
| T12. ХранилищеЗначения | Har qanday qiymatni bazada saqlash | yo'q | Ichida ochiq format va zstd siqish | 1 | M |
| T13. СообщениеПользователю | Xabar maydonga bog'lanadi | yo'q: faqat Сообщить | Xabar bosilsa maydonga o'tadi va u qizil bo'ladi (F20 bilan) | 1 | S |
| T14. МенеджерВременныхТаблиц | Vaqtinchalik jadval bir necha so'rovda yashaydi | yo'q: ПОМЕСТИТЬ faqat bitta paket ichida | Jadvalni bazaning TEMP jadvali sifatida menejer umriga bog'lash, kichigini xotirada saqlash | 1 | M |
| T15. СхемаЗапроса, ПостроительЗапроса | So'rovni koddan o'zgartirish | yo'q | query.rs dagi daraxtni obyekt qilib ochish, matnni qaytadan yozib berish | 2 | L |
| T16. Fayl va matn (Файл, НайтиФайлы, ЧтениеТекста, ЗаписьТекста) | Mijoz va server uchun alohida | yo'q | Serverda ruxsat berilgan papkalar ro'yxati, tashqarisi xato | 1 | M |
| T17. ДвоичныеДанные va oqimlar | 8.3.10 da kengaygan | yo'q | Oqim bo'lib o'qish, hammasini xotiraga olmaslik | 2 | M |
| T18. XML, JSON | ЧтениеXML, ЗаписьXML, DOM, XDTO, ЧтениеJSON | yo'q | Tayyor oqimli kutubxona, JSON'ni to'g'ridan Структура ga. Tashqi tomoni 2-qismda | 1 | M |
| T19. ZIP, Base64, hash, shifr | Bor | yo'q | Tayyor kutubxonalar; eski algoritm (MD5) ishlasa ham "xavfli" degan izoh | 2 | M |
| T20. HTTPСоединение va boshqalar | HTTP, FTP, SMTP, 8.3.27 dan WebSocket | yo'q | Batafsil 2-qismda, bu yerda bog'liqlik uchun | 2 | M |
| T21. ЗначениеВСтрокуВнутр, XMLСтрока, XMLЗначение, КодироватьСтроку | Bor | yo'q | XMLСтрока uchun bitta qiymat yozuvchisi, T18 bilan umumiy | 2 | S |
| T22. НСтр va foydalanuvchi tili | Til foydalanuvchidan olinadi [?] | qisman: til berilmasa konfiguratsiyaniki, form.rs:1271 | Joriy tilni sessiyadan olish, tarjima yo'q bo'lsa asosiy til | 1 | S |
| T23. ИнформацияОбОшибке to'liq (Причина, ОтчетОбОшибке) | Sabab zanjiri bor | qisman: Причина doim bo'sh, interp.rs:601 | Zanjirni saqlash, qator va chaqiruvlar ro'yxati bilan | 1 | S |
| T24. НайтиПоСсылкам, УдалитьОбъекты | Bor | **bor** (`src/uses.rs`), oynasi bilan | Z6 dagi havola indeksi | 1 | M |
| T25. Sessiya va dastur (ПараметрЗапуска, СистемнаяИнформация, ЗавершитьРаботуСистемы, МонопольныйРежим) | Bor | yo'q | 1C'niki yetarli | 2 | S |
| T26. Xavfsiz rejim | Tashqi kod cheklanadi | yo'q | Boshidan "ruxsat ro'yxati" bilan: fayl, tarmoq, dastur ochish alohida ruxsat | 2 | M |
| T27. ЗаписьЖурналаРегистрации | Bor | yo'q: faqat daraja nomlari, builtins.rs:22 | Bitta jadval va kunlik bo'lim, qidiruv indeks bilan. Ko'rish oynasi 2-qismda | 2 | M |
| T28. Fon ishlari (ФоновыеЗадания, ДлительнаяОперация) | Bor, ОжидатьЗавершенияВыполнения 8.3.13 dan | bor: jobs.rs, jobs.rs:183 | Foizni so'rab turmasdan kanal orqali berish | 1 | S |
| T29. ВызватьПаузу | 8.3.25 dan | yo'q | 1C'niki yetarli | 3 | S |

## 3. So'rovlar

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| S1. Asosiy til (birlashma, ichki so'rov, paket, ИТОГИ, ПЕРИОДАМИ) | Bor | bor: query.rs:48 | 1C'niki yetarli | 1 | S |
| S2. Virtual jadvallar | Qoldiq, aylanma, kesim, hisob registrlari | bor: query.rs:717, :729, :892, :975 | 1C'niki yetarli, oylik jami allaqachon bor | 1 | S |
| S3. `(А, Б) В (ВЫБРАТЬ...)` | Bir necha maydon bilan | **bor** | EXISTS ga aylantirish, bazaning o'zi tezlashtiradi | 1 | S |
| S4. ГРУППИРУЮЩИМ НАБОРАМ | 8.3.16 dan | yo'q | PostgreSQL'da o'zi bor; SQLite'da UNION ALL | 2 | M |
| S5. Vaqtinchalik jadvalga qo'shish, unikal indeks | 8.3.25 dan | yo'q: ИНДЕКСИРОВАТЬ bor, query.rs | Indeksni birlashma maydoniga qarab o'zimiz qo'yish, yozuvchi unutsa ham tez | 2 | S |
| S6. Yetishmagan funksiyalar (ЦЕЛ, СОКРЛ, СОКРП, trigonometriya, УНИКАЛЬНЫЙИДЕНТИФИКАТОР, РАЗМЕРХРАНИМЫХДАННЫХ) | Bor | yo'q: xato beradi, query.rs:1540 | 1C'niki yetarli | 2 | S |
| S7. Birlashmada jadval qismi, ВЫРАЗИТЬ ning qolgan turlari | Bor | qisman: query.rs:487, :1482, :1648 | 1C'niki yetarli | 2 | M |
| S8. МоментВремени so'rov maydoni sifatida | Bor | yo'q: faqat parametr | Sana va havola juftligi, taqqoslash ikkisi bilan | 2 | S |
| S9. Natijani ierarxiya va guruh bo'yicha aylanish | Выбрать turlari | qisman: query.rs:1881, :1890 | 1C'niki yetarli | 2 | M |
| S10. Natijani oqim bilan o'qish | Portsiya bilan [?] | qisman: hammasi xotiraga, interp.rs:942 | Выбрать uchun kursor; natija bir million qator bo'lsa ham xotira o'smaydi | 2 | M |
| S11. Sekin so'rovni ko'rish | Tashqi vosita, texnologik jurnal | yo'q | Oynaning o'zida: so'rov vaqti, reja va "indeks yo'q" maslahati (trace.rs asosida) [maket] | 2 | M |

## 4. Registrlar, o'tkazish, blokirovka, jami

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| R1. Harakatlarni yozish va o'tkazish | Bor | bor: write.rs:442 | 1C'niki yetarli | 1 | S |
| R2. Qayta o'tkazish | Eski harakat o'chib yangisi yoziladi | qisman: doim o'chirib yozadi, write.rs:458 | Eski va yangi harakat farqini topib faqat farqni yozish: o'zgarmagan hujjat jamini va blokirovkani tegmaydi | 2 | M |
| R3. Operativ o'tkazish | "Оперативный" rejim, hozirgi vaqt | yo'q: doim Неоперативный, write.rs:396 | 1C'niki yetarli | 2 | S |
| R4. Oylik jami | Har oy boshi va joriy jami | qisman: oylik bor, totals.rs:13; joriy jami qatori yo'q | "Hozirgi qoldiq" qatorini o'sha tranzaksiyada yangilash: hozirgi qoldiq bir qator o'qiladi | 2 | M |
| R5. Jamini ajratish (splitter) | Bir vaqtda yozish uchun | yo'q | PostgreSQL'da qo'shish UPDATE bilan: avval oddiy holatni o'lchash, faqat navbat ko'rinsa ajratish | 3 | M |
| R6. Agregatlar | Aylanma registrlariga [?] | yo'q | Hisobot tarixiga qarab o'zi taklif qiladigan yig'ma jadval | 3 | L |
| R7. Boshqariladigan blokirovka | Qiymat va oraliq bo'yicha | qisman: butun registr yopiladi, locks.rs:123, :152 | O'lchov qiymati xeshini tartiblab olish (advisory lock): har xil tovar bir-birini kutmaydi, bir registr ichida o'zaro qotish bo'lmaydi | 1 | M |
| R8. SQLite'da yozish | Fayl bazada jadval blokirovkasi | bor: bitta yozuvchi, db.rs:132 | WAL bor (db.rs:342), o'qish kutmaydi. Ko'p odam uchun PostgreSQL | 2 | S |
| R9. Kutish tugadi xatosi | Kim ushlab turgani jurnalda | qisman: 20 soniya kutadi, interp.rs:82 | Xatoda "Sardor, Buyurtma 125 ni o'tkazmoqda" deb aytish | 2 | S |
| R10. Registr menejeri metodlari (Остатки(), Обороты(), Выбрать()) | Bor | **bor** (`src/write.rs`) | Hammasi ichki so'rovga aylanadi, alohida yo'l yozilmaydi | 1 | S |
| R11. Ma'lumotlar registrini birlashtirib yozish | 8.3.25 va 8.3.26 dan | yo'q | Bazaning UPSERT amali | 2 | S |
| R12. Hisob registri | Subkonto, valyuta, korrespondensiya | qisman: yozish bor, write.rs:842; tanlangan subkonto va ДвиженияССубконто tartibi cheklangan, query.rs:999 | 1C'niki yetarli | 2 | M |
| R13. Hisoblash registri | Siqib chiqarish, baza, qayta hisob | qisman: calc.rs:54, :204; ФактическийПериодДействия xossasi va Выбрать yo'q | 1C'niki yetarli | 2 | M |
| R14. Ketma-ketlik | Hujjatlar tartibi va chegarasi | qisman: write.rs:600; jadval qismi maydoniga bog'lash yo'q | R2 farqi borida chegarani faqat haqiqatan o'zgarganda orqaga surish | 3 | S |
| R15. Jamini qayta hisoblash oynasi | "Управление итогами" [?] | qisman: ПересчитатьИтоги() bor, write.rs:179; oyna yo'q | Tekshirib, faqat noto'g'ri registrni ko'rsatish [maket] | 3 | S |

## 5. Obyekt bilan ishlash va ma'lumot yaxlitligi

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| Z1. Yozish hodisalari va obunalar | ПередЗаписью, ПриЗаписи va hokazo | bor: write.rs:346, :391; menejer hodisalariga obuna yo'q | 1C'niki yetarli | 1 | S |
| Z2. Ikki kishi bitta obyektni ochsa | Birinchisi ushlaydi, ikkinchisi xato oladi | **bor** (`src/clash.rs`): jadval qismi butunlay bir tomondan olinadi | Obyektda versiya raqami, yozishda taqqoslash. Mos kelmasa ikki o'zgarish yonma-yon: "Narx: sizda 120, bazada 125". Uzoq blokirovka kerak emas [maket] | 1 | M |
| Z3. Raqam va kod berish | Prefiks, davr, umumiy numerator | bor: write.rs:495 | 1C'niki yetarli | 1 | S |
| Z4. To'ldirishni tekshirish | ПроверитьЗаполнение | bor: write.rs:317 | 1C'niki yetarli | 1 | S |
| Z5. O'chirishda havola nazorati | O'chirishdan oldin havola qidiriladi | **bor**: `УдалитьОбъекты` va oynasi | Z6 indeksidan tekshirish, o'sha tranzaksiya ichida | 1 | M |
| Z6. "Qayerda ishlatilgan" | Hamma jadval bo'ylab qidiruv, katta bazada uzoq [?] | **bor**: `НайтиПоСсылкам` va oynasi. Indeks o'lchandi va qo'yilmadi (yozish 2,2 baravar sekin) | Havola ustunlariga oddiy indeks (jadvalga yozish biroz sekinlashadi, o'lchanadi) yoki faqat kerakli turlarga (kim, kimga) jadvali. Avval oddiy indeks | 1 | M |
| Z7. Belgilanganlarni o'chirish oynasi | Ro'yxat, sabab, birga o'chirish | yo'q | Har biri yonida darhol "3 hujjatda ishlatilgan", bog'liqlar guruhi bilan bitta tugma [maket] | 2 | M |
| Z8. Ma'lumotlar tarixi (versiyalar) | Alohida yoqiladi, versiyalar solishtiriladi, qaytariladi, 8.3.11 dan | yo'q | Bitta faqat qo'shiladigan jadval, faqat o'zgargan maydonlar, yozish tranzaksiyasida: 1C'dagi kabi keyin qayta ishlash shart emas. Formada "kim, qachon, nima" [maket] | 2 | M |
| Z9. Guruhiy o'zgartirish | Alohida ishlov (БСП) | yo'q | Ro'yxatda bir necha qator tanlab shu yerda o'zgartirish, yozishdan oldin farqi va bekor qilish (Z8 orqali) [maket] | 2 | M |
| Z10. Almashtirish va birlashtirish (dublikatlar) | БСП ishlovi [?] | yo'q | Z6 indeksi bilan faqat kerakli qatorlar yangilanadi | 3 | M |
| Z11. Almashinuv rejasi | O'zgarishlarni qayd qilish, xabar | qisman: tur bor, qayd va xabar yo'q, meta.rs:6 | Bitta jurnal jadvali va har tugunning o'qigan joyi: tugun soni ko'paysa yozish sekinlashmaydi | 2 | L |
| Z12. Huquqlar va RLS | Rollar, cheklov matni | bor: rights.rs:164, access.rs:66 | "Nega ko'rinmaydi?" degan tushuntirish oynasi qo'shish [maket] | 1 | S |
| Z13. Foydalanuvchi, parol, kirish oynasi | Bor | bor: users.rs:39, studio/login.rs:143 | 1C'niki yetarli. Sozlash oynasi 2-qismda | 1 | S |

## 6. Buyruqlar, bosh oyna, harakatlanish

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| V1. Bo'limlar va funksiyalar paneli | Quyi tizimlardan quriladi, huquq va opsiya yashiradi | qisman: tur bo'yicha bo'lim, ui.rs:59, studio/work.rs:320 | Quyi tizim bo'limlari, tepasida "ko'p ishlatganlarim" o'zi yig'iladi [maket] | 1 | M |
| V2. Ochiq oynalar (tablar) | Tablar, 8.5 da mahkamlangan tab | qisman: bitta sahifa va ustma-ust formalar, studio/work.rs:104 | Tab va yonma-yon ikki oyna; ro'yxat o'z joyi va filtrini saqlaydi [maket] | 1 | L |
| V3. Bosh sahifa | Vidjet formalari, foydalanuvchi sozlaydi | yo'q | Bugungi vazifalar, oxirgi hujjatlar, tanlangan hisobot raqami; har bo'lak fonda yuklanadi [maket] | 2 | M |
| V4. Tarix | 200 tagacha, kun bo'yicha, qidiruv | yo'q | Bitta jadval, buyruq oynasi (V7) dan ham topiladi [maket] | 2 | S |
| V5. Sevimlilar | Obyekt, ro'yxat, hisobotga havola, tartib, qidiruv | yo'q | Bo'lim panelining tepasida, filtr bilan birga saqlash: "Bugungi buyurtmalarim" [maket] | 2 | S |
| V6. Foydalanuvchi sozlamalari ombori | Kalit bo'yicha saqlash (ХранилищеОбщихНастроек va boshqalar) | yo'q: hisobot variantlari kompyuterdagi faylda, studio/report.rs:37 | Bazada bitta jadval (kim, kalit, qiymat): boshqa kompyuterda ham o'sha ko'rinish | 1 | M |
| V7. "Hamma funksiyalar" va qidiruv | "Функции для технического специалиста", "Искать везде" | yo'q | Ctrl+K: buyruq, obyekt, raqam va sozlama bitta maydonda, huquqqa qarab. Alohida uzun daraxt shart emas [maket] | 2 | M |
| V8. Navigatsion havolalar | e1cib havolalari, Перейти | qisman: ПолучитьНавигационнуюСсылку bor, bosilganda faqat yozuv chiqadi, studio/work.rs:113 | Havolani ochish; nusxalangan havola matni bazaning nomini ham bilishi | 1 | S |
| V9. Obyekt ichida bog'liq ma'lumot | Navigatsiya paneli, 8.5 da harakatlar | yo'q | "Harakatlar", "Bog'liq hujjatlar", "Tarix" bitta yon panelda, tugma bosilmasdan soni ko'rinadi [maket] | 1 | M |
| V10. Bildirishnomalar markazi | O'ngda chiqadi, markazda yig'iladi; 8.3.26 dan serverdan so'rovsiz | qisman: ПоказатьОповещениеПользователя bor, form.rs:1263; markaz yo'q | Markaz [maket]; server xabari uchun PostgreSQL LISTEN, SQLite'da qisqa so'rov | 2 | M |
| V11. Tezkor tugmalar | Ctrl+F4, F9, Shift+F4, Ctrl+D va boshqalar | qisman: 11 ta atrofida, studio/work.rs:163 | 1C tugmalari o'zgarmasin, qo'shimchasi: F1 bosilsa shu oynadagi tugmalar ro'yxati | 1 | S |
| V12. Sichqonchaning o'ng tugmasi (kontekst menyu) | Hamma jadval va maydonda | qisman: ContextMenu o'qilmaydi, form.rs:81 | Buyruqlar yonida tugmasi yozilgan [maket] | 1 | S |
| V13. Tema va zichlik | 8.5: yorug' va qorong'i, 8.3 da ixcham | qisman: tema bor, studio/look.rs:13; zichlik yo'q | Uch zichlik va shrift o'lchami, V6 da saqlanadi [maket] | 2 | S |
| V14. Kalkulyator, taqvim | Alohida oyna, tugma bilan | yo'q | Raqam maydonining o'zida `=120*12` hisoblash; alohida oyna shart emas | 2 | S |
| V15. Xato hisoboti | 8.3.17 dan sozlanadigan yuborish | qisman: xato matni bor, yig'ish yo'q | Bitta tugma: xato, qator, chaqiruvlar, versiya. Ma'lumot qiymatlari yuborilmaydi, avval ko'rsatiladi [maket] | 2 | S |
| V16. Suhbatlar (Обсуждения) | Alohida server | yo'q | Obyektga izoh va eslatish bazaning o'zida, alohida serversiz [maket] | 3 | L |

## 7. Boshqariladigan formalar: ro'yxat va jadval

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| F1. Katta ro'yxatni aylantirish | Portsiya bilan, taxminan 45-50 qator, shart to'g'ri kelsa | yo'q: birinchi 1000 qator, form.rs:15; oddiy ro'yxatda 200, ui.rs:10 | Kalit bo'yicha davom etish (keyset), ikki tomonga oldindan yuklash, virtual aylantirish. OFFSET ishlatilmaydi: million qatorda ham oxiri tez | 1 | L |
| F2. Ro'yxatda qidiruv | Tanlangan ustun yoki hammasi bo'yicha | qisman: faqat yuklangan qatorlarda, studio/work.rs:329 | Bazadan: SQLite FTS5 (trigram), PostgreSQL pg_trgm; indeks o'sha tranzaksiyada yangilanadi | 1 | M |
| F3. Sarlavhani bosib tartiblash | Bor | qisman: buyruq bor, form.rs:697; sarlavha bosilmaydi | Tartib ustuniga indeks yo'q bo'lsa ogohlantirish | 1 | S |
| F4. Filtr | Guruhlar, turli taqqoslash, foydalanuvchi sozlaydi | qisman: guruhli filtr xato, form.rs:1203 | Yacheyka ustida "shu qiymat bo'yicha", tepada olib tashlanadigan belgilar [maket] | 1 | M |
| F5. Guruhlash | Bir necha maydon bo'yicha | yo'q | Sarlavhalarni bitta GROUP BY, ichini ochilganda yuklash; guruhda jami ham ko'rinadi [maket] | 2 | M |
| F6. Ierarxik ko'rinish (daraxt, papka) | Uch xil ko'rinish | yo'q | Papka yo'li tepada, qidirganda daraxt topilgan joygacha ochiladi [maket] | 1 | M |
| F7. Davr tanlash | Ro'yxat tepasida | yo'q: hisobotda bor, studio/report.rs:307 | Hisobotdagi davr tugmasini qayta ishlatish [maket] | 1 | S |
| F8. Shartli bezash | Qoida bilan rang, shrift, yashirish | yo'q: formada chizilmaydi, form.rs:1277 | Qoidani so'rov ustuni qilib bir marta hisoblash, qator chizilganda emas | 2 | M |
| F9. Bir necha qatorni tanlash | Ctrl, Shift, Ctrl+A | yo'q: bitta qator, form.rs:1089 | "Hammasi" tanlansa kalitlar ro'yxati emas, shart saqlanadi | 1 | M |
| F10. Ustunlarni sozlash | Kenglik, tartib, yashirish, saqlash | yo'q | Sarlavhani sudrash, ortiqcha oynasiz, V6 da saqlash [maket] | 2 | M |
| F11. Ro'yxatni chop etish va saqlash | "Вывести список" | yo'q | Shu filtr bilan to'g'ridan XLSX, oqim bilan yozish | 2 | S |
| F12. Jadval qismini tahrirlash | Yacheykada, Enter bilan yurish | qisman: qo'shish, nusxa, surish, o'chirish bor, form.rs:572, :691 | Exceldan bir necha ustunni qo'yish (Ctrl+V), Enter yo'li sozlanadi [maket] | 1 | M |
| F13. Jadvaldagi daraxt (ДеревоЗначений) | Bor | yo'q: noma'lum rekvizit, form.rs:158 | Yassi massiv va daraja ustuni, virtual aylantirish | 2 | M |
| F14. Jami qatori (podval) | Bor | yo'q | Tanlangan yacheykalar yig'indisi pastda, hisobotdagi kabi (studio/report.rs:342) [maket] | 2 | S |
| F15. Ro'yxat so'rovi va hodisalari (ПриПолученииДанныхНаСервере) | 8.3.10 dan | yo'q | Faqat ko'ringan qatorlar uchun chaqirish | 2 | M |
| F16. Avtomatik yangilanish | Vaqt bilan | qisman: F5 va o'zimiz yozganda, form.rs:1267 | O'zgarish belgisini (jadval versiyasi) so'rash, o'zgarmagan bo'lsa qayta o'qilmaydi | 2 | S |

## 8. Boshqariladigan formalar: maydon va boshqa elementlar

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| F17. Guruh, sahifa, panel, tugma, belgi, yorliq | Bor | bor: form.rs:77, studio/forms.rs:157 | 1C'niki yetarli | 1 | S |
| F18. Maydon tugmalari (tanlash, tozalash, ochish, sozlash) | Bor | yo'q: xossa saqlanadi, chizilmaydi, form.rs:1278 | Tugma faqat maydon faol bo'lganda chiqadi, joy tejaladi [maket] | 1 | S |
| F19. Havola tanlash | Ochiladigan ro'yxat, tarix, "Hammasini ko'rsat", yangi yaratish | qisman: ro'yxat bor, studio/forms.rs:284 | Oxirgi tanlanganlar tepada, topilmasa "Yangi: Akme" darhol [maket] | 1 | M |
| F20. Majburiy maydon va xato ko'rsatish | Qizil chiziq, xabar maydonga olib boradi | qisman: noto'g'ri yozilgan qiymat qizil, studio/work.rs:483; ПроверитьЗаполнение xatosi maydonga bog'lanmaydi | Maydon ostida yozuv, birinchi xatoga o'zi o'tadi [maket] | 1 | S |
| F21. Sana maydoni | Taqvim, davr tanlash | qisman: matn sifatida, taqvim yo'q | "bugun", "25", "+3" yozsa ham tushunadi, yonida taqvim [maket] | 1 | S |
| F22. Raqam maydoni | Kalkulyator, format, spin | qisman: matn sifatida | V14 dagi hisob, minglar ajratiladi | 1 | S |
| F23. Matn terayotganda taklif (Автоподбор) | ДанныеВыбора hodisalari | yo'q: form.rs:180 dagi 24 hodisada yo'q | F2 indeksidan, 150 ms kutib, eski javob tashlanadi | 1 | M |
| F24. Turi tanlanadigan maydon (составной тип) | Avval tur, keyin qiymat | qisman: qiymat saqlanadi, tur tanlash yo'q | Hamma turdan birdan qidirish, natijada turi yozilgan [maket] | 2 | M |
| F25. Format satri, giperhavola matn | ФорматированнаяСтрока | yo'q | Bo'laklar ro'yxati, HTML emas | 2 | S |
| F26. Rang, shrift, rasm, fon | Uslub elementlari | yo'q: saqlanadi, chizilmaydi, form.rs:1277 | Qorong'i temada ranglarni o'zi moslash (studio/sheets.rs:21 da tayyor) | 2 | M |
| F27. Diagramma maydoni | Bor, 8.3.16 da aralash turi | yo'q: hisobotda bor, studio/plot.rs; formada chizilmaydi | Tayyor chart.rs:79 ni ulash | 2 | S |
| F28. Gant diagrammasi | Bor | yo'q | chart.rs Shape qatlami ustida, faqat ko'ringan oraliq chiziladi [maket] | 3 | L |
| F29. Dendrogramma | Tahlil natijasi uchun [?] | yo'q | Shu chizish qatlami; kamdan-kam ishlatiladi | 3 | S |
| F30. Rejalashtiruvchi (Планировщик) | 8.3.6 dan, 8.3.17 da ichma-ich o'lchov | yo'q | Xona yoki xodim ustun, vaqt qator, sudrash; ustma-ust tushsa darhol qizil [maket] | 3 | L |
| F31. Formatlangan hujjat | Matn, rasm, havola, HTML [?] | yo'q | Ichida oddiy bo'lak daraxti, chiqishda HTML [maket] | 3 | L |
| F32. HTML maydoni | Brauzer dvigateli | yo'q | Ichki brauzer qo'shmaslik: oddiy HTML'ni o'zimiz chizish, qolganini tashqi brauzerda ochish | 2 | M |
| F33. PDF ko'rish | 8.3.16 dan ЧтениеPDF [?] | yo'q | Tayyor PDF chizuvchi, sahifalar fonda | 2 | M |
| F34. Rasm maydoni | Bor | qisman: faqat bezak rasmi, form.rs:80 | Kichik nusxani keshlash | 2 | S |
| F35. Grafik sxema (marshrut xaritasi) | Blok-sxema | yo'q | P1 bilan bitta komponent [maket] | 2 | M |
| F36. Geografik sxema | Xarita qatlamlari [?] | yo'q | Kerak bo'lganda ochiq xarita plitkasi. Hozir yozilmaydi | 3 | L |
| F37. Taqvim, progress, slayder maydonlari | Bor | yo'q: "ko'rsatmaydi" yozuvi, studio/forms.rs:249 | Kichik egui elementlari | 2 | S |
| F38. Matn hujjati maydoni | Bor | qisman: ko'p qatorli matn, studio/forms.rs:298 | 1C'niki yetarli | 3 | S |
| F39. Jadval hujjati maydoni | Bor, tahrirlash bilan | qisman: ko'rish bor, studio/forms.rs:312; yacheykada yozish yo'q | 1C'niki yetarli | 2 | M |
| F40. Standart buyruqlar | Записать, Провести, Скопировать... | qisman: form.rs:647, :684 | 1C'niki yetarli | 1 | S |
| F41. Dialoglar (savol, ogohlantirish, qiymat kiritish) | ПоказатьВопрос, ПоказатьВвод... | qisman: savol bor, studio/work.rs:450; ПоказатьВвод* yo'q | Bitta kichik kiritish oynasi hamma tur uchun | 1 | S |
| F42. Bir martalik ochish, ОткрытьФорму parametrlari | Уникальность, Окно, РежимОткрытия | qisman: form.rs:1245 | 1C'niki yetarli | 2 | S |
| F43. Bloklash rejimi va formani saqlash | O'zgargan forma so'raydi, sozlama saqlanadi | qisman: savol bor, studio/work.rs:450 | Yozilmagan o'zgarishni kompyuterda qoralama qilib saqlash: tok o'chsa ham yo'qolmaydi [maket] | 2 | M |

## 9. Jadval hujjati va chop etish

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| D1. Maket va sohalar | ПолучитьОбласть, Вывести, Присоединить | bor: sheet.rs:340 | 1C'niki yetarli | 1 | S |
| D2. Qator va ustun guruhlari | Cheksiz daraja, raqam bosib ochish | qisman: qatorlar bor, studio/sheets.rs:171; ustunlar yo'q | 1C'niki yetarli | 2 | S |
| D3. Rasmlar, shtrix-kod, matn ichida rasm | Bor | yo'q: Рисунки bo'sh ro'yxat, sheet.rs:326 | Rasmni bir marta saqlash (xesh bo'yicha), logotip ming sahifada ham bitta | 1 | M |
| D4. Qattiq ustunlar | ФиксацияСлева | yo'q: saqlanadi, ishlamaydi, sheet.rs:250 | 1C'niki yetarli | 2 | S |
| D5. Yacheykalarni tahrirlash | ТолькоПросмотр, himoya | yo'q | To'ldiriladigan soha belgilanadi, qolgani yopiq | 2 | M |
| D6. Qidiruv oynada | Ctrl+F | qisman: НайтиТекст tilda bor, sheet.rs:340; oynada yo'q | Hamma topilgan joy chetda belgilanadi [maket] | 2 | S |
| D7. Saqlash formatlari | PDF, XLSX, DOCX, HTML, ODS, MXL va boshqalar | qisman: PDF, HTML, XLSX, TXT, sheet_out.rs:11 | MXL o'qish 2-qism bilan kelishiladi, DOCX faqat so'ralsa | 2 | M |
| D8. Chop etish | Printer tanlash, nusxa, to'plam | qisman: brauzer orqali, studio/preview.rs:24 | Tizim printeriga PDF yuborish (CUPS, Windows spooler), oxirgi printer har maket uchun esda [maket] | 1 | M |
| D9. Sahifa sozlamasi | Qog'oz, chet, kolontitul, takror sarlavha | qisman: A4 ko'rish, studio/preview.rs:14; chet va kolontitul xossalari saqlanadi, sheet.rs:251 | 1C'niki yetarli | 1 | M |
| D10. Chop etish formalari to'plami va foydalanuvchi maketi | БСП: "Печать", o'z maketi [?] | yo'q | Hujjat yonida ko'rish, bir necha forma va nusxa bitta oynada [maket] | 2 | M |
| D11. Svodnaya jadval | Сводная таблица [?] | yo'q | Hisobotlar oynasi (H1) shu ishni qiladi, alohida yozilmaydi | 3 | L |

## 10. Hisobotlar (СКД)

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| H1. Schema, guruh, jadval, diagramma | Bor | bor: dcs.rs:15, dcs_run.rs | 1C'niki yetarli | 1 | S |
| H2. Hisobot oynasi, tez filtr, davr | Bor | bor: studio/report.rs:175 va :307, fonda hisoblash report.rs:425 | Bizniki 1C'dan qulayroq: filtr o'zgarsa o'zi qayta chiqadi | 1 | S |
| H3. Raqamni ochish (расшифровка) | Menyu yoki hodisa | bor: report.rs:324, drill.rs:204; raqam ortidagi hujjatlar | 1C'niki yetarli | 1 | S |
| H4. Tuzilmani tahrirlash | Daraxt: guruh, jadval, diagramma | qisman: oddiy guruhlar, report.rs:137; jadval va diagramma tuzilmasi yo'q | Natija ustida sudrab o'zgartirish: maydonni qatorga yoki ustunga tashlash [maket] | 2 | L |
| H5. Filtr guruhlari (И, ИЛИ, НЕ) | Bor | qisman: hisoblashda bor, oynada oddiy shartlar, report.rs:151 | O'qiladigan gap ko'rinishi: "Ombor = Asosiy yoki Filial" [maket] | 2 | M |
| H6. Shartli bezash oynasi | Bor | qisman: hisoblashda bor, dcs.rs:34; oynada yo'q | Yacheykani o'ng tugma: "shundan kattasi qizil" [maket] | 2 | M |
| H7. Foydalanuvchi maydonlari, chiqarish parametrlari | Bor | qisman: hisoblashda bor, dcs_run.rs:105; oynada yo'q | Formulani taklif bilan yozish va darhol natija [maket] | 3 | M |
| H8. Variantlarni saqlash va ulashish | Ombor, foydalanuvchilar bo'yicha [?] | qisman: o'z variantlari faylda, studio/report.rs:50 | V6 jadvalida, "hammaga" belgisi bilan | 2 | S |
| H9. Hisobotni jadval bo'yicha yuborish | БСП "Рассылки отчетов" [?] | yo'q: rejalovchi bor, schedule.rs:293 | Rejalovchi, PDF va XLSX tayyor; pochta (T20) kerak. "Raqam chegaradan o'tsa yubor" sharti [maket] | 3 | M |
| H10. ГрупповаяОбработка, МестоВПорядке ierarxiyada | Bor | qisman: ierarxiyasiz ishlaydi, ierarxiyada xato, dcs_run.rs:1003 va :1019 | 1C'niki yetarli | 3 | S |
| H11. Ikki davrni solishtirish | Schemada yoziladi | yo'q | Davr yonida "o'tgan yil bilan" belgisi: schemani o'zgartirmasdan farq va foiz ustuni [maket] | 2 | M |
| H12. Tashqi hisobot va ishlov | ВнешниеОтчеты, .epf va .erf | yo'q | XML papkadan ochish; ikkilik faylni bevosita o'qimaslik, 2-qismdagi import orqali; T26 cheklovi bilan ishlatish | 2 | M |

## 11. Jarayon, fon ishlari, qidiruv, kengaytma

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yo'q, fayl) | Yaxshiroq yechim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| P1. Biznes-jarayon: marshrut xaritasi, Старт | Shartli va parallel tarmoq, yig'ilish nuqtasi | yo'q: Старт xato beradi, write.rs:312 | Xaritani holat mashinasi sifatida bajarish, har o'tish bitta tranzaksiya, qayerda turgani xaritada [maket] | 2 | L |
| P2. Vazifalar va adreslash | Rol, bo'lim, o'rinbosar bo'yicha | qisman: vazifa va adreslash rekvizitlari o'qiladi, meta.rs:532; vazifani rol bo'yicha taqsimlash yo'q | "Menga" ro'yxati bosh sahifada, bajarish ro'yxatdan chiqmasdan [maket] | 2 | M |
| P3. Reja bo'yicha ishlar | Регламентные задания | bor: schedule.rs:293 | 1C'niki yetarli. Kuzatish oynasi 2-qismda | 1 | S |
| P4. Uzoq ish ko'rinishi | Kutish oynasi, foiz | qisman: hisobot fonda, report.rs:425; Состояние hech narsa qilmaydi, form.rs:1269 | Oyna to'silmaydi: pastda ishlar, foiz va to'xtatish [maket] | 1 | M |
| P5. To'liq matnli qidiruv | Indeks reja bilan yangilanadi, #hashtag 8.3.16 dan | yo'q | FTS5 yoki tsvector, yozish bilan birga yangilanadi, natija huquq bo'yicha kesiladi | 2 | M |
| P6. Almashinuv oynalari | БСП orqali [?] | yo'q | Tugun, oxirgi vaqt, navbatdagi qator soni, xato bitta jadvalda [maket] | 3 | M |
| P7. Kengaytmalar ishlashda | Obyekt qo'shish, &Перед, &После, &ИзменениеИКонтроль | yo'q: faqat #Вставка va #Удаление o'qiladi, lexer.rs:120 | Yuklashda birlashtirish, chaqiruvda emas: ish paytida qo'shimcha vaqt yo'q; asos matn o'zgarsa ziddiyat aniq ko'rsatiladi | 2 | L |
| P8. Ko'rish qulayligi (ekran o'qigich) | UI Automation, NVDA; veb-mijozda yo'q | qisman: accesskit yoqilgan, studio/Cargo.toml:12; o'zimiz chizgan jadval qatorlari nomsiz | Jadval qatorlariga nom berish; Linux va macOS'da ham ishlaydi | 2 | M |
| P9. Oyna tillari (uz, ru, en) | Oyna tili tanlanadi | yo'q: yozuvlar kodda ruscha, studio/work.rs | Bitta lug'at fayli, uchala til; yetishmagan tarjimani test topadi. O'zbekcha 1C'da bor-yo'qligi tekshirilmadi [?] | 1 | M |
| P10. Oyna tezligi | Server chaqiruvlari soni muhim | qisman: hisobot fonda, ro'yxat va yozish oyna oqimida, studio/work.rs:329 | Hamma baza ishi fonda, oyna 16 ms da chiziladi; ro'yxat ochilishini testda o'lchab turish | 1 | L |
| P11. Veb-mijoz | Brauzerda deyarli hammasi | yo'q | form.rs oynadan mustaqil, shuni saqlash. Ilova serveri kerak, 2-qism bilan birga | 3 | L |
| P12. Imlo tekshirish, nutq | 8.5.6 rejada, nutq 8.3.25 | yo'q | Tizim lug'atidan foydalanish | 3 | M |

## Ish tartibi

Har bosqich oldingisiga tayanadi. Qavsda jadvaldagi raqam, "keyin:" esa nima tugagan bo'lishi kerakligi.

### 0. Boshlashdan oldin
- [ ] Bitta kichik ochiq konfiguratsiya tanlab, u nimaga tiqilishini ro'yxat qilish (shu ro'yxat quyidagi tartibni o'zgartirishi mumkin)
- [ ] README'dagi eskirgan joyni tuzatish: diagramma hisobot oynasida chiziladi (studio/plot.rs)
- [ ] O'lchov namunasi: 1 million qatorli ro'yxat, 1000 qatorli hujjat, sikl va satr ishi
- [ ] Maketlar: V1 va V2 (bosh oyna), F4-F7 (ro'yxat), F18-F22 (maydonlar), Z2 (ziddiyat), D8 (chop etish)

### 1. Kichik konfiguratsiya ishlashi uchun: til
- [ ] Satr, matematika, sana, Формат (T5, T6, T7, T8)
- [ ] ФиксированныеКоллекции, СообщениеПользователю, xato zanjiri (T11, T13, T23)
- [ ] ЧислоПрописью, ПредставлениеПериода (T9)
- [ ] НСтр joriy til bilan (T22)
- [ ] МенеджерВременныхТаблиц (T14)
- [x] `(А, Б) В (...)` (S3)
- [x] Registr menejeri metodlari (R10)
- [ ] ХранилищеЗначения (T12)
- [ ] Fayl, matn, XML, JSON (T16, T18)

### 2. Ma'lumot yo'qolmasligi uchun
- [x] Obyekt versiyasi va ziddiyat oynasi (Z2) [maket]
- [x] Havola qidiruvi, indekssiz, va НайтиПоСсылкам (Z6, T24)
- [x] O'chirishda havola nazorati (Z5), keyin: Z6
- [ ] Qiymat bo'yicha blokirovka (R7)

### 3. Ro'yxatlar
- [ ] Baza ishini oyna oqimidan chiqarish (P10)
- [ ] Keyset sahifalash va virtual aylantirish (F1), keyin: P10
- [ ] Bazadan qidiruv indeksi (F2), keyin: F1
- [ ] Sarlavha bilan tartib, davr, filtr (F3, F7, F4), keyin: F1 [maket]
- [ ] Ierarxiya (F6), keyin: F1 [maket]
- [ ] Bir necha qatorni tanlash (F9), keyin: F1

### 4. Formalar
- [ ] Rekvizit xossalari va tanlash bog'lanishlari (M2, M3)
- [ ] Taqdimot va tanlov hodisalari (M14)
- [ ] Maydon tugmalari, havola tanlash, taklif (F18, F19, F23, M4), keyin: F2, M3, M14 [maket]
- [ ] Sana va raqam maydonlari (F21, F22, V14) [maket]
- [ ] Majburiy maydon va xatoga o'tish (F20), keyin: T13 [maket]
- [ ] ПоказатьВвод* dialoglari, qolgan standart buyruqlar, asosida kiritish (F41, F40, M6)
- [ ] Jadval qismini tez to'ldirish, Exceldan qo'yish (F12) [maket]

### 5. Bosh oyna
- [ ] Oyna tillari lug'ati (P9): yangi oynalardan oldin, keyin qayta yozilmasin
- [ ] Sozlamalar jadvali (V6)
- [ ] Quyi tizimlar, umumiy buyruqlar, bo'limlar (M7, M8, V1) [maket]
- [ ] Tablar (V2) [maket]
- [ ] Havolalarni ochish, tugmalar, kontekst menyu (V8, V11, V12)
- [ ] Harakatlar va bog'liq hujjatlar paneli (V9), keyin: Z6, V2 [maket]
- [ ] Uzoq ish ko'rinishi (P4), keyin: P10 [maket]

### 6. Chop etish
- [ ] Sahifa sozlamasi va kolontitul (D9)
- [ ] Rasmlar (D3)
- [ ] Printerga chop etish (D8), keyin: D9 [maket]

**Shu yerda kichik konfiguratsiya ishlashi kerak. To'xtab, haqiqiy odam bilan sinash.**

### 7. UT qismlari: hisob va tezlik
- [ ] Interpretatorda slot va metod keshi (T4), 0-bosqich o'lchovi bilan
- [ ] Harakat farqini yozish (R2), joriy qoldiq qatori (R4)
- [ ] ГРУППИРУЮЩИМ НАБОРАМ, vaqtinchalik jadval, funksiyalar, МоментВремени (S4, S5, S6, S7, S8), keyin: T14
- [ ] Natija kursori (S10)
- [ ] СхемаЗапроса, natijani ierarxiya bilan aylanish, qiymatni satrga (T15, S9, T21)
- [ ] Sekin so'rovni ko'rish oynasi, kim ushlab turgani (S11, R9) [maket]
- [ ] Funksional opsiyalar to'liq (M13), Метаданные to'liq (M16), nomlar (M5)
- [ ] Перейти, ДобавитьОбработчик, sessiya funksiyalari (T2, T25)
- [ ] Hisob va hisoblash registrining qolgani (R12, R13), operativ o'tkazish (R3), birlashtirib yozish (R11)

### 8. UT qismlari: oyna
- [ ] Shartli bezash, rang va shrift (F8, F26), keyin: F1
- [ ] Ro'yxatni guruhlash, ustunlarni sozlash, jami (F5, F10, F14), keyin: F1, V6 [maket]
- [ ] ПриПолученииДанныхНаСервере va avtomatik yangilanish (F15, F16), keyin: F1
- [ ] Daraxt jadvali, turi tanlanadigan maydon, format satri (F13, F24, F25)
- [ ] Diagramma, taqvim, progress, rasm maydonlari (F27, F37, F34)
- [ ] Tarix, sevimlilar, Ctrl+K, bosh sahifa (V4, V5, V7, V3), keyin: V6, V2 [maket]
- [ ] Bildirishnoma markazi, xato hisoboti, zichlik (V10, V15, V13) [maket]
- [ ] Jadval hujjati: tahrirlash, qattiq ustun, qidiruv, ustun guruhi (D5, F39, D4, D6, D2)
- [ ] Qoralama, ОткрытьФорму parametrlari, ro'yxatni XLSX ga, o'z ombori (F43, F42, F11, M11), keyin: V6, F1
- [ ] Hujjat jurnali oynasi, kriteriy (M12, M10), keyin: F1, Z6

### 9. UT qismlari: ma'lumot va hisobot
- [ ] Belgilanganlarni o'chirish (Z7), keyin: Z5, F9 [maket]
- [ ] Ma'lumotlar tarixi (Z8), keyin: Z2 [maket]
- [ ] Guruhiy o'zgartirish (Z9), keyin: F9, Z8 [maket]
- [ ] To'liq matnli qidiruv (P5), keyin: F2, V7
- [ ] Variantlar bazada (H8), keyin: V6
- [ ] Filtr guruhlari, bezash, tuzilma, davr solishtirish (H5, H6, H4, H11) [maket]
- [ ] Xavfsiz rejim (T26), keyin tashqi hisobot va ishlovlar (H12)
- [ ] Kengaytmalar (P7)
- [ ] Marshrut xaritasi va Старт (P1, F35), vazifalar (P2) [maket]
- [ ] Almashinuv: qayd va xabar (Z11), keyin: T18
- [ ] Ikkilik ma'lumot, ZIP, HTTP (T17, T19, T20), 2-qism bilan kelishib
- [ ] Jurnalga yozish (T27), 2-qism bilan kelishib
- [ ] Chop etish formalari to'plami, qolgan formatlar (D10, D7)
- [ ] Ekran o'qigich uchun jadval nomlari (P8)

### 10. Keyinroq, so'ralsa
- [ ] Gant, rejalashtiruvchi, formatlangan hujjat (F28, F30, F31) [maket]
- [ ] HTML va PDF maydonlari (F32, F33)
- [ ] Ajratish, splitter, agregat (M9, R5, R6)
- [ ] Hisobotlarni yuborish (H9), keyin: T20, H8
- [ ] Асинх haqiqiy fonda (T3), veb-mijoz (P11), keyin: ilova serveri
- [ ] Kichik qoldiqlar (M15, T29, R14, R15, F38, H7, H10)
- [ ] Suhbatlar, dublikatlar, almashinuv oynasi, sklonenie, imlo (V16, Z10, P6, T10, P12)

### Yozilmasligi kerak deb o'ylaganlarimiz
Kelishilgandan keyin: geografik sxema (F36), dendrogramma (F29), svodnaya jadval (D11), alohida kalkulyator oynasi (V14 o'rnini bosadi), "Hamma funksiyalar" daraxti (V7 o'rnini bosadi).

## Tekshirib bo'lmagan joylar

- Internetdan sahifa ochish limiti (soatiga 100 ta, hamma agent uchun umumiy) ikki marta tugadi. Quyidagi sahifalarning havolasi topildi, lekin ichi o'qilmadi: diagrammy, planirovshchik, formatirovannyy-dokument, geograficheskaya-shema, graficheskaya-shema, centr-opoveshcheniy, sistema-komponovki-dannykh, registr-nakopleniya, registr-rascheta, buhgalterskiy-uchet, podsistemy (hammasi https://v8.1c.ru/platforma/ ostida).
- its.1c.ru, wonderland.v8.1c.ru maqolalari va infostart'ning ko'p sahifalari ochilmadi. 8.5 ning qaysi versiyasida nima chiqqani faqat e'lon sahifalaridan olindi.
- БСП (standart quyi tizimlar kutubxonasi) platforma emas. Undagi narsalar jadvalda "БСП" deb yozilgan.
- 2-bo'limda yo'q deb yozilgan funksiyalar nomi bo'yicha qidirildi. Global kontekstning to'liq ro'yxati bilan bittama-bitta solishtirish hali qilinmagan.

## Manbalar

Ochib o'qilganlar:
- https://v8.1c.ru/platforma/dinamicheskiy-spisok/
- https://v8.1c.ru/platforma/komandnyy-interfeys/
- https://v8.1c.ru/platforma/istoriya/
- https://v8.1c.ru/platforma/izbrannoe/
- https://v8.1c.ru/platforma/elementy-formy/
- https://v8.1c.ru/platforma/tablichnyy-dokument/
- https://v8.1c.ru/platforma/nevizualnaya-dostupnost-prikladnykh-resheniy/
- https://v8.1c.ru/platforma/biznes-processy/
- https://v8.1c.ru/platforma/news/novoe-v-platforme-8-5-1/
- https://v8.1c.ru/platforma/new-ui-85/
- https://v8.1c.ru/platforma/news/novoe-v-platforme-8-3-25/
- https://v8.1c.ru/platforma/news/novoe-v-platforme-8-3-26/
- https://v8.1c.ru/platforma/news/novoe-v-platforme-8-3-27/
- https://downloads.v8.1c.ru/content/Platform/8_3_6_1977/1cv8upd.htm
- https://downloads.v8.1c.ru/content/AutoUpdatesFiles/Platform/8_3_10_2561/V8Update.htm
- https://downloads.v8.1c.ru/content//AutoUpdatesFiles/Platform/8_3_11_2867/V8Update.htm
- https://downloads.v8.1c.ru/content/Platform/8_3_14_1565/1cv8upd_8_3_14_1565.htm
- https://downloads.v8.1c.ru/content/Platform/8_3_17_1469/1cv8upd_8_3_17_1469.htm
- https://buhexpert8.ru/obuchenie-1s/administrirovanie-1s/goryachie-klavishi-v-1s.html
- https://buhexpert8.ru/1s-buhgalteriya/lajfhaki-dlya-buhgaltera/putevoditel-po-interfejsu/znakomstvo-s-interfejsom-taksi/znakomstvo-s-interfejsom-1s-predpriyatie-8-5-v-1s.html
- https://infostart.ru/public/445857/ (ro'yxat portsiyalari)
- https://infostart.ru/public/2656846/ (ro'yxat portsiyalari)
- https://infostart.ru/public/1061227/ (jami jadvallari)
- https://infostart.ru/public/1051660/ (blokirovkalar)
- https://infostart.ru/journal/news/mir-1s/novye-vozmozhnosti-dlya-sozdaniya-predstavleniy-v-dinamicheskikh-spiskakh-platformy-8-3-20_1456036/

Faqat mundarijasi ko'rilganlar:
- https://its.1c.kz/db/v851doc/content/10/1
- https://its.1c.ru/db/pubnewui85/content/210/hdoc
- https://wonderland.v8.1c.ru/
