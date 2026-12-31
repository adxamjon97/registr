# Reja, 1-qism: platformaning işlaş tomoni va foydalanuvçi oynasi

Bu yerda 1C:Enterprise nima qila olişi, bizda nima borligi va nimani qanday tartibda yoziş kerakligi turibdi.
Konfigurator, EDT, administrator işi, integratsiya, mobil va örnatiş ikkinçi qismda (docs/reja-2.md).

## Qanday öqiladi

- **Bizda** ustuni kodni öqib tekşirilgan (commit cc4efc6, 2026-12-25). `form.rs:15` degani `src/form.rs`, 15-qator. `studio/work.rs:163` degani `studio/src/work.rs`. "yöq" yonida fayl bölmasa, `src` va `studio/src` böyiça qidiruv heç narsa topmagan.
- Dastur işga tuşirilmagan, faqat kod öqilgan. "bor" degani kod bor degani, haqiqiy 1C bilan bir xil natija berişi alohida soliştiriladi.
- `[?]`: 1C tomoni haqidagi gap umumiy bilimdan yozilgan, oçiq hujjatdan oçib tekşirilmagan. Işni boşlaşdan oldin hujjatga qaraş kerak.
- `[maket]`: ekran körinişi özgaradi, avval maket çiziladi va kelişiladi.
- **Muhimligi**: 1 = usiz kiçik konfiguratsiya işlamaydi, 2 = UT darajasidagi konfiguratsiyaga kerak, 3 = keyinroq.
- **Hajmi**: S = bitta joyda kiçik iş, M = bir neça fayl, L = yangi katta qism.
- "Yaxşiroq yeçim" ustunidagi tezlik haqidagi gaplar taxmin. Har biri yozilganda ölçanadi.

## 1. Metadata obyektlari

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| M1. Obyekt turlari | Spravoçnik, hujjat, registrlar, reja va boşqalar | bor: 19 tur, meta.rs:6 | 1C'niki yetarli | 1 | S |
| M2. Rekvizitni töldiriş xossalari (FillValue, Mask, MinValue, MaxValue, EditFormat) | Rekvizitda yoziladi, forma va obyekt özi qöllaydi [?] | **bor**: `Mask`, `MinValue`, `MaxValue`, `EditFormat`, `PasswordMode`, `MultiLine`, `FillValue` | Xossalarni bitta "qoida" röyxatiga öqiş; forma, obyekt va import şu bitta tekşiruvdan ötadi. 1C'da Min/Max faqat formada tekşiriladi [?], bizda modul yozganda ogohlantiriş ham mumkin | 1 | M |
| M3. Tanlaş parametrlari va boğlanişlari (ChoiceParameters, ChoiceParameterLinks) | "Договор" faqat tanlangan "Контрагент" böyiça çiqadi [?] | tayyor: şart, boğlanişdagi özgarişda eski qiymat aytilib tozalanadi, src/choice.rs | Boğlanişni sörov filtriga aylantiriş; egasi özgarsa mos kelmay qolgan qiymatni jim öçirmasdan belgilab körsatiş | 1 | M |
| M4. Satr böyiça kiritiş (InputByString) va tez tanlaş | Maydonga kod yoki nom yoziladi, röyxat çiqadi | tayyor | Indeks böyiça bazadan qidiriş (U4 bilan bitta), söz örtasidan ham topadi | 1 | M |
| M5. Nomlar (ObjectPresentation, ListPresentation) | Forma sarlavhasi va buyruqlarda | yöq | 1C'niki yetarli, faqat meta.rs ga öqiş | 2 | S |
| M6. Asosida kiritiş (BasedOn, Generate) | "Ввод на основании" tugmasi, ОбработкаЗаполнения | tayyor: «Создать на основании» forma va röyxatda; nima köçişini oldindan körsatiş yöq | Tugma bosilganda nima köçişini oldindan körsatib, keraksiz qatorni olib taşlaş | 1 | S |
| M7. Quyi tizimlar (Подсистемы) | Bölimlar daraxti şundan quriladi | **bor** (`src/sections.rs`): tartib, yaşiriş, huquq, rasm | 1C'niki yetarli, V1 ga asos | 1 | S |
| M8. Umumiy buyruqlar va obyekt buyruqlari | Bölimlarda va formalarda özi çiqadi | **bor** (`src/commands.rs`): bölim panelida, röyxat va forma menyusida; huquq, `CommandInterface`, funksional opsiyalar hisobga olinadi. Rol böyiça körinişi hali yöq | 1C'niki yetarli, V1 içida | 1 | M |
| M9. Umumiy rekvizitlar | Hamma obyektga bitta rekvizit, ma'lumotni ajratiş | qisman: öqiladi, meta.rs:331, ajratiş yöq | Ajratiş uçun RLS mexanizmini (access.rs:66) qayta işlatiş, PostgreSQL'da bölim (partition) qöyiş | 3 | L |
| M10. Kriteriy otbora | Bir qiymat uçraydigan hujjatlar röyxati | yöq | Havola indeksi (Z6) borida deyarli tekin: heç narsa sozlamasdan "qayerda işlatilgan" | 2 | M |
| M11. Sozlama omborlari | Öz ombori yozilişi mumkin [?] | yöq | V6 dagi bitta jadval, modul hodisalari ustiga qöyiladi | 2 | M |
| M12. Hujjat jurnali | Bir neça turdagi hujjat bitta röyxatda | qisman: tur bor, oyna faqat konfiguratsiyaning öz formasi bölsa, ui.rs:62 | Formasi yöq jurnalga umumiy röyxat, tur filtri bilan [maket] | 2 | M |
| M13. Funksional opsiyalar | Konstanta, spravoçnik yoki registrdan, parametr bilan | qisman: faqat konstantadan, meta.rs:372 | Natijani keşlab, manba yozilganda öşa opsiyani tozalaş | 2 | M |
| M14. Obyekt taqdimoti hodisalari (ОбработкаПолученияПредставления, ДанныхВыбора, Формы) | Menejer moduli taqdimot, tanlov va formani özgartiradi [?] | tayyor: taqdimot bir sahifaga bitta çaqiruvda, src/called.rs | Taqdimotni röyxat uçun töplam bilan bitta çaqiruvda söraş, qatorma-qator emas | 1 | M |
| M15. Ierarxiya çegaralari, egalik turlari | Daraja soni, guruhga böysuniş | qisman: ierarxiya bor, daraja çeklovi öqilmaydi, meta.rs | 1C'niki yetarli | 3 | S |
| M16. Obyekt va rekvizit xossalarini koddan söraş (Метаданные) | Hamma xossa oçiq | qisman: köp xossa xato beradi, metadata.rs | XML xossasini nomi bilan umumiy öqiş: har xossa uçun qölda kod yozilmaydi | 2 | M |

