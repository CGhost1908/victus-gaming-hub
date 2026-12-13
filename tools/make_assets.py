"""Draws the app logo, tray icons and the exe icon.

The mark is a V outline with flowing contour lines inside, in each theme's
gradient. Everything is drawn 4x larger and scaled down for smooth edges.
Run from the project root: python tools/make_assets.py
"""

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

THEMES = {
    "blue": ((0x00, 0xF0, 0xF0), (0x14, 0x46, 0xFF)),
    "fire": ((0xFF, 0x1E, 0x00), (0xFF, 0xD2, 0x00)),
    "neon": ((0x7A, 0x00, 0xFF), (0xFF, 0x00, 0x99)),
    "green": ((0x6C, 0xFF, 0x00), (0x00, 0xE6, 0x7A)),
}
SCALE = 4
OUT = Path(__file__).resolve().parent.parent / "assets"

# V outline on a 2:1 box, as fractions of width and height.
V_SHAPE = [(0.0, 0.0), (0.33, 0.0), (0.5, 0.36), (0.67, 0.0), (1.0, 0.0), (0.5, 1.0)]


def gradient(size: tuple[int, int], start: tuple, end: tuple) -> Image.Image:
    width, height = size
    row = Image.new("RGB", (width, 1))
    for x in range(width):
        t = x / max(width - 1, 1)
        row.putpixel((x, 0), tuple(round(a + (b - a) * t) for a, b in zip(start, end)))
    return row.resize((width, height))


def v_points(left: float, top: float, width: float, height: float) -> list[tuple[float, float]]:
    return [(left + x * width, top + y * height) for x, y in V_SHAPE]


def contour_lines(draw: ImageDraw.ImageDraw, box: tuple, line: int, count: int = 7) -> None:
    """Flowing lines; an original pattern, not traced from any artwork."""
    left, top, width, height = box
    for index in range(count):
        place = index * 7 / count
        base = top + height * (0.08 + place * 0.13)
        phase = place * 0.9
        points = []
        for step in range(121):
            t = step / 120
            wave = math.sin(t * math.pi * 2.2 + phase) * 0.07 + math.sin(t * math.pi * 5 + phase * 2) * 0.025
            points.append((left + t * width, base + wave * height + (t - 0.5) * 0.18 * height))
        draw.line(points, fill=255, width=line, joint="curve")


def mark(size: tuple[int, int], colors: tuple, filled: bool) -> Image.Image:
    """The V mark on a transparent background, `size` in final pixels."""
    width, height = size[0] * SCALE, size[1] * SCALE
    pad = width * 0.04
    box = (pad, pad, width - 2 * pad, height - 2 * pad)
    shape = Image.new("L", (width, height))
    ImageDraw.Draw(shape).polygon(v_points(*box), fill=255)
    if filled:
        alpha = shape
    else:
        stroke = max(int(width * 0.012), SCALE)
        outline = Image.new("L", (width, height))
        ImageDraw.Draw(outline).line(v_points(*box) + [v_points(*box)[0]], fill=255, width=stroke, joint="curve")
        lines = Image.new("L", (width, height))
        contour_lines(ImageDraw.Draw(lines), box, max(stroke * 2 // 3, SCALE))
        alpha = ImageChops.lighter(outline, ImageChops.multiply(lines, shape))
    image = gradient((width, height), *colors).convert("RGBA")
    image.putalpha(alpha)
    return image.resize(size, Image.LANCZOS)


def icon(size: int, colors: tuple) -> Image.Image:
    """The logo for a square icon: fewer, relatively thicker lines when small."""
    side = size * SCALE
    # Taller than the 2:1 logo, so that it still reads in a small square.
    width, height = side * 0.96, side * 0.68
    box = ((side - width) / 2, (side - height) / 2, width, height)
    points = v_points(*box)
    shape = Image.new("L", (side, side))
    ImageDraw.Draw(shape).polygon(points, fill=255)
    stroke = round(max(size * 0.03, 1.5 if size >= 24 else 1.2) * SCALE)
    count = 7 if size >= 128 else 4 if size >= 48 else 2
    lines = Image.new("L", (side, side))
    contour_lines(ImageDraw.Draw(lines), box, round(max(size * 0.018, 1.1) * SCALE), count)
    alpha = ImageChops.multiply(lines, shape)
    outline = ImageDraw.Draw(alpha)
    outline.line(points + points[:2], fill=255, width=stroke, joint="curve")
    if size < 48:
        # A faint fill keeps the shape visible on any taskbar.
        alpha = ImageChops.lighter(alpha, shape.point(lambda v: v * 2 // 5))
    image = gradient((side, side), *colors).convert("RGBA")
    image.putalpha(alpha)
    return image.resize((size, size), Image.LANCZOS)


# The Store build's own mark: a hexagon, like a piece of amber.
HEXAGON = [(0.5, 0.03), (0.91, 0.265), (0.91, 0.735), (0.5, 0.97), (0.09, 0.735), (0.09, 0.265)]


def hexagon(size: int, colors: tuple) -> Image.Image:
    side = size * SCALE
    points = [(x * side, y * side) for x, y in HEXAGON]
    shape = Image.new("L", (side, side))
    ImageDraw.Draw(shape).polygon(points, fill=255)
    count = 7 if size >= 128 else 4 if size >= 48 else 2
    alpha = Image.new("L", (side, side))
    box = (0, side * 0.04, side, side * 0.88)
    contour_lines(ImageDraw.Draw(alpha), box, round(max(size * 0.018, 1.1) * SCALE), count)
    alpha = ImageChops.multiply(alpha, shape)
    stroke = round(max(size * 0.028, 1.4) * SCALE)
    ImageDraw.Draw(alpha).line(points + points[:2], fill=255, width=stroke, joint="curve")
    if size < 48:
        alpha = ImageChops.lighter(alpha, shape.point(lambda v: v * 2 // 5))
    image = gradient((side, side), *colors).convert("RGBA")
    image.putalpha(alpha)
    return image.resize((size, size), Image.LANCZOS)


def store_assets() -> None:
    folder = OUT / "store"
    folder.mkdir(exist_ok=True)
    for name, colors in THEMES.items():
        # The window draws logos in a 2:1 box, so the mark is centred in one.
        logo = Image.new("RGBA", (256, 128))
        logo.paste(hexagon(128, colors), (64, 0))
        logo.save(folder / f"logo_{name}.png", optimize=True)
        hexagon(32, colors).save(folder / f"icon_{name}.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    images = [hexagon(size, THEMES["fire"]) for size in sizes]
    images[-1].save(folder / "app.ico", sizes=[(s, s) for s in sizes], append_images=images[:-1])


def main() -> None:
    OUT.mkdir(exist_ok=True)
    for name, colors in THEMES.items():
        # 2x the 128x64 logical size the window draws it at.
        mark((256, 128), colors, filled=False).save(OUT / f"logo_{name}.png", optimize=True)
        icon(32, colors).save(OUT / f"icon_{name}.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    images = [icon(size, THEMES["fire"]) for size in sizes]
    images[-1].save(OUT / "app.ico", sizes=[(s, s) for s in sizes], append_images=images[:-1])
    store_assets()
    for stale in ["wordmark.png"]:
        (OUT / stale).unlink(missing_ok=True)


if __name__ == "__main__":
    main()
