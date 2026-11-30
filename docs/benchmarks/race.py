"""A real-time race: three Mermaid renderers drawing the same diagram.

Times are mean wall-clock milliseconds from scripts/bench_compare.py
(process start-up included), measured on an Apple M5 on 2026-11-30.
Run: <codimate venv>/bin/python race.py <out.mp4> <data.json>
"""

import json
import sys
from dataclasses import dataclass

import codimate as cm

FPS = 30
W, H = 1200, 560
cm.canvas(W, H)

RACERS = [
    ("cli", "mermaid-cli", "JavaScript + headless Chrome", "#9aa3b2"),
    ("orig", "mermaid-rs-renderer", "the original Rust renderer", "#5b8def"),
    ("ours", "mermaidrs", "this project", "#f28c28"),
]

out_path, data_path = sys.argv[1], sys.argv[2]
# ROUNDS: [{"title": str, "ms": {"cli": float, "orig": float, "ours": float}}]
ROUNDS = json.load(open(data_path))

TRACK_X0, TRACK_X1 = 430, 1080
LANE_Y = [250, 345, 440]


@dataclass
class Race:
    round: int = 0
    t_ms: float = 0.0


def run(race, emit):
    for r, rnd in enumerate(ROUNDS):
        race.round = r
        race.t_ms = 0.0
        emit("start")
        end = max(rnd["ms"].values())
        step = 1000.0 / FPS
        t = 0.0
        while t < end:
            t = min(end, t + step)
            race.t_ms = t
            emit("tick")
        emit("hold")


def view(frame):
    s = frame.state
    rnd = ROUNDS[s.round]
    scene = cm.Scene()
    scene.rect("paper", w=W, h=H, at=(W / 2, H / 2)).fill("white").on(layer=-1)
    scene.text("title", rnd["title"], size=34, at=(W / 2, 60)).fill("#1c2430")
    scene.text("sub", "real time, same machine, same input", size=20,
               at=(W / 2, 100)).fill("#6b7280")
    scene.text("clock", f"{s.t_ms / 1000:5.2f} s", size=30,
               at=(W / 2, 165)).fill("#1c2430")
    for i, (key, name, note, color) in enumerate(RACERS):
        y = LANE_Y[i]
        ms = rnd["ms"][key]
        frac = min(1.0, s.t_ms / ms) if ms > 0 else 1.0
        done = s.t_ms >= ms
        scene.text(("name", key), name, size=24, at=cm.at(x=215, y=y - 13)).fill("#1c2430")
        scene.text(("note", key), note, size=16, at=cm.at(x=215, y=y + 17)).fill("#6b7280")
        track_w = TRACK_X1 - TRACK_X0
        scene.rect(("track", key), w=track_w, h=34,
                   at=(TRACK_X0 + track_w / 2, y)).fill("#eef1f6").round(6)
        bar_w = max(2.0, track_w * frac)
        scene.rect(("bar", key), w=bar_w, h=34,
                   at=(TRACK_X0 + bar_w / 2, y)).fill(color).round(6).on(layer=1)
        label = f"{ms / 1000:.3f} s" if done else ""
        scene.text(("time", key), label or " ", size=22,
                   at=cm.at(x=TRACK_X1 + 60, y=y)).fill("#1c2430")
    return scene


timing = cm.Timing(default=1 / FPS, events={"start": 0.8, "hold": 2.2},
                   opening=0.3, final_hold=0.3)
cm.explain(trace=cm.trace(run, Race()), view=view, timing=timing).render(out_path, fps=FPS)
print("wrote", out_path)
