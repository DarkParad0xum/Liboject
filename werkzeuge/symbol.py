"""Zeichnet das Symbol nach assets/liboject.png und icons/liboject.ico, aus dem Repo aufrufen."""
from PIL import Image, ImageDraw
S = 1024
BLUE, ORANGE, WHITE, SOFT = '#2b6cb8', '#e8912d', '#ffffff', '#dbe7f5'

def canvas():
    im = Image.new('RGBA', (S, S)); return im, ImageDraw.Draw(im)

def box(d, x0, y0, x1, y1, r, fill): d.rounded_rectangle((x0, y0, x1, y1), r, fill=fill)

def buchstabe():
    im, d = canvas()
    box(d, 50, 50, 974, 974, 180, BLUE)
    d.polygon([(290, 200), (450, 200), (450, 664), (790, 664), (790, 824), (290, 824)], fill=WHITE)
    for i in range(3): box(d, 540, 214 + i * 134, 790 - (i == 2) * 90, 284 + i * 134, 20, ORANGE if i == 0 else SOFT)
    return im

im = buchstabe()
at = lambda n: im.resize((n, n), Image.LANCZOS)
at(256).save('assets/liboject.png')
at(256).save('icons/liboject.ico', sizes=[(n, n) for n in (16, 20, 24, 32, 40, 48, 64, 128, 256)])
