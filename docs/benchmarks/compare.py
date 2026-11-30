"""Still chart: render time of mermaid-cli, the original mermaid-rs-renderer
and mermaidrs, from three-way-2026-11-30.json. Made with Codimate.

Run: <python with codimate> docs/benchmarks/compare.py docs/benchmarks/compare.png
"""

import json
import sys
from dataclasses import dataclass
from pathlib import Path

import codimate as cm

HERE = Path(__file__).resolve().parent
DATA = json.loads((HERE / "three-way-2026-11-30.json").read_text())

ROWS = [
    ("class_medium", "Class"),
    ("sequence_medium", "Sequence"),
    ("pie_medium", "Pie"),
    ("flowchart_small", "Flowchart, 10 nodes"),
    ("flowchart_medium", "Flowchart, 45 nodes"),
    ("flowchart_large", "Flowchart, 200 nodes"),
]
SERIES = [
    ("cli", "mermaid-cli", "#9aa3b2"),
    ("orig", "original Rust renderer", "#5b8def"),
    ("ours", "mermaidrs", "#f28c28"),
]

W, H = 1200, 760
X0, X1 = 300, 1060          # plot area for 0 .. 1600 ms (linear scale)
MAX_MS = 1600.0
TOP, ROW_H, BAR_H, BAR_GAP = 150, 88, 20, 4
cm.canvas(W, H)


def x_of(ms):
    return X0 + ms / MAX_MS * (X1 - X0)


def text_w(text, size):
    # The default font is monospaced: about 0.6 em per character.
    return len(text) * size * 0.6


def fmt(ms):
    return f"{ms:,.0f} ms" if ms >= 100 else f"{ms:.1f} ms"


@dataclass
class Still:
    shown: bool = True


def once(state, emit):
    emit("shown")


def view(frame):
    s = cm.Scene()
    s.rect("paper", w=W, h=H, at=(W / 2, H / 2)).fill("white").on(layer=-1)
    s.text("title", "Time to render one diagram (lower is better)", size=30,
           at=(W / 2, 44)).fill("#1c2430")
    # legend
    widths = [18 + 10 + text_w(name, 18) for _, name, _ in SERIES]
    lx = W / 2 - (sum(widths) + 48 * (len(SERIES) - 1)) / 2 + 9
    for i, (key, name, color) in enumerate(SERIES):
        if i:
            lx += widths[i - 1] + 48
        s.rect(("leg", key), w=18, h=18, at=(lx, 92)).fill(color).round(3)
        s.text(("legt", key), name, size=18,
               at=cm.at(x=lx + 19 + text_w(name, 18) / 2, y=92)).fill("#374151")
    # grid every 400 ms
    bottom = TOP + ROW_H * len(ROWS)
    for p, label in enumerate(["0", "400 ms", "800 ms", "1,200 ms", "1,600 ms"]):
        gx = x_of(400 * p)
        s.line(("grid", p), start=(gx, TOP - 12), end=(gx, bottom), w=1).fill("#e5e7eb")
        s.text(("gridt", p), label, size=15, at=cm.at(x=gx, top=bottom + 8)).fill("#6b7280")
    # rows
    for r, (case, label) in enumerate(ROWS):
        y0 = TOP + r * ROW_H
        s.text(("row", case), label, size=19,
               at=cm.at(x=150, y=y0 + 1.5 * (BAR_H + BAR_GAP) - BAR_GAP)).fill("#1c2430")
        for i, (key, _, color) in enumerate(SERIES):
            ms = DATA[case][key]
            y = y0 + i * (BAR_H + BAR_GAP) + BAR_H / 2
            w = max(2.0, x_of(ms) - X0)  # 2 px minimum so a 3 ms bar is visible
            s.rect(("bar", case, key), w=w, h=BAR_H, at=(X0 + w / 2, y)).fill(color).round(3).on(layer=1)
            s.text(("val", case, key), fmt(ms), size=14,
                   at=cm.at(x=X0 + w + 10 + text_w(fmt(ms), 14) / 2, y=y)).fill("#374151")
    s.text("foot", "Median of whole-process runs, alternating tools, same inputs. "
           "Apple M5, macOS 26.6, mermaid-cli 11.12.0 (Chrome 158), 2026-11-30.",
           size=14, at=(W / 2, H - 22)).fill("#9ca3af")
    return s


exp = cm.explain(trace=cm.trace(once, Still()), view=view,
                 timing=cm.Timing(default=0.1, opening=0.1, final_hold=0.1))
exp.frame_at(0.0, sys.argv[1])
print("wrote", sys.argv[1])
