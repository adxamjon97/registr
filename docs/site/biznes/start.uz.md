order: 10
icon: settings
tags: user Администратор | clock 15 daqiqa

# Boşlanğiç sozlaş

Boş baza birinçi oçilganda kerakli yozuvlarni özi yaratadi: asosiy kompaniya, ombor, kassa, bank hisobi, narx turi va xarajat moddalari. Sizga ularni özingizga moslaş qoladi.

## Qadamlar

1. **[Kompaniya](obj:Организации) nomini yozing** va soliq turini tanlang: QQS tölaydi yoki aylanmadan soliq. Hujjatlarda QQS şunga qarab çiqadi.
2. **[Omborlarni](obj:Склады) yozing.** Asosiy ombor yangi hujjatga özi qöyiladi.
3. **[Kassa va bank hisoblarini](obj:ДенежныеСчета) yozing.**
4. **[Tovar va xizmatlarni](obj:Номенклатура) kiriting,** keyin [narxlarini](obj:УстановкаЦен).
5. **Hozirgi qoldiqlarni [«Boşlanğiç qoldiq kiritiş»](obj:ВводОстатков) bilan yozing:** ombordagi tovar tannarxi bilan, kassadagi pul, mijozlar va yetkazuvçilar qarzi.

## Foydalanuvçilar

Bazada foydalanuvçi bölmasa, u parolsiz oçiladi. Işni boşlaşdan oldin kamida bitta administrator qöşing:

```sh
registr user examples/biznes biznes.db Aziza Администратор
```

Yettita rol bor:

- **Администратор:** hammasi.
- **Руководитель:** hamma hujjat va narxlar, foyda ham. Bazani boşqarmaydi, belgilanganlarni öçirmaydi.
- **Продавец:** bitim, vazifa, buyurtma, sotuv, mijozdan pul oliş.
- **Кладовщик:** kirim, jönatiş, köçiriş, sanoq.
- **Мастер:** retseptlar, işlab çiqariş, kerakli material.
- **Кассир:** faqat [dökon kassasi](obj:КассоваяСмена): smena, çek, qaytariş.
- **Бухгалтер:** pul, qarz, oylik maoş, byudjet, qaytarişlar, hisobotlar.

## Modullar

CRM, dökon, işlab çiqariş, reja yoki buxgalteriya kerak bölmasa, «Sozlamalar → Modullar»da öçiring: modul menyudan yöqoladi, ma'lumoti saqlanib turadi.

## QQS stavkasi

Stavka kodda emas, sana bilan [jadvalda](obj:СтавкиНДС) turadi. Qonun özgarsa, yangi sana va yangi foiz yoziladi, eski hujjatlar özgarmaydi.
