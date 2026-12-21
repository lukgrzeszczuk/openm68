"""Draws icon.ico, icon.png and installer.bmp in assets/ (original artwork, standard library only)."""
import struct
import sys
import zlib

OUT = sys.argv[1]
TEAL, WHITE = (11, 110, 110), (255, 255, 255)


def inside(x, y, x0, y0, x1, y1, r):
    """Is the point inside a rounded rectangle?"""
    cx, cy = min(max(x, x0 + r), x1 - r), min(max(y, y0 + r), y1 - r)
    return x0 <= x <= x1 and y0 <= y <= y1 and (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def colour(x, y):
    if not inside(x, y, 0.02, 0.02, 0.98, 0.98, 0.22):
        return None
    if inside(x, y, 0.29, 0.16, 0.71, 0.84, 0.21):
        wheel = inside(x, y, 0.455, 0.26, 0.545, 0.46, 0.045)
        return TEAL if wheel else WHITE
    return TEAL


def draw(n, s=8):
    rows = []
    for py in range(n):
        row = []
        for px in range(n):
            hits = [colour((px + (i + .5) / s) / n, (py + (j + .5) / s) / n) for i in range(s) for j in range(s)]
            hits = [h for h in hits if h]
            rgb = [round(sum(h[k] for h in hits) / len(hits)) for k in range(3)] if hits else [0, 0, 0]
            row.append((*rgb, round(255 * len(hits) / (s * s))))
        rows.append(row)
    return rows


def bmp(rows):
    n = len(rows)
    head = struct.pack("<IiiHHIIiiII", 40, n, 2 * n, 1, 32, 0, 0, 0, 0, 0, 0)
    pixels = b"".join(bytes((b, g, r, a)) for row in reversed(rows) for r, g, b, a in row)
    return head + pixels + bytes(((n + 31) // 32) * 4 * n)


def png(rows):
    n = len(rows)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    raw = b"".join(b"\0" + bytes(v for p in row for v in p) for row in rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def panel(w, h, s=4):
    """The picture at the side of the installer: the mouse on a plain background."""
    out = b""
    for py in reversed(range(h)):
        row = b""
        for px in range(w):
            white = 0
            for i in range(s * s):
                x, y = (px + (i % s + .5) / s - w / 2) / w, (py + (i // s + .5) / s - h * .4) / w
                body = inside(x, y, -.21, -.34, .21, .34, .21)
                white += body and not inside(x, y, -.045, -.24, .045, -.04, .045)
            row += bytes(round(t + (255 - t) * white / (s * s)) for t in reversed(TEAL))
        out += row + bytes(-len(row) % 4)
    return struct.pack("<2sIIIIiiHHIIiiII", b"BM", 54 + len(out), 0, 54, 40, w, h, 1, 24, 0, len(out), 0, 0, 0, 0) + out


sizes = [16, 20, 24, 32, 48, 64]
images = [bmp(draw(n)) for n in sizes]
offset = 6 + 16 * len(sizes)
ico = struct.pack("<HHH", 0, 1, len(sizes))
for n, image in zip(sizes, images):
    ico += struct.pack("<BBBBHHII", n, n, 0, 0, 1, 32, len(image), offset)
    offset += len(image)
open(f"{OUT}/icon.ico", "wb").write(ico + b"".join(images))
open(f"{OUT}/icon.png", "wb").write(png(draw(64)))
open(f"{OUT}/installer.bmp", "wb").write(panel(328, 628))