# winflick.py <burst.npz> <out.png or -> [x0 y0 x1 y1]: the flicker of a winburst.py recording, with passing traffic
# left out. A frame counts when under 12 per mille of its pixels are more than 40 levels off their median over time (no
# car or person in the way). A pixel's flicker is how far a frame is from the mean of the one before and the one after
# (what comes and goes, not what drifts). Prints the mean and the share of pixels over 2, 4 and 8 levels, and saves the
# median picture over the flicker map (x16). For comparing two builds at the same spot with the same box. A car that
# stops, or leaves that sway, still count: look at the map and at winstrip.py before believing a number.
import os, sys, numpy as np
from PIL import Image
if len(sys.argv) not in (3, 7): sys.exit('winflick.py <burst.npz> <out.png or -> [x0 y0 x1 y1]')
f = np.load(sys.argv[1])['f']; name = os.path.basename(sys.argv[1])
if len(sys.argv) == 7:
    x0, y0, x1, y1 = map(int, sys.argv[3:7]); f = f[:, y0:y1, x0:x1]
f = f.astype(np.float32); g = f.mean(-1); med = np.median(g, axis=0)
calm = (np.abs(g - med) > 40).mean((1, 2)) * 1000 < 12
ok = [i for i in range(1, len(g) - 1) if calm[i - 1] and calm[i] and calm[i + 1]]
if len(ok) < 5: sys.exit('%s: only %d calm frames of %d, record again' % (name, len(ok), len(g)))
fl = np.mean([np.abs(g[i] - 0.5 * (g[i - 1] + g[i + 1])) for i in ok], axis=0)
print('%s: %d calm frames of %d | flicker mean %.3f, top hundredth %.2f | pixels over 2 levels: %.1f, over 4: %.1f, over 8: %.1f per mille | brightness %.1f'
      % (name, len(ok), len(g), fl.mean(), np.percentile(fl, 99), 1000 * (fl > 2).mean(), 1000 * (fl > 4).mean(), 1000 * (fl > 8).mean(), g.mean()))
if sys.argv[2] != '-':
    pic = np.concatenate([np.median(f, axis=0), np.repeat(np.clip(fl * 16, 0, 255)[..., None], 3, 2)], axis=0).astype(np.uint8)
    Image.fromarray(pic.repeat(2, 0).repeat(2, 1)).save(sys.argv[2])
