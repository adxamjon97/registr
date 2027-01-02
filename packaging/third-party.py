#!/usr/bin/env python3
"""Licences of everything inside the programs: names, versions, licences and their texts, for THIRD-PARTY.txt of a package.
  packaging/third-party.py <target, as x86_64-unknown-linux-gnu> [<Cargo.toml>, by default the one of the studio] > THIRD-PARTY.txt
Ends with an error, and nothing is packed, when a crate has a licence that is not allowed or no text of it can be found."""
import json, os, re, subprocess, sys

ALLOWED = {"MIT", "Apache-2.0", "ISC", "BSD-2-Clause", "BSD-3-Clause", "Zlib", "Unicode-3.0", "Unicode-DFS-2016", "MPL-2.0", "CC0-1.0", "Unlicense", "BSL-1.0", "OFL-1.1"}
OURS = {"MIT", "Apache-2.0", "BSL-1.0"}
# MPL-2.0 asks to give the source of the changed files: it is allowed only for crates that are data
MPL_DATA = {"webpki-roots", "webpki-root-certs"}
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONTS = [("Inter", "OFL-1.1", "Inter-LICENSE.txt"), ("JetBrains Mono", "OFL-1.1", "JetBrainsMono-OFL.txt"), ("Lucide icons", "ISC", "lucide-LICENSE.txt")]


def chosen(text, name):
    """The licences we take, or None. Of `A OR B` one allowed is enough, of `A AND B` each is needed."""
    words = re.findall(r"[()]|[^\s()/]+|/", text)
    pos = 0

    def atom():
        nonlocal pos
        if pos >= len(words): return None
        w = words[pos]; pos += 1
        if w == "(":
            r = either(); pos += 1
            return r
        if words[pos:pos + 1] == ["WITH"]:  # an exception only adds rights, but it is not on the list
            pos += 2
            return None
        return {w} if w in ALLOWED and (w != "MPL-2.0" or name in MPL_DATA) else None

    def both():
        nonlocal pos
        r = atom()
        while words[pos:pos + 1] == ["AND"]:
            pos += 1; x = atom()
            r = r | x if r is not None and x is not None else None
        return r

    def either():
        nonlocal pos
        r = both()
        while words[pos:pos + 1] in (["OR"], ["/"]):
            pos += 1; x = both()
            # of two that suit, the one whose text we have if the crate brings none
            if r is None or (x is not None and not r <= OURS and x <= OURS): r = x
        return r

    r = either()
    return r if pos == len(words) else None


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f: return "\n".join(x.rstrip() for x in f.read().strip().splitlines())


def texts(p, take):
    """The files of licences in a crate; for a crate without them the usual text of its licence."""
    d = os.path.dirname(p["manifest_path"])
    names = sorted(f for f in os.listdir(d) if re.match(r"(?i)(licen[cs]e|copying|unlicense|notice|copyright)", f) and os.path.isfile(os.path.join(d, f)))
    if p.get("license_file") and p["license_file"] not in names: names.append(p["license_file"])
    # which of its licences a file holds is seen from its name only sometimes, so all go in, but GPL that was not chosen
    found = [read(os.path.join(d, f)) for f in names if "GPL" not in f.upper()]
    if found: return found
    who = ", ".join(re.sub(r"\s*<.*?>", "", a) for a in p["authors"]) or f"the authors of {p['name']}"
    out = []
    for l in sorted(take):
        if l == "MIT": out.append(re.sub(r"(?m)^Copyright.*$", f"Copyright (c) {who}", read(f"{ROOT}/LICENSE-MIT"), count=1))
        elif l == "Apache-2.0": out.append(read(f"{ROOT}/LICENSE-APACHE"))
        elif l == "BSL-1.0": out.append(read(f"{ROOT}/packaging/BSL-1.0.txt"))
        else: return []
    return out


def main():
    if len(sys.argv) < 2: sys.exit(__doc__)
    manifest = sys.argv[2] if len(sys.argv) > 2 else f"{ROOT}/studio/Cargo.toml"
    m = json.loads(subprocess.run([os.environ.get("CARGO", "cargo"), "metadata", "--locked", "--format-version", "1", "--all-features", "--filter-platform", sys.argv[1], "--manifest-path", manifest], check=True, stdout=subprocess.PIPE).stdout)
    used = {n["id"] for n in m["resolve"]["nodes"]}
    bad, rows, by = [], [], {}
    for p in sorted((p for p in m["packages"] if p["id"] in used and p["source"]), key=lambda p: (p["name"], p["version"])):
        name, take = f"{p['name']} {p['version']}", chosen(p["license"] or "", p["name"])
        if take is None: bad.append(f"{name}: the licence \"{p['license'] or 'not given'}\" is not in the list"); continue
        # a crate that was put out without its licence has a neighbour from the same repository with it
        t = texts(p, take) or next((x for q in m["packages"] if q["repository"] and q["repository"] == p["repository"] and q["license"] == p["license"] and q is not p for x in [texts(q, take)] if x), [])
        if not t: bad.append(f"{name}: no text of the licence {p['license']}")
        rows.append((name, p["license"], p["repository"] or ""))
        for x in t: by.setdefault(x, []).append(name)
    for name, l, f in FONTS:
        rows.append((name, l, "")); by.setdefault(read(f"{ROOT}/studio/fonts/{f}"), []).append(name)
    # the program for phones goes into the packages with a window, and the reader of QR codes is inside it
    if os.environ.get("ANDROID") and len(sys.argv) < 3:
        rows.append(("ZXing core 3.3.3, inside registr-android.apk", "Apache-2.0", "https://github.com/zxing/zxing"))
        by.setdefault(read(f"{ROOT}/LICENSE-APACHE"), []).append("ZXing core 3.3.3")
    if bad: sys.exit("\n".join(["Third-party licences:"] + bad))
    out = ["Registr is under MIT or Apache-2.0. It contains the works of other people listed here; their licences follow.", "SQLite, inside libsqlite3-sys, is in the public domain.", ""]
    out += [f"{n}  |  {l}  |  {r}".rstrip(" |") for n, l, r in rows]
    for t, names in sorted(by.items(), key=lambda x: x[1]): out += ["", "=" * 80, ", ".join(names), "-" * 80, t]
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    print("\n".join(out))


main()
