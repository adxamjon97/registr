"""Templates that documents, receipts and labels are printed from. Areas Шапка, Строка and Подвал go into what is printed."""
from objects import text

WIDTHS = (24, 30, 190, 50, 65, 95, 110, 125)  # a margin, then the seven columns
MERGED = (*((row, 1, 6) for row in (0, 2, 3, 4, 9)), (11, 1, 1), (11, 4, 3))  # a row, a column, how many more columns
COLUMNS = ("№|№|No.", "Товар|Tovar|Goods", "Ед.|Birl.|Unit", "Кол-во|Soni|Quantity", "Цена|Narxi|Price", "НДС|QQS|VAT", "Всего|Jami|Total")
FIGURES = "".join(f"<v8:item><v8:lang>{lang}</v8:lang><v8:content>ЧДЦ=2</v8:content></v8:item>" for lang in ("ru", "uz", "en"))
FORMATS = ["<font>0</font><fillType>Template</fillType>", "<fillType>Template</fillType><textPlacement>Wrap</textPlacement>",
           "<border>0</border><font>1</font><horizontalAlignment>Center</horizontalAlignment><verticalAlignment>Center</verticalAlignment><backColor>#F0F0F0</backColor>",
           "<border>0</border><fillType>Parameter</fillType><textPlacement>Wrap</textPlacement>", "<border>0</border><horizontalAlignment>Center</horizontalAlignment><fillType>Parameter</fillType>",
           "<border>0</border><horizontalAlignment>Right</horizontalAlignment><fillType>Parameter</fillType>",
           f"<border>0</border><horizontalAlignment>Right</horizontalAlignment><fillType>Parameter</fillType><format>{FIGURES}</format>", "<font>1</font><horizontalAlignment>Right</horizontalAlignment>",
           f"<border>0</border><font>1</font><horizontalAlignment>Right</horizontalAlignment><fillType>Parameter</fillType><format>{FIGURES}</format>"]
TITLE, LINE, HEAD, NAME, CENTER, COUNT, MONEY, LABEL, TOTAL = range(len(WIDTHS) + 1, len(WIDTHS) + 1 + len(FORMATS))


def said(format, words):
    return f"<f>{format}</f><tl>{text(words)}</tl>"


def value(format, name):
    return f"<f>{format}</f><parameter>{name}</parameter>"


def drawn(widths, rows, merged, areas, fonts, formats, pictures=(), heights=None):
    """A template. `rows`: cells by columns; `pictures`: (name, row, column, how many columns) that a program fills; `heights`: numbers of formats by rows."""
    body = ('<?xml version="1.0" encoding="UTF-8"?>\n<document xmlns="http://v8.1c.ru/8.2/data/spreadsheet" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" '
            'xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">\n'
            f"<columns><size>{len(widths)}</size>" + "".join(f"<columnsItem><index>{number}</index><column><formatIndex>{number + 1}</formatIndex></column></columnsItem>" for number in range(len(widths))) + "</columns>\n")
    for number, cells in enumerate(rows):
        high = f"<formatIndex>{heights[number]}</formatIndex>" if number in (heights or {}) else ""
        inner = "".join(f"<c><i>{column}</i><c>{cell}</c></c>" for column, cell in cells.items()) or "<empty>true</empty>"
        body += f"<rowsItem><index>{number}</index><row>{high}{inner}</row></rowsItem>\n"
    body += "".join(f"<drawing><drawingType>Picture</drawingType><id>{number}</id><formatIndex>0</formatIndex><beginRow>{row}</beginRow><beginRowOffset>0</beginRowOffset><endRow>{row + 1}</endRow><endRowOffset>0</endRowOffset>"
                    f"<beginColumn>{column}</beginColumn><beginColumnOffset>0</beginColumnOffset><endColumn>{column + wide}</endColumn><endColumnOffset>0</endColumnOffset><autoSize>false</autoSize>"
                    f"<pictureSize>Proportionally</pictureSize><zOrder>{number}</zOrder></drawing>\n" for number, (_, row, column, wide) in enumerate(pictures, 1))
    body += f"<height>{len(rows)}</height>\n" + "".join(f"<merge><r>{row}</r><c>{column}</c><w>{more}</w></merge>\n" for row, column, more in merged)
    for name, first, last in areas:
        body += (f'<namedItem xsi:type="NamedItemCells"><name>{name}</name><area><type>Rows</type><beginRow>{first}</beginRow><endRow>{last}</endRow>'
                 "<beginColumn>-1</beginColumn><endColumn>-1</endColumn></area></namedItem>\n")
    body += "".join(f'<namedItem xsi:type="NamedItemDrawing"><name>{name}</name><drawingID>{number}</drawingID></namedItem>\n' for number, (name, *_) in enumerate(pictures, 1))
    body += "".join(f'<line width="1" gap="false"><v8ui:style xsi:type="v8ui:SpreadsheetDocumentCellLineType">{style}</v8ui:style></line>\n' for style in ("Solid",) + ("Dotted",) * bool(heights))
    body += "".join(f'<font faceName="Arial" height="{height}" bold="{bold}" italic="false" underline="false" strikeout="false" kind="Absolute" scale="100"/>\n' for height, bold in fonts)
    return body + "".join(f"<format><width>{width}</width></format>\n" for width in widths) + "".join(f"<format>{one}</format>\n" for one in formats) + "</document>\n"


