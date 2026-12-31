order: 10
icon: settings
tags: user Administrator | clock 10 minutes

# First set-up

Done once: the name of the company, a warehouse, units, goods and users.

## Steps

1. **In the section «Настройки» open «Организация»** and write the name of the company. It is printed as the seller.
2. **Make a [warehouse](obj:Склады).** Even one is needed: a new document takes it by itself.
3. **Write [units](obj:Единицы):** piece, kilogram, box.
4. **Enter [goods](obj:Товары):** the name, the unit, the price. If there is a bar code, write it too.
5. **Enter [customers and suppliers](obj:Контрагенты).** Not all at once: you can make them inside of a document as well.
6. **Bring goods to the warehouse:** post a [«Поступление товаров»](obj:Поступление). A sale is not posted without it.

> Rows copied from Excel can be pasted into the list, which is faster for many goods.

## Users

While the base has no users it opens without a password. Before the work begins add at least one administrator:

```sh
registr user examples/savdo savdo.db Администратор Администратор
registr user examples/savdo savdo.db Aziza Продавец
```

The first word is a name, the next one is a role. **Продавец** (the seller) writes sales and payments and only sees goods and prices. **Администратор** may do everything.

## Sales without stock

With «Разрешить продажу без остатка» on, goods that are not in the warehouse can be sold as well. When the receipt is written after the sale the cost is wrong, so it is better to leave it off.
