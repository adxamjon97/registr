"""Writes objects of a configuration as the XML files of 1C (MDClasses 2.18) from a short description.

An object is described once and is drawn after that in the configurator: a file that exists is kept,
`--again` writes it anew. Identifiers are made from names, so the same object always has the same ones.
Modules (.bsl) are never written here.
"""
import uuid
from pathlib import Path
from xml.sax.saxutils import escape

HEAD = ('<?xml version="1.0" encoding="UTF-8"?>\n<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" '
        'xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" '
        'xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">\n')
FORM_HEAD = ('<?xml version="1.0" encoding="UTF-8"?>\n<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" '
             'xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" '
             'xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" version="2.18">\n')
FOLDERS = {"Catalog": "Catalogs", "Document": "Documents", "Enum": "Enums", "Constant": "Constants", "Report": "Reports", "Role": "Roles",
           "Subsystem": "Subsystems", "CommonModule": "CommonModules", "CommonForm": "CommonForms", "CommonCommand": "CommonCommands", "Language": "Languages",
           "InformationRegister": "InformationRegisters", "AccumulationRegister": "AccumulationRegisters", "FunctionalOption": "FunctionalOptions", "CommonTemplate": "CommonTemplates",
           "ChartOfCharacteristicTypes": "ChartsOfCharacteristicTypes", "ChartOfAccounts": "ChartsOfAccounts", "AccountingRegister": "AccountingRegisters", "EventSubscription": "EventSubscriptions", "ScheduledJob": "ScheduledJobs"}
MADE = {"Catalog": "Object Ref Selection List Manager", "Document": "Object Ref Selection List Manager", "Enum": "Ref Manager List",
        "Constant": "Manager ValueManager ValueKey", "Report": "Object Manager", "AccumulationRegister": "Record Manager Selection List RecordSet RecordKey",
        "InformationRegister": "Record Manager Selection List RecordSet RecordKey RecordManager",
        "ChartOfCharacteristicTypes": "Object Ref Selection List Characteristic Manager", "ChartOfAccounts": "Object Ref Selection List Manager ExtDimensionTypes ExtDimensionTypesRow",
        "AccountingRegister": "Record ExtDimensions RecordSet RecordKey Selection List Manager"}
# the order in which the root file names kinds of objects
ORDER = ["Language", "Subsystem", "Role", "CommonTemplate", "CommonModule", "EventSubscription", "ScheduledJob", "FunctionalOption", "CommonCommand", "Constant", "CommonForm", "Catalog", "Document", "Enum", "Report",
         "InformationRegister", "AccumulationRegister", "ChartOfCharacteristicTypes", "ChartOfAccounts", "AccountingRegister"]


def text(words):
    """A text in three languages: `ru|uz|en`."""
    return "".join(f"<v8:item><v8:lang>{lang}</v8:lang><v8:content>{escape(word)}</v8:content></v8:item>"
                   for lang, word in zip(("ru", "uz", "en"), words.split("|"), strict=True))


def kind(spec):
    """Type of a value: `s50`, `n15.2`, `b`, `d` date, `dt` date and time, `vs`, `Catalog.X`, several through a space."""
    parts = []
    for one in spec.split():
        if one == "b":
            parts.append("<v8:Type>xs:boolean</v8:Type>")
        elif one in ("d", "dt"):
            parts.append(f"<v8:Type>xs:dateTime</v8:Type><v8:DateQualifiers><v8:DateFractions>{'Date' if one == 'd' else 'DateTime'}</v8:DateFractions></v8:DateQualifiers>")
        elif one == "vs":
            parts.append("<v8:Type>v8:ValueStorage</v8:Type>")
        elif one[0] == "s" and one[1:].isdigit():
            parts.append(f"<v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>{one[1:]}</v8:Length><v8:AllowedLength>Variable</v8:AllowedLength></v8:StringQualifiers>")
        elif one[0] == "n" and one[1].isdigit():
            digits, _, fraction = one[1:].partition(".")
            parts.append(f"<v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>{digits}</v8:Digits><v8:FractionDigits>{fraction or 0}</v8:FractionDigits>"
                         "<v8:AllowedSign>Any</v8:AllowedSign></v8:NumberQualifiers>")
        else:
            owner, name = one.split(".")
            parts.append(f"<v8:Type>cfg:{owner}Ref.{name}</v8:Type>")
    return "<Type>" + "".join(parts) + "</Type>"


