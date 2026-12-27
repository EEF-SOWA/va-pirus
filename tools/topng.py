"""Turn the PPM renders from `render_ui` into PNGs with the standard library only.

    cargo test --lib render_ui -- --ignored
    python3 tools/topng.py target/ui
"""

import pathlib, struct, sys, zlib


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


for src in sorted(pathlib.Path(sys.argv[1]).glob("*.ppm")):
    _, size, _, rgb = src.read_bytes().split(b"\n", 3)
    w, h = map(int, size.split())
    rows = b"".join(b"\0" + rgb[y * w * 3 : (y + 1) * w * 3] for y in range(h))
    out = src.with_suffix(".png")
    out.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )
    print(out)
