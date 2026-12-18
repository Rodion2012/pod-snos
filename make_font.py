"""Растеризует шрифт Inter (лицензия OFL) в font_ui.h."""
from PIL import Image, ImageDraw, ImageFont

def build(name, path, size, chars):
    font = ImageFont.truetype(path, size)
    ascent, descent = font.getmetrics()
    data, glyphs = bytearray(), []
    for ch in chars:
        box = font.getbbox(ch, anchor="ls")
        adv = round(font.getlength(ch))
        if not box or box[2] <= box[0] or box[3] <= box[1]:
            glyphs.append((ord(ch), 0, 0, 0, 0, adv, 0))
            continue
        w, h = box[2] - box[0], box[3] - box[1]
        img = Image.new("L", (w, h), 0)
        ImageDraw.Draw(img).text((-box[0], -box[1]), ch, font=font, fill=255, anchor="ls")
        glyphs.append((ord(ch), w, h, box[0], box[1], adv, len(data)))
        data += img.tobytes()
    cap = -font.getbbox("Н", anchor="ls")[1]
    out = [f"static const unsigned char {name}_bits[] = {{"]
    for i in range(0, len(data), 24):
        out.append(",".join(map(str, data[i:i + 24])) + ",")
    out.append("};")
    out.append(f"static const Glyph {name}_glyphs[] = {{")
    out += [f"{{{c},{w},{h},{x},{y},{a},{o}}}," for c, w, h, x, y, a, o in glyphs]
    out.append("};")
    out.append(f"static const Face {name} = {{{name}_bits, {name}_glyphs, {len(glyphs)}, {size}, {cap}}};")
    return "\n".join(out), len(data)

chars = "".join(map(chr, range(32, 127))) + "".join(map(chr, range(0x410, 0x450))) + "Ёё«»—–·×№…"
small, a = build("font_body", "/usr/share/fonts/opentype/inter/Inter-Bold.otf", 44, chars)
big, b = build("font_title", "/usr/share/fonts/opentype/inter/Inter-Black.otf", 120, " ПОДСНАУЗБЪЕКТЁРЫЙИГЛМВШЬ!0123456789%:")
open("font_ui.h", "w").write("typedef struct { int code, w, h, x, y, advance, offset; } Glyph;\n"
    "typedef struct { const unsigned char *bits; const Glyph *glyphs; int count, size, cap; } Face;\n" + small + "\n" + big + "\n")
print(a, b)
