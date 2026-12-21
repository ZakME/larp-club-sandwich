# capdiff.py <capture folder> <x0 y0 x1 y1 as fractions of the picture> [frames...]: for a run of consecutive frames
# captured with their targets (diagnostics build, LARP_CAPTURE + the file `now`), lists each target that all the frames
# have, in the order the first frame used it, with how it differs from frame to frame inside the box: the mean change,
# and the share of pixels that are in a patch (12 pixels or more together) more than 24 levels off the frames' median
# in one frame (per mille; "patches"). With the program that writes it (from the frame's ops.txt), where one names it.
import glob, os, re, sys, collections
import numpy as np
from PIL import Image
d = sys.argv[1]; fx0, fy0, fx1, fy1 = map(float, sys.argv[2:6]); want = [int(a) for a in sys.argv[6:]]
tg = collections.defaultdict(dict)
for f in glob.glob(os.path.join(d, 'frame-*-*-0x*-*x*-f*.png')):
    m = re.fullmatch(r'frame-(\d+)-(\d+)-(0x[0-9a-f]+)-(\d+)x(\d+)-f(\d+)\.png', os.path.basename(f))
    if m: tg[int(m.group(1))][(m.group(3), int(m.group(4)), int(m.group(5)), int(m.group(6)))] = (int(m.group(2)), f)
frames = want or sorted(n for n in tg if len(tg[n]) > 50)
print('frames', frames, 'targets', [len(tg[n]) for n in frames])
writers = collections.defaultdict(list)
ops = os.path.join(d, 'frame-%d-ops.txt' % frames[1])
if os.path.exists(ops):
    for line in open(ops, encoding='utf-8', errors='replace'):
        m = re.match(r'(\d+) list \S+ (?:dispatch|indirect)[^\[]*\[compute ([0-9a-f]{16})\]', line)
        if not m: continue
        for addr in re.findall(r'Uav [^"]*?of (0x[0-9a-f]+)', line):
            if (m.group(2), int(m.group(1))) not in writers[addr]: writers[addr].append((m.group(2), int(m.group(1))))
def blobs_px(mask):
    H, W = mask.shape; seen = np.zeros_like(mask); total = 0
    for y, x in zip(*np.nonzero(mask)):
        if seen[y, x]: continue
        st = [(y, x)]; seen[y, x] = True; n = 0
        while st:
            a, b = st.pop(); n += 1
            for c, e in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)):
                if 0 <= c < H and 0 <= e < W and mask[c, e] and not seen[c, e]: seen[c, e] = True; st.append((c, e))
        if n >= 12: total += n
    return total
keys = [k for k in tg[frames[0]] if all(k in tg[n] for n in frames)]
rows = []
for k in keys:
    addr, w, h, fmt = k
    if w < 256 or h < 144: continue
    box = (int(fx0 * w), int(fy0 * h), int(fx1 * w), int(fy1 * h))
    a = np.stack([np.asarray(Image.open(tg[n][k][1]).convert('RGB').crop(box), dtype=np.float32) for n in frames])
    g = a.mean(-1); med = np.median(g, axis=0)
    change = np.abs(np.diff(g, axis=0)).mean()
    patch = sum(blobs_px(np.abs(g[i] - med) > 24) for i in range(len(frames))) / g.size * 1000
    rows.append((tg[frames[1]][k][0], k, change, patch, g.mean()))
rows.sort()
for idx, k, change, patch, mean in rows:
    who = ', '.join('%s@%d' % w for w in writers.get(k[0], [])[:3]) or '-'
    flag = '  <==' if patch > 1.0 else ''
    print('%3d %s %4dx%-4d f%-3d mean %5.1f change %5.2f patches %6.2f  %s%s' % (idx, k[0], k[1], k[2], k[3], mean, change, patch, who, flag))
