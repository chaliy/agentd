#!/usr/bin/env python3
"""Capture successful runs and typeset stdout as silent, paced terminal videos."""
from pathlib import Path
import subprocess
import sys
import tempfile

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
FONT = "DejaVuSansMono"
REGULAR = ImageFont.truetype(FONT + ".ttf", 23)
BOLD = ImageFont.truetype(FONT + "-Bold.ttf", 23)
TITLE = ImageFont.truetype(FONT + "-Bold.ttf", 32)
SMALL = ImageFont.truetype(FONT + ".ttf", 18)
MINT = "#70ead0"
GOLD = "#ffc772"
WHITE = "#eef4ff"


def frame(title, lines, progress):
    canvas = Image.new("RGB", (1280, 720), "#101e35")
    draw = ImageDraw.Draw(canvas)
    draw.text((48, 32), "agentd", font=TITLE, fill=MINT)
    draw.text((202, 32), title, font=TITLE, fill=WHITE)
    draw.text((1230, 52), "SIMULATED MODEL  /  LOCAL TOOLS", anchor="rm", font=SMALL, fill=GOLD)
    draw.rounded_rectangle((38, 103, 1242, 651), radius=16, fill="#081120")
    for row, line in enumerate(lines[-15:]):
        color = WHITE
        if line.startswith(("$", "Agent:", "+", "Verified")) or "PASS" in line:
            color = MINT
        elif line.startswith("-") or "FAIL" in line:
            color = "#ff9389"
        elif line.startswith(">"):
            color = GOLD
        elif line.startswith("  ") and "(" in line:
            color = "#91baff"
        font = BOLD if color != WHITE else REGULAR
        if draw.textlength(line, font=font) > 1140:
            raise ValueError(f"Terminal line too long: {line}")
        draw.text((68, 129 + row * 33), line, font=font, fill=color)
    draw.text((48, 669), "agentd.chaliy.name", font=SMALL, fill="#a9bdd4")
    draw.line((310, 682, 1230, 682), width=4, fill="#304663")
    draw.line((310, 682, 310 + 920 * progress, 682), width=4, fill=MINT)
    return canvas


def record(name, folder, title):
    args = [f"examples/{folder}/app.py", "--replay"]
    run = subprocess.run([sys.executable, *args], cwd=ROOT, text=True,
                         stdout=subprocess.PIPE, timeout=120, check=True)
    print(run.stdout)
    lines = ["$ python3 " + " ".join(args), *run.stdout.splitlines()]
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        frames = []
        for index, line in enumerate(lines, 1):
            frame(title, lines[:index], index / len(lines)).save(work / f"{index}.png")
            pause = 4 if index == len(lines) else max(1, len(line) / 26)
            frames.extend([f"file {index}.png", f"duration {pause:.2f}"])
        frames.append(f"file {len(lines)}.png")
        (work / "frames.txt").write_text("\n".join(frames) + "\n")
        subprocess.run([
            "ffmpeg", "-loglevel", "error", "-y", "-f", "concat", "-i", "frames.txt",
            "-vf", "fps=10", "-an", "-c:v", "libx264", "-threads", "2",
            "-pix_fmt", "yuv420p", "-crf", "16", "-movflags", "+faststart",
            ROOT / "docs/assets" / f"{name}.mp4",
        ], cwd=work, check=True)


if __name__ == "__main__":
    record("coding-agent", "coding-agent", "Fix a checkout bug")
    record("client-tools", "agentd-client-tools", "Update a delivery")
