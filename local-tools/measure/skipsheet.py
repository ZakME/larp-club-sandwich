# skipsheet.py <live dir> <out prefix> <x0 y0 x1 y1 box in the game window's own picture (wingrab)> <label=hash[,hash]>...: with the game running with
# LARP_LIVE_DIR, skips each group in turn (skip.txt), grabs the box after it settles, and writes a labelled contact
# sheet <out>-sheet.png plus the mean abs difference of each crop from the unskipped one before it. Clears the list after.
import sys, time, os, numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wingrab
d=sys.argv[1]; out=sys.argv[2]; bb=tuple(map(int,sys.argv[3:7])); groups=[a.split('=',1) for a in sys.argv[7:]]
settle=float(os.environ.get('SETTLE','2.5'))
def setskip(text):
    open(os.path.join(d,'skip.tmp'),'w').write(text+'\n'); os.replace(os.path.join(d,'skip.tmp'),os.path.join(d,'skip.txt')); time.sleep(settle)
full={}
def grab(tag=None):
    im=wingrab.grab()
    if tag: im.crop((0,0,2048,1152)).save(f'{out}-{tag}.jpg',quality=90)
    return im.crop(bb)
tiles=[]; setskip(''); base=grab(); tiles.append(('base',base))
for label,hs in groups:
    setskip(hs.replace(',','\n')); im=grab(label); setskip(''); ref=grab()
    diff=np.abs(np.asarray(im,dtype=np.float32)-np.asarray(ref,dtype=np.float32)).mean()
    noise=np.abs(np.asarray(base,dtype=np.float32)-np.asarray(ref,dtype=np.float32)).mean()
    print(f'{label}\t{hs}\tdiff {diff:.2f}\t(rest {noise:.2f})', flush=True); tiles.append((label,im)); base=ref
w,h=tiles[0][1].size; cols=min(6,len(tiles)); rows=(len(tiles)+cols-1)//cols
sheet=Image.new('RGB',(cols*w,rows*(h+16)),'black'); dr=ImageDraw.Draw(sheet)
for i,(label,im) in enumerate(tiles):
    x=(i%cols)*w; y=(i//cols)*(h+16); sheet.paste(im,(x,y+16)); dr.text((x+2,y+2),label[:w//6],fill='white')
sheet.save(out+'-sheet.png'); print('sheet', out+'-sheet.png')
