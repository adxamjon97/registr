# Registr: batafsil qo'llanma

[← README](../../README.uz.md)

1C konfiguratsiyasining XML chiqarmasini va BSL modullarini 1C platformasisiz ishlatadigan yadro (Rust, SQLite yoki PostgreSQL).
Noldan yozilgan: 1C platformasining kodi ko'chirilmagan va dekompilyatsiya qilinmagan.

## Buyruqlar

    cargo test --release
    registr parse <papka>                                 # hamma .bsl ni o'qib, xatolarni ko'rsatadi
    registr meta  <konfiguratsiya>
    registr call  <konfiguratsiya> <baza.db> <Modul.Metod>  # eksport metodni bajaradi
    registr query <konfiguratsiya> <baza.db> "ВЫБРАТЬ ..."
    registr jobs  <konfiguratsiya> <baza.db>          # reglament vazifalari rejalashtiruvchisi, Ctrl+C bilan to'xtaydi
    registr forms <konfiguratsiya> <baza.db>              # hamma formani oynasiz ochib, xatolarni ko'rsatadi
    registr reports <konfiguratsiya> <baza.db>            # hamma hisobotning hamma variantini tuzib, xatolarni ko'rsatadi
    cd studio && cargo run --release                      # oyna: bazalar ro'yxati, konfigurator, foydalanuvchi ishi

Konfiguratsiya: XML papka, EDT loyihasi yoki .cf fayli. Oxirgi ikkitasini `edtconv` dasturi XML'ga o'giradi: u dastur
yonida, PATH'da, `~/.local/bin` da yoki `REGISTR_EDTCONV` da ko'rsatilgan bo'lsin. EDT loyihasi keshga bir marta o'giriladi,
keyin faqat o'zgargan modullar ko'chiriladi, tahrirlar loyihaning o'ziga yoziladi. .cf yonida `<nom>-xml` papkasi ochiladi,
faylning o'zi o'zgarmaydi. .cf bilan ishlash testi: `REGISTR_EDTCONV=<fayl> cargo test --test source -- --ignored`.

Baza o'rnida `postgres://foydalanuvchi@server/baza` manzili berilsa, PostgreSQL ishlaydi. Buning uchun
`cargo build --release --features postgres` kerak. Bu bog'lanish hozircha shifrlanmaydi (TLS yo'q): faqat shu
kompyuter yoki ishonchli ichki tarmoq uchun. Testlarni PostgreSQL'da yurgizish (sinov bazasida, har test o'z sxemasini ochadi):

    REGISTR_PG=postgres://postgres@localhost/sinov cargo test --release --features postgres

`REGISTR_SQL=1` so'rovdan hosil bo'lgan SQL ni ko'rsatadi.

## Fayllar

