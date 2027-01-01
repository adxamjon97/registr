"""Makes `lucide.ttf` (only the icons used) and `src/icons.rs`: python3 icons.py <folder of the npm package lucide-static>"""
import json, os, sys
from fontTools import subset
from fontTools.ttLib import TTFont

HERE = os.path.dirname(os.path.abspath(__file__))
NAMES = """baseline table-cells-merge table-cells-split bold italic underline text-align-start text-align-center blocks grid-2x2 layout-template files search git-branch play square ellipsis redo-dot arrow-down-to-dot arrow-up-from-dot x plus check
chevron-right chevron-down triangle-alert circle-x save trash-2 sun-moon refresh-cw folder-open terminal database undo-2 redo-2
crosshair arrow-right-to-line list-tree log-out text-search braces variable book-open file-text list layers table-2 tags
arrow-left-right workflow square-check chart-column cog notebook-text hash calendar toggle-left link type shapes pause
message-square-code pencil folder-tree server arrow-left circle-check circle-dashed
landmark scale calculator calendar-clock list-ordered
printer file-down sun
zap sliders-horizontal arrow-up arrow-down chevron-left zoom-in zoom-out rectangle-vertical rectangle-horizontal arrow-down-wide-narrow arrow-up-narrow-wide rotate-ccw
user eye eye-off
chart-bar chart-line chart-area chart-pie chart-column-stacked chart-no-axes-column percent
copy house shopping-cart package wallet truck factory users settings briefcase-business monitor key funnel folder-plus
minus history circle-help share-2 clipboard-paste copy-plus list-checks
 scroll-text log-in lock external-link circle-alert box clock warehouse banknote boxes tag phone mail map-pin message-square building-2 weight ruler barcode id-card sigma globe image receipt-text flag text sparkles bookmark code cloud chevron-up map tablet smartphone mouse-pointer-click trending-up trending-down layout-dashboard
lightbulb split merge circle-stop maximize
square-function corner-down-left table binary scan-barcode app-window folder
git-commit-horizontal git-compare gauge download
grip-vertical palette text-align-end puzzle upload text-cursor-input columns-2
rotate-cw panel-left maximize-2
delete archive credit-card menu
usb ethernet-port cable waypoints wand-sparkles send languages
qr-code hammer scan-line
layout-grid coffee croissant milk cup-soda candy spray-can apple wheat gem shirt eraser store lock-open cookie cake-slice""".split()
font = sys.argv[1] + "/font/"
codes = json.load(open(font + "codepoints.json"))
with open(HERE + "/../src/icons.rs", "w") as f:
    f.write("//! Icons: a font with a part of Lucide 1.96.0 (ISC and MIT, `fonts/lucide-LICENSE.txt`). Made by `fonts/icons.py`.\n\n")
    for n in NAMES:
        f.write(f'pub const {n.upper().replace("-", "_")}: &str = "\\u{{{codes[n]:x}}}";\n')
t = TTFont(font + "lucide.ttf")
for x in ("GSUB", "GPOS"):  # ligatures by names: not needed
    if x in t:
        del t[x]
s = subset.Subsetter(subset.Options(hinting=False, glyph_names=False))
s.populate(unicodes=[codes[n] for n in NAMES])
s.subset(t)
for g in t.getGlyphOrder():  # Lucide says 0 for the left side of every drawing: they would stand too far left
    t["glyf"][g].expand(t["glyf"])  # else it does not know its sides yet
    t["hmtx"][g] = (t["hmtx"][g][0], getattr(t["glyf"][g], "xMin", 0))
t.save(HERE + "/lucide.ttf")