class Configuration:
    def __init__(self, root, name, words, again=False):
        self.root, self.name, self.words, self.again = Path(root), name, words, again
        self.synonyms, self.objects, self.made = {}, [], []

    def ident(self, *path):
        return str(uuid.uuid5(uuid.NAMESPACE_URL, "/".join(("registr", self.name, *path))))

    def says(self, name):
        """What a name is called in three languages; a name without words stops the work, so that nothing is left untranslated."""
        if name not in self.words:
            raise SystemExit(f"no words for {name}")
        return self.words[name]

    def write(self, path, body):
        file = self.root / path
        if file.exists() and not self.again:
            return
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(body, encoding="utf-8", newline="\n")
        self.made.append(str(path))

    def types(self, tag, name, kinds=None):
        rows = ""
        for one in (kinds or MADE.get(tag, "")).split():
            full = f"{tag}{one}.{name}"
            rows += (f'\t\t\t<xr:GeneratedType name="{full}" category="{one}">\n\t\t\t\t<xr:TypeId>{self.ident(full, "type")}</xr:TypeId>\n'
                     f'\t\t\t\t<xr:ValueId>{self.ident(full, "value")}</xr:ValueId>\n\t\t\t</xr:GeneratedType>\n')
        return f"\t\t<InternalInfo>\n{rows}\t\t</InternalInfo>\n" if rows else ""

    def put(self, tag, name, properties="", children=None, words=None):
        """One object: its file and a line in the root file."""
        self.objects.append((tag, name))
        called = f"<Synonym>{text(words or self.says(name))}</Synonym>" if tag != "Language" else ""
        inner = "" if children is None else ("\t\t<ChildObjects>\n" + "".join(f"\t\t\t{child}\n" for child in children) + "\t\t</ChildObjects>\n" if children else "\t\t<ChildObjects/>\n")
        self.write(f"{FOLDERS[tag]}/{name}.xml",
                   f'{HEAD}\t<{tag} uuid="{self.ident(tag, name)}">\n{self.types(tag, name)}\t\t<Properties><Name>{name}</Name>{called}{properties}</Properties>\n{inner}\t</{tag}>\n</MetaDataObject>\n')

    def predefined(self, tag, name, items):
        """Items the configuration itself knows by name."""
        self.write(f"{FOLDERS[tag]}/{name}/Ext/Predefined.xml", '<?xml version="1.0" encoding="UTF-8"?>\n<PredefinedData xmlns="http://v8.1c.ru/8.3/xcf/predef" xmlns:v8="http://v8.1c.ru/8.1/data/core" '
                   f'xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:type="{tag}PredefinedItems" version="2.18">\n'
                   + "".join(f'<Item id="{self.ident(tag, name, one)}"><Name>{one}</Name>{body}</Item>\n' for one, body in items) + "</PredefinedData>\n")

    def field(self, owner, line, tag="Attribute", extra=""):
        """`Name type marks`; marks: `!` must be filled, `#` is indexed, `+` for folders, too."""
        name, spec = line.split(" ", 1)
        marks = ""
        while spec[-1] in "!#+":
            marks, spec = marks + spec[-1], spec[:-1].rstrip()
        more = ("<FillChecking>ShowError</FillChecking>" if "!" in marks else "") + ("<Indexing>Index</Indexing>" if "#" in marks else "") + ("<Use>ForFolderAndItem</Use>" if "+" in marks else "")
        return f'<{tag} uuid="{self.ident(owner, tag, name)}"><Properties><Name>{name}</Name><Synonym>{text(self.says(name))}</Synonym>{kind(spec)}{more}{extra}</Properties></{tag}>'

    def table(self, tag, owner, name, lines):
        full = f"{owner}.{name}"
        types = "".join(f'<xr:GeneratedType name="{tag}{one}.{full}" category="{one}"><xr:TypeId>{self.ident(tag, one, full, "type")}</xr:TypeId>'
                        f'<xr:ValueId>{self.ident(tag, one, full, "value")}</xr:ValueId></xr:GeneratedType>' for one in ("TabularSection", "TabularSectionRow"))
        return (f'<TabularSection uuid="{self.ident(tag, full)}"><InternalInfo>{types}</InternalInfo><Properties><Name>{name}</Name><Synonym>{text(self.says(name))}</Synonym></Properties><ChildObjects>'
                + "".join("\n\t\t\t\t" + self.field(f"{tag}.{full}", line) for line in lines) + "\n\t\t\t</ChildObjects></TabularSection>")

    def form_file(self, owner, name, words, main=True):
        """The description of a form beside its owner."""
        folder = f"{owner}/Forms/{name}" if owner else f"CommonForms/{name}"
        if owner:
            self.write(f"{folder}.xml", f'{HEAD}\t<Form uuid="{self.ident(owner, name)}"><Properties><Name>{name}</Name><Synonym>{text(words)}</Synonym><FormType>Managed</FormType></Properties></Form>\n</MetaDataObject>\n')
        return f"{folder}/Ext/Form.xml"

    def root_file(self, properties):
        classes = ["9cd510cd-abfc-11d4-9434-004095e12fc7", "9fcd25a0-4822-11d4-9414-008048da11f9", "e3687481-0a87-462c-a166-9f34594f9bba", "9de14907-ec23-4a07-96f0-85521cb6b53b",
                   "51f2d5d8-ea4d-4064-8892-82951750031e", "e68182ea-4237-4383-967f-90c1e3370bc7", "fb282519-d103-4dd3-bc12-cb271d631dfc"]
        own = "".join(f"\t\t\t<xr:ContainedObject><xr:ClassId>{one}</xr:ClassId><xr:ObjectId>{self.ident('root', one)}</xr:ObjectId></xr:ContainedObject>\n" for one in classes)
        rows = "".join(f"\t\t\t<{tag}>{name}</{tag}>\n" for tag, name in sorted(self.objects, key=lambda one: ORDER.index(one[0])))
        self.write("Configuration.xml", f'{HEAD}\t<Configuration uuid="{self.ident("root")}">\n\t\t<InternalInfo>\n{own}\t\t</InternalInfo>\n\t\t<Properties>{properties}</Properties>\n'
                   f"\t\t<ChildObjects>\n{rows}\t\t</ChildObjects>\n\t</Configuration>\n</MetaDataObject>\n")