| Fayl | Vazifasi |
| --- | --- |
| `src/lexer.rs`, `src/parser.rs` | BSL matni, rus va ingliz kalit so'zlari, `#Если` |
| `src/meta.rs` | XML chiqarmadan metama'lumot |
| `src/interp.rs`, `src/builtins.rs`, `src/objects.rs`, `src/value.rs` | kodni bajarish, obyektlar |
| `src/write.rs` | menejerlar, yozish va o'tkazish, hodisalar va obunalar, registr to'plamlari, konstantalar, seans parametrlari |
| `src/query.rs` | so'rov tili va virtual jadvallar, SQL ga o'girish |
| `src/totals.rs` | Jamg'arma va buxgalteriya registrlarining oylik jamlari: yozishda yangilanadi, virtual jadvallar butun oylarni shundan oladi |
| `src/columns.rs` | Jamg'arma registrlarining xotiradagi ustunli nusxasi: katta hisobotlar shundan o'qiydi |
| `src/report.rs` | Hisobot oynasining modeli: tanlov, davr, faylga yozish, orqa fonda tuzish. Interfeys kutubxonasiga bog'liq emas |
| `src/table.rs` | ТаблицаЗначений, ЗаполнитьЗначенияСвойств |
| `src/tree.rs` | ДеревоЗначений, so'rov natijasini daraxtga chiqarish |
| `src/locks.rs` | БлокировкаДанных |
| `src/exchange.rs` | Planlar obmeni: o'zgarishlarni ro'yxatga olish (`<jadval>_Изменения`), ВыбратьИзменения, ЗаписьСообщенияОбмена va ЧтениеСообщенияОбмена |
| `src/xml.rs` | ЗаписьXML, ЧтениеXML; ЗаписатьXML va ПрочитатьXML — obyekt, yozuvlar to'plami, konstanta, УдалениеОбъекта, oddiy qiymatlar va to'plamlar |
| `src/jobs.rs` | ФоновыеЗадания va ВременноеХранилище: har vazifa o'z oqimida, o'z seansi va ulanishi bilan; qiymatlar nusxa bo'lib o'tadi |
| `src/schedule.rs` | РегламентныеЗадания, jadval (`ТребуетсяВыполнение`) va rejalashtiruvchi |
| `src/users.rs`, `src/rights.rs`, `src/access.rs` | foydalanuvchilar va kirish; rollar, huquqlar, cheklov shablonlari; so'rovlarga qator cheklovini qo'yish |
| `src/regex.rs`, `src/zones.rs`, `src/uses.rs` | Regulyar ifodalar, vaqt zonalari, havolalarni topish va o'chirish nazorati |
| `src/clash.rs`, `src/holds.rs` | Ikki kishining o'zgarishlarini birlashtirish, obyektni ushlab turish |
| `studio/src/order.rs` | Oynalar: ikki o'zgarish, «Где используется», «Удаление помеченных» |
| `src/sessions.rs` | Bazada hozir kim ishlayotgani, seansni tugatish, oxirgi kirish vaqti |
| `src/login.rs` | Kirish oynasining holati: ism, parol, tanlash uchun ismlar, xato matni. Interfeys kutubxonasiga bog'liq emas, hamma oyna shuni chizadi |
| `src/calc.rs` | hisob registrining перерасчёты, bazasi va grafigi |
| `src/pdf.rs` | Tabloviy hujjatni PDF ga yozish: brauzersiz va qo'shimcha kutubxonasiz |
| `src/pages.rs` | Qator va ustunlar o'rni, A4 sahifalarga bo'lish (qatorlar va ustunlar bo'yicha): oyna, chop etish va PDF uchun bitta |
| `src/picture.rs`, `src/zlib.rs` | Rasmlar: PNG va JPEG fayllari, PNG piksellari oyna uchun; zlib (deflate va inflate) PDF va PNG uchun, kutubxonasiz |
| `src/face.rs` | Inter shrifti: matn kengligi, qatorga bo'lish, faylga shriftning kerakli qismini olish |
| `src/chart.rs` | Diagramma: ma'lumoti, tanlangan ko'rinishi va oddiy shakllardagi chizmasi. Interfeys kutubxonasiga bog'liq emas: oyna, chop etish, PDF va HTML (SVG) bitta chizmadan foydalanadi |
| `src/db.rs` | baza bilan ishlash, tranzaksiya, SQLite, jadvallar |
| `src/pg.rs` | PostgreSQL: SQL ni uning tiliga o'girish |
| `src/debug.rs` | Otladka: dastur `REGISTR_DEBUG=port:kalit` bilan ishga tushsa, studiyaga ulanadi. To'xtash nuqtasi, qadamlar, o'zgaruvchilar, ifoda hisoblash |
| `src/ui.rs` | Hamma oynalar uchun umumiy qism: bo'limlar, ro'yxatlar, forma holati. Hech qaysi interfeys kutubxonasiga bog'liq emas |
| `src/storage.rs` | ХранилищеЗначения: istalgan qiymat baza maydonida, format ochiq |
| `src/raster.rs` | Jadvalni PNG rasm qilish: PDF chizmasini piksellarga aylantiradi, kutubxonasiz |
| `src/port.rs` | `ПоследовательныйПорт`: COM-port yoki tarmoqdagi qurilma (`COM3`, `/dev/ttyUSB0`, `192.168.1.50:9100`), Windows va Linux'da bir xil BSL kodi |
| `src/files.rs` | Файл, НайтиФайлы, ЧтениеТекста, ЗаписьТекста, kodirovkalar |
| `src/sections.rs` | Подсистемы va ularning командный интерфейс, oynaning bo'limlari |
| `src/form.rs` | 1C boshqariladigan formalari: `Form.xml`, forma moduli, hodisalar, buyruqlar, dinamik ro'yxatlar, savol va ogohlantirishlar. Interfeys kutubxonasiga bog'liq emas |
| `src/metadata.rs` | `Метаданные` va turlarning inglizcha nomlari |
| `ui-iced/` | Linux oynasi (iced): `cd ui-iced && cargo run --release -- ../tests/cfg baza.db` |
| `ui-win32/` | Windows oynasi (tizimning o'z elementlari, `windows-sys`): `cd ui-win32 && cargo build --release --target x86_64-pc-windows-gnu`, keyin `registr-win32 <konfiguratsiya> <baza>` |
| `src/change.rs` | Konfiguratsiya XML ini o'zgartirish: maydon, tur, xossa, yangi obyekt, nusxa, nomini o'zgartirish, o'chirish, noldan yangi konfiguratsiya. Faylda faqat o'zgargan qator almashadi |
| `src/names.rs` | Maydon, jadval yoki ro'yxat qiymati nomi o'zgarganda eski nom ishlatilgan joylarni topish va almashtirish: formalar, huquqlar, modullar, so'rovlar. O'zgaruvchi turini metama'lumotdan hisoblaydi |
| `src/shape.rs` | Konfiguratsiya o'zgarganda bazani moslash: nom va tur o'zgarsa ma'lumot saqlanadi, oldin nusxa olinadi |
| `src/source.rs` | XML, EDT va .cf: `edtconv` ni ishga tushirish, kesh, modullarning loyihadagi o'rni |
| `studio/` | Asosiy oyna (egui): `launch.rs` bazalar ro'yxati, `login.rs` kirish, `app.rs` va `view.rs` konfigurator (daraxt, modullar, xatolar, qidiruv, git, F5 bilan otladka), `work.rs` foydalanuvchi oynasi, `access.rs` foydalanuvchilar va seanslar, `forms.rs` konfiguratsiyaning o'z formalarini chizish, `report.rs` hisobot oynasi, `sheets.rs` tabloviy hujjat, `preview.rs` chop etish ko'rinishi |
| `docs/launcher.html`, `docs/minimal.html`, `docs/hisobot.html` | Tasdiqlangan maketlar: ishga tushirish oynasi, hisobot oynasi, konfigurator va foydalanuvchi oynasi |
| `docs/diagramma.html` | Hisobot oynasidagi diagramma maketi, tasdiqlangan |
| `docs/obyekt.html` | Konfiguratorda obyekt yaratish va o'zgartirish oynasining maketi, tasdiqlash kutilmoqda |
| `docs/muharrir.html` | Registr Studio (konfigurator) maketi |
| `tests/` | kichik konfiguratsiya va testlar |

## Obyekt turlari

Har bir satr `tests/kinds.rs` va `tests/posting.rs` testlarida tekshirilgan. Haqiqiy 1C bilan solishtirilmagan.

| Tur | Ishlaydi | Hali yo'q |
| --- | --- | --- |
| Константа | Получить, Установить, менеджер значения, so'rovda | |
| Справочник | guruhlar, kod va prefiks, oldindan berilgan elementlar, to'ldirish, nusxalash, belgilash, o'chirish, В ИЕРАРХИИ | havolalar yaxlitligi nazorati |
| Документ | raqam davrlari, umumiy numerator, o'tkazish, bekor qilish | operativ o'tkazish |
| Перечисление | qiymatlar, tartib, so'rovda | |
| План видов характеристик | qiymat turi, tarkibiy maydon (`Характеристика.X`) | |
| План обмена | tugunlar, ЭтотУзел, tarkib bo'yicha o'zgarishlarni avtomatik ro'yxatga olish, ЗарегистрироватьИзменения, ВыбратьИзменения, УдалитьРегистрациюИзменений, `.Изменения` jadvali so'rovda, ЗаписьСообщенияОбмена, ЧтениеСообщенияОбмена, ОбменДанными (Загрузка, Отправитель, Получатели) | РИБ (ГлавныйУзел, konfiguratsiya almashish) |
| Регистр накопления | qoldiq va aylanma jadvallari, oylik jamlar | |
| Регистр сведений | davriylik, менеджер записи, набор записей va Отбор, СрезПоследних, СрезПервых | |
| План счетов | вид, забалансовый, порядок, ВидыСубконто, hisob va subkonto belgilari, oldindan berilgan hisoblar | |
| Регистр бухгалтерии | korrespondensiyali va korrespondensiyasiz; СубконтоДт/Кт; Остатки, Обороты, ОстаткиИОбороты, ОборотыДтКт, ДвиженияССубконто; ОстаткиИОбороты davriyligi (Авто, Регистратор, Запись ham) va to'ldirish usuli; oylik jamlar | belgilangan subkonto bo'yicha hisobni cheklash |
| План видов расчета | вытесняющие, базовые, ведущие turlari | |
| Регистр расчета | haqiqiy amal davri (вытеснение, сторно), ДанныеГрафика, База va uning разрезы, перерасчёты (avtomatik to'ldirish, to'plam moduli), ПолучитьБазу, ПолучитьДанныеГрафика, ПолучитьДополнение, Записать ning to'rt parametri | Выбрать, yozuvning ФактическийПериодДействия xossasi, перерасчётda umumiy rekvizitlar |
| Последовательность | hujjat o'tkazilganda to'ldirish, chegara, Проверить, Восстановить, Границы jadvali | jadval qismidagi rekvizitga bog'lash |
| Журнал документов | so'rovda, ustunlari bilan | |
| Задача, Бизнес-процесс | yaratish, yozish, bajarish hodisalari | marshrut kartasi, Старт |
| Отчет, Обработка | rekvizitlar, jadval qismlari, modullar, o'z formasi, maketlar, СКД | |
| Общий реквизит, определяемый тип, нумератор | hammasida | ma'lumot ajratish |
| Подписка на событие | obyekt hodisalari | menejer hodisalari |
| Параметр сеанса | seans moduli bilan | |
| Функциональная опция | konstantadagisi | registr va rekvizitdagisi |

## Formalar

Obyekt yoki ro'yxat uchun konfiguratsiyada forma bo'lsa, o'sha ochiladi. Bo'lmasa yoki xato bersa, metama'lumotdan
yasalgan umumiy forma ochiladi va xato tepada yoziladi. Testlar: `tests/forms.rs`, `tests/forms/`.

Ishlaydi: guruhlar, sahifalar, maydonlar, bayroqcha va tugmalar, jadval qismlari, dinamik ro'yxat (so'rov, otbor, tartib,
birinchi 1000 qator), `ПриСозданииНаСервере`, `ПриОткрытии`, `ПриИзменении`, yozish hodisalari, forma buyruqlari,
`ОткрытьФорму`, `ПоказатьВопрос`, `ПоказатьПредупреждение`, `ОписаниеОповещения`, elementlarni moduldan o'zgartirish.

Hali yo'q: diagramma, HTML va rasm maydonlari (o'rnida izoh chiqadi), daraxt, jadval qismining
qo'shimcha ustunlari, tanlash parametrlarining bog'lanishi, shartli bezak, СКД sozlamalari.

