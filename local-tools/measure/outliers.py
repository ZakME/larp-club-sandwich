# outliers.py <seconds> <x0 y0 x1 y1 full-res box> [png]: one-frame outliers in a screen box: the share of pixel-frames
# whose brightness is more than 30 levels from that pixel's median over the stretch (per mille), the mean frame-to-frame
# change, and the same change with the outliers left out (the steady shimmer). Frames where more than a tenth of the box
# is off its median (a car passing, the desktop showing) are dropped and counted. A crop of the last frame if a path is given.
import sys, time, numpy as np
from PIL import ImageGrab
secs = float(sys.argv[1]); box = tuple(map(int, sys.argv[2:6])); fr = []; t0 = time.time(); last = None
while time.time() - t0 < secs:
    last = ImageGrab.grab(bbox=box); fr.append(np.asarray(last.convert('L'), dtype=np.float32))
keep = [fr[0]]
for f in fr[1:]:
    if np.abs(f - keep[-1]).max() > 0: keep.append(f)
f = np.stack(keep); med = np.median(f, axis=0); off = np.abs(f - med) > 30
busy = off.mean((1, 2)) > 0.10; g = f[~busy]; o = off[~busy]
d = np.abs(np.diff(g, axis=0)); calm = ~(o[1:] | o[:-1])
print('frames %d (dropped %d) | outliers %.2f per mille | change %.2f, without outliers %.2f | brightness %.1f'
      % (len(g), int(busy.sum()), 1000 * o.mean(), d.mean(), d[calm].mean(), g.mean()))
if len(sys.argv) > 6: last.save(sys.argv[6])
