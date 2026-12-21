# speckle.py <x0 y0 x1 y1> <png>...: how grainy a box of each screenshot is: the mean distance of a pixel's brightness
# from the median of its 5x5 neighbours (levels), over the box and over its brightest fifth.
import sys, numpy as np
from PIL import Image, ImageFilter
bb = tuple(map(int, sys.argv[1:5]))
for f in sys.argv[5:]:
    g = Image.open(f).convert('L').crop(bb); a = np.asarray(g, dtype=np.float32)
    m = np.asarray(g.filter(ImageFilter.MedianFilter(5)), dtype=np.float32)
    d = np.abs(a - m); hi = m >= np.percentile(m, 80)
    print('%-40s grain %.2f, lit part %.2f | brightness %.1f' % (__import__('os').path.basename(f), d.mean(), d[hi].mean(), a.mean()))
