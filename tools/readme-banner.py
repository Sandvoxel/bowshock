#!/usr/bin/env python3
"""Draws the README banner: the logo and the name on a transparent ground, in a version for GitHub's dark theme and one for its light
theme (guide/src/images/banner-dark.png, banner-light.png; the README picks with a <picture> element).

    python3 tools/readme-banner.py

The logo is cut out of the app icon `crates/bowshock/assets/icons/bowshock.png` (made by `bowshock icons`): the icon's dark tile becomes
transparent, the orange arc stays, and the nose takes the theme's text colour. Needs Pillow and NumPy.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ICON = ROOT / "crates/bowshock/assets/icons/bowshock.png"
FONT = ROOT / "crates/bowshock/assets/fonts/IBMPlexSans-SemiBold.ttf"
OUT = ROOT / "guide/src/images"

W, H = 1200, 200  # shown at 600 x 100
LOGO = 150
TEXT_PX = 96


def logo(nose_rgb):
    """The icon's mark on a transparent ground, the nose in `nose_rgb`."""
    icon = np.array(Image.open(ICON).convert("RGBA")).astype(float)
    tile = icon[128, 8, :3]
    alpha = np.clip(np.sqrt(((icon[..., :3] - tile) ** 2).sum(-1)) / 60.0, 0.0, 1.0)
    # the colour each pixel had before it was blended onto the tile
    a = np.maximum(alpha[..., None], 1e-3)
    rgb = np.clip((icon[..., :3] - tile * (1.0 - alpha[..., None])) / a, 0, 255)
    # the nose is the unsaturated part of the mark (the arc is orange): recolour it, keep its soft edge
    saturation = (rgb.max(-1) - rgb.min(-1)) / np.maximum(rgb.max(-1), 1.0)
    rgb[saturation < 0.35] = nose_rgb
    out = np.dstack([rgb, alpha * 255.0]).astype(np.uint8)
    return Image.fromarray(out, "RGBA").crop((6, 6, 250, 250)).resize((LOGO, LOGO), Image.LANCZOS)


def banner(text_rgb, name):
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    draw = ImageDraw.Draw(im)
    font = ImageFont.truetype(str(FONT), TEXT_PX)
    left, top, right, bottom = draw.textbbox((0, 0), "Bowshock", font=font)
    gap = 28
    x = (W - (LOGO + gap + right - left)) // 2
    im.alpha_composite(logo(text_rgb), (x, (H - LOGO) // 2))
    # the cap height centred on the logo
    draw.text((x + LOGO + gap - left, (H - (bottom - top)) // 2 - top), "Bowshock", font=font, fill=text_rgb)
    path = OUT / name
    im.save(path, optimize=True)
    print(path.relative_to(ROOT))


OUT.mkdir(parents=True, exist_ok=True)
banner((236, 239, 244), "banner-dark.png")  # for GitHub's dark theme
banner((31, 35, 40), "banner-light.png")  # for GitHub's light theme
