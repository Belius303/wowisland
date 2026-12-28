"""Draws the icon: the island alone, black, with a cover and a wave. python icons/draw.py
Every size has its own measures, on whole pixels, so that the small ones stay sharp."""
from pathlib import Path
from PIL import Image, ImageDraw

HERE, FINE = Path(__file__).parent, 16
# size: (height of the island, (cover x, side, radius), (first bar x, width, step), heights of the bars)
SIZES = {
    16: (10, (3, 4, 1.2), (9, 1, 2), (4, 6, 2)),
    20: (12, (3, 6, 1.8), (12, 1, 2), (4, 8, 4)),
    24: (14, (3, 8, 2.4), (13, 2, 3), (4, 8, 6)),
    32: (18, (4, 10, 2.8), (17, 2, 3), (6, 12, 8, 4)),
    40: (22, (5, 12, 3.4), (21, 2, 4), (8, 14, 10, 4)),
    48: (26, (6, 16, 4.4), (25, 3, 5), (8, 18, 12, 6)),
    64: (34, (8, 20, 5.6), (33, 4, 6), (12, 24, 16, 8)),
    128: (66, (16, 40, 11), (70, 6, 11), (22, 46, 32, 14)),
    256: (132, (32, 80, 22), (140, 13, 22), (44, 92, 62, 28)),
}


def blend(size, stops, diagonal):
    """A gradient from left to right, or from corner to corner."""
    w, h = size
    row = Image.new("RGB", (512, 1))
    for x in range(512):
        t = x / 511 * (len(stops) - 1)
        a, b = stops[int(t)], stops[min(int(t) + 1, len(stops) - 1)]
        row.putpixel((x, 0), tuple(round(p + (q - p) * (t - int(t))) for p, q in zip(a, b)))
    if not diagonal:
        return row.resize((w, h))
    return row.transform((w, h), Image.Transform.AFFINE, (256 / w, 256 / h, 0, 0, 0, 0.5), Image.Resampling.BILINEAR)


def icon(n):
    high, (cx, side, radius), (bx, wide, step), bars = SIZES[n]
    f, top, im = FINE, (n - high) / 2, Image.new("RGBA", (n * FINE, n * FINE))

    def shape(box, r, paint, alpha=1.0):
        mask = Image.new("L", im.size)
        ImageDraw.Draw(mask).rounded_rectangle([round(v * f) - (i > 1) for i, v in enumerate(box)], r * f, fill=round(255 * alpha))
        over = Image.new("RGBA", im.size, paint if isinstance(paint, tuple) else (0, 0, 0))
        if not isinstance(paint, tuple):
            over.paste(paint, (round(box[0] * f), round(box[1] * f)))
        over.putalpha(mask)
        im.alpha_composite(over)

    # The rim keeps it visible on a black taskbar.
    rim = max(1.0, n / 100)
    shape((0, top, n, top + high), high / 2, (74, 74, 78))
    shape((rim, top + rim, n - rim, top + high - rim), high / 2 - rim, (0, 0, 0))
    y = (n - side) / 2
    shape((cx, y, cx + side, y + side), radius, blend((side * f, side * f), [(255, 209, 102), (255, 122, 89), (255, 61, 127)], True))
    if n >= 32:
        for r, alpha in ((side * 0.2125, 0.35), (side * 0.085, 0.85)):
            c = cx + side / 2
            shape((c - r, n / 2 - r, c + r, n / 2 + r), r, (255, 255, 255), alpha)
    span = step * (len(bars) - 1) + wide
    wave = blend((span * f, 1), [(79, 216, 201), (124, 242, 154)], False)
    for i, h in enumerate(bars):
        x = bx + i * step
        part = wave.crop((i * step * f, 0, (i * step + wide) * f, 1)).resize((wide * f, h * f))
        shape((x, (n - h) / 2, x + wide, (n + h) / 2), wide / 2 if wide > 1 else 0, part)
    return im.resize((n, n), Image.Resampling.BOX)


if __name__ == "__main__":
    all_sizes = {n: icon(n) for n in SIZES}
    big = all_sizes[256]
    big.save(HERE / "icon.ico", sizes=[(n, n) for n in SIZES], append_images=[im for n, im in all_sizes.items() if n != 256])
    big.save(HERE / "icon.png")
    all_sizes[32].save(HERE / "32x32.png")
