"""Generate the Nava waveform mark as a native multi-size Windows icon."""
from math import hypot
from pathlib import Path
from struct import pack

SIZES = (16, 24, 32, 48, 64, 128)
TILE = (0xC6, 0xD2, 0x62)  # turquoise, stored blue-green-red
MARK = (0x12, 0x11, 0x10)
BARS = (6, 12, 16, 10, 5)
STEPS = 4  # samples per pixel and axis


def inside(x, y, cx, cy, w, h, r):
    """Rounded rectangle around a centre."""
    dx, dy = max(abs(x - cx) - w + r, 0), max(abs(y - cy) - h + r, 0)
    return hypot(dx, dy) <= r


def pixel(i, j, n):
    tile = mark = 0
    for a in range(STEPS):
        for b in range(STEPS):
            x = (i + (a + 0.5) / STEPS) * 46 / n
            y = (j + (b + 0.5) / STEPS) * 46 / n
            if inside(x, y, 23, 23, 22, 22, 11):
                tile += 1
                mark += any(inside(x, y, 9 + 7 * k, 23, 2.2, h, 2.2) for k, h in enumerate(BARS))
    if not tile:
        return bytes(4)
    t = mark / tile
    rgb = (round(a + (b - a) * t) for a, b in zip(TILE, MARK))
    return bytes((*rgb, round(255 * tile / STEPS**2)))


def main():
    header = pack("<HHH", 0, 1, len(SIZES))
    images = b""
    for n in SIZES:
        # Icon bitmaps are stored bottom-up. The mark is symmetrical either way.
        data = b"".join(pixel(i, j, n) for j in range(n) for i in range(n))
        body = pack("<IiiHHIIiiII", 40, n, n * 2, 1, 32, 0, len(data), 0, 0, 0, 0)
        body += data + bytes(((n + 31) // 32) * 4 * n)
        header += pack("<BBBBHHII", n, n, 0, 0, 1, 32, len(body), 6 + 16 * len(SIZES) + len(images))
        images += body
    Path(__file__).with_name("Nava.ico").write_bytes(header + images)


if __name__ == "__main__":
    main()
