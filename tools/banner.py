"""Genera assets/banner.png (README y vista previa de GitHub).

Uso: python3 tools/banner.py   (requiere Pillow y docs/img/inicio.png)
"""
from PIL import Image, ImageDraw, ImageFont, ImageFilter

W, H, S = 1280, 640, 2
w, h = W * S, H * S
F = "/System/Library/Fonts/Avenir Next.ttc"  # Bold=0, Demi=2, Medium=5, Heavy=8
f = lambda size, idx: ImageFont.truetype(F, size * S, index=idx)

img = Image.new("RGB", (w, h))
d = ImageDraw.Draw(img)
top, bot = (16, 52, 40), (10, 30, 24)
for y in range(h):
    t = y / h
    d.line([(0, y), (w, y)], fill=tuple(int(top[i] * (1 - t) + bot[i] * t) for i in range(3)))
glow = Image.new("L", (w, h), 0)
ImageDraw.Draw(glow).ellipse([-300 * S, -200 * S, 700 * S, 700 * S], fill=110)
img = Image.composite(Image.new("RGB", (w, h), (52, 168, 110)), img, glow.filter(ImageFilter.GaussianBlur(160 * S)))

# Captura de la app
shot = Image.open("docs/img/inicio.png").convert("RGB")
sw = 760 * S
shot = shot.resize((sw, int(shot.height * sw / shot.width)), Image.LANCZOS).crop((0, 0, sw, 505 * S))
mask = Image.new("L", shot.size, 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, shot.width, shot.height], 22 * S, fill=255)
x0, y0 = 600 * S, 66 * S
shadow = Image.new("L", (w, h), 0)
ImageDraw.Draw(shadow).rounded_rectangle([x0 + 10 * S, y0 + 24 * S, x0 + shot.width + 10 * S, y0 + shot.height + 24 * S], 24 * S, fill=170)
img = Image.composite(Image.new("RGB", (w, h), (0, 0, 0)), img, shadow.filter(ImageFilter.GaussianBlur(28 * S)))
border = Image.new("RGB", (shot.width + 4 * S, shot.height + 4 * S), (60, 90, 74))
bm = Image.new("L", border.size, 0)
ImageDraw.Draw(bm).rounded_rectangle([0, 0, border.width, border.height], 24 * S, fill=255)
img.paste(border, (x0 - 2 * S, y0 - 2 * S), bm)
img.paste(shot, (x0, y0), mask)

# Texto
d = ImageDraw.Draw(img)
icon = Image.open("assets/icon.png").convert("RGBA").resize((150 * S, 150 * S), Image.LANCZOS)
img.paste(icon, (56 * S, 80 * S), icon)
d.text((70 * S, 246 * S), "Vernadisk", font=f(68, 8), fill=(246, 242, 230))
d.text((72 * S, 338 * S), "Tu disco vuelve a florecer.", font=f(28, 2), fill=(140, 226, 140))
d.text((72 * S, 388 * S), "Limpieza inteligente y salud de disco para", font=f(19, 5), fill=(200, 214, 205))
d.text((72 * S, 416 * S), "macOS, Windows y Linux. Gratis, con plugins.", font=f(19, 5), fill=(200, 214, 205))
badge, bf = "BETA PÚBLICA", f(13, 0)
bw = d.textlength(badge, font=bf)
d.rounded_rectangle([72 * S, 464 * S, 72 * S + bw + 28 * S, 494 * S], 15 * S, outline=(242, 163, 179), width=2 * S)
d.text((86 * S, 470 * S), badge, font=bf, fill=(242, 163, 179))

# DESIGNED BY + logo de ARCAYLABS
d.text((72 * S, 566 * S), "DESIGNED BY", font=f(13, 0), fill=(170, 190, 180))
logo = Image.open("assets/arcaylabs/logo-horizontal-blanco.png").convert("RGBA")
lh = 46 * S
logo = logo.resize((int(logo.width * lh / logo.height), lh), Image.LANCZOS)
img.paste(logo, (int(72 * S + d.textlength("DESIGNED BY", font=f(13, 0)) + 16 * S), 550 * S), logo)

img.resize((W, H), Image.LANCZOS).save("assets/banner.png", optimize=True)
print("assets/banner.png listo")
