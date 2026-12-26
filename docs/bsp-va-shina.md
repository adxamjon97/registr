# БСП va 1С:Шина: Registr uçun nima olamiz

Sana: 2026-12-25. "Tekşirildi" deb yozilmagan gaplar manbadagi ma'lumot, özimiz sinamaganmiz.

## 1. БСП (Библиотека стандартных подсистем, xalqaro nomi SSL)

**Nima u:** tayyor quyi tizimlar kutubxonasi. УТ, Бухгалтерия, ЗУП va ERP uning ustiga qurilgan, şuning uçun БСП işga tuşmasa, ularning heç biri işga tuşmaydi.

**Litsenziya (tekşirildi):** УТ 11.4 içidagi `ОбщегоНазначения` modulining boşida "Attribution 4.0 International (CC BY 4.0)" deb yozilgan. Bu litsenziya muallifni körsatiş şarti bilan işlatiş, özgartiriş va tarqatişga, şu jumladan tijoratda, ruxsat beradi. УТ ning öz modullarida, masalan `ЗаказыСервер` da, bunday yozuv yöq.

Qoidalar:
- faqat boşida CC BY 4.0 yozuvi bor fayllar olinadi, har biri alohida tekşiriladi;
- mualliflik yozuvi özgartirilmaydi, özgartirgan joyimiz belgilanadi;
- metama'lumot (XML), rasm va şakllarda yozuv bölmasligi mumkin: ular olinişidan oldin БСП ning öz tarqatmasidagi litsenziya matni öqiladi;
- Registr yadrosi (Rust) БСП kodidan olinmaydi, u alohida litsenziyada qoladi.

**УТ 11.4 içidagi quyi tizimlar:** jami 60 ta (tekşirildi). Içida yana bölimlari borlari: jurnal tahlili, anketalar, biznes-jarayonlar, valyutalar, obyekt versiyalari, guruhiy özgartiriş, qöşimça hisobot va işlovlar, foydalanuvçilar işini tugatiş, rekvizitlarni taqiqlaş, kalendar, aloqa ma'lumoti, tartiblaş, ma'lumot almaşiş, konfiguratsiyani yangilaş, tezlikni baholaş, çop etiş, töliq matnli qidiruv, internetdan fayl oliş, foydalanuvçilar, prefikslar, servis modeli, poçta, fayllar, reja böyiça işlar, zaxira nusxa, xossalar, kiriş huquqi, jamlar.

**Tartib:**

| Bosqiç | Nima | Registr'da nima kerak |
| --- | --- | --- |
| 1 | БСП modullarini `registr parse` va `meta` dan ötkaziş, yetişmagan funksiyalar röyxati | R-1, R-2 |
| 2 | Базовая функциональность: `ОбщегоНазначения`, `СтандартныеПодсистемыСервер`, işga tuşiş | R-4, R-9, R-11, R-12, R-13, R-28, R-29 |
| 3 | Длительные операции, Регламентные задания | bor mexanizmlar ustida sinov |
| 4 | Пользователи, Управление доступом | R-54, R-61, `ХранилищеЗначения` (R-18) |
| 5 | Печать, Работа с файлами, Контактная информация, Свойства | R-44, R-48, R-64 |
| 6 | Обмен данными | R-65, R-66 |

## 2. 1С:Шина (integratsiya şinasi)

**Nima u:** alohida pullik dastur. Bir neça tizim (1C, sayt, CRM, SAP) bir-biriga töğridan-töğri emas, şina orqali xabar yuboradi. "1С:Предприятие.Элемент" texnologiyasida yozilgan, kodi yopiq: köçirilmaydi va dekompilyatsiya qilinmaydi.

**Nimalarga ulanadi (manbalar böyiça):** 1C ning "Сервисы интеграции" obyekti (platforma 8.3.17 dan, HTTP ustida), HTTP servislar, SOAP, AMQP va RabbitMQ, Kafka, JMS, JDBC orqali bazalar, fayl va FTP, poçta.

**Bizga nimasi kerak:** ikki narsa, ular alohida.

1. **Platforma tomoni:** `IntegrationService` metama'lumotini öqiş, kanallar, `СервисыИнтеграции.ВыполнитьОбработку()`, `Сообщение.Параметры`, `ПолучитьТелоКакПоток()`. Şunda şina bilan işlaydigan konfiguratsiya Registr'da ham oçiladi. УТ 11.4 da bunday obyekt 0 ta, demak u УТ ni töxtatib turmaydi.
2. **Özimizning oddiy şina:** yangi server yozmaymiz. Xabar hujjat bilan bitta tranzaksiyada "çiqiş qutisi" jadvaliga yoziladi, alohida işçi uni yetkazadi (kamida bir marta, takrorini kalit böyiça taşlab yuboradi). Ulagiçlar: avval HTTP, keyin RabbitMQ yoki Kafka. Ularning ikkalasi ham oçiq manbali.

**1C dan yaxşiroq qilsa böladigan joylar** (bir integrator maqolasi böyiça 1С:Шина ning kamçiliklari, maqola raqobatçi mahsulot tarafida yozilgan): minglab xabar içidan bitta xatosini topiş qiyin, klaster yöq, özgartirişlar faqat kod bilan. Bizda har xabarning yöli, urinişlari va xatosi bitta jadvalda körinadi va qayta yuboriş tugmasi böladi.

## 3. Navbat

MVP → УТ yuklanişi → БСП 1-2 bosqiç → БСП 3-5 bosqiç → çiqiş qutisi va HTTP → integratsiya servislari → RabbitMQ yoki Kafka.

## Manbalar

- УТ 11.4 XML nusxasi, `CommonModules/ОбщегоНазначения/Ext/Module.bsl` boşi.
- [Xalqaro БСП ning CC BY 4.0 litsenziyasi haqida](https://infostart.ru/journal/news/mir-1s/opublikovana-testovaya-versiya-delokalizovannoy-biblioteki-standartnykh-podsistem_1826846/)
- [1С:Шина ning rasmiy tavsifi](https://v8.1c.ru/upload/iblock/2f2/l4e4oqwxmbmp2wiogyz8mx1yhk37kamf.pdf)
- [RabbitMQ bilan ulaş misoli, ИТС](https://its.1c.ru/db/content/metod8dev/src/developers/dataexchange/esb/i8105995.htm)
- [1С:Шина va DATAREON taqqoslaşi](https://habr.com/ru/articles/833312)
