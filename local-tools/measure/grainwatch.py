# grainwatch.py <seconds> <x0 y0 x1 y1 full-res box> [png]: grain of a screen box over a stretch of time (a pixel's
# distance from the median of its 5x5 neighbours, mean over the brightest fifth; mean and worst moment), its
# frame-to-frame change there, and a screenshot of the whole screen at the end if a path is given.
import sys, time, numpy as np
from PIL import ImageGrab, ImageFilter
secs=float(sys.argv[1]); bb=tuple(map(int,sys.argv[2:6])); gr=[]; fr=[]; t0=time.time()
while time.time()-t0<secs:
    g=ImageGrab.grab(bbox=bb).convert('L'); a=np.asarray(g,dtype=np.float32); m=np.asarray(g.filter(ImageFilter.MedianFilter(5)),dtype=np.float32)
    hi=m>=np.percentile(m,80); gr.append(np.abs(a-m)[hi].mean()); fr.append(a)
f=np.stack(fr); ch=np.abs(np.diff(f,axis=0)).mean(0); hot=f.mean(0)>=np.percentile(f.mean(0),80)
print('grain %.2f (worst moment %.2f) | change per frame %.2f | brightness %.1f'%(np.mean(gr),np.max(gr),ch[hot].mean(),f.mean()))
if len(sys.argv)>6: ImageGrab.grab().save(sys.argv[6])