def sheet():
    wide = lambda words, format=LINE: {1: said(format, words)}
    rows = [wide("[Заголовок]|[Заголовок]|[Заголовок]", TITLE), {}, wide("Продавец: [Продавец]|Sotuvçi: [Продавец]|Seller: [Продавец]"), wide("Покупатель: [Покупатель]|Xaridor: [Покупатель]|Customer: [Покупатель]"),
            wide("[Дополнение]|[Дополнение]|[Дополнение]"), {}, {number: said(HEAD, words) for number, words in enumerate(COLUMNS, 1)},
            {1: value(CENTER, "НомерСтроки"), 2: value(NAME, "Товар"), 3: value(CENTER, "Единица"), 4: value(COUNT, "Количество"), 5: value(MONEY, "Цена"), 6: value(MONEY, "СуммаНДС"), 7: value(MONEY, "Всего")},
            {5: said(LABEL, "Итого:|Jami:|Total:"), 6: value(TOTAL, "НДС"), 7: value(TOTAL, "Итого")}, wide("Сумма прописью: [Прописью]|Summa söz bilan: [Прописью]|In words: [Прописью]"), {},
            {1: said(LINE, "Отпустил ____________________|Topşirdi ____________________|Handed over ____________________"), 4: said(LINE, "Получил ____________________|Qabul qildi ____________________|Received ____________________")}]
    return drawn(WIDTHS, rows, MERGED, (("Шапка", 0, 6), ("Строка", 7, 7), ("Подвал", 8, 11)), ((14, "true"), (9, "true")), FORMATS)


# ---- strips and labels: two columns, a picture stands in a high row; the formats go after those of the columns
SIDE, END, WHOLE, STRONG, STRONG_END, BIG, BIG_END, RULE, HIGH, HIGHEST = range(3, 13)
TEMPLATE, PARAMETER = "<fillType>Template</fillType><textPlacement>Wrap</textPlacement>", "<fillType>Parameter</fillType>"
ON_STRIP = [f"<font>0</font>{TEMPLATE}", f"<font>0</font><horizontalAlignment>Right</horizontalAlignment>{PARAMETER}<format>{FIGURES}</format>", f"<font>0</font><horizontalAlignment>Center</horizontalAlignment>{TEMPLATE}",
            f"<font>1</font>{TEMPLATE}", f"<font>1</font><horizontalAlignment>Center</horizontalAlignment>{TEMPLATE}", f"<font>2</font>{TEMPLATE}",
            f"<font>2</font><horizontalAlignment>Right</horizontalAlignment>{PARAMETER}<format>{FIGURES}</format>", "<topBorder>1</topBorder><height>6</height>", "<height>150</height>", "<height>430</height>"]
