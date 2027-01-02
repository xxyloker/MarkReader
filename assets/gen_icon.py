#!/usr/bin/env python3
"""生成应用图标：Zed 风格炭黑背景 + 白色 `][` 括号 + 上下双 V（上白下灰实心）。

背景借鉴 Zed 官方图标的做法（经逐像素分析其 1024px 源图）：
- 中性灰的垂直多段渐变（顶部亮、中段衰减更陡、底部暗）
- 右上角一团柔和高光（radial gradient），形成轻微的左上→右下斜向光感
- 中央极弱的提亮
- 四边轻微暗角
- 细颗粒噪点（幅度随亮度同比变化，亮处明显、暗处几乎不可见）

输出（写入 assets/）：
- icon.png（1024×1024）
- icon.ico（16/24/32/48/64/128/256）
- icon.icns（11 个尺寸，供 macOS .app）
- icon.svg（24×24 矢量源）

依赖：python3 + pycairo + Pillow。用法：python3 assets/gen_icon.py
"""

import io
import math
import os
import random
import struct

import cairo
from PIL import Image

S = 1024
SS = 2  # 超采样倍数

TOP_V = "#ffffff"  # 上面的 V：纯白
BOTTOM_V = "#909090"  # 下面的 V：实心灰

# --- 背景参数（与 Zed 图标逐像素对照后标定）---
# 垂直基底亮度（0~255），按 y 位置（0~1）多段渐变
V_STOPS = [
    (0.00, 47),
    (0.18, 39),
    (0.30, 33),
    (0.50, 22),
    (0.70, 14),
    (0.85, 11.5),
    (1.00, 8),
]
# 右上柔和高光：中心 (HL_X, HL_Y)、半径 HL_R（均为相对边长比例）、中心/中段白色透明度
HL_X, HL_Y, HL_R = 0.78, 0.22, 0.52
HL_A0, HL_A1 = 0.052, 0.016
# 中央极弱提亮
LIFT = 0.008
# 暗角：内半径、外半径（比例）与边缘黑色透明度
VIG_IN, VIG_OUT, VIG_A = 0.35, 0.78, 0.16
# 噪点幅度（相对亮度）与固定随机种子
GRAIN = 0.080
GRAIN_SEED = 20270102

ASSETS = os.path.dirname(os.path.abspath(__file__))


def hexrgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i : i + 2], 16) / 255 for i in (0, 2, 4))


def gray(v):
    g = int(round(v)) / 255.0
    return (g, g, g)


def gray_hex(v):
    return "#{0:02x}{0:02x}{0:02x}".format(int(round(v)))


def rounded_path(ctx):
    r = 4.4
    ctx.new_sub_path()
    ctx.arc(24 - r, r, r, -math.pi / 2, 0)
    ctx.arc(24 - r, 24 - r, r, 0, math.pi / 2)
    ctx.arc(r, 24 - r, r, math.pi / 2, math.pi)
    ctx.arc(r, r, r, math.pi, 3 * math.pi / 2)
    ctx.close_path()


def bg_surface():
    """背景层（24 单位坐标系，圆角方形内绘制）。"""
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, S * SS, S * SS)
    ctx = cairo.Context(surf)
    ctx.scale(S * SS / 24.0, S * SS / 24.0)
    ctx.set_antialias(cairo.ANTIALIAS_BEST)
    rounded_path(ctx)
    ctx.clip()
    # 1) 垂直底色多段渐变
    g = cairo.LinearGradient(0, 0, 0, 24)
    for t, v in V_STOPS:
        g.add_color_stop_rgb(t, *gray(v))
    ctx.set_source(g)
    ctx.paint()
    # 2) 右上柔和高光
    hx, hy, hr = HL_X * 24, HL_Y * 24, HL_R * 24
    g = cairo.RadialGradient(hx, hy, 0, hx, hy, hr)
    g.add_color_stop_rgba(0.0, 1, 1, 1, HL_A0)
    g.add_color_stop_rgba(0.6, 1, 1, 1, HL_A1)
    g.add_color_stop_rgba(1.0, 1, 1, 1, 0.0)
    ctx.set_source(g)
    ctx.paint()
    # 3) 中央极弱提亮
    if LIFT > 0:
        g = cairo.RadialGradient(12, 24 * 0.44, 0, 12, 24 * 0.44, 12)
        g.add_color_stop_rgba(0.0, 1, 1, 1, LIFT)
        g.add_color_stop_rgba(1.0, 1, 1, 1, 0.0)
        ctx.set_source(g)
        ctx.paint()
    # 4) 暗角
    g = cairo.RadialGradient(
        12, 12, 24 * VIG_IN, 12, 12, 24 * VIG_OUT
    )
    g.add_color_stop_rgba(0.0, 0, 0, 0, 0.0)
    g.add_color_stop_rgba(1.0, 0, 0, 0, VIG_A)
    ctx.set_source(g)
    ctx.paint()
    return surf


