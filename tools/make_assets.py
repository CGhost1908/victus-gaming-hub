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


def contour_lines(draw: ImageDraw.ImageDraw, box: tuple, line: int) -> None:
    """Flowing lines; an original pattern, not traced from any artwork."""
    left, top, width, height = box
    for index in range(7):
        base = top + height * (0.08 + index * 0.13)
        phase = index * 0.9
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


def icon(size: int, colors: tuple, background: bool) -> Image.Image:
    canvas = Image.new("RGBA", (size * SCALE, size * SCALE), (0, 0, 0, 0))
    if background:
        radius = size * SCALE // 5
        ImageDraw.Draw(canvas).rounded_rectangle(
            (0, 0, size * SCALE - 1, size * SCALE - 1), radius=radius, fill=(10, 11, 16, 255)
        )
    inner = int(size * SCALE * (0.78 if background else 0.98))
    v = mark((inner // SCALE, inner // SCALE // 2), colors, filled=True).resize((inner, inner // 2), Image.LANCZOS)
    canvas.alpha_composite(v, ((size * SCALE - inner) // 2, (size * SCALE - inner // 2) // 2 + size * SCALE // 16))
    return canvas.resize((size, size), Image.LANCZOS)


def main() -> None:
    OUT.mkdir(exist_ok=True)
    for name, colors in THEMES.items():
        # 2x the 128x64 logical size the window draws it at.
        mark((256, 128), colors, filled=False).save(OUT / f"logo_{name}.png", optimize=True)
        icon(32, colors, background=False).save(OUT / f"icon_{name}.png", optimize=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    big = icon(256, THEMES["fire"], background=True)
    big.save(OUT / "app.ico", sizes=[(s, s) for s in sizes])
    for stale in ["wordmark.png"]:
        (OUT / stale).unlink(missing_ok=True)


if __name__ == "__main__":
    main()