1C'dan farqi: ko'rinish Registr uslubida chiziladi, 1C'dagidek emas; tartibi ko'rsatilmagan ro'yxatda yangi hujjatlar tepada turadi.
Taxmin: `Group` yozilmagan oddiy guruh gorizontal deb olinadi.

## Табличный документ va maketlar

`src/sheet.rs` o'qiydi va hisoblaydi, `src/sheet_out.rs` faylga yozadi, `studio/src/sheets.rs` chizadi. Ishlaydi: `ПолучитьМакет`, `ПолучитьОбщийМакет`
(jadval, matn, HTML), `ПолучитьОбласть` (nom, `Строка|Колонка`, `R1C1`), `Параметры`, `Вывести`, `Присоединить`, `Область` va uning ko'rinishi, birlashtirish,
расшифровка, `ФиксацияСверху`, `ФиксацияСлева`, belgilangan sohalar, `Показать`, `Напечатать` (brauzer orqali), `Записать` (PDF, XLSX, HTML, TXT).

Rasmlar: maketdagi rasmlar (`<drawing>` Picture), `Рисунки.Добавить`, `Новый Картинка(fayl yoki ДвоичныеДанные)`, `БиблиотекаКартинок.Имя`
(`CommonPictures/Имя/Ext/Picture/*.png`), `Расположить(Область)`, `Лево/Верх/Ширина/Высота` (pikselda), `РазмерКартинки`. Rasm katakchalarga
bog'lanadi va ular bilan sahifaga o'tadi; oynada, HTML da (`data:`), PDF da (shaffoflik bilan) va XLSX da (drawing) chiziladi. PNG o'z kodimiz bilan
o'qiladi, JPEG faylligicha PDF/HTML/XLSX ga kiradi, oynada o'rnida ramka va nomi. Taxmin: maketdagi rasm siljishlari (`beginRowOffset` va h.k.) — punktning o'ndan biri.

Qator guruhlari: `НачатьГруппуСтрок`/`ЗакончитьГруппуСтрок` (`Открыта` = Ложь — yig'ilgan), `НачатьАвтогруппировкуСтрок` va `Вывести(Область, Уровень)`,
`ПоказатьУровеньГруппировокСтрок`; guruh sarlavhasi — guruhdan oldingi qator, oynada «›» bilan yig'iladi. Yig'ilgan qatorlar HTML va XLSX da yashirin, XLSX da guruhlar — outline.

Sahifalar: ko'rinishdagidek bo'linadi, jadval boshi har sahifada takrorlanadi, `ОриентацияСтраницы` hisobga olinadi. Sahifadan sal keng jadval sahifaga
sig'diriladi (`АвтоМасштаб` ham shu), ikki baravardan keng jadval yoki `ВывестиВертикальныйРазделительСтраниц` — butun ustunlardan iborat bo'laklarga
bo'linadi, `ФиксацияСлева` ustunlari har bo'lakda takrorlanadi; sahifalar avval pastga, keyin o'ngga. Hoshiyadan tashqariga PDF da hech narsa chiqmaydi.
Shrift (Inter, SIL OFL, `studio/fonts/Inter-LICENSE.txt`) fayl ichida, shuning uchun matnni belgilash, nusxalash va qidirish mumkin. Qog'oz doim oq.
PDF da hali yo'q: nuqtali va qo'sh chiziqlar, Inter shriftida yo'q belgilar (o'rnida katakcha), hujjatdagi hoshiyalar va `МасштабПечати`.

