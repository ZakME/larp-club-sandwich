# calmflick.py <seconds> <x0 y0 x1 y1 full-res box> <out prefix>: flicker of a screen box with passing traffic left out.
# Records the box, takes the longest run of frames where under 6 per mille of the pixels are more than 30 levels off
# their median (no car or person crossing), and over that run prints each pixel's deviation over time: median, the top
# tenth and the top hundredth, and the share of pixels whose deviation is over 5 levels (per mille). Saves
# <prefix>-calm.png: the run's median picture over a map of the deviation (x12).
import sys, time, numpy as np
from PIL import ImageGrab, Image
secs = float(sys.argv[1]); box = tuple(map(int, sys.argv[2:6])); out = sys.argv[6]; fr = []; t0 = time.time()
while time.time() - t0 < secs:
    fr.append(np.asarray(ImageGrab.grab(bbox=box), dtype=np.float32))
keep = [fr[0]]
for f in fr[1:]:
    if np.abs(f - keep[-1]).max() > 0: keep.append(f)
f = np.stack(keep); g = f.mean(-1); med = np.median(g, axis=0)
calm = (np.abs(g - med) > 30).mean((1, 2)) * 1000 < 6
runs = []; s = None
for i, c in enumerate(calm):
    if c and s is None: s = i
    if not c and s is not None: runs.append((s, i)); s = None
if s is not None: runs.append((s, len(calm)))
if not runs: print('no calm frames of %d' % len(g)); sys.exit()
a, b = max(runs, key=lambda r: r[1] - r[0]); q = g[a:b]; sd = q.std(0)
print('frames %d, calm run %d | deviation median %.2f, top tenth %.2f, top hundredth %.2f | over 5 levels: %.1f per mille | brightness %.1f'
      % (len(g), b - a, np.median(sd), np.percentile(sd, 90), np.percentile(sd, 99), 1000 * (sd > 5).mean(), q.mean()))
pic = np.concatenate([np.median(f[a:b], axis=0), np.repeat(np.clip(sd * 12, 0, 255)[..., None], 3, 2)], axis=0)
Image.fromarray(pic.astype(np.uint8)).save(out + '-calm.png')
