#!/usr/bin/env python3
"""Draws the README banner (guide/src/images/banner.png) from the app icon and the app's fonts.

    python3 tools/readme-banner.py

The icon is `crates/bowshock/assets/icons/bowshock.png` (made by `bowshock icons`); the colours are sampled from it, so the banner
follows the logo. Needs Pillow.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ICON = ROOT / "crates/bowshock/assets/icons/bowshock.png"
FONTS = ROOT / "crates/bowshock/assets/fonts"
OUT = ROOT / "guide/src/images/banner.png"

W, H = 1600, 400  # shown at 800 x 200
icon = Image.open(ICON).convert("RGBA")
ground = icon.getpixel((8, 128))[:3]  # the tile's dark ground
accent = icon.getpixel((70, 128))[:3]  # the orange arc
ink = (230, 234, 240)
muted = (150, 160, 175)
amber = (232, 178, 64)

banner = Image.new("RGB", (W, H), ground)
draw = ImageDraw.Draw(banner)

# The mark: the icon, scaled to the banner's height less a margin.
size = 280
# inside the tile's 1 px frame, so the mark sits straight on the banner
mark = icon.crop((6, 6, icon.width - 6, icon.height - 6)).resize((size, size), Image.LANCZOS)
x0, y0 = 90, (H - size) // 2
banner.paste(mark, (x0, y0), mark)

sans = lambda weight, px: ImageFont.truetype(str(FONTS / f"IBMPlexSans-{weight}.ttf"), px)
mono = lambda weight, px: ImageFont.truetype(str(FONTS / f"IBMPlexMono-{weight}.ttf"), px)

tx = x0 + size + 70
word = sans("SemiBold", 132)
draw.text((tx, 92), "BOWSHOCK", font=word, fill=ink)
tag = sans("Regular", 46)
draw.text((tx + 4, 250), "Design, fly and analyze rockets", font=tag, fill=muted)

# The PRE-ALPHA chip, as in the top bar: amber text in an amber outline, right of the wordmark.
chip_font = mono("SemiBold", 30)
label = "PRE-ALPHA"
left, top, right, bottom = draw.textbbox((0, 0), label, font=chip_font)
cw, ch = right - left + 36, bottom - top + 24
cx = tx + draw.textlength("BOWSHOCK", font=word) + 40
cy = 92 + 58
draw.rounded_rectangle((cx, cy, cx + cw, cy + ch), radius=8, outline=amber, width=3)
draw.text((cx + 18 - left, cy + 12 - top), label, font=chip_font, fill=amber)

# A thin accent rule under the tagline.
draw.rectangle((tx + 4, 330, tx + 4 + 120, 334), fill=accent)

OUT.parent.mkdir(parents=True, exist_ok=True)
banner.save(OUT, optimize=True)
print(OUT.relative_to(ROOT))
