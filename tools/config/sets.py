#!/usr/bin/env python3
"""Folders of the ready configurations for the catalogue, from `examples/katalog.json`.

Configurations of one family have one code: each is a copy of its `from` with a name, a title and a version of its own.
Use: sets.py <an empty folder>, then `registr sign --catalogue <key> <the folder>/katalog.json <folder of the site>`.
"""
import json
import re
import shutil
import sys
from pathlib import Path
from xml.sax.saxutils import escape

EXAMPLES = Path(__file__).resolve().parents[2] / "examples"


def replaced(pattern, new, text):
    """The first place of the pattern: properties of the configuration stand before everything else."""
    result, count = re.subn(pattern, lambda _: new, text, count=1, flags=re.S)
    if count != 1:
        raise SystemExit(f"Configuration.xml: {pattern} is not found")
    return result


def make(one, into):
    """One configuration in its folder."""
    shutil.copytree(EXAMPLES / one.pop("from"), into)
    file = into / "Configuration.xml"
    title = "".join(f"<v8:item><v8:lang>{code}</v8:lang><v8:content>{escape(text)}</v8:content></v8:item>" for code, text in one["title"].items())
    text = file.read_text(encoding="utf-8")
    text = replaced(r"<Name>.*?</Name>", f"<Name>{one['name']}</Name>", text)
    text = replaced(r"<Synonym>.*?</Synonym>", f"<Synonym>{title}</Synonym>", text)
    text = replaced(r"<Version>.*?</Version>", f"<Version>{one['versions'][0]['version']}</Version>", text)
    file.write_text(text, encoding="utf-8")


def main():
    """All of them and the list beside."""
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        raise SystemExit(f"{out} is not empty")
    catalogue = json.loads((EXAMPLES / "katalog.json").read_text(encoding="utf-8"))
    for one in catalogue["configurations"]:
        make(one, out / one["id"])
        one["folder"] = one["id"]
    (out / "katalog.json").write_text(json.dumps(catalogue, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"{len(catalogue['configurations'])} configurations in {out}")


if __name__ == "__main__":
    main()
