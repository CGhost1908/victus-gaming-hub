"""Draws the README's memory and CPU comparison from measured values.

Run from the project root: python tools/make_usage_image.py
"""

from pathlib import Path
from typing import NamedTuple

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "usage.png"


class App(NamedTuple):
    name: str
    logo: Path
    color: str
    # (RAM in MB, CPU percent) with the window open and then closed.
    open: tuple[float, float]
    background: tuple[float, float]


# Measured on 2026-12-14 on one Victus 16 (i5-13500H): private working set
# summed over each app's processes, CPU as a share of all 16 threads, 30 s.
APPS = [
    App(
        "Victus Gaming Hub",
        ROOT / "assets" / "logo_fire.png",
        "#f0283c",
        (13, 0.14),
        (3.0, 0.08),
    ),
    App(
        "OMEN Gaming Hub",
        ROOT / "docs" / "omen-logo.png",
        "#8b8b95",
        (483, 1.72),
        (228, 2.17),
    ),
]
NOTE = "One laptop, one run (OMEN Gaming Hub 1101.2612.2). It also does things this app does not."

SCALE = 2
WIDTH, ROW = 900, 130
BACKGROUND, CARD, BORDER = "#1c1c1e", "#141416", "#2a2a2e"
TEXT, MUTED = "#f2f2f4", "#9a9aa2"
BAR_LEFT, BAR_WIDTH = 270, 420


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(rf"C:\Windows\Fonts\{name}", size * SCALE)


def box(*values: float) -> list[float]:
    return [value * SCALE for value in values]


def main() -> None:
    height = len(APPS) * (ROW + 14) + 46
    image = Image.new("RGB", (WIDTH * SCALE, height * SCALE), BACKGROUND)
    draw = ImageDraw.Draw(image)

    def write(x: float, y: float, text: str, face, color: str, anchor: str = "lm") -> None:
        draw.text((x * SCALE, y * SCALE), text, font=face, fill=color, anchor=anchor)

    largest = max(max(app.open[0], app.background[0]) for app in APPS)
    for index, app in enumerate(APPS):
        top = 14 + index * (ROW + 14)
        draw.rounded_rectangle(
            box(20, top, WIDTH - 20, top + ROW),
            radius=10 * SCALE,
            fill=CARD,
            outline=BORDER,
            width=SCALE,
        )
        logo = Image.open(app.logo).convert("RGBA")
        logo = logo.crop(logo.getbbox())
        logo.thumbnail((96 * SCALE, 56 * SCALE), Image.LANCZOS)
        left = 100 * SCALE - logo.width // 2
        image.paste(logo, (left, (top + 46) * SCALE - logo.height // 2), logo)
        write(100, top + 100, app.name, font(14, True), TEXT, "mm")
        for line, (label, (ram, cpu)) in enumerate(
            [("Window open", app.open), ("In the background", app.background)]
        ):
            y = top + 40 + line * 50
            write(BAR_LEFT, y - 14, label, font(12), MUTED)
            length = max(BAR_WIDTH * ram / largest, 4)
            draw.rounded_rectangle(
                box(BAR_LEFT, y, BAR_LEFT + length, y + 12), radius=4 * SCALE, fill=app.color
            )
            value = f"{ram:g} MB"
            write(BAR_LEFT + length + 10, y + 6, value, font(15, True), TEXT)
            write(WIDTH - 40, y + 6, f"{cpu:.2f} % CPU", font(13), MUTED, "rm")
    write(WIDTH / 2, height - 20, NOTE, font(12), MUTED, "mm")
    image.save(OUT, optimize=True)


if __name__ == "__main__":
    main()
