# БСП va 1С:Шина: Registr uchun nima olamiz

Sana: 2026-12-25. "Tekshirildi" deb yozilmagan gaplar manbadagi ma'lumot, o'zimiz sinamaganmiz.

## 1. БСП (Библиотека стандартных подсистем, xalqaro nomi SSL)

**Nima u:** tayyor quyi tizimlar kutubxonasi. УТ, Бухгалтерия, ЗУП va ERP uning ustiga qurilgan, shuning uchun БСП ishga tushmasa, ularning hech biri ishga tushmaydi.

**Litsenziya (tekshirildi):** УТ 11.4 ichidagi `ОбщегоНазначения` modulining boshida "Attribution 4.0 International (CC BY 4.0)" deb yozilgan. Bu litsenziya muallifni ko'rsatish sharti bilan ishlatish, o'zgartirish va tarqatishga, shu jumladan tijoratda, ruxsat beradi. УТ ning o'z modullarida, masalan `ЗаказыСервер` da, bunday yozuv yo'q.

Qoidalar:
- faqat boshida CC BY 4.0 yozuvi bor fayllar olinadi, har biri alohida tekshiriladi;
- mualliflik yozuvi o'zgartirilmaydi, o'zgartirgan joyimiz belgilanadi;
- metama'lumot (XML), rasm va shakllarda yozuv bo'lmasligi mumkin: ular olinishidan oldin БСП ning o'z tarqatmasidagi litsenziya matni o'qiladi;
- Registr yadrosi (Rust) БСП kodidan olinmaydi, u alohida litsenziyada qoladi.

**УТ 11.4 ichidagi quyi tizimlar:** jami 60 ta (tekshirildi). Ichida yana bo'limlari borlari: jurnal tahlili, anketalar, biznes-jarayonlar, valyutalar, obyekt versiyalari, guruhiy o'zgartirish, qo'shimcha hisobot va ishlovlar, foydalanuvchilar ishini tugatish, rekvizitlarni taqiqlash, kalendar, aloqa ma'lumoti, tartiblash, ma'lumot almashish, konfiguratsiyani yangilash, tezlikni baholash, chop etish, to'liq matnli qidiruv, internetdan fayl olish, foydalanuvchilar, prefikslar, servis modeli, pochta, fayllar, reja bo'yicha ishlar, zaxira nusxa, xossalar, kirish huquqi, jamlar.

**Tartib:**

| Bosqich | Nima | Registr'da nima kerak |
| --- | --- | --- |
| 1 | БСП modullarini `registr parse` va `meta` dan o'tkazish, yetishmagan funksiyalar ro'yxati | R-1, R-2 |
| 2 | Базовая функциональность: `ОбщегоНазначения`, `СтандартныеПодсистемыСервер`, ishga tushish | R-4, R-9, R-11, R-12, R-13, R-28, R-29 |
| 3 | Длительные операции, Регламентные задания | bor mexanizmlar ustida sinov |
| 4 | Пользователи, Управление доступом | R-54, R-61, `ХранилищеЗначения` (R-18) |
| 5 | Печать, Работа с файлами, Контактная информация, Свойства | R-44, R-48, R-64 |
| 6 | Обмен данными | R-65, R-66 |

## 2. 1С:Шина (integratsiya shinasi)

**Nima u:** alohida pullik dastur. Bir necha tizim (1C, sayt, CRM, SAP) bir-biriga to'g'ridan-to'g'ri emas, shina orqali xabar yuboradi. "1С:Предприятие.Элемент" texnologiyasida yozilgan, kodi yopiq: ko'chirilmaydi va dekompilyatsiya qilinmaydi.

**Nimalarga ulanadi (manbalar bo'yicha):** 1C ning "Сервисы интеграции" obyekti (platforma 8.3.17 dan, HTTP ustida), HTTP servislar, SOAP, AMQP va RabbitMQ, Kafka, JMS, JDBC orqali bazalar, fayl va FTP, pochta.

**Bizga nimasi kerak:** ikki narsa, ular alohida.

1. **Platforma tomoni:** `IntegrationService` metama'lumotini o'qish, kanallar, `СервисыИнтеграции.ВыполнитьОбработку()`, `Сообщение.Параметры`, `ПолучитьТелоКакПоток()`. Shunda shina bilan ishlaydigan konfiguratsiya Registr'da ham ochiladi. УТ 11.4 da bunday obyekt 0 ta, demak u УТ ni to'xtatib turmaydi.
2. **O'zimizning oddiy shina:** yangi server yozmaymiz. Xabar hujjat bilan bitta tranzaksiyada "chiqish qutisi" jadvaliga yoziladi, alohida ishchi uni yetkazadi (kamida bir marta, takrorini kalit bo'yicha tashlab yuboradi). Ulagichlar: avval HTTP, keyin RabbitMQ yoki Kafka. Ularning ikkalasi ham ochiq manbali.

**1C dan yaxshiroq qilsa bo'ladigan joylar** (bir integrator maqolasi bo'yicha 1С:Шина ning kamchiliklari, maqola raqobatchi mahsulot tarafida yozilgan): minglab xabar ichidan bitta xatosini topish qiyin, klaster yo'q, o'zgartirishlar faqat kod bilan. Bizda har xabarning yo'li, urinishlari va xatosi bitta jadvalda ko'rinadi va qayta yuborish tugmasi bo'ladi.

## 3. Navbat

MVP → УТ yuklanishi → БСП 1-2 bosqich → БСП 3-5 bosqich → chiqish qutisi va HTTP → integratsiya servislari → RabbitMQ yoki Kafka.

## Manbalar

- УТ 11.4 XML nusxasi, `CommonModules/ОбщегоНазначения/Ext/Module.bsl` boshi.
- [Xalqaro БСП ning CC BY 4.0 litsenziyasi haqida](https://infostart.ru/journal/news/mir-1s/opublikovana-testovaya-versiya-delokalizovannoy-biblioteki-standartnykh-podsistem_1826846/)
- [1С:Шина ning rasmiy tavsifi](https://v8.1c.ru/upload/iblock/2f2/l4e4oqwxmbmp2wiogyz8mx1yhk37kamf.pdf)
- [RabbitMQ bilan ulash misoli, ИТС](https://its.1c.ru/db/content/metod8dev/src/developers/dataexchange/esb/i8105995.htm)
- [1С:Шина va DATAREON taqqoslashi](https://habr.com/ru/articles/833312)
