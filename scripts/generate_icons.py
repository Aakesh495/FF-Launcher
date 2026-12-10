"""Generate minimal valid RGBA PNG and Windows ICO icons for FF Launcher."""
import os
import struct
import zlib


def make_rgba_png(width: int, height: int) -> bytes:
    rows = []
    for y in range(height):
        row = bytearray([0])  # filter type 0
        for x in range(width):
            # Dark graphite background (#0d1018) with purple/cyan accent border & F-mark
            nx = x / max(1, width - 1)
            ny = y / max(1, height - 1)
            border = x < 2 or y < 2 or x >= width - 2 or y >= height - 2
            in_glyph = (
                (0.28 <= nx <= 0.40 and 0.22 <= ny <= 0.78)
                or (0.28 <= nx <= 0.72 and 0.22 <= ny <= 0.34)
                or (0.28 <= nx <= 0.62 and 0.45 <= ny <= 0.56)
            )
            if border:
                r, g, b, a = 124, 58, 237, 255  # violet accent
            elif in_glyph:
                r, g, b, a = 34, 211, 238, 255  # cyan glyph
            else:
                r, g, b, a = 15, 18, 28, 255
            row.extend((r, g, b, a))
        rows.append(bytes(row))

    raw = b"".join(rows)

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = chunk(b"IDAT", zlib.compress(raw, level=9))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + idat + chunk(b"IEND", b"")


def make_ico_from_png(png_32: bytes) -> bytes:
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", 32, 32, 0, 0, 1, 32, len(png_32), 6 + 16)
    return header + entry + png_32


def main() -> None:
    out_dir = os.path.join("apps", "desktop", "src-tauri", "icons")
    os.makedirs(out_dir, exist_ok=True)
    png32 = make_rgba_png(32, 32)
    png128 = make_rgba_png(128, 128)
    ico = make_ico_from_png(png32)

    with open(os.path.join(out_dir, "32x32.png"), "wb") as f:
        f.write(png32)
    with open(os.path.join(out_dir, "128x128.png"), "wb") as f:
        f.write(png128)
    with open(os.path.join(out_dir, "icon.ico"), "wb") as f:
        f.write(ico)
    print(f"Generated icons in {out_dir}")


if __name__ == "__main__":
    main()