def add_grain(img):
    """叠加细颗粒噪点（幅度 ∝ 当前亮度），逐像素抖动 RGB、不改 alpha。"""
    rnd = random.Random(GRAIN_SEED)
    px = img.load()
    w, h = img.size
    for y in range(h):
        for x in range(w):
            c = px[x, y]
            if c[3] == 0:
                continue
            lum = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
            d = rnd.gauss(0, GRAIN * lum)
            px[x, y] = (
                max(0, min(255, int(round(c[0] + d)))),
                max(0, min(255, int(round(c[1] + d)))),
                max(0, min(255, int(round(c[2] + d)))),
                c[3],
            )
    return img


def fg_surface():
    """前景层：`][` 括号 + 上白下灰两个 V。"""
    surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, S * SS, S * SS)
    ctx = cairo.Context(surf)
    ctx.scale(S * SS / 24.0, S * SS / 24.0)
    ctx.set_antialias(cairo.ANTIALIAS_BEST)
    brackets(ctx)
    ctx.set_source_rgb(*hexrgb(TOP_V))
    v_path(ctx, 12, 8.55, 12.2, 3.35, 1.22)
    ctx.fill()
    ctx.set_source_rgb(*hexrgb(BOTTOM_V))
    v_path(ctx, 12, 12.75, 16.4, 3.35, 1.22)
    ctx.fill()
    return surf


def brackets(ctx):
    """MobX 式括号：左 ] 右 [（竖边朝内，开口朝外），沿用 simple-icons 的 24 单位几何。"""
    ctx.set_source_rgb(1, 1, 1)
    ctx.move_to(4.284, 5.465)
    ctx.line_to(7.322, 5.465)
    ctx.line_to(7.322, 18.533)
    ctx.line_to(4.284, 18.533)
    ctx.line_to(4.284, 17.547)
    ctx.line_to(6.147, 17.547)
    ctx.line_to(6.147, 6.45)
    ctx.line_to(4.284, 6.45)
    ctx.close_path()
    ctx.fill()
    ctx.move_to(16.678, 5.465)
    ctx.line_to(19.716, 5.465)
    ctx.line_to(19.716, 6.45)
    ctx.line_to(17.853, 6.45)
    ctx.line_to(17.853, 17.547)
    ctx.line_to(19.716, 17.547)
    ctx.line_to(19.716, 18.533)
    ctx.line_to(16.678, 18.533)
    ctx.close_path()
    ctx.fill()


def v_path(ctx, cx, top, tip_y, half_w, thick):
    dx, dy = half_w, tip_y - top
    vthick = thick * math.hypot(dx, dy) / dy
    ctx.move_to(cx - half_w, top)
    ctx.line_to(cx, tip_y)
    ctx.line_to(cx + half_w, top)
    ctx.line_to(cx + half_w - thick, top)
    ctx.line_to(cx, tip_y - vthick)
    ctx.line_to(cx - half_w + thick, top)
    ctx.close_path()


def v_poly_svg(cx, top, tip_y, half_w, thick):
    dx, dy = half_w, tip_y - top
    vthick = thick * math.hypot(dx, dy) / dy
    pts = [
        (cx - half_w, top),
        (cx, tip_y),
        (cx + half_w, top),
        (cx + half_w - thick, top),
        (cx, tip_y - vthick),
        (cx - half_w + thick, top),
    ]
    return (
        "M"
        + " ".join(
            f"{x:.3f} {y:.3f}" if i == 0 else f"L{x:.3f} {y:.3f}"
            for i, (x, y) in enumerate(pts)
        )
        + "Z"
    )