STRIP_FONTS = ((9, "false"), (9, "true"), (12, "true"))


def strip(widths, rows, pictures=()):
    """`rows`: (area, cells, height); cells that are one text take both columns."""
    areas, cells, merged, heights = [], [], [], {}
    for number, (area, own, high) in enumerate(rows):
        if areas and areas[-1][0] == area:
            areas[-1][2] = number
        else:
            areas.append([area, number, number])
        cells.append(own)
        if len(own) == 1:
            merged.append((number, 0, 1))
        if high:
            heights[number] = high
    return drawn(widths, cells, merged, areas, STRIP_FONTS, ON_STRIP, pictures, heights)


def receipt():
    """A receipt: a row whose fields are all empty is not printed. The tax part is put by the program, whoever changes the template."""
    line = lambda area: (area, {0: f"<f>{RULE}</f>", 1: f"<f>{RULE}</f>"}, RULE)
    same = lambda words: "|".join([words] * 3)
    pair = lambda area, words, name, left=SIDE, right=END: (area, {0: said(left, words), 1: value(right, name)}, 0)
    rows = [("Логотип", {0: f"<f>{WHOLE}</f>"}, HIGH), ("Шапка", {0: said(STRONG_END, same("[Продавец]"))}, 0), ("Шапка", {0: said(WHOLE, "ИНН [ИНН]|STIR [ИНН]|TIN [ИНН]")}, 0), ("Шапка", {0: said(WHOLE, same("[Адрес]"))}, 0),
            ("Шапка", {0: said(SIDE, same("[ВидЧека] № [Номер]")), 1: value(END, "Дата")}, 0), pair("Шапка", "Кассир|Kassir|Cashier", "Кассир"), line("Шапка"),
            ("Строка", {0: said(SIDE, same("[Товар]"))}, 0), pair("Строка", same("[Количество] × [Цена]"), "Сумма"), line("Подвал"),
            pair("Подвал", "Скидка|Çegirma|Discount", "Скидка"), pair("Подвал", "Бонусами|Bonus bilan|With bonuses", "Бонусы"), pair("Подвал", "ИТОГО|JAMI|TOTAL", "Итого", BIG, BIG_END),
            pair("Подвал", "НДС|QQS|VAT", "НДС"), pair("Подвал", same("[Оплата]"), "Получено"), pair("Подвал", "Сдача|Qaytim|Change", "Сдача"),
            pair("Подвал", "Начислено бонусов|Yiğilgan bonus|Bonuses earned", "Начислено"), pair("Подвал", "Остаток бонусов|Bonus qoldiği|Bonuses left", "ОстатокБонусов"),
            ("Подвал", {0: said(WHOLE, "Спасибо за покупку!|Xaridingiz uçun rahmat!|Thank you!")}, 0),
            line("Налоги"), pair("Налоги", "Модуль|Modul|Module", "НомерМодуля"), pair("Налоги", "Номер в ФМ|FM raqami|FM number", "НомерВМодуле"),
            pair("Налоги", "Признак|Belgi|Sign", "ФискальныйПризнак"), ("Налоги", {0: f"<f>{WHOLE}</f>"}, HIGHEST),
            ("Черновик", {0: said(STRONG_END, "ЧЕРНОВИК|QORALAMA|DRAFT")}, 0)]
    return strip((109, 163), rows, (("Логотип", 0, 0, 2), ("QRКод", len(rows) - 2, 0, 2)))


def label():
    same = lambda words: "|".join([words] * 3)
    rows = [("Строка", {0: said(WHOLE, same("[Товар]"))}, 0), ("Строка", {0: said(BIG, "[Цена] сум|[Цена] söm|[Цена] sum")}, 0), ("Строка", {0: f"<f>{WHOLE}</f>"}, HIGH)]
    return strip((104, 104), rows, (("Штрихкод", 2, 0, 2),)).replace(f"<format>{ON_STRIP[5]}</format>", f"<format>{ON_STRIP[5].replace('</font>', '</font><horizontalAlignment>Center</horizontalAlignment>')}</format>").replace("<height>150</height>", "<height>190</height>")
