"""Write the fonts WordPerch's font tests read (#144): an open-licence subset and synthetic fonts.

    nix-shell -p "python3.withPackages(p: [p.fonttools p.brotli])" --run "python3 -I tests/fixtures/fonts.py"

- `inter-latin.*` is a small subset of Inter (SIL Open Font License 1.1, see `fonts/Inter-OFL.txt`), the variable
  font the design kit already ships, as TTF, WOFF and WOFF2. `inter-latin-hmtx.woff2` also packs its metrics.
- `test-han.*` is a synthetic TrueType font with two Han characters, one of them a composite glyph, and an outline
  that reaches past the em box. `test-cff.otf` is a synthetic CFF OpenType font and `test-cff2.otf` a variable one.
- The Playground's reader font, `ui/catalog/src/desktopMain/resources/reader-fonts/harbor-display.ttf`, is Newsreader
  (SIL Open Font License 1.1, with its licence beside it) set at its display size and a light weight, cut to Latin
  and renamed Harbor Display, so a page set in a reader's own font looks different from the kit's.

Every outline in the synthetic fonts is a box, written here, and like the rest of this directory they're CC0.
"""
import sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont, woff2
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.ttLib.tables._g_l_y_f import Glyph, GlyphComponent

HERE = Path(__file__).parent
ROOT = HERE.parent.parent
OUT = HERE / "fonts"
STAMP = 3_000_000_000  # head.created and head.modified, so every run writes the same bytes


def save(font, path, flavor=None):
    font.recalcTimestamp = False
    font["head"].created = font["head"].modified = STAMP
    font.flavor = flavor
    font.save(str(path))


def box(pen, x0, y0, x1, y1):
    pen.moveTo((x0, y0)); pen.lineTo((x0, y1)); pen.lineTo((x1, y1)); pen.lineTo((x1, y0)); pen.closePath()


def inter():
    options = subset.Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    font = TTFont(str(ROOT / "ui/kit/src/commonMain/composeResources/font/inter.ttf"))
    subsetter = subset.Subsetter(options)
    subsetter.populate(text="WordPerch reads 2026.")
    subsetter.subset(font)
    save(font, OUT / "inter-latin.ttf")
    save(TTFont(str(OUT / "inter-latin.ttf")), OUT / "inter-latin.woff", "woff")
    save(TTFont(str(OUT / "inter-latin.ttf")), OUT / "inter-latin.woff2", "woff2")
    woff2.compress(str(OUT / "inter-latin.ttf"), str(OUT / "inter-latin-hmtx.woff2"), transform_tables={"glyf", "loca", "hmtx"})


def han():
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder([".notdef", "space", "uni6587", "half", "uni6F22", "wide"])
    fb.setupCharacterMap({0x20: "space", 0x6587: "uni6587", 0x6F22: "uni6F22", 0x4E00: "wide"})
    glyphs = {}
    for name, shapes in {".notdef": [(50, 0, 450, 700)], "space": [], "uni6587": [(60, -80, 940, 820), (200, 60, 800, 680)],
                         "half": [(0, 0, 400, 800)], "wide": [(-300, -200, 1300, 3000), (3, 4, 9, 12)]}.items():
        pen = TTGlyphPen(None)
        for shape in shapes:
            box(pen, *shape)
        glyphs[name] = pen.glyph()
    both = Glyph()
    both.numberOfContours = -1
    both.components = []
    for x in (0, 520):
        component = GlyphComponent()
        component.glyphName, component.x, component.y, component.flags = "half", x, 0, 0x0001 | 0x0002
        both.components.append(component)
    glyphs["uni6F22"] = both
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics({n: (500 if n == "space" else 1000, 0) for n in fb.font.getGlyphOrder()})
    fb.setupHorizontalHeader(ascent=880, descent=-120)
    fb.setupNameTable({"familyName": "WordPerch Test Han", "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=880, usWinAscent=880, usWinDescent=120)
    fb.setupPost()
    save(fb.font, OUT / "test-han.ttf")
    save(TTFont(str(OUT / "test-han.ttf")), OUT / "test-han.woff2", "woff2")


def cff():
    fb = FontBuilder(1000, isTTF=False)
    fb.setupGlyphOrder([".notdef", "A"])
    fb.setupCharacterMap({0x41: "A"})
    strings = {}
    for name in (".notdef", "A"):
        pen = T2CharStringPen(600, None)
        box(pen, 50, 0, 550, 700)
        strings[name] = pen.getCharString()
    fb.setupCFF("WordPerchTestOtf", {"FullName": "WordPerch Test OTF"}, strings, {})
    fb.setupHorizontalMetrics({".notdef": (600, 50), "A": (600, 50)})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({"familyName": "WordPerch Test OTF", "styleName": "Bold Italic"})
    fb.setupOS2(usWeightClass=700, fsSelection=0x01)
    fb.font["head"].macStyle = 0x03
    fb.setupPost()
    save(fb.font, OUT / "test-cff.otf")


def cff2():
    fb = FontBuilder(1000, isTTF=False)
    fb.setupGlyphOrder([".notdef", "A"])
    fb.setupCharacterMap({0x41: "A"})
    strings = {}
    for name in (".notdef", "A"):
        pen = T2CharStringPen(None, None, CFF2=True)
        box(pen, 50, 0, 550, 700)
        strings[name] = pen.getCharString()
    fb.setupCFF2(strings)
    fb.setupHorizontalMetrics({".notdef": (600, 50), "A": (600, 50)})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({"familyName": "WordPerch Test Variable", "styleName": "Regular"})
    fb.setupOS2()
    fb.setupPost()
    fb.setupFvar([("wght", 100, 400, 900, "Weight")], [])
    save(fb.font, OUT / "test-cff2.otf")


def harbor():
    from fontTools.varLib import instancer
    out = ROOT / "ui/catalog/src/desktopMain/resources/reader-fonts"
    out.mkdir(parents=True, exist_ok=True)
    font = instancer.instantiateVariableFont(TTFont(str(ROOT / "ui/kit/src/commonMain/composeResources/font/newsreader.ttf")), {"wght": 300, "opsz": 72})
    options = subset.Options()
    options.layout_features = ["kern", "liga", "calt"]
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=list(range(0x20, 0x7F)) + [0xA0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2013, 0x2014, 0x2026, 0xB7])
    subsetter.subset(font)
    names = font["name"]
    for record in list(names.names):
        if record.nameID in (1, 4, 16, 21):
            names.setName("Harbor Display", record.nameID, record.platformID, record.platEncID, record.langID)
        elif record.nameID in (2, 17, 22):
            names.setName("Light", record.nameID, record.platformID, record.platEncID, record.langID)
        elif record.nameID in (3, 6):
            names.setName("HarborDisplay-Light", record.nameID, record.platformID, record.platEncID, record.langID)
    names.removeNames(nameID=16); names.removeNames(nameID=17)
    font["OS/2"].usWeightClass = 300
    save(font, out / "harbor-display.ttf")
    (out / "Newsreader-OFL.txt").write_text("".join(l.rstrip() + "\n" for l in (ROOT / "ui/kit/licenses/Newsreader-OFL.txt").read_text().splitlines()))


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    inter(); han(); cff(); cff2(); harbor()
    for path in sorted(OUT.glob("*.*")):
        print(path.name, path.stat().st_size)
