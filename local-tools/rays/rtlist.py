# rtlist.py <listing or - for the pipe> <out folder>: takes the ray tracing shaders out of the full shader listing (64 of
# 26,503), one file each, for firstlane.py. The listing comes from your own copy of the game, in Git Bash:
#   bin/larp.exe shader-info --disasm "<game folder>/shaders.rpf" 2>/dev/null | py -3 local-tools/rays/rtlist.py - <out folder>
# (through the pipe, because as a file it is over 4 GB). Takes about two minutes.
import os, re, sys
if len(sys.argv) != 3: sys.exit('rtlist.py <listing or -> <out folder>')
src = sys.stdin.buffer if sys.argv[1] == '-' else open(sys.argv[1], 'rb', buffering=1 << 24)
out = sys.argv[2]; os.makedirs(out, exist_ok=True)
# A shader starts at a line that is not indented: <package>@0x<place> <file>:<name>_<hash>: ...
START = re.compile(rb'\S.*@0x[0-9a-f]+ ([^ ]+): ')
head = None; buf = []; walks = False; seen = {}; total = 0
def flush():
    if not (head and walks): return
    name = re.sub(r'[^A-Za-z0-9_.-]', '_', START.match(head).group(1).decode().replace(':', '.'))
    seen[name] = n = seen.get(name, 0) + 1
    with open(os.path.join(out, name + ('~%d' % n if n > 1 else '') + '.dis'), 'wb') as f: f.writelines([head] + buf)
for l in src:
    if l[:1] not in b' \t\r\n' and START.match(l): flush(); head = l; buf = []; walks = False; total += 1; continue
    buf.append(l)
    walks = walks or b'image_bvh' in l
flush(); print('%d shaders, %d of them trace rays' % (total, sum(seen.values())))
