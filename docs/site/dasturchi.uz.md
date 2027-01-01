Noldan işlaydigan konfiguratsiyagaça. Har bobda faqat kerakli narsa va işlaydigan kod.

## Birinçi konfiguratsiya

Registr'da öz formatimiz yöq. Konfiguratsiya oddiy papka: obyektlar XML'da, kod `.bsl` faylda. Uni 1C ham, Git ham, matn muharriri ham öqiydi.

1. `registr-studio` ni oçing, röyxatga konfiguratsiya va baza qöşing.
2. Konfiguratorni oçing. Çapda obyektlar daraxti, örtada kod yoki forma, pastda xatolar.
3. Obyekt qöşing, saqlang va bazani oçing: jadvallar özi yaratiladi.

Namuna: `examples/savdo`. Unda spravoçnik, hujjat, registr, hisobot, HTTP servis va rollar bor. Öz işingizni şu nusxadan boşlaş osonroq.

```sh
registr meta  examples/savdo              # nima öqildi
registr check examples/savdo              # kod va sörov xatolari
registr check examples/savdo --standards  # standartga mos emas joylar
```

### 1C'dan kelgan konfiguratsiya

`.cf` fayl ham, XML papka ham oçiladi. Faqat özingiz işlatişga huquqi bor konfiguratsiyani oçing. Nima bir xil va nima hali yöqligi: [1C bilan farqlar](/diff.html).

## Obyektni tanlaş

Avval savolni bering, keyin obyektni tanlang.

| Savol | Obyekt | Misol |
|---|---|---|
| Kim, nima, qayerda? | Spravoçnik | Tovar, mijoz, ombor |
| Nima böldi va qaçon? | Hujjat | Sotuv, kirim, tölov |
| Qança bor, qança aylandi? | Jamğarma registri | Qoldiq, savdo, qarz |
| Şu kunda qiymati qanday edi? | Ma'lumot registri | Narx, kurs |
| Özgarmas qisqa röyxatmi? | Sanab ötiş | Tölov turi |
| Butun baza uçun bitta qiymatmi? | Konstanta | Taşkilot nomi |

### Uçta qoida

- Miqdor va pulni hujjatdan emas, registrdan oling: [M-2](/standards/m-2.html).
- Hisoblanadigan narsani saqlamang. Istisno: hujjat summasi, uni röyxatda köp körsatadi.
- Qidiriladigan rekvizitga indeks qöying: artikul, ştrix-kod, taşqi raqam.

## Hujjatni ötkaziş

Hujjat nima bölganini yozadi, registr esa natijani saqlaydi. Orada `ОбработкаПроведения` turadi.

1. Tovar va omborni qulflang, keyin qoldiqni öqing.
2. Yetmasa, qaysi qatorda qança yetmasligini ayting va `Отказ = Истина` qiling.
3. Yetsa, yozuvlarni qöşing: ularni platforma özi yozadi.

```bsl
Процедура ОбработкаПроведения(Отказ, РежимПроведения)
  Движения.ОстаткиТоваров.Записывать = Истина;
  
  Для Каждого СтрокаТовара Из Товары Цикл
    Движение            = Движения.ОстаткиТоваров.ДобавитьПриход();
    Движение.Период     = Дата;
    Движение.Товар      = СтрокаТовара.Товар;
    Движение.Склад      = Склад;
    Движение.Количество = СтрокаТовара.Количество;
    Движение.Стоимость  = СтрокаТовара.Сумма;
  КонецЦикла;
КонецПроцедуры
```

Töliq misol, qulf va özi tuşgan narx bilan: `examples/savdo/Documents/Реализация`. Nega avval qulf: [M-3](/standards/m-3.html).

> !Bazani qölda tuzatmang. Jami summalar yozuvlarga mosligini `registr check <konfiguratsiya> <baza>` körsatadi, `--repair` qayta hisoblaydi.

## Sörovlar

Sörov tili 1C'niki bilan bir xil. Matni `Новый Запрос("` içida, bir qadam içkarida turadi, muharrir uni sörov ranglarida körsatadi.

```bsl
Запрос = Новый Запрос("
  |ВЫБРАТЬ
  |  Остатки.Товар КАК Товар,
  |  Остатки.КоличествоОстаток КАК Количество
  |ИЗ
  |  РегистрНакопления.ОстаткиТоваров.Остатки(
  |    ,
  |    Склад = &Склад) КАК Остатки
  |");

Запрос.УстановитьПараметр("Склад", Склад);

Выборка = Запрос.Выполнить().Выбрать();
```

### Tez işlaşi uçun

- Siklda sörov yöq: [S-1](/standards/s-1.html).
- Virtual jadval şarti qavs içida: [S-2](/standards/s-2.html).
- Faqat kerakli ustunlar: [S-4](/standards/s-4.html).

### Ölçaş