Hali yo'q: MXL (ochiq tavsifi yo'q) va XLS ga yozish, ustun guruhlari, rasmdan boshqa chizmalar (matn, chiziq, to'rtburchak), chересстрочный (interlaced) PNG, JPEG oynada.

So'rovda tabloviy qism maydon bo'lib keladi: `П.Товары.(Товар, Количество)`. Cheklar va bosma shakllar shundan foydalanadi.

Qorong'i oynada hujjat ham qoramtir chiziladi, «quyosh» tugmasi uni qog'ozdagidek ko'rsatadi. Chop etish va fayllar doim o'z ranglarida.

## СКД

`src/dcs.rs` sxema va sozlamalarni o'qiydi, `src/dcs_run.rs` hisobotni tuzadi. Ishlaydi: so'rov, obyekt va birlashma to'plamlari, ularning bog'lanishi,
`{…}` kengaytmalari, parametrlar va davrlar, hisoblanadigan maydonlar, jamlar (`ВычислитьВыражение`, ulushlar, qoldiq rollari bilan), guruhlash, ierarxiya,
kesma jadvallar, otbor, tartib, shartli bezash, `КомпоновщикНастроек`, `КомпоновщикМакета`, `ПроцессорКомпоновки`, qiymatlar jadvaliga chiqarish.
So'rov tilida: `ДОБАВИТЬКДАТЕ`, `РАЗНОСТЬДАТ`, `ТИПЗНАЧЕНИЯ`, `ОстаткиИОбороты` davriyligi, qavssiz ichma-ich ulanishlar.

Hisobot oynasi (`studio/src/report.rs`): o'z formasi yo'q hisobot ochilishi bilan oxirgi tanlov bo'yicha o'zi tuziladi. Авто yoqilgan bo'lsa har o'zgarishda
qayta tuziladi, aks holda «Сформировать» (F5) kutiladi. Davr Alt+← va Alt+→ bilan suriladi. Tanlov va o'z variantlar bazalar ro'yxati yonidagi `reports/`
papkasida turadi. Tuzish orqa fonda, alohida ulanishda ketadi, yangi tanlov eskisini to'xtatadi. Belgilangan kataklar yig'indisi pastda, Ctrl+P qog'oz ko'rinishi.

Ifodalar tilida: `КлассификацияABC`, `МестоВПорядке`, `ГрупповаяОбработка`, `ТаблицаЗначений`, `Свернуть`, `ПолучитьЧасть`, `Упорядочить`, `СоединитьСтроки`,
`ВычислитьВыражениеСГруппировкойМассив` va `…ТаблицаЗначений`, `Каждый`, `Любой`, dispersiya, korrelyatsiya va regressiya, `ПОДОБНО`. `МоментВремени` parametr bo'la oladi.
Foydalanuvchi maydonlari (`ПользовательскиеПоля`) tanlangan maydonlarda, guruhlashda, otborda va shartli bezashda ishlaydi.

Hisobotdagi diagramma (`studio/src/chart.rs`, chizmasi `src/chart.rs`): yuqoridagi uchta tugma diagramma va jadvalni, faqat diagrammani yoki faqat jadvalni ko'rsatadi.
Sxemasida diagrammasi bor variant diagramma va jadval bo'lib ochiladi. Oddiy guruhlangan variant jadval bo'lib ochiladi, diagrammasi tugma bilan chiqadi.
Turi ma'lumotga qarab tanlanadi (vaqt bo'yicha ustun yoki chiziq, qismlar uchun yotiq ustun), uni ustun, yotiq ustun, chiziq, soha yoki doiraga, jamlangan yoki 100 % ga
almashtirish mumkin. Qator 8 tadan ko'p bo'lsa, eng katta 7 tasi va «Прочие» qoladi. Izohdagi nomni bosish qatorni yashiradi. Bosish jadvaldagi kataklarni belgilaydi
(Ctrl qo'shadi) va aksincha, ikki marta bosish yoki Enter shu son ortidagi hujjatlarni ochadi, klaviaturada strelkalar yuradi, Esc bekor qiladi.
Tanlov har variant uchun saqlanadi, chop etish, PDF va HTML ham shu ko'rinishda chiqadi, yashirilgan qatorlar «Скрыто: …» deb yoziladi.

Hali yo'q: diagrammani XLSX da chizish; satr va ustunli kesma jadvaldan diagramma (sxemada o'zi bo'lmasa); radar, o'lchagich, voronka va birja diagrammalari (o'rnida ustunli chiqadi); `МестоВПорядке` va
`ГрупповаяОбработка` da ierarxiya ifodalari; so'rovda `МоментВремени`; kesma jadval tuzilishini oynada o'zgartirish.
Taxminlar (haqiqiy 1C bilan solishtirish kerak): bog'lanmagan to'plamlarning qatorlari ketma-ket qo'yiladi va faqat o'z maydonlari bo'yicha guruhlanadi;
`КлассификацияABC` da element ulushi qaysi sinf ichida boshlansa, o'sha sinfga kiradi; resurs bo'yicha tanlov maydoni guruhning jamiga qarab hisoblanadi;
XML dagi tanlov maydoni va `ТипДиаграммы` nomlari xotiradan yozilgan.

## So'rov tili

`ИТОГИ … ПО Поле [ТОЛЬКО] ИЕРАРХИЯ`, `ПЕРИОДАМИ(МЕСЯЦ, &Нач, &Кон)`, guruh nomi (`КАК`). `Выбрать()`: `ПоГруппировкам`, `ПоГруппировкамСИерархией`, ikkinchi parametr
guruh nomi, uchinchisi «Все». `УПОРЯДОЧИТЬ ПО … ИЕРАРХИЯ`: ota element bolalaridan oldin turadi. `ПОДОБНО` da `[абв]`, `[а-я]`, `[^0-9]` va `СПЕЦСИМВОЛ`.
`ДЛЯ ИЗМЕНЕНИЯ` va `АВТОУПОРЯДОЧИВАНИЕ` qabul qilinadi, lekin ta'siri yo'q. Testlar: `tests/queries.rs`.

Hali yo'q: bir nechta guruh nomi bilan `Выбрать()`, ierarxik guruh uchun «Все», ИТОГИ da qoldiq maydonlarini alohida hisoblash (hozir oddiy yig'indi).

## Выполнить, daraxt va blokirovkalar

`Выполнить` va `Вычислить` chaqirgan metodning lokal o'zgaruvchilari bilan ishlaydi. Matnning o'zida paydo bo'lgan o'zgaruvchi matn tugagach yo'qoladi.
Xato joyi `{Модуль(12), Выполнить(2)}` ko'rinishida: moduldagi qator va matn ichidagi qator. Otladkada matn bitta qadam hisoblanadi.

`ДеревоЗначений`: qatorlar, ustunlar, `Уровень`, `Родитель`, ichki qatorlar bilan qidirish, jamlash va saralash, `Скопировать`,
`РезультатЗапроса.Выгрузить(ОбходРезультатаЗапроса.ПоГруппировкам)`. Hali yo'q: ayrim qatorlarnigina nusxalash, `Владелец()`, formadagi daraxt.

`БлокировкаДанных` faqat tranzaksiya ichida ishlaydi. SQLite'da yozuvchi tranzaksiya bitta, ikkinchi dastur tranzaksiya boshida kutadi. PostgreSQL'da registr
butunligicha blokirovka qilinadi (o'lchov qiymatlari uni toraytirmaydi: aks holda ikki hujjat yozish paytida bir-birini kutib qoladi), ma'lumotnoma va hujjatlar
havola bo'yicha. Kutish vaqti 20 soniya, `REGISTR_LOCK_WAIT=<soniya>` uni o'zgartiradi, keyin «Конфликт блокировок при выполнении транзакции…» xatosi chiqadi.

Menejerlarning `Выбрать` metodi: ma'lumotnomada (Родитель, Владелец, Отбор, Порядок), hujjatda (ДатаНачала, ДатаОкончания, Отбор, Порядок).
`ПолучитьСсылку`, `УстановитьСсылкуНового`, `Новый УникальныйИдентификатор` bor. Hali yo'q: `ВыбратьИерархически`, registr menejerining `Выбрать` metodi.

## Fon va reglament vazifalari

`ФоновыеЗадания.Выполнить` metodni alohida oqimda, o'z ulanishi va seans parametrlari bilan, uni boshlagan foydalanuvchi huquqida bajaradi. Parametrlar va
vaqtinchalik xotiradagi qiymatlar nusxa bo'lib o'tadi; obyekt, forma va so'rov xato beradi. Bir metod bir kalit bilan ikki marta parallel ishlamaydi.
`Отменить` keyingi qatorda to'xtatadi, ketayotgan so'rovni ham uzadi. `:memory:` bazada fon vazifasi xato beradi. Vazifalar faqat shu dastur ichida ko'rinadi.

Reglament vazifalarini faqat `registr jobs <konfiguratsiya> <baza>` ishga tushiradi, oyna hech qachon. Har bazada bitta rejalashtiruvchi. Har ishga tushish va xato
`_ЗапускиЗаданий` jadvaliga yoziladi (har vazifaning oxirgi 100 tasi), xato boshqalarini to'xtatmaydi. `ИмяПользователя` berilgan vazifa o'sha foydalanuvchi huquqida
ishlaydi. Foydalanuvchili bazada rejalashtiruvchi va `РегламентныеЗадания` uchun `Администрирование` huquqi kerak. Formalarda `ПодключитьОбработчикОжидания` ishlaydi.

Hali yo'q: formadan tashqaridagi `ПодключитьОбработчикОжидания`, `Новый СообщениеПользователю`, fon vazifasida to'xtash nuqtalari.
Taxminlar: yo'q adresdan `Неопределено` qaytadi; `ДетальныеРасписанияДня` bo'lsa faqat ularning vaqti olinadi; bugun o'tkazib yuborilgan vazifa kechroq ishlaydi.

## Satr, vaqt va ma'lumot himoyasi

Regulyar ifodalar (`src/regex.rs`): `СтрНайтиПоРегулярномуВыражению`, `СтрНайтиВсеПоРегулярномуВыражению`, `СтрЗаменитьПоРегулярномуВыражению`, `СтрПодобнаПоРегулярномуВыражению`. Taxminlar: `ПолучитьГруппы()` butun topilmani qo'shmaydi, `СтрПодобна…` satrning bir qismi mos kelsa ham `Истина` qaytaradi (butun satr uchun `^…$`).
Vaqt zonalari (`src/zones.rs`): `УниверсальноеВремя`, `МестноеВремя`, `СмещениеСтандартногоВремени`, `ЧасовойПоясСеанса` va boshqalar; nom `Asia/Tashkent` yoki `GMT+5`. Linux va macOS'da tizim bazasi, Windows'da dastur ichidagisi ishlatiladi.
`Формат`: `ЧФ` (son matn ichida: `ЧФ=Ч%`), `ЧВН` (oldidagi nollar), chorak va `tt`. Notanish kalit natijani o'zgartirmaydi.

Har bir obyekt jadvalida qator versiyasi (`ВерсияДанных`) va oxirgi o'zgartirgan odam bor. Obyekt ochilgandan keyin uni boshqa odam o'zgartirsa, modulda xato chiqadi, `Прочитать()` dan keyin yozsa bo'ladi. Oynada xato o'rniga ikki o'zgarish solishtiriladi (`src/clash.rs`): faqat bir kishi o'zgartirgan maydon o'zi olinadi, ikkalasi o'zgartirganini odam tanlaydi. Jadval qismi butunlay bir tomondan olinadi, qatorma-qator birlashtirilmaydi.

`Заблокировать()`, `Разблокировать()`, `ЗаблокироватьДанныеДляРедактирования`, `РазблокироватьДанныеДляРедактирования` ishlaydi (`src/holds.rs`): ushlab turilgan obyektni boshqa seans yoza va o'chira olmaydi, xatoda kim ushlagani aytiladi. Ushlash seans bilan birga tugaydi: dastur birdan o'chsa, 90 soniyadan keyin bo'shaydi. Farqlar: formalar obyektni o'zi ushlamaydi (o'rniga solishtirish oynasi bor); kalit faqat havola bo'la oladi, registr yozuvi emas; oynasiz ishlayotgan dastur tranzaksiya ichida birinchi marta ushlasa, ushlash faqat shu dasturda hisobga olinadi.
Havolalar (`src/uses.rs`): `НайтиПоСсылкам`, `НайтиПомеченныеНаУдаление`, `УдалитьОбъекты`. Oxirgisi boshqa joyda ishlatilayotgan obyektni o'chirmaydi va joylarini jadvalga yozadi. `Объект.Удалить()` tekshirmasdan o'chiradi, 1C'dagi kabi. Mustaqil registr yozuvi uchun `Данные` ustunida o'lchovlar strukturasi turadi. Qidiruv hozircha indekssiz, katta bazada sekin bo'lishi mumkin. Qidiruv har jadvalni bir marta o'qiydi. Har bir havola ustuniga indeks o'lchab ko'rildi: 1 million qatorli jadval 126 dan 232 MB ga, yozish 18 dan 41 soniyaga oshdi, qidiruv esa indekssiz ham 0,15 soniya, shuning uchun indeks qo'yilmadi.

Parol: bir ismga ketma-ket 5 marta xato terilsa, keyingi urinish 5, 10, 20, 40, so'ng 60 soniya kutadi. To'g'ri parol ham kutadi. 15 daqiqa jim tursa yoki administrator foydalanuvchini qayta saqlasa, hisob noldan boshlanadi.
Registr menejeri: `Остатки`, `Обороты`, `Выбрать`, `ВыбратьПоРегистратору`; natija ustunlari o'lchov va resurs nomi bilan chiqadi (1C bilan solishtirilmagan).

## Foydalanuvchilar va huquqlar

Foydalanuvchisi yo'q baza to'liq huquq bilan ochiladi. Foydalanuvchilar `ПользователиИнформационнойБазы` orqali yaratiladi, kamida bittasida `Администрирование` bo'lishi shart.
Parol saqlanmaydi, faqat tuzlangan sekin xesh (PBKDF2-HMAC-SHA256, 600 000 aylanish). Buyruq qatorida `--user Имя`, parol `REGISTR_PASSWORD` dan yoki standart kiritishdan.
Obyekt sahifasi (`studio/src/object.rs`, maketi `docs/obyekt.html`): konfiguratorda spravochnik, hujjat, registr, ro'yxat va konstantaning nomi, maydonlari, jadvallari va xossalari shu yerda o'zgaradi. Yangi maydon oxirgi bo'sh qatorga nom yozib Enter bosish bilan qo'shiladi, turi nomiga qarab taxmin qilinadi. Ctrl+Z, Ctrl+Y, Ctrl+S ishlaydi. Daraxtdagi «+» yangi obyekt ochadi, «…» nusxa oladi, qayerda ishlatilishini ko'rsatadi, o'chiradi. Hozircha faqat XML papka o'zgartiriladi, EDT va .cf faqat ko'riladi.

Maydon nomi o'zgarib saqlansa, «Заменить старое имя?» oynasi eski nom ishlatilgan joylarni ko'rsatadi. Birinchi ro'yxatda aynan shu maydon ekani turlardan bilingan joylar belgilangan turadi, ikkinchisida faqat nomi bir xil bo'lganlari belgilanmagan. So'rovda natija nomi saqlanadi: `Т.Цена` o'rniga `Т.Стоит КАК Цена` yoziladi, shuning uchun natijani o'qiydigan kod o'zgarmaydi. Obyekt nomi o'zgarsa modul va so'rovlardagi nomi ham o'zgaradi. Tekshiruv: `tests/names.rs` savdo konfiguratsiyasidagi har bir nomni o'zgartirib, hisobotlar avvalgidek chiqishini solishtiradi.

F5 dan oldin konfigurator bazani solishtiradi. Nom yoki tur o'zgargan, maydon olib tashlangan bo'lsa «База будет изменена» oynasi har bir o'zgarishni va nechta qiymat mos kelmasligini aytadi. Fayl bazaning nusxasi yoniga `<nom>.копия-<vaqt>.db` bo'lib yoziladi. Olib tashlangan maydon ma'lumoti bazada qoladi va maydon qaytsa u ham qaytadi. Baza qaysi maydon qaysi ustunda turganini `_Структура` jadvalida eslab qoladi, shuning uchun shu versiyada hali bir marta ham ochilmagan bazada nom o'zgarishi bilinmaydi.

Kirish oynasi (`studio/src/login.rs`, maketi `docs/kirish.html`): foydalanuvchisi bor baza ochilganda chiqadi, `REGISTR_USER` va `REGISTR_PASSWORD` to'g'ri bo'lsa chiqmaydi. Parol alohida oqimda
tekshiriladi, xotiradan o'chiriladi va hech qayerga yozilmaydi; oxirgi foydalanuvchining faqat nomi `users.txt` da (bazalar ro'yxati yonida) turadi. Hisobotlar ham shu foydalanuvchi huquqida tuziladi.
Ish oynasida odam belgisi «Сменить пользователя» ni beradi. Konfigurator parol so'ramaydi: u bazani ochmaydi, faqat konfiguratsiya fayllari bilan ishlaydi.

Foydalanuvchilar oynasi (`studio/src/access.rs`, maketi `docs/foydalanuvchilar.html`): `Администрирование` huquqi bor kishiga ish oynasining chap pastki belgisida chiqadi. «Пользователи»: ism, rollar, qaysi bo'limlarni ko'rishi, parol, kirishi mumkinligi, oxirgi kirgan vaqti (`_Входы` jadvali). Bazada foydalanuvchi bo'lmasa birinchi qo'shilgani administrator bo'ladi va shu oynada ishini davom ettiradi; oxirgi administratorni o'chirib yoki yopib bo'lmaydi. Yangi huquqlar foydalanuvchining keyingi kirishida kuchga kiradi.
«Сейчас работают» (`src/sessions.rs`): har bir ish oynasi `_Сеансы` jadvalida turadi, 90 soniya jim qolgan yozuv yo'qolgan hisoblanadi. «Завершить» bosilsa narigi dastur bir necha soniyada xabar chiqaradi va 20 soniyadan keyin yopiladi, yozilmagan narsa yo'qoladi. Koddan: `ПолучитьСеансыИнформационнойБазы()`, `НомерСеансаИнформационнойБазы()`, `ИмяПользователя()`, `ИмяКомпьютера()`. Buyruq qatoridagi `registr call` va boshqa buyruqlar bu ro'yxatda ko'rinmaydi.

Yadro qismi (`src/login.rs`) bitta, uni ui-iced va ui-win32 oynalari ham ishlatadi: noto'g'ri ism, parol yoki kirishi yopiq foydalanuvchiga bitta javob beriladi, parol `{:?}` ga ham yozilmaydi. Test: `tests/login.rs`.

Rollar `Roles/X/Ext/Rights.xml` dan o'qiladi: huquqlar birlashadi, cheklovlar ИЛИ bilan qo'shiladi, cheklovsiz rol barcha qatorlarni ochadi. Cheklov yadroda ishlaydi: ichki
so'rovlar, virtual jadvallar, havola orqali olingan maydonlar, jadval qismlari, ro'yxatlar va hisobotlar. Cheklangan registrda oylik jamlar ishlatilmaydi, yozuvlar o'qiladi.
`РАЗРЕШЕННЫЕ` bo'lmasa taqiqlangan qatorga tekkan so'rov «Нарушение прав доступа!» beradi (so'rov ikki marta bajariladi). Tushunilmagan cheklov taqiqlaydi.
Yozishda qator o'zgarishdan oldin ham, keyin ham tekshiriladi. Yangi kod modul uchun jadval o'qisa `look`/`fetch` ishlatsin, `select`/`read` huquqni tekshirmaydi.

Hali yo'q: jurnallar va ketma-ketlik chegaralari uchun qator cheklovi (xato beradi), konfiguratsiyaning o'z formalarida rekvizitlarni yashirish.
Taxminlar: imtiyozli rejim uni yoqqan metod bilan tugaydi; avtoto'ldiriladigan СКД to'plami va dinamik ro'yxat `РАЗРЕШЕННЫЕ` yozilgandek ishlaydi.

## Перерасчёты

So'rovda `РегистрРасчета.X.Y` (Y: перерасчёт nomi), kodda `РегистрыРасчета.X.Перерасчеты.Y.СоздатьНаборЗаписей()`. Yozuv ikki holda o'zi paydo bo'ladi: boshqa yozuvning haqiqiy
amal davri o'zgarsa yoki baza davri ichida ведущий вид расчёта o'zgarsa. Registratorning to'plami qayta yozilsa, uning kutayotgan yozuvlari o'chadi.
Taxminlar: avtomatik to'ldirishda to'plam moduli chaqirilmaydi; ведущие данные berilmagan o'lchov shart qo'shmaydi; разрезlarda bazasi yo'q yozuv `NULL` va 0 bilan qoladi;
XML dagi `RegisterDimension` va `LeadingRegisterData` nomlari xotiradan yozilgan.

## Planlar obmeni

Plan tarkibidagi (`Content`) har obyektga `<jadval>_Изменения` jadvali ochiladi: `Узел`, `НомерСообщения` (yuborilmaguncha NULL) va kalit — havola,
registrator yoki mustaqil ma'lumot registrining «asosiy otbor» (`MainFilter`, `MainFilterOnPeriod`) maydonlari; asosiy otbor yo'q bo'lsa butun registr bitta
o'zgarish. So'rovda `Справочник.X.Изменения`. Yozish va o'chirishda o'zgarish `Авторегистрация = Разрешить` bo'lgan planlarning hamma tugunlari uchun
(ЭтотУзел va `ОбменДанными.Отправитель` dan tashqari) ro'yxatga olinadi; `ОбменДанными.Получатели` (`АвтоЗаполнение`, `Добавить`) ro'yxatni o'zi belgilaydi.
Konstanta o'z menejeri yozilganda ro'yxatga olinadi. `ЗарегистрироватьИзменения(Узел|Массив, Данные)`: obyekt, havola, набор записей, менеджер записи,
менеджер значения, `УдалениеОбъекта`, metama'lumot obyekti (bazadagi hammasi), massiv; `ПланыОбмена` da ham, `ПланыОбмена.X` da ham.
`ВыбратьИзменения(Узел, Номер[, Отбор])` tugunning hamma o'zgarishiga (oldin yuborilgan, lekin tasdiqlanmaganlariga ham) shu raqamni qo'yadi;
`Получить()` obyekt, o'chirilgan uchun `УдалениеОбъекта`, kalit bo'yicha o'qilgan набор yoki менеджер значения qaytaradi. Yuborilgandan keyin yana
o'zgargan obyektning raqami NULL ga qaytadi. `УдалитьРегистрациюИзменений(Узел, Номер)` shu raqamgacha yuborilganlarni o'chiradi; `Данные` bilan — shu
o'zgarishni, parametrsiz — tugunning hammasini. Testlar: `tests/exchange.rs` (ikki baza orasida to'liq almashinuv ham).

Xabar: `ЗаписьСообщенияОбмена.НачатьЗапись` tugunning `НомерОтправленного` ini oshiradi va `<Message xmlns="http://www.1c.ru/e1c/exchange"><Header>`
(`ExchangePlan`, `To`, `From`, `MessageNo`, `ReceivedNo`) `<Body>` yozadi; `ЧтениеСообщенияОбмена.НачатьЧтение` sarlavhani tekshiradi (plan, `To` = ЭтотУзел kodi,
`From` tuguni bor, raqam `НомерПринятого` dan katta), `ЗакончитьЧтение` jo'natuvchi tugunga `НомерПринятого` yozadi. Obyekt XML da `<CatalogObject.X xmlns="…/current-config">`,
standart maydonlar inglizcha (`Ref`, `Code`, `Description`, `LineNumber`, `Recorder`…), jadval qismi `<Row>`, набор `<Filter>` va `<Record>`, bir necha turli maydon `xsi:type`,
Неопределено `xsi:nil`; `ПрочитатьXML` dan chiqqan obyekt bazada bo'lsa yangilanadi, bo'lmasa o'sha havola bilan qo'shiladi.

`ВыборкаИзменений` tartibi: plan tarkibi bo'yicha, ichida kalit bo'yicha (1C dagi tartib noma'lum).

Hali yo'q: РИБ (`ГлавныйУзел`, `УстановитьГлавныйУзел`, konfiguratsiya o'zgarishlarini yuborish), ketma-ketlik va перерасчёт tarkibda,
XDTO va `СериализаторXDTO`, ЗаписьXML da `Отступ`, ЧтениеXML da atributlar bo'yicha yurish (`ПервыйАтрибут`).
Taxminlar (hujjatlarda topilmadi yoki xotiradan): XML chiqarmadagi `Content/Item/Metadata/AutoRecord`, `MainFilter`, `MainFilterOnPeriod` nomlari; obyekt va xabarning XML
shakli xotiradan, haqiqiy 1C bilan solishtirilmagan; `ЗарегистрироватьИзменения` havolani ham qabul qiladi; ЭтотУзел uchun ro'yxatga olish xato; ro'yxatga olish huquq tekshirmaydi;
asosiy otbor maydoni otborda bo'lmasa kalit yozuvlardan olinadi; hujjat harakatlari hujjatning `Отправитель` ini oladi; `ОтменитьЗапись` `НомерОтправленного` ni qaytaradi;
qabul qilingan raqamdan katta bo'lmagan xabar xato beradi; `ПрочитатьXML` dan keyin o'quvchi keyingi elementda turadi (oraliq bo'shliqlar o'tkaziladi).

## Registr jamlari

Har jamg'arma registri yonida `<jadval>_Итоги` bor: oy, harakat turi va o'lchovlar bo'yicha yig'indi. Eski bazada u birinchi ochilishda quriladi.
`РегистрыНакопления.X.ПересчитатьИтоги()` uni qaytadan hisoblaydi, `REGISTR_NO_TOTALS=1` so'rovlarni jamlarsiz bajaradi (solishtirish uchun).
Bazaga eski Registr bilan yozilgan bo'lsa, jamlarni qayta hisoblash kerak.

Buxgalteriya registrida `<jadval>_Итоги` oy, tomon (debet yoki kredit), hisob, subkontolar va o'lchovlar bo'yicha yig'iladi. Korrespondensiyali
registrda yana `<jadval>_ИтогиСчетов` bor: ikki hisob orasidagi aylanmalar, subkontosiz (hisob tahlili va ОборотыДтКт uchun). Qarama-qarshi
hisobning subkontosi so'ralsa, provodkalarning o'zi o'qiladi. 1 million provodka, 3 yil, 500 mijoz, SQLite (jamlarsiz va jamlar bilan, ms):
bir mijoz qoldig'i 834 va 71; hisoblar qoldig'i 3246 va 149; mijozlar qoldig'i sanaga 4980 va 261; 8 oylik aylanma-qoldiq 6094 va 166;
oylar bo'yicha aylanma 1496 va 62; korrespondensiya 1497 va 28; oylar bo'yicha qoldiq va aylanma 7379 va 176. O'lchash: `cargo test --release --test totals a_million_entries -- --ignored --nocapture`.

Jamg'arma registri: 1 million yozuv, 3 yil, 500 tovar, 2 ombor (`cargo test --release --test totals -- --ignored --nocapture`), millisekund:

| So'rov | SQLite, jamlarsiz | SQLite | PostgreSQL, jamlarsiz | PostgreSQL |
| --- | ---: | ---: | ---: | ---: |
| bitta tovar qoldig'i | 4,1 | 0,1 | 2,2 | 0,4 |
| hamma qoldiqlar | 2034 | 41 | 238 | 63 |
| sakkiz oy aylanmasi | 267 | 33 | 127 | 49 |
| qoldiq va aylanma | 2454 | 86 | 268 | 79 |
| bir oy, kunlar bo'yicha | 2638 | 164 | 1042 | 674 |

## Fayl bazasi nega SQLite

Fayl rejimidagi baza SQLite, server rejimida PostgreSQL. 25.12.2026 da 1 million registr yozuvi (hujjatda 10 qator, uch indeks) bilan solishtirildi, millisekund:

| Ish | SQLite 3 | Turso 0.8 (Rust) | redb 5 (Rust) | DuckDB 2.0 | Bizning ustunli nusxa |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 million yozuvni yozish | 6129 | 17796 | 3822 | 289 (SQL ichida) | 323 (SQLite'dan o'qish) |
| bitta hujjatni qayta o'tkazish | 0,33 | 1,6 | 0,93 (diskka kutib) | 12 | - |
| havola bo'yicha bitta o'qish | 0,003 | 0,017 | 0,001 | 0,59 | - |
| bir yil, tovarlar bo'yicha | 210 | 266 | 133 (qo'lda kod) | 21 | 1,6 |
| hammasi, oy va ombor bo'yicha | 619 | 659 | 155 (qo'lda kod) | 9 | 3,0 |

