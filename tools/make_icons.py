#!/usr/bin/env python3
"""Draw MiReader's original icons using only the Python standard library.

The watch icon uses LVGL v9 ARGB8888 (12-byte header + BGRA pixels) for
the Xiaomi Band 10 Pro 3.101.043 launcher. The AstroBox icon is a
conventional 512 x 512 RGBA PNG.
"""
from pathlib import Path
import math
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
SIZE = 1024


def rgba(hex_color):
    h = hex_color.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)) + (255,)


class Canvas:
    def __init__(self, n):
        self.n = n
        self.data = bytearray(n * n * 4)

    def blend(self, x, y, color):
        if not (0 <= x < self.n and 0 <= y < self.n) or color[3] == 0:
            return
        i = (y * self.n + x) * 4
        a = color[3]
        if a == 255:
            self.data[i:i + 4] = bytes(color)
            return
        old_a = self.data[i + 3]
        out_a = a + old_a * (255 - a) // 255
        if out_a:
            for c in range(3):
                self.data[i + c] = (color[c] * a + self.data[i + c] * old_a * (255 - a) // 255) // out_a
        self.data[i + 3] = out_a

    def circle(self, cx, cy, radius, color):
        cx, cy, radius = (v * self.n / 512 for v in (cx, cy, radius))
        x0, x1 = max(0, int(cx - radius - 1)), min(self.n, int(cx + radius + 2))
        y0, y1 = max(0, int(cy - radius - 1)), min(self.n, int(cy + radius + 2))
        rr = radius * radius
        for y in range(y0, y1):
            dy = y + 0.5 - cy
            for x in range(x0, x1):
                dx = x + 0.5 - cx
                if dx * dx + dy * dy <= rr:
                    self.blend(x, y, color)

    def polygon(self, points, color):
        points = [(x * self.n / 512, y * self.n / 512) for x, y in points]
        y0 = max(0, int(min(y for _, y in points)))
        y1 = min(self.n, int(max(y for _, y in points)) + 1)
        for y in range(y0, y1):
            scan_y = y + 0.5
            hits = []
            for i, (x1, y1p) in enumerate(points):
                x2, y2 = points[(i + 1) % len(points)]
                if (y1p <= scan_y < y2) or (y2 <= scan_y < y1p):
                    hits.append(x1 + (scan_y - y1p) * (x2 - x1) / (y2 - y1p))
            hits.sort()
            for i in range(0, len(hits) - 1, 2):
                for x in range(max(0, int(hits[i])), min(self.n, int(hits[i + 1] + 1))):
                    self.blend(x, y, color)

    def stroke(self, points, width, color):
        # Round-jointed polyline, sampled densely enough for the small curves.
        scaled = [(x * self.n / 512, y * self.n / 512) for x, y in points]
        radius = width * self.n / 1024
        for (x1, y1), (x2, y2) in zip(scaled, scaled[1:]):
            distance = math.hypot(x2 - x1, y2 - y1)
            steps = max(1, int(distance / max(1.0, radius / 2)))
            for i in range(steps + 1):
                t = i / steps
                self.circle((x1 + (x2 - x1) * t) * 512 / self.n,
                            (y1 + (y2 - y1) * t) * 512 / self.n,
                            radius * 512 / self.n, color)


def bezier(p0, p1, p2, p3, steps=48):
    out = []
    for i in range(steps + 1):
        t = i / steps
        u = 1 - t
        out.append((u**3 * p0[0] + 3 * u*u*t * p1[0] + 3 * u*t*t * p2[0] + t**3 * p3[0],
                    u**3 * p0[1] + 3 * u*u*t * p1[1] + 3 * u*t*t * p2[1] + t**3 * p3[1]))
    return out


def draw():
    c = Canvas(SIZE)
    # Transparent exterior, crisp teal rim and a calm ink-navy center.
    c.circle(256, 256, 240, rgba("#58C7B5"))
    c.circle(256, 256, 228, rgba("#10232D"))
    c.circle(256, 246, 202, rgba("#16313B"))

    # A single ink stroke rises from the book's spine.
    c.stroke(bezier((256, 202), (226, 160), (254, 105), (313, 108)), 13, rgba("#66D4BE"))
    c.circle(319, 111, 10, rgba("#66D4BE"))

    # Open book: strong, uncomplicated shapes remain legible at launcher size.
    left = [(78, 181), (119, 159), (169, 155), (214, 165), (256, 192),
            (256, 369), (215, 346), (169, 335), (121, 339), (78, 357)]
    right = [(256, 192), (298, 165), (343, 155), (393, 159), (434, 181),
             (434, 357), (391, 339), (343, 335), (297, 346), (256, 369)]
    c.polygon(left, rgba("#EDE4CF"))
    c.polygon(right, rgba("#FFF6DF"))
    c.polygon([(248, 187), (256, 192), (264, 187), (264, 366),
               (256, 373), (248, 366)], rgba("#48B6A5"))

    ink = rgba("#68817F")
    for y, shift in ((213, 0), (246, 4), (279, 8)):
        c.polygon([(113, y), (211, y + 14), (211, y + 21), (113, y + 7)], ink)
        c.polygon([(301, y + 14), (399, y), (399, y + 7), (301, y + 21)], ink)
    return c.data, SIZE


def resize_rgba(data, n, out_n):
    # Exact area average with premultiplied alpha avoids bright transparent halos.
    out = bytearray(out_n * out_n * 4)
    for oy in range(out_n):
        y0, y1 = oy * n // out_n, (oy + 1) * n // out_n
        for ox in range(out_n):
            x0, x1 = ox * n // out_n, (ox + 1) * n // out_n
            count = (x1 - x0) * (y1 - y0)
            sums = [0, 0, 0, 0]
            for y in range(y0, y1):
                for x in range(x0, x1):
                    i = (y * n + x) * 4
                    a = data[i + 3]
                    sums[0] += data[i] * a
                    sums[1] += data[i + 1] * a
                    sums[2] += data[i + 2] * a
                    sums[3] += a
            j = (oy * out_n + ox) * 4
            alpha = (sums[3] + count // 2) // count
            if sums[3]:
                for ch in range(3):
                    out[j + ch] = (sums[ch] + sums[3] // 2) // sums[3]
            out[j + 3] = alpha
    return out


def png_rgba(data, n):
    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload) & 0xffffffff)
    scanlines = b"".join(b"\0" + bytes(data[y*n*4:(y+1)*n*4]) for y in range(n))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(scanlines, 9)) + chunk(b"IEND", b"")


def main():
    data, n = draw()
    companion = resize_rgba(data, n, 512)
    watch = resize_rgba(data, n, 117)
    (ROOT / "companion" / "icon.png").write_bytes(png_rgba(companion, 512))
    bgra = bytearray(len(watch))
    for i in range(0, len(watch), 4):
        bgra[i:i + 4] = bytes((watch[i + 2], watch[i + 1], watch[i], watch[i + 3]))
    # Xiaomi Band 10 Pro (firmware 3.101.043) Launcher icons are LVGL v9
    # ARGB8888 .bin files: 12-byte header (magic 0x19, format 0x10, reserved,
    # width, height, stride, reserved) followed by BGRA pixels.
    header = struct.pack("<BBHHHHH", 0x19, 0x10, 0, 117, 117, 117 * 4, 0)
    target = ROOT / "assets" / "mireader_icon.bin"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(header + bgra)
    print("wrote companion/icon.png (512 x 512 RGBA)")
    print(f"wrote assets/mireader_icon.bin (117 x 117 LVGL v9 ARGB8888, {target.stat().st_size} bytes)")


if __name__ == "__main__":
    main()