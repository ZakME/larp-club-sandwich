# setsheet.py <live dir> <out prefix> <x0 y0 x1 y1 box in the game window's own picture> <label=key:value[,key:value]>...:
# with the game running with LARP_LIVE_DIR (build with set.txt), applies each group of settings in turn, grabs the
# box, then puts back the values in RESTORE (env, same form). A labelled contact sheet <out>-sheet.png, full frames too.
import sys, time, os
from PIL import Image, ImageDraw
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wingrab
d=sys.argv[1]; out=sys.argv[2]; bb=tuple(map(int,sys.argv[3:7])); groups=[a.split('=',1) for a in sys.argv[7:]]
settle=float(os.environ.get('SETTLE','6')); restore=os.environ.get('RESTORE','')
n=[0]
def put(spec):
    n[0]+=1; text=''.join(f"{kv.split(':')[0]} {kv.split(':')[1]}\n" for kv in spec.split(',') if kv)+f'# {n[0]}\n'
    open(os.path.join(d,'set.tmp'),'w').write(text); os.replace(os.path.join(d,'set.tmp'),os.path.join(d,'set.txt')); time.sleep(settle)
def grab(tag):
    im=wingrab.grab(); im.crop((0,0,2048,1152)).save(f'{out}-{tag}.jpg',quality=92); return im.crop(bb)
tiles=[('base',grab('base'))]
for label,spec in groups:
    put(spec); tiles.append((label,grab(label)))
    if restore: put(restore); tiles.append(('back',grab(label+'-back')))
w,h=tiles[0][1].size; cols=min(6,len(tiles)); rows=(len(tiles)+cols-1)//cols
sheet=Image.new('RGB',(cols*w,rows*(h+16)),'black'); dr=ImageDraw.Draw(sheet)
for i,(label,im) in enumerate(tiles):
    x=(i%cols)*w; y=(i//cols)*(h+16); sheet.paste(im,(x,y+16)); dr.text((x+2,y+2),label,fill='white')
sheet.save(out+'-sheet.png'); print('sheet', out+'-sheet.png')
