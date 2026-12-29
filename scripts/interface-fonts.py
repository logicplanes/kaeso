#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools[woff]==4.63.0"]
# ///
"""Cuts the interface fonts down to the weights Kaeso writes in: 400 to 700, the last for the browser's own bold.

    scripts/interface-fonts.py <folder>    writes packages/ui/src/styles/fonts from Fontsource's full variable files

The folder holds Fontsource's files under the names used here. Every page loads the Latin ones before its first text, and the
weights nobody uses were a quarter of them. Afterwards: scripts/picture-font.py, and the sums in packages/ui/brand-assets.json.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS = Path(__file__).parent.parent / "packages/ui/src/styles/fonts"

for out in sorted(FONTS.glob("*.woff2")):
    font = instancer.instantiateVariableFont(TTFont(Path(sys.argv[1]) / out.name, recalcTimestamp=False), {"wght": (400, 700)})
    font.flavor = "woff2"
    font.save(out)
    print(f"{out.name}: {out.stat().st_size} bytes")
