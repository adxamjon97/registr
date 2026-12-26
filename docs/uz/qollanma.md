# Registr: batafsil qöllanma

[← README](../../README.uz.md)

1C konfiguratsiyasining XML çiqarmasini va BSL modullarini 1C platformasisiz işlatadigan yadro (Rust, SQLite yoki PostgreSQL).
Noldan yozilgan: 1C platformasining kodi köçirilmagan va dekompilyatsiya qilinmagan.

## Buyruqlar

    cargo test --release
    registr parse <papka>                                 # hamma .bsl ni öqib, xatolarni körsatadi
    registr meta  <konfiguratsiya>
    registr call  <konfiguratsiya> <baza.db> <Modul.Metod>  # eksport metodni bajaradi
    registr query <konfiguratsiya> <baza.db> "ВЫБРАТЬ ..."
    registr jobs  <konfiguratsiya> <baza.db>          # reglament vazifalari rejalaştiruvçisi, Ctrl+C bilan töxtaydi
    registr forms <konfiguratsiya> <baza.db>              # hamma formani oynasiz oçib, xatolarni körsatadi
    registr reports <konfiguratsiya> <baza.db>            # hamma hisobotning hamma variantini tuzib, xatolarni körsatadi
    cd studio && cargo run --release                      # oyna: bazalar röyxati, konfigurator, foydalanuvçi işi

Konfiguratsiya: XML papka, EDT loyihasi yoki .cf fayli. Oxirgi ikkitasini `edtconv` dasturi XML'ga ögiradi: u dastur
yonida, PATH'da, `~/.local/bin` da yoki `REGISTR_EDTCONV` da körsatilgan bölsin. EDT loyihasi keşga bir marta ögiriladi,
keyin faqat özgargan modullar köçiriladi, tahrirlar loyihaning öziga yoziladi. .cf yonida `<nom>-xml` papkasi oçiladi,
faylning özi özgarmaydi. .cf bilan işlaş testi: `REGISTR_EDTCONV=<fayl> cargo test --test source -- --ignored`.

Baza örnida `postgres://foydalanuvchi@server/baza` manzili berilsa, PostgreSQL işlaydi. Buning uçun
`cargo build --release --features postgres` kerak. Bu boğlaniş hozirça şifrlanmaydi (TLS yöq): faqat şu
kompyuter yoki işonçli içki tarmoq uçun. Testlarni PostgreSQL'da yurgiziş (sinov bazasida, har test öz sxemasini oçadi):

    REGISTR_PG=postgres://postgres@localhost/sinov cargo test --release --features postgres

`REGISTR_SQL=1` sörovdan hosil bölgan SQL ni körsatadi.

## Fayllar

| Fayl | Vazifasi |
| --- | --- |
| `src/lexer.rs`, `src/parser.rs` | BSL matni, rus va ingliz kalit sözlari, `#Если` |
| `src/meta.rs` | XML çiqarmadan metama'lumot |
| `src/interp.rs`, `src/builtins.rs`, `src/objects.rs`, `src/value.rs` | kodni bajariş, obyektlar |
| `src/write.rs` | menejerlar, yoziş va ötkaziş, hodisalar va obunalar, registr töplamlari, konstantalar, seans parametrlari |
| `src/query.rs` | sörov tili va virtual jadvallar, SQL ga ögiriş |
| `src/totals.rs` | Jamğarma va buxgalteriya registrlarining oylik jamlari: yozişda yangilanadi, virtual jadvallar butun oylarni şundan oladi |
| `src/columns.rs` | Jamğarma registrlarining xotiradagi ustunli nusxasi: katta hisobotlar şundan öqiydi |
| `src/report.rs` | Hisobot oynasining modeli: tanlov, davr, faylga yoziş, orqa fonda tuziş. Interfeys kutubxonasiga boğliq emas |
| `src/table.rs` | ТаблицаЗначений, ЗаполнитьЗначенияСвойств |
| `src/tree.rs` | ДеревоЗначений, sörov natijasini daraxtga çiqariş |
| `src/locks.rs` | БлокировкаДанных |
| `src/exchange.rs` | Planlar obmeni: özgarişlarni röyxatga oliş (`<jadval>_Изменения`), ВыбратьИзменения, ЗаписьСообщенияОбмена va ЧтениеСообщенияОбмена |
| `src/xml.rs` | ЗаписьXML, ЧтениеXML; ЗаписатьXML va ПрочитатьXML — obyekt, yozuvlar töplami, konstanta, УдалениеОбъекта, oddiy qiymatlar va töplamlar |
| `src/jobs.rs` | ФоновыеЗадания va ВременноеХранилище: har vazifa öz oqimida, öz seansi va ulanişi bilan; qiymatlar nusxa bölib ötadi |
| `src/schedule.rs` | РегламентныеЗадания, jadval (`ТребуетсяВыполнение`) va rejalaştiruvçi |
| `src/users.rs`, `src/rights.rs`, `src/access.rs` | foydalanuvçilar va kiriş; rollar, huquqlar, çeklov şablonlari; sörovlarga qator çeklovini qöyiş |
| `src/regex.rs`, `src/zones.rs`, `src/uses.rs` | Regulyar ifodalar, vaqt zonalari, havolalarni topiş va öçiriş nazorati |
| `src/clash.rs`, `src/holds.rs` | Ikki kişining özgarişlarini birlaştiriş, obyektni uşlab turiş |
| `studio/src/order.rs` | Oynalar: ikki özgariş, «Где используется», «Удаление помеченных» |
| `src/sessions.rs` | Bazada hozir kim işlayotgani, seansni tugatiş, oxirgi kiriş vaqti |
| `src/login.rs` | Kiriş oynasining holati: ism, parol, tanlaş uçun ismlar, xato matni. Interfeys kutubxonasiga boğliq emas, hamma oyna şuni çizadi |
| `src/calc.rs` | hisob registrining перерасчёты, bazasi va grafigi |
| `src/pdf.rs` | Tabloviy hujjatni PDF ga yoziş: brauzersiz va qöşimça kutubxonasiz |
| `src/pages.rs` | Qator va ustunlar örni, A4 sahifalarga böliş (qatorlar va ustunlar böyiça): oyna, çop etiş va PDF uçun bitta |
| `src/picture.rs`, `src/zlib.rs` | Rasmlar: PNG va JPEG fayllari, PNG piksellari oyna uçun; zlib (deflate va inflate) PDF va PNG uçun, kutubxonasiz |
| `src/face.rs` | Inter şrifti: matn kengligi, qatorga böliş, faylga şriftning kerakli qismini oliş |
| `src/chart.rs` | Diagramma: ma'lumoti, tanlangan körinişi va oddiy şakllardagi çizmasi. Interfeys kutubxonasiga boğliq emas: oyna, çop etiş, PDF va HTML (SVG) bitta çizmadan foydalanadi |
| `src/db.rs` | baza bilan işlaş, tranzaksiya, SQLite, jadvallar |
| `src/pg.rs` | PostgreSQL: SQL ni uning tiliga ögiriş |
| `src/debug.rs` | Otladka: dastur `REGISTR_DEBUG=port:kalit` bilan işga tuşsa, studiyaga ulanadi. Töxtaş nuqtasi, qadamlar, özgaruvçilar, ifoda hisoblaş |
| `src/ui.rs` | Hamma oynalar uçun umumiy qism: bölimlar, röyxatlar, forma holati. Heç qaysi interfeys kutubxonasiga boğliq emas |
| `src/storage.rs` | ХранилищеЗначения: istalgan qiymat baza maydonida, format oçiq |
| `src/raster.rs` | Jadvalni PNG rasm qiliş: PDF çizmasini piksellarga aylantiradi, kutubxonasiz |
| `src/port.rs` | `ПоследовательныйПорт`: COM-port yoki tarmoqdagi qurilma (`COM3`, `/dev/ttyUSB0`, `192.168.1.50:9100`), Windows va Linux'da bir xil BSL kodi |
| `src/files.rs` | Файл, НайтиФайлы, ЧтениеТекста, ЗаписьТекста, kodirovkalar |
| `src/sections.rs` | Подсистемы va ularning командный интерфейс, oynaning bölimlari |
| `src/form.rs` | 1C boşqariladigan formalari: `Form.xml`, forma moduli, hodisalar, buyruqlar, dinamik röyxatlar, savol va ogohlantirişlar. Interfeys kutubxonasiga boğliq emas |
| `src/metadata.rs` | `Метаданные` va turlarning inglizça nomlari |
| `src/change.rs` | Konfiguratsiya XML ini özgartiriş: maydon, tur, xossa, yangi obyekt, nusxa, nomini özgartiriş, öçiriş, noldan yangi konfiguratsiya. Faylda faqat özgargan qator almaşadi |
| `src/names.rs` | Maydon, jadval yoki röyxat qiymati nomi özgarganda eski nom işlatilgan joylarni topiş va almaştiriş: formalar, huquqlar, modullar, sörovlar. Özgaruvçi turini metama'lumotdan hisoblaydi |
| `src/shape.rs` | Konfiguratsiya özgarganda bazani moslaş: nom va tur özgarsa ma'lumot saqlanadi, oldin nusxa olinadi |
| `src/source.rs` | XML, EDT va .cf: `edtconv` ni işga tuşiriş, keş, modullarning loyihadagi örni |
| `studio/` | Asosiy oyna (egui): `launch.rs` bazalar röyxati, `login.rs` kiriş, `app.rs` va `view.rs` konfigurator (daraxt, modullar, xatolar, qidiruv, git, F5 bilan otladka), `work.rs` foydalanuvçi oynasi, `access.rs` foydalanuvçilar va seanslar, `forms.rs` konfiguratsiyaning öz formalarini çiziş, `report.rs` hisobot oynasi, `sheets.rs` tabloviy hujjat, `preview.rs` çop etiş körinişi |
| `docs/launcher.html`, `docs/minimal.html`, `docs/hisobot.html` | Tasdiqlangan maketlar: işga tuşiriş oynasi, hisobot oynasi, konfigurator va foydalanuvçi oynasi |
| `docs/diagramma.html` | Hisobot oynasidagi diagramma maketi, tasdiqlangan |
| `docs/obyekt.html` | Konfiguratorda obyekt yaratiş va özgartiriş oynasining maketi, tasdiqlaş kutilmoqda |
| `docs/muharrir.html` | Registr Studio (konfigurator) maketi |
| `tests/` | kiçik konfiguratsiya va testlar |

