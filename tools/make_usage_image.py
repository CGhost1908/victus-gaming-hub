"""Draws the README's memory and CPU picture from measured values.

Run from the project root: python tools/make_usage_image.py
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parent.parent / "docs" / "usage.png"
# Measured on 2026-12-14, i5-13500H, v0.1.2: private working set (Task Manager's
# "Memory") and CPU share of all 16 threads, over 30 s.
STATES = [
    ("In the tray", "3.0 MB", "0.08 %"),
    ("Tray + performance bar", "3.2 MB", "0.13 %"),
    ("Window open", "13 MB", "0.14 %"),
]
NOTE = "Measured on one Victus 16 (i5-13500H). Committed memory is about 32-34 MB."

SCALE = 2
WIDTH, HEIGHT = 900, 250
BACKGROUND, CARD, BORDER = "#1c1c1e", "#141416", "#2a2a2e"
TEXT, MUTED, ACCENT = "#f2f2f4", "#9a9aa2", "#f0283c"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    name = "segoeuib.ttf" if bold else "segoeui.ttf"
    return ImageFont.truetype(rf"C:\Windows\Fonts\{name}", size * SCALE)


def main() -> None:
    image = Image.new("RGB", (WIDTH * SCALE, HEIGHT * SCALE), BACKGROUND)
    draw = ImageDraw.Draw(image)

    def write(x: float, y: float, text: str, face, color: str) -> None:
        draw.text((x * SCALE, y * SCALE), text, font=face, fill=color, anchor="mm")

    for index, (name, memory, cpu) in enumerate(STATES):
        left = 20 + index * 290
        box = [v * SCALE for v in (left, 20, left + 280, 205)]
        draw.rounded_rectangle(box, radius=10 * SCALE, fill=CARD, outline=BORDER, width=SCALE)
        middle = left + 140
        write(middle, 48, name, font(16, True), TEXT)
        write(middle, 100, memory, font(40, True), ACCENT)
        write(middle, 134, "RAM", font(13), MUTED)
        write(middle, 166, cpu, font(24, True), TEXT)
        write(middle, 190, "CPU", font(13), MUTED)
    write(WIDTH / 2, 228, NOTE, font(13), MUTED)
    OUT.parent.mkdir(exist_ok=True)
    image.save(OUT, optimize=True)


if __name__ == "__main__":
    main()
