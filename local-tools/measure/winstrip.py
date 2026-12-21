# winstrip.py <burst.npz> <out.png> <x0 y0 x1 y1> [first=0] [count=6] [zoom=4] [columns=3]: frames of a winburst.py
# recording that follow each other, a crop of each blown up and laid side by side. Look at this before measuring: blocks
# that change all at once are something a group of pixels shares, single dots are noise, a slide is just motion.
import sys, numpy as np
from PIL import Image
if len(sys.argv) < 7: sys.exit('winstrip.py <burst.npz> <out.png> <x0 y0 x1 y1> [first] [count] [zoom] [columns]')
f = np.load(sys.argv[1])['f']; x0, y0, x1, y1 = map(int, sys.argv[3:7])
first, count, zoom, cols = [int(a) for a in sys.argv[7:11]] + [0, 6, 4, 3][len(sys.argv) - 7:]
t = [np.pad(x[y0:y1, x0:x1].repeat(zoom, 0).repeat(zoom, 1), ((0, 6), (0, 6), (0, 0)), constant_values=255) for x in f[first:first + count]]
if not t: sys.exit('no frame %d: the recording has %d' % (first, len(f)))
t += [np.full_like(t[0], 255)] * (-len(t) % cols)
Image.fromarray(np.concatenate([np.concatenate(t[i:i + cols], axis=1) for i in range(0, len(t), cols)], axis=0)).save(sys.argv[2])
