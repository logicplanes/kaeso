#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools[woff]==4.63.0"]
# ///
"""Makes the letters a shared link's picture is written in: Inter Medium at its display size, Latin and the signs of currencies.

    scripts/picture-font.py    writes crates/kaeso-server/assets/inter-medium.json from the fonts of @logicplanes/taso

For each character how far it leads and its outline as an SVG path in font units, y down; for the pairs that lean to each
other a class for the left and the right one and what to add between two classes.
"""

import hashlib
import json
from pathlib import Path

from fontTools.misc.transform import Transform
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = Path(__file__).parent.parent
FONTS = ROOT / "packages/ui/node_modules/@logicplanes/taso/dist/fonts"
OUT = ROOT / "crates/kaeso-server/assets/inter-medium.json"


def latin(c: int) -> bool:
    return c >= 0x20 and c not in (0xA0, 0x200B, 0xFEFF) and not 0x300 <= c <= 0x323


def extended(c: int) -> bool:
    return 0x100 <= c <= 0x17F or 0x218 <= c <= 0x21B or c == 0x1E9E or 0x20A0 <= c <= 0x20BF


def kerning(font: TTFont):
    gpos = font["GPOS"].table
    wanted = {i for f in gpos.FeatureList.FeatureRecord if f.FeatureTag == "kern" for i in f.Feature.LookupListIndex}
    tables = []
    for i in sorted(wanted):
        for t in gpos.LookupList.Lookup[i].SubTable:
            t = getattr(t, "ExtSubTable", t)
            if t.LookupType == 2:
                tables.append(t)

    def between(left: str, right: str) -> int:
        for t in tables:
            if left not in t.Coverage.glyphs:
                continue
            if t.Format == 1:
                pairs = t.PairSet[t.Coverage.glyphs.index(left)].PairValueRecord
                found = next((p.Value1 for p in pairs if p.SecondGlyph == right), None)
                if found is None:
                    continue
            else:
                row = t.Class1Record[t.ClassDef1.classDefs.get(left, 0)]
                found = row.Class2Record[t.ClassDef2.classDefs.get(right, 0)].Value1
            return getattr(found, "XAdvance", 0) or 0
        return 0

    return between


glyphs: dict[str, list] = {}
rows: dict[str, dict[str, int]] = {}
made_from = {}
for name, keep in (("inter-latin-opsz-normal", latin), ("inter-latin-ext-opsz-normal", extended)):
    file = FONTS / f"{name}.woff2"
    made_from[file.name] = hashlib.sha256(file.read_bytes()).hexdigest()
    font = instancer.instantiateVariableFont(TTFont(file), {"opsz": 32, "wght": 500})
    cmap = {chr(c): g for c, g in font.getBestCmap().items() if keep(c) and chr(c) not in glyphs}
    shapes, between = font.getGlyphSet(), kerning(font)
    for c, g in cmap.items():
        pen = SVGPathPen(shapes, ntos=lambda v: str(round(v)))
        shapes[g].draw(TransformPen(pen, Transform(1, 0, 0, -1, 0, 0)))
        glyphs[c] = [font["hmtx"][g][0], pen.getCommands()]
        rows[c] = {d: k for d, h in cmap.items() if (k := between(g, h))}
    units = font["head"].unitsPerEm

letters = sorted(glyphs)
left: dict[tuple, int] = {}
right: dict[tuple, int] = {}
lefts = {c: left.setdefault(tuple(rows[c].get(d, 0) for d in letters), len(left)) for c in letters}
rights = {d: right.setdefault(tuple(rows[c].get(d, 0) for c in letters), len(right)) for d in letters}
between = [[0] * len(right) for _ in left]
for c in letters:
    for d in letters:
        between[lefts[c]][rights[d]] = rows[c].get(d, 0)

OUT.write_text(
    json.dumps(
        {
            "made_from": made_from,
            "units": units,
            "letters": {c: [lefts[c], rights[c], *glyphs[c]] for c in letters},
            "between": between,
        },
        ensure_ascii=False,
        separators=(",", ":"),
    )
    + "\n"
)
print(f"{OUT.relative_to(ROOT)}: {OUT.stat().st_size} bytes, {len(letters)} characters, {len(left)} by {len(right)} classes")
