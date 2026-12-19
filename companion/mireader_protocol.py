"""MRT1 reference codec used by host tests and third-party native senders."""
import struct
import zlib

HEADER = struct.Struct("<4sBBHIIHH")
MAX_PAYLOAD = 456

def crc32(data: bytes, crc: int = 0) -> int:
    return zlib.crc32(data, crc) & 0xffffffff

def encode(kind: int, session: int, offset: int, payload: bytes = b"") -> bytes:
    if len(payload) > MAX_PAYLOAD:
        raise ValueError("payload too large")
    prefix = HEADER.pack(b"MRT1", kind, 0, 24, session, offset, len(payload), 0)
    checksum = crc32(payload, crc32(prefix))
    return prefix + struct.pack("<I", checksum) + payload

def decode(frame: bytes) -> dict:
    if len(frame) < 24:
        raise ValueError("short frame")
    magic, kind, flags, hlen, session, offset, length, reserved = HEADER.unpack(frame[:20])
    if magic != b"MRT1" or hlen != 24 or len(frame) != 24 + length:
        raise ValueError("invalid frame")
    expected, = struct.unpack("<I", frame[20:24])
    if crc32(frame[24:], crc32(frame[:20])) != expected:
        raise ValueError("CRC mismatch")
    return {"type": kind, "flags": flags, "session": session,
            "offset": offset, "payload": frame[24:]}

def normalize_book(data: bytes) -> bytes:
    """Convert UTF-8/UTF-16/GB18030 TXT to canonical UTF-8."""
    if data.startswith((b"\xff\xfe", b"\xfe\xff")):
        return data.decode("utf-16").encode("utf-8")
    raw = data.removeprefix(b"\xef\xbb\xbf")
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        text = raw.decode("gb18030")
    return text.encode("utf-8")
