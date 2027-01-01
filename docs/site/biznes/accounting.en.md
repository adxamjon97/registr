order: 20
icon: calculator
tags: user Бухгалтер | clock 10 minutes

# Accounting

Entries are not typed in: they appear when a document is posted. The sums come from the records of trade, so the two agree to the last tiyin.

> Before you start, your accountant must check the accounts and the rules of entries.

## The entries of a document

| Document | Debit | Credit |
| --- | --- | --- |
| [Goods receipt](obj:ПоступлениеТоваров) | 2910, for services the expense account | 6010 |
| VAT of a receipt | 4410 | 6010 |
| [Sale](obj:РеализацияТоваров) | 4010 | 9020, for services 9030 |
| VAT of a sale | 4010 | 6410 |
| Cost of what was sold | 9120 | 2910 |
| [Money from a customer](obj:ПоступлениеДенег) | 5010 or 5110 | 4010 |
| [Shift of a shop](obj:КассоваяСмена): cash and cards | 5010, 5110 | 4010 |
| [Money to a supplier](obj:РасходДенег) | 6010 | 5010 or 5110 |
| Another expense | the account of the item: 9410, 9420 or 9430 | 5010 or 5110 |
| Making: materials and work | 2010 | 1010, 6710 |
| [Payroll](obj:НачислениеЗарплаты) | account of the item | 6710 |
| Tax withheld | 6710 | 6410 |
| Social tax | account of the item | 6520 |
| Payment to an employee | 6710 | 5010, 5110 |
| [A finished product](obj:Производство) | 2810 | 2010 |
| Its sale and cost | 4010, 9110 | 9010, 2810 |

The entries of one document are opened by the link «Entries» in its window.

## Changing an account

The numbers are not in the code. The kind of an entry, its debit and credit are in the [rules of entries](obj:СчетаПроводок), the expense account is in the [item](obj:СтатьиДоходовИРасходов). When a new chart of accounts comes, add a new line with a new date: old documents stay on the old accounts.

## At the end of a month

1. **Open the [comparison with records](obj:СверкаСУчетом).** The column «Difference» must be empty; only an entry made by hand can give a difference.
2. **[Close the month](obj:ЗакрытиеМесяца).**
3. **Check the [trial balance](obj:ОборотноСальдоваяВедомость).**

For what has no automatic entries there is the [manual entry](obj:Операция): you give debit, credit and the sum.

## What is not there yet

- Profit tax and turnover tax are not counted, enter them by hand.
- Advances have no accounts of their own, they stand on 4010 and 6010.
- There are no fixed assets and no depreciation.
