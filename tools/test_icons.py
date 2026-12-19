#!/usr/bin/env python3
"""Static validation for both branded icon artifacts (no third-party modules)."""
from pathlib import Path
import hashlib
import struct

root = Path(__file__).resolve().parents[1]
png = (root / "companion/icon.png").read_bytes()
assert png[:8] == b"\x89PNG\r\n\x1a\n"
w, h, depth, color = struct.unpack(">IIBB", png[16:26])
assert (w, h, depth, color) == (512, 512, 8, 6)
assert hashlib.sha256(png).hexdigest() != "c5293c24aeb86b8931700668ab7b25d1f5a71a39fc3c6d23f5af8475efb6a9f8"

icon = (root / "assets/mireader_icon.bin").read_bytes()
magic, color_format, reserved0, width, height, stride, reserved1 = struct.unpack_from("<BBHHHHH", icon)
assert magic == 0x19                 # LVGL v9 image magic
assert color_format == 0x10          # ARGB8888
assert (reserved0, width, height, stride, reserved1) == (0, 117, 117, 117 * 4, 0)
assert len(icon) == 12 + 117 * 117 * 4
pixels = icon[12:]
assert len(set(pixels[3::4])) > 1  # transparent exterior + opaque badge
assert len(set(pixels)) > 32       # not a blank/default resource
manifest = (root / "Canopus.toml").read_text()
assert 'files = ["assets/mireader_icon.bin"]' in manifest
assert 'include = ["xiaomi-band-10-pro-3.101.043"]' in manifest
print("icon format/branding tests: PASS")