Bu taxminiy solishtiruv: SQLite, Turso va redb Rust dasturidan, DuckDB esa Python orqali o'lchandi, commit paytida diskka kutish hammasida bir xil emas. Turso bizga kerakli o'z funksiyalarimiz, saralash qoidamiz va `WITHOUT ROWID` da o'zgartirishni
hali qo'llamaydi. redb da SQL yo'q. DuckDB analitikada tez, lekin har hujjatda sekin va kutubxonasi 69 MB. ClickHouse server uchun. Shuning uchun yozuv SQLite'da, analitika `src/columns.rs` da.

Ustunli nusxa: registr oyma-oy bo'laklarda, faqat so'ralgan ustunlar bilan xotirada turadi. Har yozish o'z oyining versiyasini (`_Колонки`) shu tranzaksiyada o'zgartiradi, shuning uchun boshqa dastur yozgani darhol ko'rinadi, bekor qilingan hujjat iz
qoldirmaydi. Yozuv 20 000 dan ko'p bo'lib, oylik jamlar yetmasa yoki ular yozuvlardan kam farq qilsa, o'zi ishga tushadi. `REGISTR_COLUMNS=0` o'chiradi, `1` doim yoqadi, `REGISTR_COLUMNS_MB` xotira chegarasi (512). Qator huquqi cheklangan foydalanuvchi yozuvlarning o'zidan
o'qiydi. Hozircha faqat jamg'arma registrlarining virtual jadvallari va SQLite.