class Form:
    """A managed form: items are numbered as they are added."""
    def __init__(self, configuration):
        self.cfg, self.last = configuration, 0

    def number(self):
        self.last += 1
        return self.last

    def tail(self, name, menu=True):
        return ((f'<ContextMenu name="{name}КонтекстноеМеню" id="{self.number()}"/>' if menu else "")
                + f'<ExtendedTooltip name="{name}РасширеннаяПодсказка" id="{self.number()}"/>')

    def events(self, events):
        return "<Events>" + "".join(f'<Event name="{event}">{handler}</Event>' for event, handler in events.items()) + "</Events>" if events else ""

    def item(self, tag, name, path=None, more="", title=None, events=None):
        """`more`: properties; what stands before `//` goes before the title, as the order of 1C wants it."""
        number = self.number()
        before, _, after = more.rpartition("//")
        named = f"<Title>{text(title)}</Title>" if title else ""
        return f'<{tag} name="{name}" id="{number}">' + (f"<DataPath>{path}</DataPath>" if path else "") + before + named + after + self.tail(name) + self.events(events) + f"</{tag}>\n"

    def input(self, name, path=None, more="", title=None, events=None):
        return self.item("InputField", name, path or f"Объект.{name}", more, title, events)

    def label(self, name, path=None, more="", title=None, events=None):
        return self.item("LabelField", name, path or name, more, title, events)

    def check(self, name, path=None, events=None, more=""):
        return self.item("CheckBoxField", name, path or f"Объект.{name}", more + "<CheckBoxType>Auto</CheckBoxType>", None, events)

    def note(self, name, title, more="", events=None):
        return self.item("LabelDecoration", name, None, more, title, events)

    def group(self, name, items, way="Horizontal", title=None, look="None", more=""):
        number = self.number()
        named = f"<Title>{text(title)}</Title>" if title else ""
        hidden = "" if title else "<ShowTitle>false</ShowTitle>"
        return f'<UsualGroup name="{name}" id="{number}">{named}{more}<Group>{way}</Group><Representation>{look}</Representation>{hidden}{self.tail(name, False)}<ChildItems>\n{"".join(items)}</ChildItems></UsualGroup>\n'

    def columns(self, name, items):
        """Columns of a table that stand one under another."""
        number = self.number()
        return f'<ColumnGroup name="{name}" id="{number}"><Group>Vertical</Group><ShowTitle>false</ShowTitle>{self.tail(name, False)}<ChildItems>\n{"".join(items)}</ChildItems></ColumnGroup>\n'

    def button(self, name, command=None, more="", bar=False):
        number = self.number()
        sort = "CommandBarButton" if bar else "UsualButton"
        return f'<Button name="{name}" id="{number}"><Type>{sort}</Type>{more}<CommandName>{command or "Form.Command." + name}</CommandName>{self.tail(name, False)}</Button>\n'

    def table(self, name, path, items, more="", events=None):
        number = self.number()
        bar = self.number()
        return (f'<Table name="{name}" id="{number}">{more}<DataPath>{path}</DataPath><ContextMenu name="{name}КонтекстноеМеню" id="{self.number()}"/>'
                f'<AutoCommandBar name="{name}КоманднаяПанель" id="{bar}"/><ExtendedTooltip name="{name}РасширеннаяПодсказка" id="{self.number()}"/>{self.events(events)}<ChildItems>\n{"".join(items)}</ChildItems></Table>\n')

    def whole(self, items, attributes, commands=(), events=None, bar="", title=None, auto=True, looks="", without=()):
        """`attributes`: (name, type XML, marks); `commands`: (name, words, more); `looks`: the conditional appearance; `without`: standard commands it does not offer."""
        own = "".join(f'<Attribute name="{name}" id="{number}">{sort}{more}</Attribute>\n' for number, (name, sort, more) in enumerate(attributes, 1))
        told = "".join(f'<Command name="{name}" id="{number}"><Title>{text(words)}</Title>{more}<Action>{name}</Action></Command>\n' for number, (name, words, more) in enumerate(commands, 1))
        head = f"<Title>{text(title)}</Title><AutoTitle>false</AutoTitle>\n" if title else ""
        head += ("<CommandSet>" + "".join(f"<ExcludedCommand>{one}</ExcludedCommand>" for one in without) + "</CommandSet>\n") if without else ""
        panel = f'<AutoCommandBar name="ФормаКоманднаяПанель" id="-1">{"" if auto else "<Autofill>false</Autofill>"}' + (f"<ChildItems>\n{bar}</ChildItems>" if bar else "") + "</AutoCommandBar>\n"
        return (FORM_HEAD + head + panel + self.events(events) + "\n<ChildItems>\n" + "".join(items) + "</ChildItems>\n<Attributes>\n" + own + looks + "</Attributes>\n"
                + (f"<Commands>\n{told}</Commands>\n" if told else "") + "</Form>\n")
