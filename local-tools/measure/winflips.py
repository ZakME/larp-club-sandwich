# winflips.py <burst.npz> [out.png or -] [level=24] [pixels=40] [x0 y0 x1 y1]: finds rare flips in a long winburst.py
# recording made with the camera still: places that leave their usual colour for a moment and come back. winflick.py
# averages over time, so one bad frame a minute is lost in it. Here every frame is held against each pixel's usual
# colour (its median over the 4 seconds around the frame, so slow changes of the light do not count), and each patch of at
# least <pixels> pixels that is <level> or more away gets a line: when, how long, where, and from which colour to which.
# The picture shows the biggest ones: before, during, after. A car or a person passing shows up too, mostly as one long
# patch with a wide box.
import sys, numpy as np
from PIL import Image, ImageDraw
if len(sys.argv) < 2: sys.exit('winflips.py <burst.npz> [out.png or -] [level] [pixels] [x0 y0 x1 y1]')
z = np.load(sys.argv[1]); f = z['f']; t = z['t']; CELL = 4
png = sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] != '-' else None
level = float(sys.argv[3]) if len(sys.argv) > 3 else 24; least = int(sys.argv[4]) if len(sys.argv) > 4 else 40
if len(sys.argv) > 8: x0, y0, x1, y1 = map(int, sys.argv[5:9]); f = f[:, y0:y1, x0:x1]
h, w = f.shape[1] // CELL, f.shape[2] // CELL; f = f[:, :h * CELL, :w * CELL]
STEP = 12; reach = max(6, int(2 * len(f) / max(.1, t[-1] - t[0])))  # (a median for every 12 frames, over 2 s each way)
medians = [np.median(f[max(0, i - reach):i + reach + 1][::max(1, reach // 15)], axis=0).astype(np.int16) for i in range(STEP // 2, len(f) + STEP // 2, STEP)]
def usual(i): return medians[i // STEP]
def away(i): return np.abs(f[i].astype(np.int16) - usual(i)).max(axis=2) >= level
def patches(off):
    # cells of 4x4 pixels with some of them off, joined to the cells they touch: (pixels, box)
    n = off.reshape(h, CELL, w, CELL).sum(axis=(1, 3)); todo = set(zip(*np.nonzero(n >= 3))); out = []
    while todo:
        c = todo.pop(); heap = [c]; got = [c]
        while heap:
            y, x = heap.pop()
            for q in [(y + a, x + b) for a in (-1, 0, 1) for b in (-1, 0, 1)]:
                if q in todo: todo.remove(q); heap.append(q); got.append(q)
        ys, xs = zip(*got); size = int(sum(n[g] for g in got))
        if size >= least: out.append((size, [min(xs) * CELL, min(ys) * CELL, (max(xs) + 1) * CELL, (max(ys) + 1) * CELL]))
    return out
events = []; live = []  # [first frame, last, box, most pixels, the frame with the most]
for i in range(len(f)):
    now = []
    for size, box in patches(away(i)):
        for e in live:  # still the same patch if the boxes overlap
            b = e[2]
            if box[0] < b[2] and b[0] < box[2] and box[1] < b[3] and b[1] < box[3]:
                e[1] = i; e[2] = [min(b[0], box[0]), min(b[1], box[1]), max(b[2], box[2]), max(b[3], box[3])]
                if size > e[3]: e[3] = size; e[4] = i
                break
        else: e = [i, i, box, size, i]; events.append(e)
        if e not in now: now.append(e)
    live = now
print('%d frames in %.1f s, %d patches' % (len(f), t[-1] - t[0], len(events)))
for a, b, box, size, top in events[:400]:
    x0, y0, x1, y1 = box; off = away(top)[y0:y1, x0:x1]; end = t[b + 1] if b + 1 < len(t) else t[b]
    print('%7.2f s  frame %5d  %4d frames %6.0f ms  box %3d %3d %3d %3d  %5d px  %3d %3d %3d -> %3d %3d %3d' % (t[a], a, b - a + 1,
          (end - t[a]) * 1000, *box, size, *usual(top)[y0:y1, x0:x1][off].mean(axis=0), *f[top, y0:y1, x0:x1][off].mean(axis=0)))
if png and events:
    rows = []; zoom = max(1, min(4, 900 // f.shape[2]))
    for a, b, box, size, top in sorted(events, key=lambda e: -e[3])[:12]:
        three = [f[max(0, a - 1)], f[top], f[min(len(f) - 1, b + 1)]]
        img = Image.fromarray(np.concatenate([np.pad(x.repeat(zoom, 0).repeat(zoom, 1), ((0, 6), (0, 6), (0, 0)), constant_values=255) for x in three], axis=1))
        ImageDraw.Draw(img).text((4, 4), '%.2f s, frame %d: before, during, after' % (t[a], top), fill=(255, 255, 0)); rows.append(np.asarray(img))
    Image.fromarray(np.concatenate(rows, axis=0)).save(png)