| So'rov, 1 million yozuv, ms | yozuvlardan | oylik jamlardan | ustunli nusxadan |
| --- | ---: | ---: | ---: |
| hamma qoldiqlar | 971 dan 1878 gacha | 29 | 11 |
| sakkiz oy aylanmasi | 192 | 24 | 6 |
| qoldiq va aylanma | 1519 dan 2412 gacha | 68 | 13 |
| bir oy, kunlar bo'yicha | 1467 dan 2367 gacha | 151 | 104 |

Birinchi so'rov nusxani yig'adi: 1 million yozuvga 0,4 soniya.

Indekslar: havola, kod, raqam va sana, nom, ota, egasi, registrning o'lchovlari, davri va registratori, hamda konfiguratsiyada «Индексировать» belgilangan maydonlar. Kundalik ish tezligi: `cargo test --release --test speed -- --ignored --nocapture`
(50 000 tovar, 3000 hujjat): yangi tovar 0,02 ms, 10 qatorli hujjatni o'tkazish 0,9 ms, kod yoki nom bo'yicha topish 0,01 ms, so'z bo'yicha qidirish 9 ms.

## Метаданные

`Метаданные` va obyektning `Метаданные()` metodi: to'plamlar, rekvizitlar, jadval qismlari, turlar, rollar, tillar, maketlar, `НайтиПоПолномуИмени`, `НайтиПоТипу`.
Obyekt fayldagi boshqa xossalar (masalan `Проведение`) hali o'qilmaydi va xato beradi.

