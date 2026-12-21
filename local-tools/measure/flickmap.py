# flickmap.py <seconds> <out prefix>: grabs the screen for a while and saves <prefix>-shot.png (the last frame) and
# <prefix>-flick.png (each pixel's mean frame-to-frame change, x10, half size). Prints the mean change of the whole
# picture and of a 4 x 3 grid of its parts (levels per frame), to tell where it flickers.
import sys, time, numpy as np
from PIL import ImageGrab, Image
secs=float(sys.argv[1]); out=sys.argv[2]; fr=[]; t0=time.time(); last=None
while time.time()-t0<secs:
    im=ImageGrab.grab(); last=im; fr.append(np.asarray(im.convert('L').resize((im.width//2,im.height//2)),dtype=np.float32))
f=np.stack(fr); keep=[0]+[i for i in range(1,len(f)) if np.abs(f[i]-f[i-1]).max()>0]; f=f[keep]
ch=np.abs(np.diff(f,axis=0)).mean(0)
last.save(out+'-shot.png'); Image.fromarray(np.clip(ch*10,0,255).astype(np.uint8)).save(out+'-flick.png')
h,w=ch.shape; rows=[' '.join('%4.1f'%ch[r*h//3:(r+1)*h//3,c*w//4:(c+1)*w//4].mean() for c in range(4)) for r in range(3)]
print('frames %d | whole %.2f | grid (rows top to bottom, columns left to right): %s'%(len(f),ch.mean(),' / '.join(rows)))
