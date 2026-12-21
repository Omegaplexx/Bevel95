"""Extract actual FFmpeg recording frames and aligned caption strips for review."""
import json
from pathlib import Path
import shutil
import subprocess
import numpy as np
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parents[2]
folder = root / 'target' / 'foreign-frame-resize-video'
ffmpeg = shutil.which('ffmpeg')
for label in ('before', 'after-win98', 'after-win7'):
    video = folder / label / 'top-left-resize.mp4'
    if not video.exists():
        continue
    run = subprocess.run([ffmpeg, '-v', 'error', '-i', str(video), '-vf', 'fps=4',
                          '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True, check=True)
    frames = np.frombuffer(run.stdout, np.uint8).reshape((-1, 720, 1040, 3))
    stable = []
    heights = []
    for a in frames[3:-3]:
        band = a[35:240, 750:890].astype(np.int16)
        score = ((band[:, :, 2] > band[:, :, 0] + 25) & (band[:, :, 2] > 100)).sum(axis=1)
        ys = np.flatnonzero(score > 100) + 35
        if not len(ys):
            continue
        runs = np.split(ys, np.flatnonzero(np.diff(ys) != 1) + 1)
        candidates = [r for r in runs if 20 <= len(r) <= 45]
        if not candidates:
            continue
        band_rows = max(candidates, key=len)
        top = int(band_rows[0])
        heights.append(len(band_rows))
        # The right edge is stationary. Align only the vertical movement, then
        # compare the entire button cluster; resizing must not change its shape.
        start = top - (4 if label != 'after-win7' else 2)
        stable.append(a[start:start+38, 898:984].copy())
    if stable:
        stack = np.stack(stable).astype(np.int16)
        spread = np.quantile(stack, .95, axis=0) - np.quantile(stack, .05, axis=0)
        print(f'{label}: aligned button variability mean={spread.mean():.2f}, changed channels >20={(spread > 20).sum()}, band heights={sorted(set(heights))}')
    contact = Image.new('RGB', (1040, 72 * 12), '#eeeeee')
    draw = ImageDraw.Draw(contact)
    rows = []
    for row, index in enumerate(np.linspace(3, len(frames) - 4, 12).astype(int)):
        a = frames[index]
        # Right edge is fixed during top-left corner resizing. Find the caption
        # by its saturated blue/blue-gray horizontal band, not by stale HWND y.
        area = a[35:240, 750:985].astype(np.int16)
        score = ((area[:, :, 2] > area[:, :, 0] + 12) & (area[:, :, 2] > 95)).sum(axis=1)
        run_y = np.flatnonzero(score > 90)
        runs = np.split(run_y, np.flatnonzero(np.diff(run_y) != 1) + 1)
        candidates = [r for r in runs if 20 <= len(r) <= 45]
        y = int(max(candidates, key=len)[0] + 35) if candidates else 100
        y = max(0, y - 5)
        img = Image.fromarray(a)
        strip = img.crop((0, y, 1040, min(720, y + 48)))
        contact.paste(strip, (0, row * 72 + 22))
        draw.text((8, row * 72 + 4), f'{label}  t={index / 4:.2f}s, caption scan y={y}', fill='black')
        rows.append({'time': index / 4, 'caption_y': y})
        if row in (0, 5, 11):
            img.save(folder / label / f'frame-{row:02d}.png')
    contact.save(folder / label / 'caption-frames.png')
    (folder / label / 'frame-review.json').write_text(json.dumps(rows, indent=2))
    print(f'{label}: decoded {len(frames)} actual frames; caption-frames.png and three full frames saved')
