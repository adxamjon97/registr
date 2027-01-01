"""Schemes of reports (СКД) from short descriptions."""
from xml.sax.saxutils import escape
from objects import text

HEAD = ('<?xml version="1.0" encoding="UTF-8"?>\n<DataCompositionSchema xmlns="http://v8.1c.ru/8.1/data-composition-system/schema" xmlns:dcscom="http://v8.1c.ru/8.1/data-composition-system/common" '
        'xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core" xmlns:dcsset="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:v8="http://v8.1c.ru/8.1/data/core" '
        'xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">\n'
        "<dataSource><name>ИсточникДанных1</name><dataSourceType>Local</dataSourceType></dataSource>\n")
MONEY = "ЧДЦ=2"


def local(words):
    return f'xsi:type="v8:LocalStringType">{text(words)}'


def look(format):
    if not format:
        return ""
    return ('<appearance><dcscor:item xsi:type="dcsset:SettingsParameterValue"><dcscor:parameter>Формат</dcscor:parameter>'
            f'<dcscor:value {local("|".join([format] * 3))}</dcscor:value></dcscor:item></appearance>')


def ordered(expression):
    return expression and f"<orderExpression><expression>{expression}</expression><orderType>Asc</orderType><autoOrder>false</autoOrder></orderExpression>" or ""


def scheme(ident, title, fields, query, variants, calculated=(), period=True, filters=(), orders={}, totals={}):
    """`orders`: the expression a field is ordered by; `fields`: (name, words, format, whether it is summed); `variants`: (name, words, fields shown, groups (`*`: every row, `+`: fields of one group), field of the order)."""
    body = HEAD + '<dataSet xsi:type="DataSetQuery"><name>Данные</name>\n'
    for name, words, format, _ in fields:
        body += f'<field xsi:type="DataSetFieldField"><dataPath>{name}</dataPath><field>{name}</field><title {local(words)}</title>{ordered(orders.get(name))}{look(format)}</field>\n'
    body += f"<dataSource>ИсточникДанных1</dataSource>\n<query>{escape(query.strip())}</query></dataSet>\n"
    for name, expression, words, format in calculated:
        body += f"<calculatedField><dataPath>{name}</dataPath><expression>{escape(expression)}</expression><title {local(words)}</title>{look(format)}</calculatedField>\n"
    for name in [one[0] for one in fields if one[3]] + [one[0] for one in calculated]:
        body += f"<totalField><dataPath>{name}</dataPath><expression>Сумма({name})</expression></totalField>\n"
    for name, expression in totals.items():
        body += f"<totalField><dataPath>{name}</dataPath><expression>{escape(expression)}</expression></totalField>\n"
    if period:
        body += (f'<parameter><name>Период</name><title {local("Период|Davr|Period")}</title><valueType><v8:Type>v8:StandardPeriod</v8:Type></valueType>'
                 '<value xsi:type="v8:StandardPeriod"><v8:variant xsi:type="v8:StandardPeriodVariant">ThisMonth</v8:variant></value><useRestriction>false</useRestriction></parameter>\n')
        for name, side in (("НачалоПериода", "ДатаНачала"), ("КонецПериода", "ДатаОкончания")):
            body += f"<parameter><name>{name}</name><valueType><v8:Type>xs:dateTime</v8:Type></valueType><useRestriction>true</useRestriction><expression>&amp;Период.{side}</expression></parameter>\n"
    for name, words, shown, groups, order in variants:
        body += f'<settingsVariant><dcsset:name>{name}</dcsset:name><dcsset:presentation {local(words)}</dcsset:presentation><dcsset:settings><dcsset:selection>'
        body += "".join(f'<dcsset:item xsi:type="dcsset:SelectedItemField"><dcsset:field>{one}</dcsset:field></dcsset:item>' for one in shown) + "</dcsset:selection>"
        if filters:
            body += "<dcsset:filter>" + "".join(
                f'<dcsset:item xsi:type="dcsset:FilterItemComparison"><dcsset:use>false</dcsset:use><dcsset:left xsi:type="dcscor:Field">{one}</dcsset:left>'
                f"<dcsset:comparisonType>Equal</dcsset:comparisonType><dcsset:userSettingID>{ident(title, 'filter', one)}</dcsset:userSettingID></dcsset:item>" for one in filters) + "</dcsset:filter>"
        if period:
            body += ('<dcsset:dataParameters><dcscor:item xsi:type="dcsset:SettingsParameterValue"><dcscor:parameter>Период</dcscor:parameter><dcscor:value xsi:type="v8:StandardPeriod">'
                     f'<v8:variant xsi:type="v8:StandardPeriodVariant">ThisMonth</v8:variant></dcscor:value><dcsset:userSettingID>{ident(title, "period")}</dcsset:userSettingID></dcscor:item></dcsset:dataParameters>')
        name, _, way = order.partition(" ")
        body += f'<dcsset:order><dcsset:item xsi:type="dcsset:OrderItemField"><dcsset:field>{name}</dcsset:field><dcsset:orderType>{way or "Asc"}</dcsset:orderType></dcsset:item></dcsset:order>'
        body += ('<dcsset:outputParameters><dcscor:item xsi:type="dcsset:SettingsParameterValue"><dcscor:parameter>Заголовок</dcscor:parameter>'
                 f"<dcscor:value {local(title)}</dcscor:value></dcscor:item></dcsset:outputParameters>")
        inner = ""
        for group in reversed(groups):
            fields = "".join(f'<dcsset:item xsi:type="dcsset:GroupItemField"><dcsset:field>{one}</dcsset:field><dcsset:groupType>Items</dcsset:groupType><dcsset:periodAdditionType>None</dcsset:periodAdditionType></dcsset:item>'
                             for one in group.split("+"))
            what = "" if group == "*" else f"<dcsset:groupItems>{fields}</dcsset:groupItems>"
            inner = (f'<dcsset:item xsi:type="dcsset:StructureItemGroup">{what}'
                     '<dcsset:order><dcsset:item xsi:type="dcsset:OrderItemAuto"/></dcsset:order><dcsset:selection><dcsset:item xsi:type="dcsset:SelectedItemAuto"/></dcsset:selection>'
                     f"{inner}</dcsset:item>")
        body += inner + "</dcsset:settings></settingsVariant>\n"
    return body + "</DataCompositionSchema>\n"
