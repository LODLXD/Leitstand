"""Builds the font file 0T5UIC1.HZK for the DWIN T5UIC1 display from a TTF.

The display keeps its fonts in its own flash; this file replaces them via a
DWIN_SET folder on a microSD card (docs/DISPLAY-FONT.md). Layout of the file,
for each size code 0..9 in order (6x12, 8x16, ... 32x64): 128 ASCII glyphs,
each glyph `height` rows from top to bottom, each row ceil(width / 8) bytes,
leftmost pixel in the highest bit, unused bits on the right are 0.

Usage:
  .venv/bin/python build_hzk.py [font.ttf] [out_dir]
Writes out_dir/DWIN_SET/0T5UIC1.HZK and out_dir/font-preview.png (decoded
back from the file, so the preview shows exactly what the display gets).
"""

import math
import os
import sys

from PIL import Image, ImageDraw, ImageFont

SIZES = [(6, 12), (8, 16), (10, 20), (12, 24), (14, 28), (16, 32), (20, 40), (24, 48), (28, 56), (32, 64)]
GLYPHS = 128
HERE = os.path.dirname(os.path.abspath(__file__))


def fit_font(path, width, height):
    """Largest point size whose advance fits the cell width and whose
    ascent + descent fits the cell height."""
    size = height * 2
    while size > 4:
        font = ImageFont.truetype(path, size)
        ascent, descent = font.getmetrics()
        if font.getlength("0") <= width and ascent + descent <= height + 1:
            return font
        size -= 1
    return ImageFont.truetype(path, 4)


def render_glyph(font, ch, width, height):
    """1-bit cell, glyph centred horizontally, baseline so that ascent and
    descent sit evenly in the cell."""
    img = Image.new("1", (width, height), 0)
    if 32 < ord(ch) < 127:
        draw = ImageDraw.Draw(img)
        draw.fontmode = "1"  # hinted, no anti-aliasing: crisp at small sizes
        ascent, descent = font.getmetrics()
        top = (height - (ascent + descent)) // 2
        x = (width - font.getlength(ch)) / 2
        draw.text((x, top), ch, font=font, fill=1)
    return img


def encode(img, width, height):
    row_bytes = math.ceil(width / 8)
    out = bytearray()
    px = img.load()
    for y in range(height):
        bits = 0
        for x in range(width):
            bits = (bits << 1) | (1 if px[x, y] else 0)
        bits <<= row_bytes * 8 - width
        out += bits.to_bytes(row_bytes, "big")
    return out


def decode_preview(data, path):
    """Draws every size from the finished file, one row of text per size."""
    sample = "Kliqtape 1:42:07 0O 1lI aeoeue ABC xyz"
    rows, offset = [], 0
    for width, height in SIZES:
        row_bytes = math.ceil(width / 8)
        glyph_size = row_bytes * height
        block = data[offset:offset + GLYPHS * glyph_size]
        offset += GLYPHS * glyph_size
        line = Image.new("1", (width * len(sample), height), 0)
        px = line.load()
        for i, ch in enumerate(sample):
            g = block[ord(ch) * glyph_size:(ord(ch) + 1) * glyph_size]
            for y in range(height):
                bits = int.from_bytes(g[y * row_bytes:(y + 1) * row_bytes], "big")
                for x in range(width):
                    if bits & (1 << (row_bytes * 8 - 1 - x)):
                        px[i * width + x, y] = 1
        rows.append(line)
    sheet = Image.new("RGB", (max(r.width for r in rows) + 20, sum(r.height + 8 for r in rows) + 12), (13, 16, 20))
    y = 10
    for r in rows:
        sheet.paste((255, 255, 255), (10, y), r)
        y += r.height + 8
    sheet.save(path)


def main():
    ttf = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "JetBrainsMonoNL-Medium.ttf")
    out_dir = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "build")
    os.makedirs(os.path.join(out_dir, "DWIN_SET"), exist_ok=True)
    data = bytearray()
    for width, height in SIZES:
        font = fit_font(ttf, width, height)
        for code in range(GLYPHS):
            data += encode(render_glyph(font, chr(code), width, height), width, height)
    hzk = os.path.join(out_dir, "DWIN_SET", "0T5UIC1.HZK")
    with open(hzk, "wb") as f:
        f.write(data)
    decode_preview(data, os.path.join(out_dir, "font-preview.png"))
    print(f"{hzk}: {len(data)} bytes")


if __name__ == "__main__":
    main()
