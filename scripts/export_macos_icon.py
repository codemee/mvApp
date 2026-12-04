# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow"]
# ///
"""產生 macOS 用的圖示：

- assets/icon-macos.png：圖案放在 Apple 範本的圓角方塊（squircle）上，1024 畫布中方塊佔 824px，
  是 .icns 的來源。macOS 會替「沒有自己圓角方塊的透明背景圖示」加上灰色底板，
  而滿版圖示又會顯得過大，所以要自己畫好方塊；做法與 picview 的 export_macos_icon.py 相同，
  讓 Dock、Finder 裡的圖示與 App Store、地圖、Finder 等系統應用程式的風格一致。
- assets/tray-macos.png：選單列用的單色 template 圖示（黑色＋透明，系統依淺色／深色選單列自動著色）。

用法：uv run scripts/export_macos_icon.py
"""
import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ASSETS = Path(__file__).resolve().parents[1] / "assets"
SRC = ASSETS / "icon.png"

S = 1024  # 畫布
T = 824   # 方塊邊長
M = (S - T) // 2
SS = 4    # 超取樣倍率

art = Image.open(SRC).convert("RGBA")
art = art.crop(art.getchannel("A").getbbox())

# --- Dock / Finder 圖示 ---
n = 5.0  # superellipse 指數
N = T * SS
pts = []
for i in range(720):
    t = 2 * math.pi * i / 720
    c, s = math.cos(t), math.sin(t)
    x = math.copysign(abs(c) ** (2 / n), c)
    y = math.copysign(abs(s) ** (2 / n), s)
    pts.append(((x + 1) / 2 * (N - 1), (y + 1) / 2 * (N - 1)))
mk = Image.new("L", (N, N), 0)
ImageDraw.Draw(mk).polygon(pts, fill=255)
mask = mk.resize((T, T), Image.LANCZOS)

top, bot = (250, 252, 254), (214, 224, 234)
bg = Image.new("RGBA", (T, T))
d = ImageDraw.Draw(bg)
for yy in range(T):
    k = yy / (T - 1)
    d.line([(0, yy), (T, yy)], fill=tuple(round(top[i] * (1 - k) + bot[i] * k) for i in range(3)) + (255,))
bg.putalpha(mask)

canvas = Image.new("RGBA", (S, S), (0, 0, 0, 0))
sh = Image.new("RGBA", (S, S), (0, 0, 0, 0))
blk = Image.new("RGBA", (T, T), (0, 0, 0, 0))
blk.putalpha(mask.point(lambda a: a * 70 // 255))
sh.paste(blk, (M, M + 10), blk)
sh = sh.filter(ImageFilter.GaussianBlur(14))
canvas = Image.alpha_composite(canvas, sh)
canvas.alpha_composite(bg, (M, M))

gl = int(T * 0.74)
r = gl / max(art.size)
a = art.resize((round(art.width * r), round(art.height * r)), Image.LANCZOS)
canvas.alpha_composite(a, ((S - a.width) // 2, (S - a.height) // 2 + 6))
canvas.save(ASSETS / "icon-macos.png")

# --- 選單列 template 圖示 ---
TS = 72
gl = round(TS * 0.9)
r = gl / max(art.size)
a = art.resize((round(art.width * r), round(art.height * r)), Image.LANCZOS)
# template 圖示只看透明度：視窗內部的白色要挖空，只留深色外框與橘色箭頭的線條，
# 否則整塊會被系統塗成實心方塊。以「離白色多遠」當作墨量。
rgb = a.convert("RGB")
mn = ImageChops.darker(ImageChops.darker(rgb.getchannel("R"), rgb.getchannel("G")), rgb.getchannel("B"))
ink = mn.point(lambda v: min(255, (255 - v) * 255 // 200))
alpha = ImageChops.multiply(a.getchannel("A"), ink)
glyph = Image.new("RGBA", a.size, (0, 0, 0, 255))
glyph.putalpha(alpha)
tray = Image.new("RGBA", (TS, TS), (0, 0, 0, 0))
tray.alpha_composite(glyph, ((TS - a.width) // 2, (TS - a.height) // 2))
tray.save(ASSETS / "tray-macos.png")
print("wrote", ASSETS / "icon-macos.png", ASSETS / "tray-macos.png")