```sh
registr fill    examples/savdo sinov.db --rows 100000   # öylab topilgan ma'lumot
registr measure examples/savdo sinov.db                 # röyxat, qidiruv, hisobot vaqti
```

Boş bazada hamma narsa tez. Köp ma'lumotda ölçanmagan sörovni tayyor deb hisoblamang.

## Formalar

Forma ikki qismdan iborat: mijozda oyna, serverda ma'lumot. Har protsedura qayerda işlaşi yozib qöyiladi.

```bsl
&НаКлиенте
Процедура ТоварыКоличествоПриИзменении(Элемент)
  СтрокаТовара       = Элементы.Товары.ТекущиеДанные;
  СтрокаТовара.Сумма = СтрокаТовара.Количество * СтрокаТовара.Цена;
КонецПроцедуры
```

- Arifmetika va körinişni mijozda qiling: serverga boriş kerak emas.
- Serverga bir marta, hamma kerakli narsa bilan boring: [O-1](/standards/o-1.html).
- Bir soniyadan uzoq iş fonda ketsin: [O-2](/standards/o-2.html).

Formani sinaş uçun oyna şart emas:

```sh
registr forms --press examples/savdo sinov.db   # har formani oçadi va tugmalarini bosadi
```

## Huquqlar

Rol nima qilişga ruxsat borligini aytadi. Foydalanuvçida bir neça rol bölişi mumkin, huquqlar qöşiladi.

1. Lavozimga qarab rol oçing: sotuvçi, omborçi, buxgalter.
2. Avval hammasini yoping, keyin kerakligini oçing.
3. Har rol bilan kirib köring.

```sh
registr user examples/savdo savdo.db Лола Продавец
REGISTR_USER=Лола registr forms examples/savdo savdo.db
```

`НаСервереБезКонтекста` va HTTP servisda ham huquq tekşiriladi: şu foydalanuvçi köra olmaydigan qatorni kod ham körmaydi, `УстановитьПривилегированныйРежим` yozilgan joydan taşqari. Uni qisqa va sababi bilan işlating.

## Sinovlar

Sinov oddiy eksport protsedura. Har biri tranzaksiyada işlaydi, u oxirida bekor qilinadi, şuning uçun bazada iz qolmaydi.

```bsl
// @Тест
Процедура ПустойСкладНеПродает() Экспорт
  Продажа                  = Документы.Реализация.СоздатьДокумент();
  Продажа.Дата             = ТекущаяДата();
  СтрокаПродажи            = Продажа.Товары.Добавить();
  СтрокаПродажи.Количество = 1;
  
  Попытка
    Продажа.Записать(РежимЗаписиДокумента.Проведение);
  Исключение
    // K-3: rad etilişi kutilgan
    Возврат;
  КонецПопытки;
  
  ВызватьИсключение "Продали то, чего нет";
КонецПроцедуры
```

```sh
registr test examples/savdo                      # vaqtinça bazada
registr test examples/savdo --junit natija.xml   # CI uçun
```

Har yuborişda şu tört buyruq yetadi: `check`, `check --standards`, `test`, `forms --press`. Xato bölsa çiqiş kodi 1.

## Özbekça kod

Kodni boşidan özbekça yozsa böladi: heç narsani yoqiş kerak emas, Registr rusça, inglizça va özbekça sözlarni bir xil tuşunadi. Bitta papkada uç tildagi modullar yonma-yon turaveradi.

```bsl
Funksiya OmbordagiQoldiq(Tovar, Ombor) Eksport
  Sorov = Yangi Sörov("
    |TANLA
    |  Qoldiqlar.КоличествоОстаток DEB Qoldiq
    |MANBA
    |  JamğarmaRegistri.ОстаткиТоваров.Qoldiqlar(
    |    ,
    |    Товар = &Tovar
    |      VA Склад = &Ombor) DEB Qoldiqlar
    |");
  
  Sorov.ParametrQöy("Tovar", Tovar);
  Sorov.ParametrQöy("Ombor", Ombor);
  
  Tanlov = Sorov.Bajar().Tanla();
  Agar Tanlov.Keyingi() Unda
    Natija = Tanlov.Qoldiq;
  AksHolda
    Natija = 0;
  AgarTamom;
  
  Qaytar Natija;
FunksiyaTamom
```

| Özbekça | Rusça |
|---|---|
| `Agar … Unda … AksHolda … AgarTamom` | `Если … Тогда … Иначе … КонецЕсли` |
| `Uçun Har … Içida … Sikl … SiklTamom` | `Для Каждого … Из … Цикл … КонецЦикла` |
| `Amal … AmalTamom`, `Funksiya … FunksiyaTamom` | `Процедура … КонецПроцедуры`, `Функция … КонецФункции` |
| `Qaytar`, `Eksport`, `Yangi` | `Возврат`, `Экспорт`, `Новый` |
| `TANLA … MANBA … QAYERDA` | `ВЫБРАТЬ … ИЗ … ГДЕ` |
| `GURUHLA BÖYIÇA`, `TARTIBLA BÖYIÇA` | `СГРУППИРОВАТЬ ПО`, `УПОРЯДОЧИТЬ ПО` |