## Hozircha yo'q

Ilova serveri. To'liq ro'yxat va ish tartibi: [TODO.md](../../TODO.md); 1C imkoniyatlari tahlili: [docs/1C-ANALIZ.md](../1C-ANALIZ.md); har biri uchun yaxshiroq yechim: [docs/reja-1.md](../reja-1.md) va [docs/reja-2.md](../reja-2.md).
Qo'llab-quvvatlanmagan narsa xato beradi.

Hujjatlarda topilmagan, taxmin bilan qilingan joylar (haqiqiy 1C bilan solishtirish kerak): `ДвиженияИГраницыПериода` faqat davr boshidagi qatorni qo'shadi; `ПЕРИОДАМИ` qo'shgan davrlar
faqat «Все» bilan ko'rinadi; `ПоГруппировкам` da ierarxiya qatorlari elementlar bilan bir ro'yxatda keladi; hisobda yo'q subkonto yozilsa xato beriladi;
faqat aylanma subkontosi ОстаткиИОбороты jadvalida ham `NULL`; haqiqiy amal davri butun kunlar bilan va oxirgi kunning 23:59:59 da tugaydi;
amal davri bo'yicha baza grafik soatlariga mutanosib olinadi; `edtconv` 0.7.12 ketma-ketliklarni .cf fayliga hali yozmaydi.

Litsenziya: [MIT](../../LICENSE-MIT) yoki [Apache-2.0](../../LICENSE-APACHE), tanlash sizdan.
