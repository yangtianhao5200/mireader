#!/usr/bin/env python3
"""Package the API-v4 component as an AstroBox .abp (ZIP) deterministically."""
import json
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo
ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "companion"
OUT = ROOT / "dist" / "mireader-sender-1.1.0.abp"
manifest = json.loads((SRC / "manifest.json").read_text())
files = [manifest["entry"], manifest["icon"], *manifest.get("additional_files", [])]
OUT.parent.mkdir(parents=True, exist_ok=True)
with ZipFile(OUT, "w", ZIP_DEFLATED, compresslevel=9) as z:
    for name in ["manifest.json", *files]:
        source = SRC / name
        if not source.is_file():
            raise SystemExit(f"missing {source}; run cargo build --release --target wasm32-wasip2")
        info = ZipInfo(name, (2000, 1, 2, 0, 0, 0))
        info.compress_type = ZIP_DEFLATED
        info.external_attr = 0o100644 << 16
        z.writestr(info, source.read_bytes())
print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")