Nomlar, satrlar va izohlar tarjima qilinmaydi. Nomingiz til sözi bilan bir xil bölsa, oldiga `@` qöying: `@Agar`.

1C özbekça sözlarni tuşunmaydi, unga berişdan oldin tarjima qiling: konfiguratorda «Yana» menyusidan «1C uçun çiqariş», yoki buyruq bilan:

```sh
registr translate savdo ru savdo-1c   # nusxa rusça, öz papkangiz özgarmaydi
registr translate savdo uz            # modullar joyida özbekçaga ötadi
```

Sörov bölagi alohida satrda tursa (`" QAYERDA …"`), buyruq uning joyini aytadi: uni özingiz tarjima qilasiz.

## Jamoa va Git

Konfiguratsiya matnli papka bölgani uçun Git bilan özi işlaydi.

1. Har iş uçun alohida şox.
2. Konfigurator özgarişni obyekt böyiça körsatadi, qator böyiça emas.
3. Ikki kişi bir obyektni özgartirsa:

```sh
registr merge . --branch narx-yangilash
registr compare savdo-eski savdo --report farq.html
```

Bir joyni ikkalasi özgartirgan bölsagina savol beriladi. Yöq obyektga havola qolsa, birlaştiriş töxtaydi.

## Muharrir plaginlari

Plagin oddiy BSL moduli. U muharrirga buyruq, tekşiruv yoki ranglar qöşadi. «Plaginlar» sahifasi çapdagi belgi bilan oçiladi: «Yangi plagin» işlaydigan namuna yaratadi.

```bsl
// Плагин: Подпись автора
// Описание: Ставит имя автора над методом
// Права: меняет модуль
// Клавиши: Ctrl+Alt+S

Процедура ПриНажатии(Редактор) Экспорт
  Подпись = "// " + Формат(ТекущаяДата(), "ДЛФ=D") + ", " + Редактор.Автор;
  Редактор.ВставитьСтрокуВыше(Подпись);
КонецПроцедуры
```

- Huquqlar fayl boşida yoziladi: `modulni öqiydi`, `modulni özgartiradi`, `internet: api.example.ru`. Odam ularni köradi va ruxsat beradi.
- Plagin alohida dastur bölib, xavfsiz rejimda işlaydi. Fayllar, dasturlar va boşqa saytlar unga yopiq, 30 soniyadan keyin töxtatiladi.
- `Процедура ПослеПроверки(Редактор) Экспорт` konfiguratsiya tekşiruvi yangi xato topganda çaqiriladi.
- Plagin özgartirgan hamma narsani bitta Ctrl+Z qaytaradi.

`Редактор` da bor:

| Nomi | Nima |
|---|---|
| `Текст`, `ВыделенныйТекст`, `ТекстСтроки`, `СловоПередКурсором` | öqiş va almaştiriş mumkin |
| `НомерСтроки`, `ИмяМетода`, `ИмяМодуля`, `Автор` | kursor qayerda va kim yozyapti |
| `ВставитьСтрокуВыше(Текст)`, `ВставитьСтрокуНиже(Текст)` | metod ustiga yoki kursor ostiga qator |
| `КоличествоСтрок()`, `ПолучитьСтроку(Номер)`, `ЗаменитьСтроку(Номер, Текст)` | qatorlar bilan işlaş |
| `Замечание(Номер, Текст)` | pastki röyxatdagi qator, bosilsa kodga olib boradi |
| `Настройка(Имя)` | odam yozgan qiymat; fayl boşida `// Настройка: Имя` yoki `// Секрет: Имя` qatori kerak |
| `ОшибкиПроверки()`, `ИменаМодулей()`, `ТекстМодуля(Имя)` | tekşiruv topgani va boşqa modullar |

## AI yordamçi

AI dasturi (Claude va boşqalar) bazani MCP orqali öqiydi, tanlangan foydalanuvçining huquqlari bilan.

```sh
REGISTR_USER=AI registr mcp /srv/conf /srv/registr.db
```

- Metama'lumotni, sörov natijasini va til spravoçnigini köradi. Heç narsa yozmaydi.
- Kod yozdirsangiz, natijani `registr check` va `--standards` bilan tekşiring: AI ham şu qoidalarga boğliq.
- Alohida, kam huquqli foydalanuvçi oçing.

> !AI körgan ma'lumot uning provayderiga ketişi mumkin. Taşqariga çiqmasligi kerak bölsa, `registr ask <konfiguratsiya> <baza> --set here <model>` bilan öz kompyuteringizdagi modelni tanlang.