## 2. Til va global kontekst

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| T1. Tilning asosi (sikl, Попытка, Выполнить, Вычислить, #Если) | Bor | bor: parser.rs, interp.rs:220 | 1C'niki yetarli | 1 | S |
| T2. Перейти, ДобавитьОбработчик | Bor | yöq: öqiladi, bajarilsa xato, parser.rs:392 va :399 | 1C'niki yetarli | 2 | S |
| T3. Асинх va Ждать | Mijozda fon çaqiruvi, 8.5 da Обещание kengaymoqda | **bor** (`src/wait.rs`, `src/later.rs`): `Ждать` oynani töxtatmaydi, savol, kiritiş, fayl va ilova funksiyalari `…Асинх` bilan | Avval natijasi töğri ketma-ket iş, keyin faqat haqiqiy kutiş joylari (oyna, fayl, tarmoq) fonda | 2 | L |
| T4. Interpretator tezligi | Baytkod [?] | qisman: daraxt böylab yuradi, interp.rs:247 | Özgaruvçi nomini oldindan raqamga almaştiriş (slot), metod manzilini keşlaş, keyin registrli baytkod. Avval ölçaş uçun namuna: sikl, satr yiğiş, ТаблицаЗначений | 2 | L |
| T5. Satr funksiyalari | СтрНайти yönaliş bilan, СтрЧислоВхождений, СтрЧислоСтрок, СтрПолучитьСтроку, СтрСравнить, ТРег, СтрНайтиПоРегулярномуВыражению | **bor** (`src/regex.rs`, `src/words.rs`) | Regex uçun çiziqli vaqtli kutubxona (`regex`): yomon ifoda dasturni qotirmaydi | 1 | S |
| T6. Matematika (Log, Exp, Pow, Sqrt, Sin...) | Global funksiya | **bor** | Öşa funksiyalarni tilga ham oçiş | 1 | S |
| T7. Sana funksiyalari (ДеньГода, НеделяГода, НачалоМинуты, КонецЧаса, vaqt zonalari) | Bor | **bor** (`src/zones.rs`) | Zonalar uçun tizim bazasi (tzdata) | 1 | S |
| T8. Формат töliq (ЧФ, ЧС va boşqalar) | Bor, ЧФ 8.3.11 dan | **bor**, ЧС va ЧФ ham | Format satrini bir marta ajratib keşlaş | 1 | S |
| T9. ЧислоПрописью, ПредставлениеПериода | Köp tilda | **bor** (`src/langs.rs`): rus, özbek, ingliz | Özbek va rus tili qoidasi jadval körinişida, til qöşiş oson | 1 | S |
| T10. СклоненияСтроки, СтрокаСЧислом | 8.3.10 va 8.3.13 dan | yöq | СтрокаСЧислом uçun CLDR qoidasi, sklonenie keyin | 3 | M |
| T11. Doimiy kolleksiyalar (ФиксированныйМассив, Структура, Соответствие) | Serverda keş va parametr uçun | **bor** | Oddiy kolleksiyaga "muzlagan" belgisi, nusxasiz (Rc) | 1 | S |
| T12. ХранилищеЗначения | Har qanday qiymatni bazada saqlaş | qisman (`src/storage.rs`): tabloviy hujjat kirmaydi | Içida oçiq format va zstd siqiş | 1 | M |
| T13. СообщениеПользователю | Xabar maydonga boğlanadi | **bor** | Xabar bosilsa maydonga ötadi va u qizil böladi (F20 bilan) | 1 | S |
| T14. МенеджерВременныхТаблиц | Vaqtinçalik jadval bir neça sörovda yaşaydi | **bor** | Jadvalni bazaning TEMP jadvali sifatida menejer umriga boğlaş, kiçigini xotirada saqlaş | 1 | M |
| T15. СхемаЗапроса, ПостроительЗапроса | Sörovni koddan özgartiriş | **bor** (`src/qschema.rs`): `СхемаЗапроса`, БСП ning 1398 sörovi qayta yozilgandan keyin ham bir xil natija berdi. Kompanovka rejimi yöq | query.rs dagi daraxtni obyekt qilib oçiş, matnni qaytadan yozib beriş | 2 | L |
| T16. Fayl va matn (Файл, НайтиФайлы, ЧтениеТекста, ЗаписьТекста) | Mijoz va server uçun alohida | qisman (`src/files.rs`): ruxsat berilgan papkalar röyxati yöq | Serverda ruxsat berilgan papkalar röyxati, taşqarisi xato | 1 | M |
| T17. ДвоичныеДанные va oqimlar | 8.3.10 da kengaygan | yöq | Oqim bölib öqiş, hammasini xotiraga olmaslik | 2 | M |
| T18. XML, JSON | ЧтениеXML, ЗаписьXML, DOM, XDTO, ЧтениеJSON | **bor**: `ЧтениеXML`, `ЗаписьXML`, `ЧтениеJSON`, `ЗаписьJSON`, `СериализаторXDTO`, DOM, XPath, `ФабрикаXDTO`, XSL (import va include siz) | Tayyor oqimli kutubxona, JSON'ni töğridan Структура ga. Taşqi tomoni 2-qismda | 1 | M |
| T19. ZIP, Base64, hash, şifr | Bor | **bor** (`src/zip.rs`, `src/hash.rs`, `src/raw.rs`): ZIP64 va AES yöq | Tayyor kutubxonalar; eski algoritm (MD5) işlasa ham "xavfli" degan izoh | 2 | M |
| T20. HTTPСоединение va boşqalar | HTTP, FTP, SMTP, 8.3.27 dan WebSocket | **bor** (`src/http_client.rs`, `src/mail.rs`): HTTP va SMTP; FTP, POP3, IMAP, WebSocket yöq | Batafsil 2-qismda, bu yerda boğliqlik uçun | 2 | M |
| T21. ЗначениеВСтрокуВнутр, XMLСтрока, XMLЗначение, КодироватьСтроку | Bor | **bor** | XMLСтрока uçun bitta qiymat yozuvçisi, T18 bilan umumiy | 2 | S |
| T22. НСтр va foydalanuvçi tili | Til foydalanuvçidan olinadi [?] | **bor**: til foydalanuvçidan olinadi | Joriy tilni sessiyadan oliş, tarjima yöq bölsa asosiy til | 1 | S |
| T23. ИнформацияОбОшибке töliq (Причина, ОтчетОбОшибке) | Sabab zanjiri bor | qisman: sabab zanjiri, toifa va kod bor; `ОтчетОбОшибке` yöq | Zanjirni saqlaş, qator va çaqiruvlar röyxati bilan | 1 | S |
| T24. НайтиПоСсылкам, УдалитьОбъекты | Bor | **bor** (`src/uses.rs`), oynasi bilan | Z6 dagi havola indeksi | 1 | M |
| T25. Sessiya va dastur (ПараметрЗапуска, СистемнаяИнформация, ЗавершитьРаботуСистемы, МонопольныйРежим) | Bor | yöq | 1C'niki yetarli | 2 | S |
| T26. Xavfsiz rejim | Taşqi kod çeklanadi | yöq | Boşidan "ruxsat röyxati" bilan: fayl, tarmoq, dastur oçiş alohida ruxsat | 2 | M |
| T27. ЗаписьЖурналаРегистрации | Bor | yöq: faqat daraja nomlari, builtins.rs:22 | Bitta jadval va kunlik bölim, qidiruv indeks bilan. Köriş oynasi 2-qismda | 2 | M |
| T28. Fon işlari (ФоновыеЗадания, ДлительнаяОперация) | Bor, ОжидатьЗавершенияВыполнения 8.3.13 dan | bor: jobs.rs, jobs.rs:183 | Foizni sörab turmasdan kanal orqali beriş | 1 | S |
| T29. ВызватьПаузу | 8.3.25 dan | yöq | 1C'niki yetarli | 3 | S |

## 3. Sörovlar

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| S1. Asosiy til (birlaşma, içki sörov, paket, ИТОГИ, ПЕРИОДАМИ) | Bor | bor: query.rs:48 | 1C'niki yetarli | 1 | S |
| S2. Virtual jadvallar | Qoldiq, aylanma, kesim, hisob registrlari | bor: query.rs:717, :729, :892, :975 | 1C'niki yetarli, oylik jami allaqaçon bor | 1 | S |
| S3. `(А, Б) В (ВЫБРАТЬ...)` | Bir neça maydon bilan | **bor** | EXISTS ga aylantiriş, bazaning özi tezlaştiradi | 1 | S |
| S4. ГРУППИРУЮЩИМ НАБОРАМ | 8.3.16 dan | yöq | PostgreSQL'da özi bor; SQLite'da UNION ALL | 2 | M |
| S5. Vaqtinçalik jadvalga qöşiş, unikal indeks | 8.3.25 dan | yöq: ИНДЕКСИРОВАТЬ bor, query.rs | Indeksni birlaşma maydoniga qarab özimiz qöyiş, yozuvçi unutsa ham tez | 2 | S |
| S6. Yetişmagan funksiyalar (ЦЕЛ, СОКРЛ, СОКРП, trigonometriya, УНИКАЛЬНЫЙИДЕНТИФИКАТОР, РАЗМЕРХРАНИМЫХДАННЫХ) | Bor | yöq: xato beradi, query.rs:1540 | 1C'niki yetarli | 2 | S |
| S7. Birlaşmada jadval qismi, ВЫРАЗИТЬ ning qolgan turlari | Bor | qisman: query.rs:487, :1482, :1648 | 1C'niki yetarli | 2 | M |
| S8. МоментВремени sörov maydoni sifatida | Bor | yöq: faqat parametr | Sana va havola juftligi, taqqoslaş ikkisi bilan | 2 | S |
| S9. Natijani ierarxiya va guruh böyiça aylaniş | Выбрать turlari | qisman: query.rs:1881, :1890 | 1C'niki yetarli | 2 | M |
| S10. Natijani oqim bilan öqiş | Portsiya bilan [?] | qisman: hammasi xotiraga, interp.rs:942 | Выбрать uçun kursor; natija bir million qator bölsa ham xotira ösmaydi | 2 | M |
| S11. Sekin sörovni köriş | Taşqi vosita, texnologik jurnal | yöq | Oynaning özida: sörov vaqti, reja va "indeks yöq" maslahati (trace.rs asosida) [maket] | 2 | M |

## 4. Registrlar, ötkaziş, blokirovka, jami

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| R1. Harakatlarni yoziş va ötkaziş | Bor | bor: write.rs:442 | 1C'niki yetarli | 1 | S |
| R2. Qayta ötkaziş | Eski harakat öçib yangisi yoziladi | qisman: doim öçirib yozadi, write.rs:458 | Eski va yangi harakat farqini topib faqat farqni yoziş: özgarmagan hujjat jamini va blokirovkani tegmaydi | 2 | M |
| R3. Operativ ötkaziş | "Оперативный" rejim, hozirgi vaqt | yöq: doim Неоперативный, write.rs:396 | 1C'niki yetarli | 2 | S |
| R4. Oylik jami | Har oy boşi va joriy jami | qisman: oylik bor, totals.rs:13; joriy jami qatori yöq | "Hozirgi qoldiq" qatorini öşa tranzaksiyada yangilaş: hozirgi qoldiq bir qator öqiladi | 2 | M |
| R5. Jamini ajratiş (splitter) | Bir vaqtda yoziş uçun | yöq | PostgreSQL'da qöşiş UPDATE bilan: avval oddiy holatni ölçaş, faqat navbat körinsa ajratiş | 3 | M |
| R6. Agregatlar | Aylanma registrlariga [?] | yöq | Hisobot tarixiga qarab özi taklif qiladigan yiğma jadval | 3 | L |
| R7. Boşqariladigan blokirovka | Qiymat va oraliq böyiça | tayyor PostgreSQL uçun: qiymat va oraliq; SQLite'da bitta yozuvçi | Ölçov qiymati xeşini tartiblab oliş (advisory lock): har xil tovar bir-birini kutmaydi, bir registr içida özaro qotiş bölmaydi | 1 | M |
| R8. SQLite'da yoziş | Fayl bazada jadval blokirovkasi | bor: bitta yozuvçi, db.rs:132 | WAL bor (db.rs:342), öqiş kutmaydi. Köp odam uçun PostgreSQL | 2 | S |
| R9. Kutiş tugadi xatosi | Kim uşlab turgani jurnalda | qisman: 20 soniya kutadi, interp.rs:82 | Xatoda "Sardor, Buyurtma 125 ni ötkazmoqda" deb aytiş | 2 | S |
| R10. Registr menejeri metodlari (Остатки(), Обороты(), Выбрать()) | Bor | **bor** (`src/write.rs`) | Hammasi içki sörovga aylanadi, alohida yöl yozilmaydi | 1 | S |
| R11. Ma'lumotlar registrini birlaştirib yoziş | 8.3.25 va 8.3.26 dan | yöq | Bazaning UPSERT amali | 2 | S |
| R12. Hisob registri | Subkonto, valyuta, korrespondensiya | qisman: yoziş bor, write.rs:842; tanlangan subkonto va ДвиженияССубконто tartibi çeklangan, query.rs:999 | 1C'niki yetarli | 2 | M |
| R13. Hisoblaş registri | Siqib çiqariş, baza, qayta hisob | qisman: calc.rs:54, :204; ФактическийПериодДействия xossasi va Выбрать yöq | 1C'niki yetarli | 2 | M |
| R14. Ketma-ketlik | Hujjatlar tartibi va çegarasi | qisman: write.rs:600; jadval qismi maydoniga boğlaş yöq | R2 farqi borida çegarani faqat haqiqatan özgarganda orqaga suriş | 3 | S |
| R15. Jamini qayta hisoblaş oynasi | "Управление итогами" [?] | qisman: ПересчитатьИтоги() bor, write.rs:179; oyna yöq | Tekşirib, faqat notöğri registrni körsatiş [maket] | 3 | S |

## 5. Obyekt bilan işlaş va ma'lumot yaxlitligi

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| Z1. Yoziş hodisalari va obunalar | ПередЗаписью, ПриЗаписи va hokazo | bor: write.rs:346, :391; menejer hodisalariga obuna yöq | 1C'niki yetarli | 1 | S |
| Z2. Ikki kişi bitta obyektni oçsa | Birinçisi uşlaydi, ikkinçisi xato oladi | **bor** (`src/clash.rs`): jadval qismi butunlay bir tomondan olinadi | Obyektda versiya raqami, yozişda taqqoslaş. Mos kelmasa ikki özgariş yonma-yon: "Narx: sizda 120, bazada 125". Uzoq blokirovka kerak emas [maket] | 1 | M |
| Z3. Raqam va kod beriş | Prefiks, davr, umumiy numerator | bor: write.rs:495 | 1C'niki yetarli | 1 | S |
| Z4. Töldirişni tekşiriş | ПроверитьЗаполнение | bor: write.rs:317 | 1C'niki yetarli | 1 | S |
| Z5. Öçirişda havola nazorati | Öçirişdan oldin havola qidiriladi | **bor**: `УдалитьОбъекты` va oynasi | Z6 indeksidan tekşiriş, öşa tranzaksiya içida | 1 | M |
| Z6. "Qayerda işlatilgan" | Hamma jadval böylab qidiruv, katta bazada uzoq [?] | **bor**: `НайтиПоСсылкам` va oynasi. Indeks ölçandi va qöyilmadi (yoziş 2,2 baravar sekin) | Havola ustunlariga oddiy indeks (jadvalga yoziş biroz sekinlaşadi, ölçanadi) yoki faqat kerakli turlarga (kim, kimga) jadvali. Avval oddiy indeks | 1 | M |
| Z7. Belgilanganlarni öçiriş oynasi | Röyxat, sabab, birga öçiriş | yöq | Har biri yonida darhol "3 hujjatda işlatilgan", boğliqlar guruhi bilan bitta tugma [maket] | 2 | M |
| Z8. Ma'lumotlar tarixi (versiyalar) | Alohida yoqiladi, versiyalar soliştiriladi, qaytariladi, 8.3.11 dan | yöq | Bitta faqat qöşiladigan jadval, faqat özgargan maydonlar, yoziş tranzaksiyasida: 1C'dagi kabi keyin qayta işlaş şart emas. Formada "kim, qaçon, nima" [maket] | 2 | M |
| Z9. Guruhiy özgartiriş | Alohida işlov (БСП) | yöq | Röyxatda bir neça qator tanlab şu yerda özgartiriş, yozişdan oldin farqi va bekor qiliş (Z8 orqali) [maket] | 2 | M |
| Z10. Almaştiriş va birlaştiriş (dublikatlar) | БСП işlovi [?] | yöq | Z6 indeksi bilan faqat kerakli qatorlar yangilanadi | 3 | M |
| Z11. Almaşinuv rejasi | Özgarişlarni qayd qiliş, xabar | qisman: tur bor, qayd va xabar yöq, meta.rs:6 | Bitta jurnal jadvali va har tugunning öqigan joyi: tugun soni köpaysa yoziş sekinlaşmaydi | 2 | L |
| Z12. Huquqlar va RLS | Rollar, çeklov matni | bor: rights.rs:164, access.rs:66 | "Nega körinmaydi?" degan tuşuntiriş oynasi qöşiş [maket] | 1 | S |
| Z13. Foydalanuvçi, parol, kiriş oynasi | Bor | bor: users.rs:39, studio/login.rs:143 | 1C'niki yetarli. Sozlaş oynasi 2-qismda | 1 | S |

## 6. Buyruqlar, boş oyna, harakatlaniş

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| V1. Bölimlar va funksiyalar paneli | Quyi tizimlardan quriladi, huquq va opsiya yaşiradi | **bor** (maketi `docs/bolimlar.html`) | Quyi tizim bölimlari, tepasida "köp işlatganlarim" özi yiğiladi [maket] | 1 | M |
| V2. Oçiq oynalar (tablar) | Tablar, 8.5 da mahkamlangan tab | tayyor: tablar, studio/src/work/tabs.rs; yonma-yon ikki oyna yöq | Tab va yonma-yon ikki oyna; röyxat öz joyi va filtrini saqlaydi [maket] | 1 | L |
| V3. Boş sahifa | Vidjet formalari, foydalanuvçi sozlaydi | **bor** (`src/home.rs`, `studio/src/work/home.rs`): konfiguratsiya formalari, köp kerakli va oxirgi oçilgan narsalar. Vidjetlar hali yöq | Bugungi vazifalar, oxirgi hujjatlar, tanlangan hisobot raqami; har bölak fonda yuklanadi [maket] | 2 | M |
| V4. Tarix | 200 tagaça, kun böyiça, qidiruv | qisman: oxirgi 20 ta obyekt, Ctrl+E | Bitta jadval, buyruq oynasi (V7) dan ham topiladi [maket] | 2 | S |
| V5. Sevimlilar | Obyekt, röyxat, hisobotga havola, tartib, qidiruv | yöq | Bölim panelining tepasida, filtr bilan birga saqlaş: "Bugungi buyurtmalarim" [maket] | 2 | S |
| V6. Foydalanuvçi sozlamalari ombori | Kalit böyiça saqlaş (ХранилищеОбщихНастроек va boşqalar) | **bor** (`src/settings.rs`): beşta ombor bazada, `_Настройки` jadvalida; hisobot variantlari ham şu yerga köçdi. СКД va tabloviy qiymatli sozlamalar hali yöq | Bazada bitta jadval (kim, kalit, qiymat): boşqa kompyuterda ham öşa köriniş | 1 | M |
| V7. "Hamma funksiyalar" va qidiruv | "Функции для технического специалиста", "Искать везде" | yöq | Ctrl+K: buyruq, obyekt, raqam va sozlama bitta maydonda, huquqqa qarab. Alohida uzun daraxt şart emas [maket] | 2 | M |
| V8. Navigatsion havolalar | e1cib havolalari, Перейти | **bor** (`src/links.rs`): e1cib havolalari oçiladi, Shift+F11, `ОбработкаНавигационнойСсылки` | Havolani oçiş; nusxalangan havola matni bazaning nomini ham bilişi | 1 | S |
| V9. Obyekt içida boğliq ma'lumot | Navigatsiya paneli, 8.5 da harakatlar | yöq | "Harakatlar", "Boğliq hujjatlar", "Tarix" bitta yon panelda, tugma bosilmasdan soni körinadi [maket] | 1 | M |
| V10. Bildirişnomalar markazi | Öngda çiqadi, markazda yiğiladi; 8.3.26 dan serverdan sörovsiz | qisman: ПоказатьОповещениеПользователя bor, form.rs:1263; markaz yöq | Markaz [maket]; server xabari uçun PostgreSQL LISTEN, SQLite'da qisqa sörov | 2 | M |
| V11. Tezkor tugmalar | Ctrl+F4, F9, Shift+F4, Ctrl+D va boşqalar | **bor**: röyxati F1 da, `Shortcut` ham öqiladi | 1C tugmalari özgarmasin, qöşimçasi: F1 bosilsa şu oynadagi tugmalar röyxati | 1 | S |
| V12. Siçqonçaning öng tugmasi (kontekst menyu) | Hamma jadval va maydonda | **bor** (`studio/src/menu.rs`): forma XML dagi va standart buyruqlar, yonida klavişi | Buyruqlar yonida tugmasi yozilgan [maket] | 1 | S |
| V13. Tema va ziçlik | 8.5: yoruğ va qoronği, 8.3 da ixçam | qisman: tema bor, studio/look.rs:13; ziçlik yöq | Uç ziçlik va şrift ölçami, V6 da saqlanadi [maket] | 2 | S |
| V14. Kalkulyator, taqvim | Alohida oyna, tugma bilan | yöq | Raqam maydonining özida `=120*12` hisoblaş; alohida oyna şart emas | 2 | S |
| V15. Xato hisoboti | 8.3.17 dan sozlanadigan yuboriş | qisman: xato matni bor, yiğiş yöq | Bitta tugma: xato, qator, çaqiruvlar, versiya. Ma'lumot qiymatlari yuborilmaydi, avval körsatiladi [maket] | 2 | S |
| V16. Suhbatlar (Обсуждения) | Alohida server | yöq | Obyektga izoh va eslatiş bazaning özida, alohida serversiz [maket] | 3 | L |

## 7. Boşqariladigan formalar: röyxat va jadval

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| F1. Katta röyxatni aylantiriş | Portsiya bilan, taxminan 45-50 qator, şart töğri kelsa | tayyor: kalit böyiça sahifalar, src/feed.rs | Kalit böyiça davom etiş (keyset), ikki tomonga oldindan yuklaş, virtual aylantiriş. OFFSET işlatilmaydi: million qatorda ham oxiri tez | 1 | L |
| F2. Röyxatda qidiruv | Tanlangan ustun yoki hammasi böyiça | **bor** (`src/find.rs`): bazada uç harfli indeks (FTS5, pg_trgm), 20 000 qatordan katta jadvalda özi quriladi | Bazadan: SQLite FTS5 (trigram), PostgreSQL pg_trgm; indeks öşa tranzaksiyada yangilanadi | 1 | M |
| F3. Sarlavhani bosib tartiblaş | Bor | tayyor, studio/src/list.rs | Tartib ustuniga indeks yöq bölsa ogohlantiriş | 1 | S |
| F4. Filtr | Guruhlar, turli taqqoslaş, foydalanuvçi sozlaydi | qisman: «Только: …», olib taşlanadigan belgilar; murakkab guruhlar yöq | Yaçeyka ustida "şu qiymat böyiça", tepada olib taşlanadigan belgilar [maket] | 1 | M |
| F5. Guruhlaş | Bir neça maydon böyiça | yöq | Sarlavhalarni bitta GROUP BY, içini oçilganda yuklaş; guruhda jami ham körinadi [maket] | 2 | M |
| F6. Ierarxik köriniş (daraxt, papka) | Uç xil köriniş | tayyor: papka yöli sarlavhada | Papka yöli tepada, qidirganda daraxt topilgan joygaça oçiladi [maket] | 1 | M |
| F7. Davr tanlaş | Röyxat tepasida | tayyor: davr tugmasi va strelkalar | Hisobotdagi davr tugmasini qayta işlatiş [maket] | 1 | S |
| F8. Şartli bezaş | Qoida bilan rang, şrift, yaşiriş | yöq: formada çizilmaydi, form.rs:1277 | Qoidani sörov ustuni qilib bir marta hisoblaş, qator çizilganda emas | 2 | M |
| F9. Bir neça qatorni tanlaş | Ctrl, Shift, Ctrl+A | tayyor: Ctrl, Shift, Ctrl+A | "Hammasi" tanlansa kalitlar röyxati emas, şart saqlanadi | 1 | M |
| F10. Ustunlarni sozlaş | Kenglik, tartib, yaşiriş, saqlaş | yöq | Sarlavhani sudraş, ortiqça oynasiz, V6 da saqlaş [maket] | 2 | M |
| F11. Röyxatni çop etiş va saqlaş | "Вывести список" | yöq | Şu filtr bilan töğridan XLSX, oqim bilan yoziş | 2 | S |
| F12. Jadval qismini tahrirlaş | Yaçeykada, Enter bilan yuriş | **bor** (`src/paste.rs`): Exceldan qöyiş va nusxalaş, topilmagan katakçalar belgilanadi, Ctrl+Z | Exceldan bir neça ustunni qöyiş (Ctrl+V), Enter yöli sozlanadi [maket] | 1 | M |
| F13. Jadvaldagi daraxt (ДеревоЗначений) | Bor | yöq: noma'lum rekvizit, form.rs:158 | Yassi massiv va daraja ustuni, virtual aylantiriş | 2 | M |
| F14. Jami qatori (podval) | Bor | yöq | Tanlangan yaçeykalar yiğindisi pastda, hisobotdagi kabi (studio/report.rs:342) [maket] | 2 | S |
| F15. Röyxat sörovi va hodisalari (ПриПолученииДанныхНаСервере) | 8.3.10 dan | yöq | Faqat köringan qatorlar uçun çaqiriş | 2 | M |
| F16. Avtomatik yangilaniş | Vaqt bilan | qisman: F5 va özimiz yozganda, form.rs:1267 | Özgariş belgisini (jadval versiyasi) söraş, özgarmagan bölsa qayta öqilmaydi | 2 | S |

## 8. Boşqariladigan formalar: maydon va boşqa elementlar

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| F17. Guruh, sahifa, panel, tugma, belgi, yorliq | Bor | bor: form.rs:77, studio/forms.rs:157 | 1C'niki yetarli | 1 | S |
| F18. Maydon tugmalari (tanlaş, tozalaş, oçiş, sozlaş) | Bor | tayyor, studio/src/fields.rs | Tugma faqat maydon faol bölganda çiqadi, joy tejaladi [maket] | 1 | S |
| F19. Havola tanlaş | Oçiladigan röyxat, tarix, "Hammasini körsat", yangi yaratiş | tayyor: qidiruv, oxirgi tanlanganlar, «Показать все», «Создать» | Oxirgi tanlanganlar tepada, topilmasa "Yangi: Akme" darhol [maket] | 1 | M |
| F20. Majburiy maydon va xato körsatiş | Qizil çiziq, xabar maydonga olib boradi | tayyor: yozuv maydon ostida, kursor xatoga ötadi | Maydon ostida yozuv, birinçi xatoga özi ötadi [maket] | 1 | S |
| F21. Sana maydoni | Taqvim, davr tanlaş | tayyor: taqvim, «сегодня», «25», «+3» | "bugun", "25", "+3" yozsa ham tuşunadi, yonida taqvim [maket] | 1 | S |
| F22. Raqam maydoni | Kalkulyator, format, spin | tayyor: hisob (3*4), format; spin yöq | V14 dagi hisob, minglar ajratiladi | 1 | S |
| F23. Matn terayotganda taklif (Автоподбор) | ДанныеВыбора hodisalari | tayyor: ОбработкаПолученияДанныхВыбора bilan | F2 indeksidan, 150 ms kutib, eski javob taşlanadi | 1 | M |
| F24. Turi tanlanadigan maydon (составной тип) | Avval tur, keyin qiymat | qisman: qiymat saqlanadi, tur tanlaş yöq | Hamma turdan birdan qidiriş, natijada turi yozilgan [maket] | 2 | M |
| F25. Format satri, giperhavola matn | ФорматированнаяСтрока | yöq | Bölaklar röyxati, HTML emas | 2 | S |
| F26. Rang, şrift, rasm, fon | Uslub elementlari | yöq: saqlanadi, çizilmaydi, form.rs:1277 | Qoronği temada ranglarni özi moslaş (studio/sheets.rs:21 da tayyor) | 2 | M |
| F27. Diagramma maydoni | Bor, 8.3.16 da aralaş turi | yöq: hisobotda bor, studio/plot.rs; formada çizilmaydi | Tayyor chart.rs:79 ni ulaş | 2 | S |
| F28. Gant diagrammasi | Bor | yöq | chart.rs Shape qatlami ustida, faqat köringan oraliq çiziladi [maket] | 3 | L |
| F29. Dendrogramma | Tahlil natijasi uçun [?] | yöq | Şu çiziş qatlami; kamdan-kam işlatiladi | 3 | S |
| F30. Rejalaştiruvçi (Планировщик) | 8.3.6 dan, 8.3.17 da içma-iç ölçov | yöq | Xona yoki xodim ustun, vaqt qator, sudraş; ustma-ust tuşsa darhol qizil [maket] | 3 | L |
| F31. Formatlangan hujjat | Matn, rasm, havola, HTML [?] | yöq | Içida oddiy bölak daraxti, çiqişda HTML [maket] | 3 | L |
| F32. HTML maydoni | Brauzer dvigateli | yöq | Içki brauzer qöşmaslik: oddiy HTML'ni özimiz çiziş, qolganini taşqi brauzerda oçiş | 2 | M |
| F33. PDF köriş | 8.3.16 dan ЧтениеPDF [?] | yöq | Tayyor PDF çizuvçi, sahifalar fonda | 2 | M |
| F34. Rasm maydoni | Bor | qisman: faqat bezak rasmi, form.rs:80 | Kiçik nusxani keşlaş | 2 | S |
| F35. Grafik sxema (marşrut xaritasi) | Blok-sxema | **bor**: marşrut xaritasi (`studio/src/flow.rs`, `scheme.rs`); alohida sxema maydoni yöq | P1 bilan bitta komponent [maket] | 2 | M |
| F36. Geografik sxema | Xarita qatlamlari [?] | yöq | Kerak bölganda oçiq xarita plitkasi. Hozir yozilmaydi | 3 | L |
| F37. Taqvim, progress, slayder maydonlari | Bor | yöq: "körsatmaydi" yozuvi, studio/forms.rs:249 | Kiçik egui elementlari | 2 | S |
| F38. Matn hujjati maydoni | Bor | qisman: köp qatorli matn, studio/forms.rs:298 | 1C'niki yetarli | 3 | S |
| F39. Jadval hujjati maydoni | Bor, tahrirlaş bilan | qisman: köriş bor, studio/forms.rs:312; yaçeykada yoziş yöq | 1C'niki yetarli | 2 | M |
| F40. Standart buyruqlar | Записать, Провести, Скопировать... | **bor** (`src/standard.rs`): işlay olmaydigan tugma yaşiriladi | 1C'niki yetarli | 1 | S |
| F41. Dialoglar (savol, ogohlantiriş, qiymat kiritiş) | ПоказатьВопрос, ПоказатьВвод... | tayyor: ПоказатьВводСтроки, ПоказатьВводЧисла, ПоказатьВводДаты, ПоказатьВводЗначения; Асинх yöq | Bitta kiçik kiritiş oynasi hamma tur uçun | 1 | S |
| F42. Bir martalik oçiş, ОткрытьФорму parametrlari | Уникальность, Окно, РежимОткрытия | qisman: form.rs:1245 | 1C'niki yetarli | 2 | S |
| F43. Bloklaş rejimi va formani saqlaş | Özgargan forma söraydi, sozlama saqlanadi | qisman: savol bor, studio/work.rs:450 | Yozilmagan özgarişni kompyuterda qoralama qilib saqlaş: tok öçsa ham yöqolmaydi [maket] | 2 | M |

## 9. Jadval hujjati va çop etiş

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| D1. Maket va sohalar | ПолучитьОбласть, Вывести, Присоединить | bor: sheet.rs:340 | 1C'niki yetarli | 1 | S |
| D2. Qator va ustun guruhlari | Çeksiz daraja, raqam bosib oçiş | qisman: qatorlar bor, studio/sheets.rs:171; ustunlar yöq | 1C'niki yetarli | 2 | S |
| D3. Rasmlar, ştrix-kod, matn içida rasm | Bor | yöq: Рисунки böş röyxat, sheet.rs:326 | Rasmni bir marta saqlaş (xeş böyiça), logotip ming sahifada ham bitta | 1 | M |
| D4. Qattiq ustunlar | ФиксацияСлева | yöq: saqlanadi, işlamaydi, sheet.rs:250 | 1C'niki yetarli | 2 | S |
| D5. Yaçeykalarni tahrirlaş | ТолькоПросмотр, himoya | yöq | Töldiriladigan soha belgilanadi, qolgani yopiq | 2 | M |
| D6. Qidiruv oynada | Ctrl+F | qisman: НайтиТекст tilda bor, sheet.rs:340; oynada yöq | Hamma topilgan joy çetda belgilanadi [maket] | 2 | S |
| D7. Saqlaş formatlari | PDF, XLSX, DOCX, HTML, ODS, MXL va boşqalar | qisman: PDF, HTML, XLSX, TXT, sheet_out.rs:11 | MXL öqiş 2-qism bilan kelişiladi, DOCX faqat söralsa | 2 | M |
| D8. Çop etiş | Printer tanlaş, nusxa, töplam | **bor** (`studio/src/preview.rs`, `src/spool.rs`): printer, nusxa, sahifalar, qoğoz, yönaliş, masştab, PDF. Haqiqiy printerda va Windows'da sinalmagan; ikki tomonlama yöq | Tizim printeriga PDF yuboriş (CUPS, Windows spooler), oxirgi printer har maket uçun esda [maket] | 1 | M |
| D9. Sahifa sozlamasi | Qoğoz, çet, kolontitul, takror sarlavha | tayyor, src/pages.rs | 1C'niki yetarli | 1 | M |
| D10. Çop etiş formalari töplami va foydalanuvçi maketi | БСП: "Печать", öz maketi [?] | yöq | Hujjat yonida köriş, bir neça forma va nusxa bitta oynada [maket] | 2 | M |
| D11. Svodnaya jadval | Сводная таблица [?] | yöq | Hisobotlar oynasi (H1) şu işni qiladi, alohida yozilmaydi | 3 | L |

## 10. Hisobotlar (СКД)

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| H1. Schema, guruh, jadval, diagramma | Bor | bor: dcs.rs:15, dcs_run.rs | 1C'niki yetarli | 1 | S |
| H2. Hisobot oynasi, tez filtr, davr | Bor | bor: studio/report.rs:175 va :307, fonda hisoblaş report.rs:425 | Bizniki 1C'dan qulayroq: filtr özgarsa özi qayta çiqadi | 1 | S |
| H3. Raqamni oçiş (расшифровка) | Menyu yoki hodisa | bor: report.rs:324, drill.rs:204; raqam ortidagi hujjatlar | 1C'niki yetarli | 1 | S |
| H4. Tuzilmani tahrirlaş | Daraxt: guruh, jadval, diagramma | qisman: oddiy guruhlar, report.rs:137; jadval va diagramma tuzilmasi yöq | Natija ustida sudrab özgartiriş: maydonni qatorga yoki ustunga taşlaş [maket] | 2 | L |
| H5. Filtr guruhlari (И, ИЛИ, НЕ) | Bor | qisman: hisoblaşda bor, oynada oddiy şartlar, report.rs:151 | Öqiladigan gap körinişi: "Ombor = Asosiy yoki Filial" [maket] | 2 | M |
| H6. Şartli bezaş oynasi | Bor | qisman: hisoblaşda bor, dcs.rs:34; oynada yöq | Yaçeykani öng tugma: "şundan kattasi qizil" [maket] | 2 | M |
| H7. Foydalanuvçi maydonlari, çiqariş parametrlari | Bor | qisman: hisoblaşda bor, dcs_run.rs:105; oynada yöq | Formulani taklif bilan yoziş va darhol natija [maket] | 3 | M |
| H8. Variantlarni saqlaş va ulaşiş | Ombor, foydalanuvçilar böyiça [?] | qisman: öz variantlari faylda, studio/report.rs:50 | V6 jadvalida, "hammaga" belgisi bilan | 2 | S |
| H9. Hisobotni jadval böyiça yuboriş | БСП "Рассылки отчетов" [?] | yöq: rejalovçi bor, schedule.rs:293 | Rejalovçi, PDF va XLSX tayyor; poçta (T20) kerak. "Raqam çegaradan ötsa yubor" şarti [maket] | 3 | M |
| H10. ГрупповаяОбработка, МестоВПорядке ierarxiyada | Bor | qisman: ierarxiyasiz işlaydi, ierarxiyada xato, dcs_run.rs:1003 va :1019 | 1C'niki yetarli | 3 | S |
| H11. Ikki davrni soliştiriş | Schemada yoziladi | yöq | Davr yonida "ötgan yil bilan" belgisi: schemani özgartirmasdan farq va foiz ustuni [maket] | 2 | M |
| H12. Taşqi hisobot va işlov | ВнешниеОтчеты, .epf va .erf | **bor** (`src/outer.rs`): XML papka va edtconv orqali .epf, .erf | XML papkadan oçiş; ikkilik faylni bevosita öqimaslik, 2-qismdagi import orqali; T26 çeklovi bilan işlatiş | 2 | M |

## 11. Jarayon, fon işlari, qidiruv, kengaytma

| Imkoniyat | 1C'da qanday | Bizda (bor/qisman/yöq, fayl) | Yaxşiroq yeçim | Muhimligi (1-3) | Hajmi (S/M/L) |
|---|---|---|---|---|---|
| P1. Biznes-jarayon: marşrut xaritasi, Старт | Şartli va parallel tarmoq, yiğiliş nuqtasi | **bor** (`src/route.rs`, `tests/route.rs`) | Xaritani holat maşinasi sifatida bajariş, har ötiş bitta tranzaksiya, qayerda turgani xaritada [maket] | 2 | L |
| P2. Vazifalar va adreslaş | Rol, bölim, örinbosar böyiça | qisman: vazifa va adreslaş rekvizitlari öqiladi, meta.rs:532; vazifani rol böyiça taqsimlaş yöq | "Menga" röyxati boş sahifada, bajariş röyxatdan çiqmasdan [maket] | 2 | M |
| P3. Reja böyiça işlar | Регламентные задания | bor: schedule.rs:293 | 1C'niki yetarli. Kuzatiş oynasi 2-qismda | 1 | S |
| P4. Uzoq iş körinişi | Kutiş oynasi, foiz | qisman: hisobot fonda, report.rs:425; Состояние heç narsa qilmaydi, form.rs:1269 | Oyna tösilmaydi: pastda işlar, foiz va töxtatiş [maket] | 1 | M |
| P5. Töliq matnli qidiruv | Indeks reja bilan yangilanadi, #hashtag 8.3.16 dan | yöq | FTS5 yoki tsvector, yoziş bilan birga yangilanadi, natija huquq böyiça kesiladi | 2 | M |
| P6. Almaşinuv oynalari | БСП orqali [?] | yöq | Tugun, oxirgi vaqt, navbatdagi qator soni, xato bitta jadvalda [maket] | 3 | M |
| P7. Kengaytmalar işlaşda | Obyekt qöşiş, &Перед, &После, &ИзменениеИКонтроль | yöq: faqat #Вставка va #Удаление öqiladi, lexer.rs:120 | Yuklaşda birlaştiriş, çaqiruvda emas: iş paytida qöşimça vaqt yöq; asos matn özgarsa ziddiyat aniq körsatiladi | 2 | L |
| P8. Köriş qulayligi (ekran öqigiç) | UI Automation, NVDA; veb-mijozda yöq | qisman: accesskit yoqilgan, studio/Cargo.toml:12; özimiz çizgan jadval qatorlari nomsiz | Jadval qatorlariga nom beriş; Linux va macOS'da ham işlaydi | 2 | M |
| P9. Oyna tillari (uz, ru, en) | Oyna tili tanlanadi | **bor** (`src/tr.txt`): özbek, rus, ingliz; sozlamalardan darrov almaşadi, yetişmagan tarjimani test topadi | Bitta luğat fayli, uçala til; yetişmagan tarjimani test topadi. Özbekça 1C'da bor-yöqligi tekşirilmadi [?] | 1 | M |
| P10. Oyna tezligi | Server çaqiruvlari soni muhim | qisman: hisobot fonda, röyxat va yoziş oyna oqimida, studio/work.rs:329 | Hamma baza işi fonda, oyna 16 ms da çiziladi; röyxat oçilişini testda ölçab turiş | 1 | L |
| P11. Veb-mijoz | Brauzerda deyarli hammasi | yöq | form.rs oynadan mustaqil, şuni saqlaş. Ilova serveri kerak, 2-qism bilan birga | 3 | L |
| P12. Imlo tekşiriş, nutq | 8.5.6 rejada, nutq 8.3.25 | yöq | Tizim luğatidan foydalaniş | 3 | M |

## Iş tartibi

Har bosqiç oldingisiga tayanadi. Qavsda jadvaldagi raqam, "keyin:" esa nima tugagan bölişi kerakligi.

### 0. Boşlaşdan oldin
- [ ] Bitta kiçik oçiq konfiguratsiya tanlab, u nimaga tiqilişini röyxat qiliş (şu röyxat quyidagi tartibni özgartirişi mumkin)
- [ ] README'dagi eskirgan joyni tuzatiş: diagramma hisobot oynasida çiziladi (studio/plot.rs)
- [ ] Ölçov namunasi: 1 million qatorli röyxat, 1000 qatorli hujjat, sikl va satr işi
- [ ] Maketlar: V1 va V2 (boş oyna), F4-F7 (röyxat), F18-F22 (maydonlar), Z2 (ziddiyat), D8 (çop etiş)

### 1. Kiçik konfiguratsiya işlaşi uçun: til
- [x] Satr, matematika, sana, Формат (T5, T6, T7, T8)
- [x] ФиксированныеКоллекции, СообщениеПользователю, xato zanjiri (T11, T13, T23)
- [x] ЧислоПрописью, ПредставлениеПериода (T9)
- [x] НСтр joriy til bilan (T22)
- [x] МенеджерВременныхТаблиц (T14)
- [x] `(А, Б) В (...)` (S3)
- [x] Registr menejeri metodlari (R10)
- [x] ХранилищеЗначения (T12)
- [ ] Fayl, matn, XML, JSON (T16, T18)

### 2. Ma'lumot yöqolmasligi uçun
- [x] Obyekt versiyasi va ziddiyat oynasi (Z2) [maket]
- [x] Havola qidiruvi, indekssiz, va НайтиПоСсылкам (Z6, T24)
- [x] Öçirişda havola nazorati (Z5), keyin: Z6
- [x] Qiymat böyiça blokirovka (R7)

### 3. Röyxatlar
- [ ] Baza işini oyna oqimidan çiqariş (P10)
- [x] Keyset sahifalaş va virtual aylantiriş (F1), keyin: P10
- [x] Bazadan qidiruv indeksi (F2), keyin: F1
- [x] Sarlavha bilan tartib, davr, filtr (F3, F7, F4), keyin: F1 [maket]
- [x] Ierarxiya (F6), keyin: F1 [maket]
- [x] Bir neça qatorni tanlaş (F9), keyin: F1

### 4. Formalar
- [x] Rekvizit xossalari va tanlaş boğlanişlari (M2, M3)
- [x] Taqdimot va tanlov hodisalari (M14)
- [x] Maydon tugmalari, havola tanlaş, taklif (F18, F19, F23, M4), keyin: F2, M3, M14 [maket]
- [x] Sana va raqam maydonlari (F21, F22, V14) [maket]
- [x] Majburiy maydon va xatoga ötiş (F20), keyin: T13 [maket]
- [x] ПоказатьВвод* dialoglari, qolgan standart buyruqlar, asosida kiritiş (F41, F40, M6)
- [x] Jadval qismini tez töldiriş, Exceldan qöyiş (F12) [maket]

### 5. Boş oyna
- [x] Oyna tillari luğati (P9): yangi oynalardan oldin, keyin qayta yozilmasin
- [x] Sozlamalar jadvali (V6)
- [x] Quyi tizimlar, umumiy buyruqlar, bölimlar (M7, M8, V1) [maket]
- [x] Tablar (V2) [maket]
- [x] Havolalarni oçiş, tugmalar, kontekst menyu (V8, V11, V12)
- [ ] Harakatlar va boğliq hujjatlar paneli (V9), keyin: Z6, V2 [maket]
- [ ] Uzoq iş körinişi (P4), keyin: P10 [maket]

### 6. Çop etiş
- [x] Sahifa sozlamasi va kolontitul (D9)
- [ ] Rasmlar (D3)
- [ ] Printerga çop etiş (D8), keyin: D9 [maket]

**Şu yerda kiçik konfiguratsiya işlaşi kerak. Töxtab, haqiqiy odam bilan sinaş.**

### 7. UT qismlari: hisob va tezlik
- [ ] Interpretatorda slot va metod keşi (T4), 0-bosqiç ölçovi bilan
- [ ] Harakat farqini yoziş (R2), joriy qoldiq qatori (R4)
- [ ] ГРУППИРУЮЩИМ НАБОРАМ, vaqtinçalik jadval, funksiyalar, МоментВремени (S4, S5, S6, S7, S8), keyin: T14
- [ ] Natija kursori (S10)
- [x] СхемаЗапроса (T15)
- [ ] Natijani ierarxiya bilan aylaniş, qiymatni satrga (S9, T21)
- [ ] Sekin sörovni köriş oynasi, kim uşlab turgani (S11, R9) [maket]
- [ ] Funksional opsiyalar töliq (M13), Метаданные töliq (M16), nomlar (M5)
- [ ] Перейти, ДобавитьОбработчик, sessiya funksiyalari (T2, T25)
- [ ] Hisob va hisoblaş registrining qolgani (R12, R13), operativ ötkaziş (R3), birlaştirib yoziş (R11)

### 8. UT qismlari: oyna
- [ ] Şartli bezaş, rang va şrift (F8, F26), keyin: F1
- [ ] Röyxatni guruhlaş, ustunlarni sozlaş, jami (F5, F10, F14), keyin: F1, V6 [maket]
- [ ] ПриПолученииДанныхНаСервере va avtomatik yangilaniş (F15, F16), keyin: F1
- [ ] Daraxt jadvali, turi tanlanadigan maydon, format satri (F13, F24, F25)
- [ ] Diagramma, taqvim, progress, rasm maydonlari (F27, F37, F34)
- [ ] Tarix, sevimlilar, Ctrl+K, boş sahifa (V4, V5, V7, V3), keyin: V6, V2 [maket]
- [ ] Bildirişnoma markazi, xato hisoboti, ziçlik (V10, V15, V13) [maket]
- [ ] Jadval hujjati: tahrirlaş, qattiq ustun, qidiruv, ustun guruhi (D5, F39, D4, D6, D2)
- [ ] Qoralama, ОткрытьФорму parametrlari, röyxatni XLSX ga, öz ombori (F43, F42, F11, M11), keyin: V6, F1
- [ ] Hujjat jurnali oynasi, kriteriy (M12, M10), keyin: F1, Z6

### 9. UT qismlari: ma'lumot va hisobot
- [ ] Belgilanganlarni öçiriş (Z7), keyin: Z5, F9 [maket]
- [ ] Ma'lumotlar tarixi (Z8), keyin: Z2 [maket]
- [ ] Guruhiy özgartiriş (Z9), keyin: F9, Z8 [maket]
- [ ] Töliq matnli qidiruv (P5), keyin: F2, V7
- [ ] Variantlar bazada (H8), keyin: V6
- [ ] Filtr guruhlari, bezaş, tuzilma, davr soliştiriş (H5, H6, H4, H11) [maket]
- [ ] Xavfsiz rejim (T26), keyin taşqi hisobot va işlovlar (H12)
- [x] Kengaytmalar (P7)
- [x] Marşrut xaritasi va Старт (P1, F35); vazifalar (P2) qisman [maket]
- [ ] Almaşinuv: qayd va xabar (Z11), keyin: T18
- [ ] Ikkilik ma'lumot, ZIP, HTTP (T17, T19, T20), 2-qism bilan kelişib
- [ ] Jurnalga yoziş (T27), 2-qism bilan kelişib
- [ ] Çop etiş formalari töplami, qolgan formatlar (D10, D7)
- [ ] Ekran öqigiç uçun jadval nomlari (P8)

### 10. Keyinroq, söralsa
- [ ] Gant, rejalaştiruvçi, formatlangan hujjat (F28, F30, F31) [maket]
- [ ] HTML va PDF maydonlari (F32, F33)
- [ ] Ajratiş, splitter, agregat (M9, R5, R6)
- [ ] Hisobotlarni yuboriş (H9), keyin: T20, H8
- [x] Асинх haqiqiy fonda (T3)
- [ ] Veb-mijoz (P11), keyin: ilova serveri
- [ ] Kiçik qoldiqlar (M15, T29, R14, R15, F38, H7, H10)
- [ ] Suhbatlar, dublikatlar, almaşinuv oynasi, sklonenie, imlo (V16, Z10, P6, T10, P12)

### Yozilmasligi kerak deb öylaganlarimiz
Kelişilgandan keyin: geografik sxema (F36), dendrogramma (F29), svodnaya jadval (D11), alohida kalkulyator oynasi (V14 örnini bosadi), "Hamma funksiyalar" daraxti (V7 örnini bosadi).

## Tekşirib bölmagan joylar

- Internetdan sahifa oçiş limiti (soatiga 100 ta, hamma agent uçun umumiy) ikki marta tugadi. Quyidagi sahifalarning havolasi topildi, lekin içi öqilmadi: diagrammy, planirovshchik, formatirovannyy-dokument, geograficheskaya-shema, graficheskaya-shema, centr-opoveshcheniy, sistema-komponovki-dannykh, registr-nakopleniya, registr-rascheta, buhgalterskiy-uchet, podsistemy (hammasi https://v8.1c.ru/platforma/ ostida).
- its.1c.ru, wonderland.v8.1c.ru maqolalari va infostart'ning köp sahifalari oçilmadi. 8.5 ning qaysi versiyasida nima çiqqani faqat e'lon sahifalaridan olindi.
- БСП (standart quyi tizimlar kutubxonasi) platforma emas. Undagi narsalar jadvalda "БСП" deb yozilgan.
- 2-bölimda yöq deb yozilgan funksiyalar nomi böyiça qidirildi. Global kontekstning töliq röyxati bilan bittama-bitta soliştiriş hali qilinmagan.

## Manbalar

Oçib öqilganlar:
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
- https://infostart.ru/public/445857/ (röyxat portsiyalari)
- https://infostart.ru/public/2656846/ (röyxat portsiyalari)
- https://infostart.ru/public/1061227/ (jami jadvallari)
- https://infostart.ru/public/1051660/ (blokirovkalar)
- https://infostart.ru/journal/news/mir-1s/novye-vozmozhnosti-dlya-sozdaniya-predstavleniy-v-dinamicheskikh-spiskakh-platformy-8-3-20_1456036/

Faqat mundarijasi körilganlar:
- https://its.1c.kz/db/v851doc/content/10/1
- https://its.1c.ru/db/pubnewui85/content/210/hdoc
- https://wonderland.v8.1c.ru/
