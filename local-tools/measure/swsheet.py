# swsheet.py <live dir> <out.jpg> <x0 y0 x1 y1 box in the game window's own picture> <rounds> <label=switch lines ; separated>...:
# goes round the given switch.txt contents (LARP_LIVE_DIR), two grabs of the box each, a labelled sheet; switch.txt emptied after.
import sys, time, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wingrab
from PIL import Image, ImageDraw
d=sys.argv[1]; out=sys.argv[2]; bb=tuple(map(int,sys.argv[3:7])); rounds=int(sys.argv[7]); states=[a.split('=',1) for a in sys.argv[8:]]
def put(t): open(d+'/sw.tmp','w').write(t.replace(';','\n')+'\n'); os.replace(d+'/sw.tmp',d+'/switch.txt')
tiles=[]; W,H=(bb[2]-bb[0])*2,(bb[3]-bb[1])*2
for r in range(rounds):
    for label,text in states:
        put(text); time.sleep(float(os.environ.get('SETTLE','3.5')))
        for i in range(2): tiles.append((f'{label} r{r}',wingrab.grab().crop(bb).resize((W,H),Image.LANCZOS))); time.sleep(2)
put('')
cols=2*len(states); rows=(len(tiles)+cols-1)//cols; s=Image.new('RGB',(cols*W,rows*(H+16))); dr=ImageDraw.Draw(s)
for i,(l,im) in enumerate(tiles): x=(i%cols)*W; y=(i//cols)*(H+16); s.paste(im,(x,y+16)); dr.text((x+2,y+2),l,fill='white')
s.save(out,quality=90); print(s.size)
