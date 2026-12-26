"""Cuts the app's variable Archivo into the fixed files the window loads.

    python3 mkfonts.py ../../../shell/ui/fonts/archivo.woff2 . [GolosText[wght].ttf]

Archivo has no Cyrillic letters. With the third argument, Golos Text's are added to the
four word weights (README.md here says where that file comes from).

GPUI on Windows does not take a weight between the named ones (650) or a width from a
variable font, so every weight and width the window uses is a file of its own, each
with a family name of its own ("Archivo 650"). Needs fonttools and brotli.
"""
import io
import sys

from fontTools.merge import Merger
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.varLib import instancer

# (weight, width in per cent, family name)
CUTS = [
    (400, 100, "Archivo 400"),
    (500, 100, "Archivo 500"),
    (600, 100, "Archivo 600"),
    (650, 100, "Archivo 650"),
    (650, 78, "Archivo 650 Figures"),
]

# Russian and its neighbours, the number sign and "about equal"
CYRILLIC = [*range(0x0400, 0x0460), 0x0490, 0x0491, 0x2116, 0x2248]
# Golos Text's capitals are 700 high in 1000, Archivo's 686: its letters are drawn that much smaller.
GOLOS_EM = 980


def cyrillic(golos, weight, upem):
    """Golos Text's Cyrillic letters at this weight, sized for Archivo's em."""
    f = TTFont(golos)
    f = instancer.instantiateVariableFont(f, {"wght": weight})
    options = Options()
    options.layout_features = ["kern", "mark", "mkmk"]
    options.drop_tables += ["STAT", "vhea", "vmtx"]
    options.name_IDs = [1, 2]
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=CYRILLIC)
    subsetter.subset(f)
    scale_upem(f, GOLOS_EM)
    f["head"].unitsPerEm = upem
    out = io.BytesIO()
    f.save(out)
    return out.getvalue()


def merged(font, golos, weight):
    """`font` with the Cyrillic letters in it; names, sizes and line heights stay `font`'s."""
    first = io.BytesIO()
    font.save(first)
    second = io.BytesIO(cyrillic(golos, weight, font["head"].unitsPerEm))
    first.seek(0)
    both = Merger().merge([first, second])
    for table in ("name", "OS/2", "hhea", "head"):
        kept = TTFont(io.BytesIO(first.getvalue()))[table]
        if table == "head":
            for box in ("xMin", "yMin", "xMax", "yMax"):
                of = min if box.endswith("Min") else max
                setattr(kept, box, of(getattr(kept, box), getattr(both["head"], box)))
            both["head"] = kept
        elif table == "name":
            both["name"] = kept
        elif table == "OS/2":
            both["OS/2"] = kept
        else:
            for field in ("ascent", "descent", "lineGap"):
                setattr(both["hhea"], field, getattr(kept, field))
    return both


src, out = sys.argv[1], sys.argv[2]
golos = sys.argv[3] if len(sys.argv) > 3 else None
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
    # the figures' cut holds no words
    if golos and width == 100:
        f = merged(f, golos, weight)
        f.recalcTimestamp = False
    f.save(f"{out}/{name}")
    print(name)