## Obyekt turlari

Har bir satr `tests/kinds.rs` va `tests/posting.rs` testlarida tekşirilgan. Haqiqiy 1C bilan soliştirilmagan.

| Tur | Işlaydi | Hali yöq |
| --- | --- | --- |
| Константа | Получить, Установить, менеджер значения, sörovda | |
| Справочник | guruhlar, kod va prefiks, oldindan berilgan elementlar, töldiriş, nusxalaş, belgilaş, öçiriş, В ИЕРАРХИИ | havolalar yaxlitligi nazorati |
| Документ | raqam davrlari, umumiy numerator, ötkaziş, bekor qiliş | operativ ötkaziş |
| Перечисление | qiymatlar, tartib, sörovda | |
| План видов характеристик | qiymat turi, tarkibiy maydon (`Характеристика.X`) | |
| План обмена | tugunlar, ЭтотУзел, tarkib böyiça özgarişlarni avtomatik röyxatga oliş, ЗарегистрироватьИзменения, ВыбратьИзменения, УдалитьРегистрациюИзменений, `.Изменения` jadvali sörovda, ЗаписьСообщенияОбмена, ЧтениеСообщенияОбмена, ОбменДанными (Загрузка, Отправитель, Получатели) | РИБ (ГлавныйУзел, konfiguratsiya almaşiş) |
| Регистр накопления | qoldiq va aylanma jadvallari, oylik jamlar | |
| Регистр сведений | davriylik, менеджер записи, набор записей va Отбор, СрезПоследних, СрезПервых | |
| План счетов | вид, забалансовый, порядок, ВидыСубконто, hisob va subkonto belgilari, oldindan berilgan hisoblar | |
| Регистр бухгалтерии | korrespondensiyali va korrespondensiyasiz; СубконтоДт/Кт; Остатки, Обороты, ОстаткиИОбороты, ОборотыДтКт, ДвиженияССубконто; ОстаткиИОбороты davriyligi (Авто, Регистратор, Запись ham) va töldiriş usuli; oylik jamlar | belgilangan subkonto böyiça hisobni çeklaş |
| План видов расчета | вытесняющие, базовые, ведущие turlari | |
| Регистр расчета | haqiqiy amal davri (вытеснение, сторно), ДанныеГрафика, База va uning разрезы, перерасчёты (avtomatik töldiriş, töplam moduli), ПолучитьБазу, ПолучитьДанныеГрафика, ПолучитьДополнение, Записать ning tört parametri | Выбрать, yozuvning ФактическийПериодДействия xossasi, перерасчётda umumiy rekvizitlar |
| Последовательность | hujjat ötkazilganda töldiriş, çegara, Проверить, Восстановить, Границы jadvali | jadval qismidagi rekvizitga boğlaş |
| Журнал документов | sörovda, ustunlari bilan | |
| Задача, Бизнес-процесс | yaratiş, yoziş, bajariş hodisalari | marşrut kartasi, Старт |
| Отчет, Обработка | rekvizitlar, jadval qismlari, modullar, öz formasi, maketlar, СКД | |
| Общий реквизит, определяемый тип, нумератор | hammasida | ma'lumot ajratiş |
| Подписка на событие | obyekt hodisalari | menejer hodisalari |
| Параметр сеанса | seans moduli bilan | |
| Функциональная опция | konstantadagisi | registr va rekvizitdagisi |

## Formalar

Obyekt yoki röyxat uçun konfiguratsiyada forma bölsa, öşa oçiladi. Bölmasa yoki xato bersa, metama'lumotdan
yasalgan umumiy forma oçiladi va xato tepada yoziladi. Testlar: `tests/forms.rs`, `tests/forms/`.

Işlaydi: guruhlar, sahifalar, maydonlar, bayroqça va tugmalar, jadval qismlari, dinamik röyxat (sörov, otbor, tartib,
birinçi 1000 qator), `ПриСозданииНаСервере`, `ПриОткрытии`, `ПриИзменении`, yoziş hodisalari, forma buyruqlari,
`ОткрытьФорму`, `ПоказатьВопрос`, `ПоказатьПредупреждение`, `ОписаниеОповещения`, elementlarni moduldan özgartiriş.

Hali yöq: diagramma, HTML va rasm maydonlari (örnida izoh çiqadi), daraxt, jadval qismining
qöşimça ustunlari, tanlaş parametrlarining boğlanişi, şartli bezak, СКД sozlamalari.

1C'dan farqi: köriniş Registr uslubida çiziladi, 1C'dagidek emas; tartibi körsatilmagan röyxatda yangi hujjatlar tepada turadi.
Taxmin: `Group` yozilmagan oddiy guruh gorizontal deb olinadi.

## Oyna: tablar, yöl, sozlamalar