def render_png():
    bg_tmp = os.path.join(ASSETS, "_bg.png")
    fg_tmp = os.path.join(ASSETS, "_fg.png")
    bg_surface().write_to_png(bg_tmp)
    fg_surface().write_to_png(fg_tmp)
    try:
        bg = Image.open(bg_tmp).convert("RGBA").resize((S, S), Image.LANCZOS)
        fg = Image.open(fg_tmp).convert("RGBA").resize((S, S), Image.LANCZOS)
    finally:
        for p in (bg_tmp, fg_tmp):
            if os.path.exists(p):
                os.remove(p)
    return Image.alpha_composite(add_grain(bg), fg)


def main():
    img = render_png()
    img.save(os.path.join(ASSETS, "icon.png"))

    sizes = [16, 24, 32, 48, 64, 128, 256, 512, 1024]
    imgs = {s: img.resize((s, s), Image.LANCZOS) for s in sizes}
    img.save(
        os.path.join(ASSETS, "icon.ico"),
        format="ICO",
        sizes=[(s, s) for s in [16, 24, 32, 48, 64, 128, 256]],
    )

    chunks = [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"icp6", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic13", 256),
        (b"ic14", 512),
    ]
    body = b""
    for tag, s in chunks:
        buf = io.BytesIO()
        imgs[s].save(buf, format="PNG")
        data = buf.getvalue()
        body += tag + struct.pack(">I", 8 + len(data)) + data
    with open(os.path.join(ASSETS, "icon.icns"), "wb") as fh:
        fh.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)

    v1 = v_poly_svg(12, 8.55, 12.2, 3.35, 1.22)
    v2 = v_poly_svg(12, 12.75, 16.4, 3.35, 1.22)
    bg_stops = "".join(
        f'\n      <stop offset="{t}" stop-color="{gray_hex(v)}"/>' for t, v in V_STOPS
    )
    vig_inner = VIG_IN / VIG_OUT
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" role="img" aria-label="MarkReader">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="24" gradientUnits="userSpaceOnUse">{bg_stops}
    </linearGradient>
    <radialGradient id="hl" cx="{HL_X * 24:.2f}" cy="{HL_Y * 24:.2f}" r="{HL_R * 24:.2f}" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#ffffff" stop-opacity="{HL_A0}"/>
      <stop offset="0.6" stop-color="#ffffff" stop-opacity="{HL_A1}"/>
      <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="lift" cx="12" cy="{24 * 0.44:.2f}" r="12" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#ffffff" stop-opacity="{LIFT}"/>
      <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="vig" cx="12" cy="12" r="{VIG_OUT * 24:.2f}" gradientUnits="userSpaceOnUse">
      <stop offset="0" stop-color="#000000" stop-opacity="0"/>
      <stop offset="{vig_inner:.3f}" stop-color="#000000" stop-opacity="0"/>
      <stop offset="1" stop-color="#000000" stop-opacity="{VIG_A}"/>
    </radialGradient>
    <clipPath id="clip"><rect width="24" height="24" rx="4.4"/></clipPath>
  </defs>
  <g clip-path="url(#clip)">
    <rect width="24" height="24" fill="url(#bg)"/>
    <rect width="24" height="24" fill="url(#hl)"/>
    <rect width="24" height="24" fill="url(#lift)"/>
    <rect width="24" height="24" fill="url(#vig)"/>
  </g>
  <path fill="#ffffff" d="M4.284 5.465h3.038v13.068H4.284v-.986h1.863V6.45H4.284zm12.394 0h3.038v.985h-1.863v11.098h1.863v.986h-3.038z"/>
  <path fill="{TOP_V}" d="{v1}"/>
  <path fill="{BOTTOM_V}" d="{v2}"/>
</svg>
"""
    with open(os.path.join(ASSETS, "icon.svg"), "w") as fh:
        fh.write(svg)
    print("generated icon.png / icon.ico / icon.icns / icon.svg in", ASSETS)


if __name__ == "__main__":
    main()
