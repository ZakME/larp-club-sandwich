# winburst.py <out.npz> <seconds> [x0 y0 x1 y1]: records the game's own window (by wingrab, so other windows on top of
# it do not matter) or a box of it, repeats dropped, and saves the frames with their times for winstrip.py and
# winflick.py. The box is in the pixels of wingrab's picture: take one first, because when Windows scales the display the
# game fills only its top left part (2048x1152 of 2560x1440 at 125%). The frames are kept in memory, about 11 MB each for
# a whole 2560x1440 window, so use a box.
import os, sys, time, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wingrab
if len(sys.argv) not in (3, 7): sys.exit('winburst.py <out.npz> <seconds> [x0 y0 x1 y1]')
out = sys.argv[1]; secs = float(sys.argv[2]); box = tuple(map(int, sys.argv[3:7])) if len(sys.argv) == 7 else None
fr = []; ts = []; n = 0; t0 = time.time()
while time.time() - t0 < secs:
    a = np.asarray(wingrab.grab(box)); n += 1
    if not fr or (a != fr[-1]).any(): fr.append(a.copy()); ts.append(time.time() - t0)
np.savez(out, f=np.stack(fr), t=np.array(ts))
print('%d frames of %dx%d (%d grabs), %.1f a second' % (len(fr), fr[0].shape[1], fr[0].shape[0], n, len(fr) / secs))
