#!/usr/bin/env python3
import sys
import zlib
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from companion.mireader_protocol import encode, decode, normalize_book

def main():
    for payload in (b"", b"abc", bytes(range(256))):
        frame = encode(3, 0x12345678, 456, payload)
        parsed = decode(frame)
        assert parsed["type"] == 3 and parsed["session"] == 0x12345678
        assert parsed["offset"] == 456 and parsed["payload"] == payload
        damaged = bytearray(frame); damaged[-1] ^= 1
        try: decode(damaged)
        except ValueError: pass
        else: raise AssertionError("CRC rejection missing")
    assert normalize_book("中文".encode("utf-8")) == "中文".encode("utf-8")
    assert normalize_book("中文".encode("gbk")) == "中文".encode("utf-8")
    assert normalize_book("中文".encode("utf-16")) == "中文".encode("utf-8")
    print("protocol/interop tests: PASS")

if __name__ == "__main__": main()
