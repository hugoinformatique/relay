#!/usr/bin/env python3
"""Dessine les icônes de l'iPhone et de la montre : la marque de `apps/desktop/src-tauri/icons/icon.svg`, à fond perdu.

Usage : python3 apps/ios/scripts/icon.py (demande Pillow)."""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "App/Resources/Assets.xcassets/AppIcon.appiconset"
WATCH = ROOT / "Watch/Resources/Assets.xcassets/AppIcon.appiconset"
SIZE, FINE = 1024, 4
# Le carré arrondi de l'icône du Mac va de 100 à 924 : ici il remplit l'image.
SCALE = SIZE * FINE / 824


def at(value):
    return (value - 100) * SCALE


def draw(name, top, bottom, hole, mark, folder=OUT):
    side = SIZE * FINE
    ramp = Image.linear_gradient("L").resize((side, side))
    image = Image.composite(Image.new("RGB", (side, side), bottom), Image.new("RGB", (side, side), top), ramp)
    pen = ImageDraw.Draw(image)
    half = 22

    def bar(x0, y0, x1, y1):
        pen.rectangle([at(x0), at(y0), at(x1), at(y1)], fill=mark)

    def disc(x, y, radius, fill):
        pen.ellipse([at(x - radius), at(y - radius), at(x + radius), at(y + radius)], fill=fill)

    def bend(x, y, start):
        pen.arc([at(x - 80 - half), at(y - 80 - half), at(x + 80 + half), at(y + 80 + half)], start, start + 90, fill=mark, width=round(2 * half * SCALE))

    bar(332 - half, 591, 332 + half, 692)
    bend(412, 592, 180)
    bar(411, 512 - half, 613, 512 + half)
    bend(612, 432, 0)
    bar(692 - half, 332, 692 + half, 433)
    disc(332, 692, 74, mark)
    disc(692, 332, 74 + half, mark)
    disc(692, 332, 74 - half, hole)
    image.resize((SIZE, SIZE), Image.LANCZOS).save(folder / f"{name}.png", optimize=True)


draw("icon", "#3f6283", "#26405a", "#2d4a66", "#e9f0f6")
draw("icon-dark", "#1b2733", "#0d141b", "#121b24", "#a6c3de")
draw("icon-tinted", "#1a1a1a", "#000000", "#0a0a0a", "#f2f2f2")
# La montre découpe un cercle, que la marque ne touche pas.
draw("icon", "#3f6283", "#26405a", "#2d4a66", "#e9f0f6", WATCH)
