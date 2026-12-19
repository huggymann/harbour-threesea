#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Render the launcher icon as PNGs for the sizes Sailfish needs (icons/<size>/harbour-spotime.png).

The shape of Jolla's launcher icons (a disc with one nearly square corner, here the bottom left),
filling the canvas like theirs: a disc, a ring of sound, and an off-centre dot, on a green
with a darker shade below, with light from the top left; layered like Jolla's icons with gradients
and translucent waves, no blurred shadows. Our own mark, on purpose not Spotify's (its logo is a
trademark we may not use; see ADR 0008). Kept simple so it reads in a large app grid. Needs pycairo.
"""
import math
import sys
from pathlib import Path

import cairo

SIZES = (86, 108, 128, 172)
# Drawn on a 100-unit canvas.


def rgba(colour, alpha=1.0):
    return tuple(int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)) + (alpha,)


def gradient(x0, y0, x1, y1, *stops):
    """Evenly spaced (colour, alpha) stops."""
    result = cairo.LinearGradient(x0, y0, x1, y1)
    for i, (colour, alpha) in enumerate(stops):
        result.add_color_stop_rgba(i / (len(stops) - 1), *rgba(colour, alpha))
    return result


def shape(c, x, y, w, h, r, corner):
    """A rectangle with corners of radius r, the bottom left one nearly square (radius `corner`)."""
    c.new_sub_path()
    c.arc(x + w - r, y + r, r, -math.pi / 2, 0)
    c.arc(x + w - r, y + h - r, r, 0, math.pi / 2)
    c.arc(x + corner, y + h - corner, corner, math.pi / 2, math.pi)
    c.arc(x + r, y + r, r, math.pi, 1.5 * math.pi)
    c.close_path()


def wave(c, y, amplitude, phase, crest, deep, periods=1.25):
    """Everything under a gentle wave (cut by the shape): bright at the crest on the left, deeper
    towards the bottom right. `crest` and `deep` are (colour, alpha): the sea is translucent."""
    c.move_to(-5, 105)
    for x in range(-5, 106):
        c.line_to(x, y + amplitude * math.sin(x / 100 * periods * 2 * math.pi + phase))
    c.line_to(105, 105)
    c.close_path()
    c.set_source(gradient(0, y - amplitude, 100, y + amplitude + 16, crest, deep))
    c.fill()


def draw(c):
    shape(c, 0, 0, 100, 100, 50, 2.5)
    c.save()
    c.clip()
    # Spotify green to a deeper green, with a soft light from the top left.
    c.set_source(gradient(10, 0, 90, 92, ("#3FE07C", 1), ("#1DB954", 1), ("#0C6B35", 1)))
    c.paint()
    light = cairo.RadialGradient(22, 10, 0, 22, 10, 70)
    light.add_color_stop_rgba(0, *rgba("#FFFFFF", 0.34))
    light.add_color_stop_rgba(1, *rgba("#FFFFFF", 0))
    c.set_source(light)
    c.paint()

    # The disc, its nearly square corner on the same side as the shape's.
    c.save()
    c.translate(50, 46)
    c.rotate(math.radians(-7))
    disc = 56.0
    c.translate(-disc / 2, -disc / 2)
    shape(c, 0, 0, disc, disc, disc / 2, 2.8)
    c.set_source(gradient(0, 0, disc, disc, ("#FBFFF4", 1), ("#E6F8D6", 0.97), ("#B9E6A6", 0.92)))
    c.fill()
    c.restore()

    # A ring of sound around the dot, two shades so the lower half sits in the sea's shadow.
    c.save()
    c.translate(50, 46)
    c.set_line_width(5.0)
    c.set_source_rgba(*rgba("#1B6B47", 0.55))
    c.arc(0, 0, 23.0, 0, 2 * math.pi)
    c.stroke()
    c.set_source_rgba(*rgba("#1B6B47", 0.95))
    c.arc(0, 0, 8.6, 0, 2 * math.pi)
    c.fill()
    c.restore()

    # The sea: translucent layers, so the disc's lower edge shines through the first.
    wave(c, 65, 4.0, 0.6, ("#62D48A", 0.80), ("#1FA277", 0.90))
    wave(c, 76.5, 4.0, 2.5, ("#34B578", 0.85), ("#0F8068", 0.95))
    wave(c, 88, 3.6, 4.4, ("#1B9469", 0.9), ("#085E52", 1))
    c.restore()


def render(size):
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    c = cairo.Context(surface)
    c.scale(size / 100, size / 100)
    draw(c)
    return surface


out = Path(sys.argv[1] if len(sys.argv) > 1 else "icons")
for s in SIZES:
    d = out / f"{s}x{s}"
    d.mkdir(parents=True, exist_ok=True)
    render(s).write_to_png(str(d / "harbour-spotime.png"))
