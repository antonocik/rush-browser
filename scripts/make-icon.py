#!/usr/bin/env python3
"""Generate installer/windows/rush.ico from shapes, with no external dependencies.

The mark is the same paper-and-ink language the UI uses: warm paper, a dark
round border, one bold chevron in ink orange.
"""

import struct
import sys
import zlib

SIZES = (16, 24, 32, 48, 64, 128, 256)
SS = 4  # supersampling factor

PAPER = (245, 239, 227)
INK = (26, 23, 20)
ORANGE = (194, 65, 12)


def rounded_rect(x, y, size, radius):
    """Return True when (x, y) is inside a rounded square of `size`."""
    r = radius
    cx = min(max(x, r), size - r)
    cy = min(max(y, r), size - r)
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def in_polygon(x, y, points):
    inside = False
    n = len(points)
    for i in range(n):
        x1, y1 = points[i]
        x2, y2 = points[(i + 1) % n]
        if (y1 > y) != (y2 > y):
            xin = (x2 - x1) * (y - y1) / (y2 - y1) + x1
            if x < xin:
                inside = not inside
    return inside


def chevron(size):
    t = 0.21 * size
    half = 0.26 * size
    x0, x1 = 0.295 * size, 0.725 * size
    cy = size / 2
    return [
        (x0, cy - half),
        (x0 + t, cy - half),
        (x1, cy),
        (x0 + t, cy + half),
        (x0, cy + half),
        (x1 - t, cy),
    ]


def render(size):
    h = size * SS
    border = 0.075 * size * SS
    radius = 0.20 * size * SS
    stroke = chevron(size * SS)

    rows = []
    for py in range(h):
        row = bytearray()
        for px in range(h):
            cx, cy = px + 0.5, py + 0.5
            if not rounded_rect(cx, cy, h, radius):
                row.extend((0, 0, 0, 0))
                continue
            inner = rounded_rect(cx, cy, h, max(radius - border, 0))
            color = PAPER if inner else INK
            if in_polygon(cx, cy, stroke):
                color = ORANGE
            row.extend((color[0], color[1], color[2], 255))
        rows.append(row)

    # Box-filter down to the target size.
    out = bytearray()
    factor = SS * SS
    for y in range(size):
        line = bytearray()
        for x in range(size):
            r = g = b = a = 0
            for sy in range(SS):
                src = rows[y * SS + sy]
                base = (x * SS) * 4
                for sx in range(SS):
                    o = base + sx * 4
                    r += src[o]
                    g += src[o + 1]
                    b += src[o + 2]
                    a += src[o + 3]
            line.extend((r // factor, g // factor, b // factor, a // factor))
        out.extend(b"\x00" + bytes(line))
    return bytes(out)


def png(size):
    raw = render(size)
    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def ico(path):
    images = [png(size) for size in SIZES]
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = b""
    for size, data in zip(SIZES, images):
        entries += struct.pack(
            "<BBBBHHII",
            size % 256,
            size % 256,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        offset += len(data)
    with open(path, "wb") as fh:
        fh.write(header + entries + b"".join(images))


if __name__ == "__main__":
    target = sys.argv[1] if len(sys.argv) > 1 else "installer/windows/rush.ico"
    ico(target)
    if len(sys.argv) > 2:
        with open(sys.argv[2], "wb") as fh:
            fh.write(png(256))
    print(f"tulis {target}")
