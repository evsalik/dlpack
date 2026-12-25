"""Cuts the app's variable Archivo into the fixed files the window loads.

    python3 mkfonts.py ../../../shell/ui/fonts/archivo.woff2 .

GPUI on Windows does not take a weight between the named ones (650) or a width from a
variable font, so every weight and width the window uses is a file of its own, each
with a family name of its own ("Archivo 650"). Needs fonttools and brotli.
"""
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

# (weight, width in per cent, family name)
CUTS = [
    (400, 100, "Archivo 400"),
    (500, 100, "Archivo 500"),
    (600, 100, "Archivo 600"),
    (650, 100, "Archivo 650"),
    (650, 78, "Archivo 650 Figures"),
]

src, out = sys.argv[1], sys.argv[2]
for weight, width, family in CUTS:
    f = TTFont(src)
    f.flavor = None
    f = instancer.instantiateVariableFont(f, {"wght": weight, "wdth": width})
    for rec in f["name"].names:
        if rec.nameID in (1, 4, 16):
            rec.string = family
        elif rec.nameID in (2, 17):
            rec.string = "Regular"
        elif rec.nameID == 6:
            rec.string = family.replace(" ", "-")
        elif rec.nameID == 3:
            rec.string = family + " static"
    # without the typographic names every text system groups by the plain family name
    f["name"].names = [r for r in f["name"].names if r.nameID not in (16, 17, 21, 22, 25)]
    # each file says it is the regular face of its own family
    f["OS/2"].usWeightClass = 400
    f["OS/2"].usWidthClass = 5
    f["OS/2"].fsSelection = (f["OS/2"].fsSelection & ~0x21) | 0x40
    f["head"].macStyle = 0
    # the same bytes every time
    f["head"].modified = f["head"].created
    f.recalcTimestamp = False
    if "STAT" in f:
        del f["STAT"]
    name = family.lower().replace(" ", "-") + ".ttf"
    f.save(f"{out}/{name}")
    print(name)