Kod: `studio/src/chrome.rs` (oyna ramkasi), `studio/src/work/tabs.rs`, maketi `docs/oyna.html`. Tepada bitta qator: tablar, `+`, oyna tugmalari. Boş joyidan uşlab
oyna suriladi, ikki marta bosilsa kattalaşadi. Tizimning öz ramkasi kerak bölsa: `REGISTR_FRAME=system` (macOS'da doim tizimniki).

- Bölim bosilganda: u oçiq bölsa öşa tabga ötiladi; joriy tabda faqat röyxat körilayotgan bölsa, örniga oçiladi; aks holda yangi tab. Ctrl yoki siçqonça ğildiragi bilan bosilsa doim yangi tab.
- Röyxat qatori: ğildirak yoki menyudagi «Открыть в новой вкладке».
- Tabdagi nuqta: yozilmagan özgariş bor. Tab yoki dastur yopilganda har bittasi alohida söraladi.
- Sarlavhada yöl: `Реализация товаров › Реализация 000012 › ООО Сад`. Nomini bossangiz öşa joyga qaytasiz, özgariş bölsa söraladi. Esc bir qadam orqaga.
- Çap pastda: oxirgi oçilganlar (Ctrl+E), foydalanuvçi, sozlamalar (Ctrl+,): mavzu, ölçam, bölim nomlari. Hamma klaviş: F1.

| Klaviş | Iş |
| --- | --- |
| Ctrl+T, Ctrl+W | yangi tab, tabni yopiş |
| Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+1 … 9 | tabdan tabga |
| Ctrl+F, Ctrl+Alt+F | röyxatdan qidiriş; şu qiymat böyiça topiş |
| Ins, F9, F2, Del, F5 | yangi, nusxa, özgartiriş, belgilaş yoki öçiriş, yangilaş |
| F4, Shift+F4, F8, Ctrl+Shift+F4 | maydonda tanlaş, tozalaş, yangisini yaratiş, oçiş |
| Ctrl+Enter, Ctrl+S | yozib yopiş, yoziş |
| Ctrl+C, Ctrl+V | qatorlarni Excel bilan almaşiş |
| Shift+F11 | havola böyiça ötiş |
| Shift+F10 yoki öng tugma | menyu, har buyruq yonida klavişi |

Maydonlar (`studio/src/fields.rs`): havola maydonida yozsangiz bazadan qidiradi, oxirgi tanlanganlar tepada turadi, topilmasa «Создать «…»» çiqadi. Sana: `сегодня`, `25`, `+3`.
Raqam: `3*4`. Tanlaş şartlari (`ChoiceParameters`, `ChoiceParameterLinks`) hisobga olinadi: kontragent almaşsa, mos kelmagan şartnoma tozalanadi va eskisi aytiladi.

Modul qiymat söraşi mumkin: `ПоказатьВводСтроки`, `ПоказатьВводЧисла`, `ПоказатьВводДаты`, `ПоказатьВводЗначения`. Enter qabul qiladi, Esc bekor qiladi (`Неопределено`).
«Создать на основании» (`BasedOn`, `ОбработкаЗаполнения`) formadagi «Ещё» menyusida va röyxat qatorida turadi. `Асинх` variantlari hali yöq.

## Табличный документ va maketlar

`src/sheet.rs` öqiydi va hisoblaydi, `src/sheet_out.rs` faylga yozadi, `studio/src/sheets.rs` çizadi. Işlaydi: `ПолучитьМакет`, `ПолучитьОбщийМакет`
(jadval, matn, HTML), `ПолучитьОбласть` (nom, `Строка|Колонка`, `R1C1`), `Параметры`, `Вывести`, `Присоединить`, `Область` va uning körinişi, birlaştiriş,
расшифровка, `ФиксацияСверху`, `ФиксацияСлева`, belgilangan sohalar, `Показать`, `Напечатать`, `Записать` (PDF, XLSX, HTML, TXT).

Rasmlar: maketdagi rasmlar (`<drawing>` Picture), `Рисунки.Добавить`, `Новый Картинка(fayl yoki ДвоичныеДанные)`, `БиблиотекаКартинок.Имя`
(`CommonPictures/Имя/Ext/Picture/*.png`), `Расположить(Область)`, `Лево/Верх/Ширина/Высота` (millimetrda), `РазмерКартинки`. Rasm katakçalarga
boğlanadi va ular bilan sahifaga ötadi; oynada, HTML da (`data:`), PDF da (şaffoflik bilan) va XLSX da (drawing) çiziladi. PNG öz kodimiz bilan
öqiladi, JPEG faylligiça PDF/HTML/XLSX ga kiradi, oynada örnida ramka va nomi. Taxmin: maketdagi rasm siljişlari (`beginRowOffset` va h.k.) — punktning öndan biri.

Qator guruhlari: `НачатьГруппуСтрок`/`ЗакончитьГруппуСтрок` (`Открыта` = Ложь — yiğilgan), `НачатьАвтогруппировкуСтрок` va `Вывести(Область, Уровень)`,
`ПоказатьУровеньГруппировокСтрок`; guruh sarlavhasi — guruhdan oldingi qator, oynada «›» bilan yiğiladi. Yiğilgan qatorlar HTML va XLSX da yaşirin, XLSX da guruhlar — outline.

Sahifalar: körinişdagidek bölinadi, jadval boşi har sahifada takrorlanadi, `ОриентацияСтраницы` hisobga olinadi. Sahifadan sal keng jadval sahifaga
siğdiriladi (`АвтоМасштаб` ham şu), ikki baravardan keng jadval yoki `ВывестиВертикальныйРазделительСтраниц` — butun ustunlardan iborat bölaklarga
bölinadi, `ФиксацияСлева` ustunlari har bölakda takrorlanadi; sahifalar avval pastga, keyin öngga. Hoşiyadan taşqariga PDF da heç narsa çiqmaydi.
Şrift (Inter, SIL OFL, `studio/fonts/Inter-LICENSE.txt`) fayl içida, şuning uçun matnni belgilaş, nusxalaş va qidiriş mumkin. Qoğoz doim oq.
PDF da hali yöq: nuqtali va qöş çiziqlar, Inter şriftida yöq belgilar (örnida katakça), hujjatdagi hoşiyalar va `МасштабПечати`.

Hali yöq: MXL (oçiq tavsifi yöq) va XLS ga yoziş, ustun guruhlari, rasmdan boşqa çizmalar (matn, çiziq, törtburçak), çересстрочный (interlaced) PNG, JPEG oynada.

Sörovda tabloviy qism maydon bölib keladi: `П.Товары.(Товар, Количество)`. Çeklar va bosma şakllar şundan foydalanadi.

Qoronği oynada hujjat ham qoramtir çiziladi, «quyoş» tugmasi uni qoğozdagidek körsatadi. Çop etiş va fayllar doim öz ranglarida.

Sahifa (`src/pages.rs`): qoğoz, yönaliş, çetlar, masştab, kolontitullar, takrorlanadigan qator va ustunlar, `ПроверитьВывод`. Oldindan köriş, PDF va printer bir xil sahifani beradi.
`Записать(..., ТипФайлаТабличногоДокумента.PDF)` matnni matn holida yozadi. `Напечатать()` Linux va macOS'da CUPS (`lp`), Windows'da spooler orqali çiqaradi; haqiqiy printerda va
Windows'da hali sinalmagan. `ЧерноБелаяПечать` va `ЭкземпляровНаСтранице` saqlanadi, lekin ta'sir qilmaydi.

## СКД

`src/dcs.rs` sxema va sozlamalarni öqiydi, `src/dcs_run.rs` hisobotni tuzadi. Işlaydi: sörov, obyekt va birlaşma töplamlari, ularning boğlanişi,
`{…}` kengaytmalari, parametrlar va davrlar, hisoblanadigan maydonlar, jamlar (`ВычислитьВыражение`, uluşlar, qoldiq rollari bilan), guruhlaş, ierarxiya,
kesma jadvallar, otbor, tartib, şartli bezaş, `КомпоновщикНастроек`, `КомпоновщикМакета`, `ПроцессорКомпоновки`, qiymatlar jadvaliga çiqariş.
Sörov tilida: `ДОБАВИТЬКДАТЕ`, `РАЗНОСТЬДАТ`, `ТИПЗНАЧЕНИЯ`, `ОстаткиИОбороты` davriyligi, qavssiz içma-iç ulanişlar.

Hisobot oynasi (`studio/src/report.rs`): öz formasi yöq hisobot oçilişi bilan oxirgi tanlov böyiça özi tuziladi. Авто yoqilgan bölsa har özgarişda
qayta tuziladi, aks holda «Сформировать» (F5) kutiladi. Davr Alt+← va Alt+→ bilan suriladi. Tanlov va öz variantlar bazalar röyxati yonidagi `reports/`
papkasida turadi. Tuziş orqa fonda, alohida ulanişda ketadi, yangi tanlov eskisini töxtatadi. Belgilangan kataklar yiğindisi pastda, Ctrl+P qoğoz körinişi.

Ifodalar tilida: `КлассификацияABC`, `МестоВПорядке`, `ГрупповаяОбработка`, `ТаблицаЗначений`, `Свернуть`, `ПолучитьЧасть`, `Упорядочить`, `СоединитьСтроки`,
`ВычислитьВыражениеСГруппировкойМассив` va `…ТаблицаЗначений`, `Каждый`, `Любой`, dispersiya, korrelyatsiya va regressiya, `ПОДОБНО`. `МоментВремени` parametr böla oladi.
Foydalanuvçi maydonlari (`ПользовательскиеПоля`) tanlangan maydonlarda, guruhlaşda, otborda va şartli bezaşda işlaydi.

Hisobotdagi diagramma (`studio/src/chart.rs`, çizmasi `src/chart.rs`): yuqoridagi uçta tugma diagramma va jadvalni, faqat diagrammani yoki faqat jadvalni körsatadi.
Sxemasida diagrammasi bor variant diagramma va jadval bölib oçiladi. Oddiy guruhlangan variant jadval bölib oçiladi, diagrammasi tugma bilan çiqadi.
Turi ma'lumotga qarab tanlanadi (vaqt böyiça ustun yoki çiziq, qismlar uçun yotiq ustun), uni ustun, yotiq ustun, çiziq, soha yoki doiraga, jamlangan yoki 100 % ga
almaştiriş mumkin. Qator 8 tadan köp bölsa, eng katta 7 tasi va «Прочие» qoladi. Izohdagi nomni bosiş qatorni yaşiradi. Bosiş jadvaldagi kataklarni belgilaydi
(Ctrl qöşadi) va aksinça, ikki marta bosiş yoki Enter şu son ortidagi hujjatlarni oçadi, klaviaturada strelkalar yuradi, Esc bekor qiladi.
Tanlov har variant uçun saqlanadi, çop etiş, PDF va HTML ham şu körinişda çiqadi, yaşirilgan qatorlar «Скрыто: …» deb yoziladi.

Hali yöq: diagrammani XLSX da çiziş; satr va ustunli kesma jadvaldan diagramma (sxemada özi bölmasa); radar, ölçagiç, voronka va birja diagrammalari (örnida ustunli çiqadi); `МестоВПорядке` va
`ГрупповаяОбработка` da ierarxiya ifodalari; sörovda `МоментВремени`; kesma jadval tuzilişini oynada özgartiriş.
Taxminlar (haqiqiy 1C bilan soliştiriş kerak): boğlanmagan töplamlarning qatorlari ketma-ket qöyiladi va faqat öz maydonlari böyiça guruhlanadi;
`КлассификацияABC` da element uluşi qaysi sinf içida boşlansa, öşa sinfga kiradi; resurs böyiça tanlov maydoni guruhning jamiga qarab hisoblanadi;
XML dagi tanlov maydoni va `ТипДиаграммы` nomlari xotiradan yozilgan.

## Sörov tili

`ИТОГИ … ПО Поле [ТОЛЬКО] ИЕРАРХИЯ`, `ПЕРИОДАМИ(МЕСЯЦ, &Нач, &Кон)`, guruh nomi (`КАК`). `Выбрать()`: `ПоГруппировкам`, `ПоГруппировкамСИерархией`, ikkinçi parametr
guruh nomi, uçinçisi «Все». `УПОРЯДОЧИТЬ ПО … ИЕРАРХИЯ`: ota element bolalaridan oldin turadi. `ПОДОБНО` da `[абв]`, `[а-я]`, `[^0-9]` va `СПЕЦСИМВОЛ`.
`ДЛЯ ИЗМЕНЕНИЯ` va `АВТОУПОРЯДОЧИВАНИЕ` qabul qilinadi, lekin ta'siri yöq. Testlar: `tests/queries.rs`.

Hali yöq: bir neçta guruh nomi bilan `Выбрать()`, ierarxik guruh uçun «Все», ИТОГИ da qoldiq maydonlarini alohida hisoblaş (hozir oddiy yiğindi).

## Выполнить, daraxt va blokirovkalar

`Выполнить` va `Вычислить` çaqirgan metodning lokal özgaruvçilari bilan işlaydi. Matnning özida paydo bölgan özgaruvçi matn tugagaç yöqoladi.
Xato joyi `{Модуль(12), Выполнить(2)}` körinişida: moduldagi qator va matn içidagi qator. Otladkada matn bitta qadam hisoblanadi.

`ДеревоЗначений`: qatorlar, ustunlar, `Уровень`, `Родитель`, içki qatorlar bilan qidiriş, jamlaş va saralaş, `Скопировать`,
`РезультатЗапроса.Выгрузить(ОбходРезультатаЗапроса.ПоГруппировкам)`. Hali yöq: ayrim qatorlarnigina nusxalaş, `Владелец()`, formadagi daraxt.

`БлокировкаДанных` faqat tranzaksiya içida işlaydi. SQLite'da yozuvçi tranzaksiya bitta, ikkinçi dastur tranzaksiya boşida kutadi. PostgreSQL'da registr
butunligiça blokirovka qilinadi (ölçov qiymatlari uni toraytirmaydi: aks holda ikki hujjat yoziş paytida bir-birini kutib qoladi), ma'lumotnoma va hujjatlar
havola böyiça. Kutiş vaqti 20 soniya, `REGISTR_LOCK_WAIT=<soniya>` uni özgartiradi, keyin «Конфликт блокировок при выполнении транзакции…» xatosi çiqadi.

Menejerlarning `Выбрать` metodi: ma'lumotnomada (Родитель, Владелец, Отбор, Порядок), hujjatda (ДатаНачала, ДатаОкончания, Отбор, Порядок).
`ПолучитьСсылку`, `УстановитьСсылкуНового`, `Новый УникальныйИдентификатор` bor. Hali yöq: `ВыбратьИерархически`, registr menejerining `Выбрать` metodi.

Qiymat böyiça blokirovka (`src/locks.rs`): `БлокировкаДанных` faqat berilgan qiymat va oraliqni yopadi, körsatilmagan ölçov hamma qiymatni bildiradi. PostgreSQL'da har xil tovar
bilan işlayotganlar bir-birini kutmaydi. SQLite'da bir vaqtda bitta yozuvçi, şuning uçun u yerda kutiş qoladi. Yozilgan hujjat qayta ötkazilganda, buxgalteriya va hisob registrlarida registr butunlay yopiladi.

## Fon va reglament vazifalari

`ФоновыеЗадания.Выполнить` metodni alohida oqimda, öz ulanişi va seans parametrlari bilan, uni boşlagan foydalanuvçi huquqida bajaradi. Parametrlar va
vaqtinçalik xotiradagi qiymatlar nusxa bölib ötadi; obyekt, forma va sörov xato beradi. Bir metod bir kalit bilan ikki marta parallel işlamaydi.
`Отменить` keyingi qatorda töxtatadi, ketayotgan sörovni ham uzadi. `:memory:` bazada fon vazifasi xato beradi. Vazifalar faqat şu dastur içida körinadi.

Reglament vazifalarini faqat `registr jobs <konfiguratsiya> <baza>` işga tuşiradi, oyna heç qaçon. Har bazada bitta rejalaştiruvçi. Har işga tuşiş va xato
`_ЗапускиЗаданий` jadvaliga yoziladi (har vazifaning oxirgi 100 tasi), xato boşqalarini töxtatmaydi. `ИмяПользователя` berilgan vazifa öşa foydalanuvçi huquqida
işlaydi. Foydalanuvçili bazada rejalaştiruvçi va `РегламентныеЗадания` uçun `Администрирование` huquqi kerak. Formalarda `ПодключитьОбработчикОжидания` işlaydi.

Hali yöq: formadan taşqaridagi `ПодключитьОбработчикОжидания`, `Новый СообщениеПользователю`, fon vazifasida töxtaş nuqtalari.
Taxminlar: yöq adresdan `Неопределено` qaytadi; `ДетальныеРасписанияДня` bölsa faqat ularning vaqti olinadi; bugun ötkazib yuborilgan vazifa keçroq işlaydi.

## Satr, vaqt va ma'lumot himoyasi

Regulyar ifodalar (`src/regex.rs`): `СтрНайтиПоРегулярномуВыражению`, `СтрНайтиВсеПоРегулярномуВыражению`, `СтрЗаменитьПоРегулярномуВыражению`, `СтрПодобнаПоРегулярномуВыражению`. Taxminlar: `ПолучитьГруппы()` butun topilmani qöşmaydi, `СтрПодобна…` satrning bir qismi mos kelsa ham `Истина` qaytaradi (butun satr uçun `^…$`).
Vaqt zonalari (`src/zones.rs`): `УниверсальноеВремя`, `МестноеВремя`, `СмещениеСтандартногоВремени`, `ЧасовойПоясСеанса` va boşqalar; nom `Asia/Tashkent` yoki `GMT+5`. Linux va macOS'da tizim bazasi, Windows'da dastur içidagisi işlatiladi.
`Формат`: `ЧФ` (son matn içida: `ЧФ=Ч%`), `ЧВН` (oldidagi nollar), çorak va `tt`. Notaniş kalit natijani özgartirmaydi.

Har bir obyekt jadvalida qator versiyasi (`ВерсияДанных`) va oxirgi özgartirgan odam bor. Obyekt oçilgandan keyin uni boşqa odam özgartirsa, modulda xato çiqadi, `Прочитать()` dan keyin yozsa böladi. Oynada xato örniga ikki özgariş soliştiriladi (`src/clash.rs`): faqat bir kişi özgartirgan maydon özi olinadi, ikkalasi özgartirganini odam tanlaydi. Jadval qismi butunlay bir tomondan olinadi, qatorma-qator birlaştirilmaydi.

`Заблокировать()`, `Разблокировать()`, `ЗаблокироватьДанныеДляРедактирования`, `РазблокироватьДанныеДляРедактирования` işlaydi (`src/holds.rs`): uşlab turilgan obyektni boşqa seans yoza va öçira olmaydi, xatoda kim uşlagani aytiladi. Uşlaş seans bilan birga tugaydi: dastur birdan öçsa, 90 soniyadan keyin böşaydi. Farqlar: formalar obyektni özi uşlamaydi (örniga soliştiriş oynasi bor); kalit faqat havola böla oladi, registr yozuvi emas; oynasiz işlayotgan dastur tranzaksiya içida birinçi marta uşlasa, uşlaş faqat şu dasturda hisobga olinadi.
Havolalar (`src/uses.rs`): `НайтиПоСсылкам`, `НайтиПомеченныеНаУдаление`, `УдалитьОбъекты`. Oxirgisi boşqa joyda işlatilayotgan obyektni öçirmaydi va joylarini jadvalga yozadi. `Объект.Удалить()` tekşirmasdan öçiradi, 1C'dagi kabi. Mustaqil registr yozuvi uçun `Данные` ustunida ölçovlar strukturasi turadi. Qidiruv hozirça indekssiz, katta bazada sekin bölişi mumkin. Qidiruv har jadvalni bir marta öqiydi. Har bir havola ustuniga indeks ölçab körildi: 1 million qatorli jadval 126 dan 232 MB ga, yoziş 18 dan 41 soniyaga oşdi, qidiruv esa indekssiz ham 0,15 soniya, şuning uçun indeks qöyilmadi.

Parol: bir ismga ketma-ket 5 marta xato terilsa, keyingi uriniş 5, 10, 20, 40, söng 60 soniya kutadi. Töğri parol ham kutadi. 15 daqiqa jim tursa yoki administrator foydalanuvçini qayta saqlasa, hisob noldan boşlanadi.
Registr menejeri: `Остатки`, `Обороты`, `Выбрать`, `ВыбратьПоРегистратору`; natija ustunlari ölçov va resurs nomi bilan çiqadi (1C bilan soliştirilmagan).

## Foydalanuvçilar va huquqlar

Foydalanuvçisi yöq baza töliq huquq bilan oçiladi. Foydalanuvçilar `ПользователиИнформационнойБазы` orqali yaratiladi, kamida bittasida `Администрирование` bölişi şart.
Parol saqlanmaydi, faqat tuzlangan sekin xeş (PBKDF2-HMAC-SHA256, 600 000 aylaniş). Buyruq qatorida `--user Имя`, parol `REGISTR_PASSWORD` dan yoki standart kiritişdan.
Obyekt sahifasi (`studio/src/object.rs`, maketi `docs/obyekt.html`): konfiguratorda spravoçnik, hujjat, registr, röyxat va konstantaning nomi, maydonlari, jadvallari va xossalari şu yerda özgaradi. Yangi maydon oxirgi böş qatorga nom yozib Enter bosiş bilan qöşiladi, turi nomiga qarab taxmin qilinadi. Ctrl+Z, Ctrl+Y, Ctrl+S işlaydi. Daraxtdagi «+» yangi obyekt oçadi, «…» nusxa oladi, qayerda işlatilişini körsatadi, öçiradi. Hozirça faqat XML papka özgartiriladi, EDT va .cf faqat köriladi.

Maydon nomi özgarib saqlansa, «Заменить старое имя?» oynasi eski nom işlatilgan joylarni körsatadi. Birinçi röyxatda aynan şu maydon ekani turlardan bilingan joylar belgilangan turadi, ikkinçisida faqat nomi bir xil bölganlari belgilanmagan. Sörovda natija nomi saqlanadi: `Т.Цена` örniga `Т.Стоит КАК Цена` yoziladi, şuning uçun natijani öqiydigan kod özgarmaydi. Obyekt nomi özgarsa modul va sörovlardagi nomi ham özgaradi. Tekşiruv: `tests/names.rs` savdo konfiguratsiyasidagi har bir nomni özgartirib, hisobotlar avvalgidek çiqişini soliştiradi.

F5 dan oldin konfigurator bazani soliştiradi. Nom yoki tur özgargan, maydon olib taşlangan bölsa «База будет изменена» oynasi har bir özgarişni va neçta qiymat mos kelmasligini aytadi. Fayl bazaning nusxasi yoniga `<nom>.копия-<vaqt>.db` bölib yoziladi. Olib taşlangan maydon ma'lumoti bazada qoladi va maydon qaytsa u ham qaytadi. Baza qaysi maydon qaysi ustunda turganini `_Структура` jadvalida eslab qoladi, şuning uçun şu versiyada hali bir marta ham oçilmagan bazada nom özgarişi bilinmaydi.

Kiriş oynasi (`studio/src/login.rs`, maketi `docs/kirish.html`): foydalanuvçisi bor baza oçilganda çiqadi, `REGISTR_USER` va `REGISTR_PASSWORD` töğri bölsa çiqmaydi. Parol alohida oqimda
tekşiriladi, xotiradan öçiriladi va heç qayerga yozilmaydi; oxirgi foydalanuvçining faqat nomi `users.txt` da (bazalar röyxati yonida) turadi. Hisobotlar ham şu foydalanuvçi huquqida tuziladi.
Iş oynasida odam belgisi «Сменить пользователя» ni beradi. Konfigurator parol söramaydi: u bazani oçmaydi, faqat konfiguratsiya fayllari bilan işlaydi.

Foydalanuvçilar oynasi (`studio/src/access.rs`, maketi `docs/foydalanuvchilar.html`): `Администрирование` huquqi bor kişiga iş oynasining çap pastki belgisida çiqadi. «Пользователи»: ism, rollar, qaysi bölimlarni körişi, parol, kirişi mumkinligi, oxirgi kirgan vaqti (`_Входы` jadvali). Bazada foydalanuvçi bölmasa birinçi qöşilgani administrator böladi va şu oynada işini davom ettiradi; oxirgi administratorni öçirib yoki yopib bölmaydi. Yangi huquqlar foydalanuvçining keyingi kirişida kuçga kiradi.
«Сейчас работают» (`src/sessions.rs`): har bir iş oynasi `_Сеансы` jadvalida turadi, 90 soniya jim qolgan yozuv yöqolgan hisoblanadi. «Завершить» bosilsa narigi dastur bir neça soniyada xabar çiqaradi va 20 soniyadan keyin yopiladi, yozilmagan narsa yöqoladi. Koddan: `ПолучитьСеансыИнформационнойБазы()`, `НомерСеансаИнформационнойБазы()`, `ИмяПользователя()`, `ИмяКомпьютера()`. Buyruq qatoridagi `registr call` va boşqa buyruqlar bu röyxatda körinmaydi.

Yadro qismi (`src/login.rs`) oynaga boğliq emas: notöğri ism, parol yoki kirişi yopiq foydalanuvçiga bitta javob beriladi, parol `{:?}` ga ham yozilmaydi. Test: `tests/login.rs`.

Rollar `Roles/X/Ext/Rights.xml` dan öqiladi: huquqlar birlaşadi, çeklovlar ИЛИ bilan qöşiladi, çeklovsiz rol barça qatorlarni oçadi. Çeklov yadroda işlaydi: içki
sörovlar, virtual jadvallar, havola orqali olingan maydonlar, jadval qismlari, röyxatlar va hisobotlar. Çeklangan registrda oylik jamlar işlatilmaydi, yozuvlar öqiladi.
`РАЗРЕШЕННЫЕ` bölmasa taqiqlangan qatorga tekkan sörov «Нарушение прав доступа!» beradi (sörov ikki marta bajariladi). Tuşunilmagan çeklov taqiqlaydi.
Yozişda qator özgarişdan oldin ham, keyin ham tekşiriladi. Yangi kod modul uçun jadval öqisa `look`/`fetch` işlatsin, `select`/`read` huquqni tekşirmaydi.

Hali yöq: jurnallar va ketma-ketlik çegaralari uçun qator çeklovi (xato beradi), konfiguratsiyaning öz formalarida rekvizitlarni yaşiriş.
Taxminlar: imtiyozli rejim uni yoqqan metod bilan tugaydi; avtotöldiriladigan СКД töplami va dinamik röyxat `РАЗРЕШЕННЫЕ` yozilgandek işlaydi.

## Перерасчёты

Sörovda `РегистрРасчета.X.Y` (Y: перерасчёт nomi), kodda `РегистрыРасчета.X.Перерасчеты.Y.СоздатьНаборЗаписей()`. Yozuv ikki holda özi paydo böladi: boşqa yozuvning haqiqiy
amal davri özgarsa yoki baza davri içida ведущий вид расчёта özgarsa. Registratorning töplami qayta yozilsa, uning kutayotgan yozuvlari öçadi.
Taxminlar: avtomatik töldirişda töplam moduli çaqirilmaydi; ведущие данные berilmagan ölçov şart qöşmaydi; разрезlarda bazasi yöq yozuv `NULL` va 0 bilan qoladi;
XML dagi `RegisterDimension` va `LeadingRegisterData` nomlari xotiradan yozilgan.

## Planlar obmeni

Plan tarkibidagi (`Content`) har obyektga `<jadval>_Изменения` jadvali oçiladi: `Узел`, `НомерСообщения` (yuborilmagunça NULL) va kalit — havola,
registrator yoki mustaqil ma'lumot registrining «asosiy otbor» (`MainFilter`, `MainFilterOnPeriod`) maydonlari; asosiy otbor yöq bölsa butun registr bitta
özgariş. Sörovda `Справочник.X.Изменения`. Yoziş va öçirişda özgariş `Авторегистрация = Разрешить` bölgan planlarning hamma tugunlari uçun
(ЭтотУзел va `ОбменДанными.Отправитель` dan taşqari) röyxatga olinadi; `ОбменДанными.Получатели` (`АвтоЗаполнение`, `Добавить`) röyxatni özi belgilaydi.
Konstanta öz menejeri yozilganda röyxatga olinadi. `ЗарегистрироватьИзменения(Узел|Массив, Данные)`: obyekt, havola, набор записей, менеджер записи,
менеджер значения, `УдалениеОбъекта`, metama'lumot obyekti (bazadagi hammasi), massiv; `ПланыОбмена` da ham, `ПланыОбмена.X` da ham.
`ВыбратьИзменения(Узел, Номер[, Отбор])` tugunning hamma özgarişiga (oldin yuborilgan, lekin tasdiqlanmaganlariga ham) şu raqamni qöyadi;
`Получить()` obyekt, öçirilgan uçun `УдалениеОбъекта`, kalit böyiça öqilgan набор yoki менеджер значения qaytaradi. Yuborilgandan keyin yana
özgargan obyektning raqami NULL ga qaytadi. `УдалитьРегистрациюИзменений(Узел, Номер)` şu raqamgaça yuborilganlarni öçiradi; `Данные` bilan — şu
özgarişni, parametrsiz — tugunning hammasini. Testlar: `tests/exchange.rs` (ikki baza orasida töliq almaşinuv ham).

Xabar: `ЗаписьСообщенияОбмена.НачатьЗапись` tugunning `НомерОтправленного` ini oşiradi va `<Message xmlns="http://www.1c.ru/e1c/exchange"><Header>`
(`ExchangePlan`, `To`, `From`, `MessageNo`, `ReceivedNo`) `<Body>` yozadi; `ЧтениеСообщенияОбмена.НачатьЧтение` sarlavhani tekşiradi (plan, `To` = ЭтотУзел kodi,
`From` tuguni bor, raqam `НомерПринятого` dan katta), `ЗакончитьЧтение` jönatuvçi tugunga `НомерПринятого` yozadi. Obyekt XML da `<CatalogObject.X xmlns="…/current-config">`,
standart maydonlar inglizça (`Ref`, `Code`, `Description`, `LineNumber`, `Recorder`…), jadval qismi `<Row>`, набор `<Filter>` va `<Record>`, bir neça turli maydon `xsi:type`,
Неопределено `xsi:nil`; `ПрочитатьXML` dan çiqqan obyekt bazada bölsa yangilanadi, bölmasa öşa havola bilan qöşiladi.

`ВыборкаИзменений` tartibi: plan tarkibi böyiça, içida kalit böyiça (1C dagi tartib noma'lum).

Hali yöq: РИБ (`ГлавныйУзел`, `УстановитьГлавныйУзел`, konfiguratsiya özgarişlarini yuboriş), ketma-ketlik va перерасчёт tarkibda,
XDTO va `СериализаторXDTO`, ЗаписьXML da `Отступ`, ЧтениеXML da atributlar böyiça yuriş (`ПервыйАтрибут`).
Taxminlar (hujjatlarda topilmadi yoki xotiradan): XML çiqarmadagi `Content/Item/Metadata/AutoRecord`, `MainFilter`, `MainFilterOnPeriod` nomlari; obyekt va xabarning XML
şakli xotiradan, haqiqiy 1C bilan soliştirilmagan; `ЗарегистрироватьИзменения` havolani ham qabul qiladi; ЭтотУзел uçun röyxatga oliş xato; röyxatga oliş huquq tekşirmaydi;
asosiy otbor maydoni otborda bölmasa kalit yozuvlardan olinadi; hujjat harakatlari hujjatning `Отправитель` ini oladi; `ОтменитьЗапись` `НомерОтправленного` ni qaytaradi;
qabul qilingan raqamdan katta bölmagan xabar xato beradi; `ПрочитатьXML` dan keyin öquvçi keyingi elementda turadi (oraliq böşliqlar ötkaziladi).

## Registr jamlari

Har jamğarma registri yonida `<jadval>_Итоги` bor: oy, harakat turi va ölçovlar böyiça yiğindi. Eski bazada u birinçi oçilişda quriladi.
`РегистрыНакопления.X.ПересчитатьИтоги()` uni qaytadan hisoblaydi, `REGISTR_NO_TOTALS=1` sörovlarni jamlarsiz bajaradi (soliştiriş uçun).
Bazaga eski Registr bilan yozilgan bölsa, jamlarni qayta hisoblaş kerak.

Buxgalteriya registrida `<jadval>_Итоги` oy, tomon (debet yoki kredit), hisob, subkontolar va ölçovlar böyiça yiğiladi. Korrespondensiyali
registrda yana `<jadval>_ИтогиСчетов` bor: ikki hisob orasidagi aylanmalar, subkontosiz (hisob tahlili va ОборотыДтКт uçun). Qarama-qarşi
hisobning subkontosi söralsa, provodkalarning özi öqiladi. 1 million provodka, 3 yil, 500 mijoz, SQLite (jamlarsiz va jamlar bilan, ms):
bir mijoz qoldiği 834 va 71; hisoblar qoldiği 3246 va 149; mijozlar qoldiği sanaga 4980 va 261; 8 oylik aylanma-qoldiq 6094 va 166;
oylar böyiça aylanma 1496 va 62; korrespondensiya 1497 va 28; oylar böyiça qoldiq va aylanma 7379 va 176. Ölçaş: `cargo test --release --test totals a_million_entries -- --ignored --nocapture`.

Jamğarma registri: 1 million yozuv, 3 yil, 500 tovar, 2 ombor (`cargo test --release --test totals -- --ignored --nocapture`), millisekund:

| Sörov | SQLite, jamlarsiz | SQLite | PostgreSQL, jamlarsiz | PostgreSQL |
| --- | ---: | ---: | ---: | ---: |
| bitta tovar qoldiği | 4,1 | 0,1 | 2,2 | 0,4 |
| hamma qoldiqlar | 2034 | 41 | 238 | 63 |
| sakkiz oy aylanmasi | 267 | 33 | 127 | 49 |
| qoldiq va aylanma | 2454 | 86 | 268 | 79 |
| bir oy, kunlar böyiça | 2638 | 164 | 1042 | 674 |

## Fayl bazasi nega SQLite

Fayl rejimidagi baza SQLite, server rejimida PostgreSQL. 25.12.2026 da 1 million registr yozuvi (hujjatda 10 qator, uç indeks) bilan soliştirildi, millisekund:

| Iş | SQLite 3 | Turso 0.8 (Rust) | redb 5 (Rust) | DuckDB 2.0 | Bizning ustunli nusxa |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 million yozuvni yoziş | 6129 | 17796 | 3822 | 289 (SQL içida) | 323 (SQLite'dan öqiş) |
| bitta hujjatni qayta ötkaziş | 0,33 | 1,6 | 0,93 (diskka kutib) | 12 | - |
| havola böyiça bitta öqiş | 0,003 | 0,017 | 0,001 | 0,59 | - |
| bir yil, tovarlar böyiça | 210 | 266 | 133 (qölda kod) | 21 | 1,6 |
| hammasi, oy va ombor böyiça | 619 | 659 | 155 (qölda kod) | 9 | 3,0 |

Bu taxminiy soliştiruv: SQLite, Turso va redb Rust dasturidan, DuckDB esa Python orqali ölçandi, commit paytida diskka kutiş hammasida bir xil emas. Turso bizga kerakli öz funksiyalarimiz, saralaş qoidamiz va `WITHOUT ROWID` da özgartirişni
hali qöllamaydi. redb da SQL yöq. DuckDB analitikada tez, lekin har hujjatda sekin va kutubxonasi 69 MB. ClickHouse server uçun. Şuning uçun yozuv SQLite'da, analitika `src/columns.rs` da.

Ustunli nusxa: registr oyma-oy bölaklarda, faqat söralgan ustunlar bilan xotirada turadi. Har yoziş öz oyining versiyasini (`_Колонки`) şu tranzaksiyada özgartiradi, şuning uçun boşqa dastur yozgani darhol körinadi, bekor qilingan hujjat iz
qoldirmaydi. Yozuv 20 000 dan köp bölib, oylik jamlar yetmasa yoki ular yozuvlardan kam farq qilsa, özi işga tuşadi. `REGISTR_COLUMNS=0` öçiradi, `1` doim yoqadi, `REGISTR_COLUMNS_MB` xotira çegarasi (512). Qator huquqi çeklangan foydalanuvçi yozuvlarning özidan
öqiydi. Hozirça faqat jamğarma registrlarining virtual jadvallari va SQLite.

| Sörov, 1 million yozuv, ms | yozuvlardan | oylik jamlardan | ustunli nusxadan |
| --- | ---: | ---: | ---: |
| hamma qoldiqlar | 971 dan 1878 gaça | 29 | 11 |
| sakkiz oy aylanmasi | 192 | 24 | 6 |
| qoldiq va aylanma | 1519 dan 2412 gaça | 68 | 13 |
| bir oy, kunlar böyiça | 1467 dan 2367 gaça | 151 | 104 |

Birinçi sörov nusxani yiğadi: 1 million yozuvga 0,4 soniya.

Indekslar: havola, kod, raqam va sana, nom, ota, egasi, registrning ölçovlari, davri va registratori, hamda konfiguratsiyada «Индексировать» belgilangan maydonlar. Kundalik iş tezligi: `cargo test --release --test speed -- --ignored --nocapture`
(50 000 tovar, 3000 hujjat): yangi tovar 0,02 ms, 10 qatorli hujjatni ötkaziş 0,9 ms, kod yoki nom böyiça topiş 0,01 ms, söz böyiça qidiriş 9 ms.

## Метаданные

`Метаданные` va obyektning `Метаданные()` metodi: töplamlar, rekvizitlar, jadval qismlari, turlar, rollar, tillar, maketlar, `НайтиПоПолномуИмени`, `НайтиПоТипу`.
Obyekt fayldagi boşqa xossalar (masalan `Проведение`) hali öqilmaydi va xato beradi.

## Buyruqlar va foydalanuvçi sozlamalari

Umumiy buyruqlar (`ОбщиеКоманды`) va obyekt buyruqlari bölim panelida, parametrlilari esa röyxat va formaning «Ещё» menyusida özi çiqadi. Huquq, `CommandInterface` va funksional opsiyalar hisobga olinadi (`src/commands.rs`).
Sozlamalar bazada, `_Настройки` jadvalida: `ХранилищеОбщихНастроек`, `ХранилищеСистемныхНастроек`, `ХранилищеВариантовОтчетов` va boşqalar, `Сохранить`, `Загрузить`, `Удалить`, `Выбрать`. Boşqa kompyuterdan kirgan odam öz sozlamalarini köradi.
Forma `AutoSaveDataInSettings` bilan belgilangan rekvizitlarini eslab qoladi. Kompyuterdagi eski hisobot variantlari birinçi oçilişda bazaga ötadi.

## JSON, XML va matn

- `ПрочитатьJSON(Чтение, ВСоответствие)`, `ЗаписатьJSON(Запись, Значение)`, oqimli `ЧтениеJSON` va `ЗаписьJSON`. Sonlar `Decimal` bölib qoladi.
- `ЧтениеXML`, `ЗаписьXML`, `СериализаторXDTO`, `XMLСтрока`, `XMLЗначение`. DOM va `ФабрикаXDTO` hali yöq.
- `ЧислоПрописью`, `ПредставлениеПериода`, `Формат`: rus, özbek, ingliz tilida. Til foydalanuvçining `Язык` xossasidan olinadi.
- `ВызватьИсключение(Текст, Категория, Код, Дополнительно, Причина)`; `ИнформацияОбОшибке().Причина` zanjirni beradi.

## Ştrix-kod, skaner, çek printeri

1C'da buning uçun taşqi komponenta kerak, Registr'da platformaning özida, Linux va Windows'da bir xil kod.

```bsl
Рис.Картинка = НарисоватьШтрихкод("QR", "https://example.ru/чек");   // EAN13, EAN8, Code128, GS1-128, Code39, ITF14, DataMatrix, GS1DataMatrix

&НаКлиенте
Процедура ВнешнееСобытие(Источник, Событие, Данные)                  // skaner öqigan kod
КонецПроцедуры

Чек = Новый ПринтерЧеков("192.0.2.10:9100", 80);                     // tarmoq, COM-port yoki /dev/usb/lp0
Чек.ДобавитьТабличныйДокумент(Т);
Чек.Отправить();
```

Klaviatura kabi işlaydigan skaner özi taniladi: belgilar orasi 30 ms dan kam, kamida 4 belgi, oxirida Enter. COM-portdagi skaner: `Порт.ПодключитьСобытия()`.
Haqiqiy skaner va çek printerida hali sinalmagan. Hodisa faqat konfiguratsiyaning öz formalariga keladi.

## Jurnal, qidiruv indeksi, operativ ötkaziş

- Jurnal (`src/journal.rs`): `ЗаписьЖурналаРегистрации`, `ВыгрузитьЖурналРегистрации`, `ОчиститьЖурналРегистрации`. Kiriş, yoziş, ötkaziş, xato va fon vazifalari özi yoziladi. Fayl bazada u alohida `baza.db.events` faylida, PostgreSQL'da `_Журнал` jadvalida. Bekor bölgan tranzaksiya hodisalari ham qoladi. Nusxa olganda bu fayl alohida köçiriladi.
- Qidiruv indeksi (`src/find.rs`): 20 000 qatordan katta jadvalda birinçi qidiruvdan keyin fonda quriladi. 1 000 000 tovarda noyob söz 25-261 ms da topiladi (indekssiz 0,56-2 s). Juda köp qatorga mos keladigan sözda foyda yöq, taxminan 1 s. `REGISTR_FIND=0` öçiradi, `1` doim yoqadi. Baza hajmi oşadi: uç jadval uçun 750 dan 1047 MB ga.
- «Провести» bugungi hujjatni operativ ötkazadi va vaqtini hozirgi qiladi, ötgan sanadagi hujjat öz vaqtida qoladi. `ПолучитьОперативнуюОтметкуВремени`, `РежимПроведенияДокумента`.

## Oyna tili

Sozlamalar (çap pastda) içida `Язык окна`: Авто, Русский, Özbekça, English. Avto: avval foydalanuvçining `Язык` xossasi, keyin tizim tili. Matnlar `src/tr.txt` da: bir qatorda rusça, özbekça, inglizça.
Konfiguratsiyaning öz matnlari (sinonimlar) foydalanuvçi tilida bölsa şu tilda çiqadi. Yadroning 900 ga yaqin xato matni hozirça rusça.

## HTTP, ZIP, poçta

- Mijoz: `HTTPСоединение`, `HTTPЗапрос`, `HTTPОтвет`, `ИнтернетПрокси`. TLS sertifikati doim tekşiriladi, bir qadam köpi bilan 180 soniya kutadi.
- Servis: `registr http <konfiguratsiya> <baza> [manzil]`, standart `127.0.0.1:8080`. `HTTPServices/*.xml` marşrutlari, baza foydalanuvçisi bilan kiriş, har metodga huquq. TLS yöq: taşqariga oçişdan oldin oldiga proksi qöying.
- `ЗаписьZipФайла`, `ЧтениеZipФайла`, `ХешированиеДанных`, `ПотокВПамяти`, `ФайловыйПоток`, `БуферДвоичныхДанных`.
- `ИнтернетПочта`: SMTP orqali yuboriş. Öqiş (POP3, IMAP) hali yöq.
- `registr start <konfiguratsiya> <baza>`: konfiguratsiyaning birinçi işga tuşiş işlovlarini oynasiz bajaradi.

## DOM, XDTO, sörov sxemasi, Асинх

- `src/dom.rs`, `src/xpath.rs`, `src/html.rs`: XML va HTML daraxti, XPath, XSL. Taşqi entity öqilmaydi, çuqurlik va hajm çeklangan.
- `ФабрикаXDTO` konfiguratsiyaning XDTO paketlaridan quriladi va qiymatlarni tekşiradi.
- `src/qschema.rs`: `СхемаЗапроса` sörovni qismlarga ajratadi va qaytadan matnga yozadi.
- `src/wait.rs`, `src/later.rs`: `Асинх` usul `Ждать` da töxtab turadi, oyna işlayveradi. Parametrlar qiymat böyiça ötadi.

## Tezlikni ölçaş

`REGISTR_PROFILE=<fayl>` seans tugaganda har bir usul, sörov va baza buyruğining çaqiruvlari soni, öz vaqti va töliq vaqtini yozadi. Til tezligi sinovi:
`cargo test --release --test pace -- --ignored --nocapture`, `PACE=<söz>` bittasini tanlaydi.

## Paketlar

`packaging/make.sh linux x86_64 0.1.0 target/release studio/target/release` `.deb` va `.tar.gz` yasaydi, `windows` esa zip va örnatuvçi. Natija `dist/` da.
Örnatilgan fayllar öçirilganda bazalar joyida qoladi. Naşr uçun paket CI da yiğiladi: şu kompyuterda yiğilgani faqat yangi Linux'da (glibc 2.39) işlaydi.

## Röyxat, printer, jurnal, boş sahifa

- Röyxat (`src/feed/tally.rs`, `studio/src/list/bar.rs`): filtrlar sörovning öziga qöşiladi, xotirada saralanmaydi. Jami faqat filtr yoki qidiruv yoqilganda sanaladi; narx, kurs va foiz nomiga qarab qöşilmaydi, sarlavha menyusidan özgartiriladi. Öçirişga belgilanganlar jamiga kirmaydi.
- Hisob ustuni: kalkulyator tugmasi, ikki ustun va amal. Çop etiş: Ctrl+P, 50 000 qatorgaça.
- Ikonkalar `studio/src/signs.rs` da: maydon nomi (rus, özbek, ingliz) va turiga qarab tanlanadi.
- Printer: `studio/src/preview.rs`; tanlov printer va hujjat turi böyiça eslab qolinadi.
- Jurnal oynasi `ЖурналРегистрации` yoki `Администрирование` huquqi borlarga körinadi.

## Server sifatida

Örnatiş, konteyner, nginx va nusxa oliş: [ornatish.md](../ornatish.md). Özgaruvçilar: `REGISTR_HTTP_PROXY` (işonçli proksilar), `REGISTR_HTTP_STOP` (töxtaşda kutiş, soniya),
`REGISTR_PASSWORD_FILE`, `REGISTR_NEW_PASSWORD_FILE`, `REGISTR_PG_PASSWORD` va `_FILE`. Tekşiruv: `registr health [manzil]`, `/healthz`.

## Hozirça yöq

Ilova serveri. Töliq röyxat va iş tartibi: [TODO.md](../../TODO.md); 1C imkoniyatlari tahlili: [docs/1C-ANALIZ.md](../1C-ANALIZ.md); har biri uçun yaxşiroq yeçim: [docs/reja-1.md](../reja-1.md) va [docs/reja-2.md](../reja-2.md).
Qöllab-quvvatlanmagan narsa xato beradi.

Hujjatlarda topilmagan, taxmin bilan qilingan joylar (haqiqiy 1C bilan soliştiriş kerak): `ДвиженияИГраницыПериода` faqat davr boşidagi qatorni qöşadi; `ПЕРИОДАМИ` qöşgan davrlar
faqat «Все» bilan körinadi; `ПоГруппировкам` da ierarxiya qatorlari elementlar bilan bir röyxatda keladi; hisobda yöq subkonto yozilsa xato beriladi;
faqat aylanma subkontosi ОстаткиИОбороты jadvalida ham `NULL`; haqiqiy amal davri butun kunlar bilan va oxirgi kunning 23:59:59 da tugaydi;
amal davri böyiça baza grafik soatlariga mutanosib olinadi; `edtconv` 0.7.12 ketma-ketliklarni .cf fayliga hali yozmaydi.

Litsenziya: [MIT](../../LICENSE-MIT) yoki [Apache-2.0](../../LICENSE-APACHE), tanlaş sizdan.
