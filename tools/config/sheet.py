"""The sheet that documents are printed on: areas Шапка, Строка, Подвал."""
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


def sheet():
    wide = lambda words, format=LINE: {1: said(format, words)}
    rows = [wide("[Заголовок]|[Заголовок]|[Заголовок]", TITLE), {}, wide("Продавец: [Продавец]|Sotuvçi: [Продавец]|Seller: [Продавец]"), wide("Покупатель: [Покупатель]|Xaridor: [Покупатель]|Customer: [Покупатель]"),
            wide("[Дополнение]|[Дополнение]|[Дополнение]"), {}, {number: said(HEAD, words) for number, words in enumerate(COLUMNS, 1)},
            {1: value(CENTER, "НомерСтроки"), 2: value(NAME, "Товар"), 3: value(CENTER, "Единица"), 4: value(COUNT, "Количество"), 5: value(MONEY, "Цена"), 6: value(MONEY, "СуммаНДС"), 7: value(MONEY, "Всего")},
            {5: said(LABEL, "Итого:|Jami:|Total:"), 6: value(TOTAL, "НДС"), 7: value(TOTAL, "Итого")}, wide("Сумма прописью: [Прописью]|Summa söz bilan: [Прописью]|In words: [Прописью]"), {},
            {1: said(LINE, "Отпустил ____________________|Topşirdi ____________________|Handed over ____________________"), 4: said(LINE, "Получил ____________________|Qabul qildi ____________________|Received ____________________")}]
    body = ('<?xml version="1.0" encoding="UTF-8"?>\n<document xmlns="http://v8.1c.ru/8.2/data/spreadsheet" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" '
            'xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">\n'
            f"<columns><size>{len(WIDTHS)}</size>" + "".join(f"<columnsItem><index>{number}</index><column><formatIndex>{number + 1}</formatIndex></column></columnsItem>" for number in range(len(WIDTHS))) + "</columns>\n")
    for number, cells in enumerate(rows):
        inner = "".join(f"<c><i>{column}</i><c>{cell}</c></c>" for column, cell in cells.items()) or "<empty>true</empty>"
        body += f"<rowsItem><index>{number}</index><row>{inner}</row></rowsItem>\n"
    body += f"<height>{len(rows)}</height>\n" + "".join(f"<merge><r>{row}</r><c>{column}</c><w>{more}</w></merge>\n" for row, column, more in MERGED)
    for name, first, last in (("Шапка", 0, 6), ("Строка", 7, 7), ("Подвал", 8, 11)):
        body += (f'<namedItem xsi:type="NamedItemCells"><name>{name}</name><area><type>Rows</type><beginRow>{first}</beginRow><endRow>{last}</endRow>'
                 "<beginColumn>-1</beginColumn><endColumn>-1</endColumn></area></namedItem>\n")
    body += '<line width="1" gap="false"><v8ui:style xsi:type="v8ui:SpreadsheetDocumentCellLineType">Solid</v8ui:style></line>\n'
    body += "".join(f'<font faceName="Arial" height="{height}" bold="true" italic="false" underline="false" strikeout="false" kind="Absolute" scale="100"/>\n' for height in (14, 9))
    body += "".join(f"<format><width>{width}</width></format>\n" for width in WIDTHS) + "".join(f"<format>{one}</format>\n" for one in FORMATS)
    return body + "</document>\n"
