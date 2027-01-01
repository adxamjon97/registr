order: 20
icon: calculator
tags: user Бухгалтер | clock 10 daqiqa

# Buxgalteriya

Yozuvlar qölda kiritilmaydi: hujjat ötkazilganda ular özi paydo böladi. Summalar savdo hisobidan olinadi, şuning uçun ikkalasi tiyinigaça teng.

> Işga tuşirişdan oldin sçyotlar va yozuv qoidalarini buxgalteringiz tekşirib çiqişi kerak.

## Hujjat qanday yozuv beradi

| Hujjat | Debet | Kredit |
| --- | --- | --- |
| [Tovar kirimi](obj:ПоступлениеТоваров) | 2910, xizmat uçun xarajat sçyoti | 6010 |
| Kirimdagi QQS | 4410 | 6010 |
| [Sotuv](obj:РеализацияТоваров) | 4010 | 9020, xizmat uçun 9030 |
| Sotuvdagi QQS | 4010 | 6410 |
| Sotilgan tovar tannarxi | 9120 | 2910 |
| [Mijozdan pul](obj:ПоступлениеДенег) | 5010 yoki 5110 | 4010 |
| [Dökon smenasi](obj:КассоваяСмена): naqd va karta puli | 5010, 5110 | 4010 |
| [Yetkazuvçiga pul](obj:РасходДенег) | 6010 | 5010 yoki 5110 |
| Boşqa xarajat | moddaning sçyoti: 9410, 9420 yoki 9430 | 5010 yoki 5110 |
| Mahsulot yasaş: material va iş haqi | 2010 | 1010, 6710 |
| [Oylik maoş](obj:НачислениеЗарплаты) | moddaning sçyoti | 6710 |
| Xodimdan uşlangan soliq | 6710 | 6410 |
| Ijtimoiy soliq | moddaning sçyoti | 6520 |
| Xodimga tölov | 6710 | 5010, 5110 |
| [Tayyor mahsulot](obj:Производство) | 2810 | 2010 |
| Uni sotiş va tannarxi | 4010, 9110 | 9010, 2810 |

Hujjatning öz yozuvlarini uning oynasidagi «Yozuvlar» havolasi oçadi.

## Sçyotni almaştiriş

Raqamlar kodda emas. Yozuv turi, debet va kredit [yozuv qoidalarida](obj:СчетаПроводок), xarajat sçyoti [moddada](obj:СтатьиДоходовИРасходов) turadi. Yangi sçyotlar rejasi çiqsa, yangi sana bilan yangi qator qöşing: eski hujjatlar eski sçyotlarda qoladi.

## Oy oxirida

1. **[Hisob bilan soliştiriş](obj:СверкаСУчетом)** hisobotini oçing. «Farqi» ustuni böş bölişi kerak; farq faqat qölda kiritilgan operatsiyadan çiqadi.
2. **[Oyni yoping](obj:ЗакрытиеМесяца).**
3. **[Aylanma qaydnomani](obj:ОборотноСальдоваяВедомость) tekşiring.**

Avtomatik yozuvi yöq narsalar uçun [operatsiya](obj:Операция) bor: debet, kredit va summani özingiz yozasiz.

## Hozirça yöq

- Foyda soliği va aylanma soliği hisoblanmaydi, ularni operatsiya bilan kiriting.
- Avanslar alohida sçyotga ajratilmaydi, 4010 va 6010 da turadi.
- Asosiy vositalar va amortizatsiya yöq.
