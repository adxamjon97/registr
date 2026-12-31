order: 10
icon: settings
tags: user Administrator | clock 10 daqiqa

# Boşlanğiç sozlaş

Bir marta qilinadi: taşkilot nomi, ombor, ölçov birligi, tovarlar va foydalanuvçilar.

## Qadamlar

1. **«Настройки» bölimida «Организация» ni oçing** va taşkilot nomini yozing. U nakladnoyda sotuvçi bölib çiqadi.
2. **[Ombor](obj:Склады) yarating.** Bitta bölsa ham kerak: yangi hujjatga ombor özi qöyiladi.
3. **[Ölçov birliklarini](obj:Единицы) yozing:** dona, kg, quti.
4. **[Tovarlarni](obj:Товары) kiriting:** nomi, birligi, sotuv narxi. Ştrix-kod bölsa, uni ham yozing.
5. **[Mijoz va yetkazib beruvçilarni](obj:Контрагенты) kiriting.** Hammasini birdan yoziş şart emas: ularni hujjatning özida ham yaratasiz.
6. **Omborga tovar kiriting:** [«Поступление товаров»](obj:Поступление) hujjatini ötkazing. Usiz sotuv ötmaydi.

> Jadvalni Excel'dan nusxalab, röyxatga qöyiş mumkin: köp tovar uçun şunisi tezroq.

## Foydalanuvçilar

Bazada foydalanuvçi bölmasa, u parolsiz oçiladi. Işni boşlaşdan oldin kamida bitta administrator qöşing:

```sh
registr user examples/savdo savdo.db Администратор Администратор
registr user examples/savdo savdo.db Aziza Продавец
```

Birinçi söz ism, keyingisi rol. **Продавец** sotuv va tölov yozadi, tovar va narxni faqat köradi. **Администратор** hammasini qila oladi.

## Qoldiqsiz sotuv

«Разрешить продажу без остатка» yoqilsa, omborda yöq tovar ham sotiladi. Sotuvdan keyin kirim yozilsa, tannarx notöğri bölib qoladi, şuning uçun uni öçiq qoldirgan yaxşi.
