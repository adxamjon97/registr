order: 10
icon: settings
tags: user Администратор | clock 15 minutes

# First settings

An empty base makes the records it needs when it is opened for the first time: the main company, a warehouse, a cash desk, a bank account, a price type and items of expenses. You only change them to your own.

## Steps

1. **Write the name of the [company](obj:Организации)** and its tax: VAT or turnover tax. VAT in documents depends on it.
2. **Enter the [warehouses](obj:Склады).** The main one is put into new documents.
3. **Enter the [cash desks and bank accounts](obj:ДенежныеСчета).**
4. **Enter the [goods and services](obj:Номенклатура),** then [their prices](obj:УстановкаЦен).
5. **Write today's balances with [«Opening balances»](obj:ВводОстатков):** goods with their cost, money, debts of customers and suppliers.

## Users

While a base has no users it opens without a password. Add at least one administrator before the work begins:

```sh
registr user examples/biznes biznes.db Aziza Администратор
```

There are seven roles:

- **Администратор** (administrator): everything.
- **Руководитель** (manager): all documents and prices, profit too. Does not manage the base or delete what is marked.
- **Продавец** (seller): deals, calls, orders, sales, payments of customers.
- **Кладовщик** (warehouse keeper): receipts, shipments, transfers, stock-taking.
- **Мастер** (foreman): recipes, production, materials needed.
- **Кассир** (cashier): only [the till of a shop](obj:КассоваяСмена): shifts, receipts, returns.
- **Бухгалтер** (accountant): money, debts, payroll, the budget, returns, reports.

## Modules

If you do not need CRM, the shop, production, planning or accounting, switch it off in «Settings → Modules»: the module leaves the menu, its data stays.

## The rate of VAT

The rate is not in the code but in a [table with dates](obj:СтавкиНДС). When the law changes, add a new date and a new percent: old documents stay as they are.
