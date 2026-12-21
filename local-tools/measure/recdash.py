# recdash.py <record folder> [program prefix=1069ceb5]: from a pass record (diagnostics build, LARP_RECORD, F8) of the
# glass reflection resolve, takes each frame's inputs (the hit radiance t1+9, the hit words t0+117 and t1+5, t1+2) and
# its output, finds the pixels whose radiance is off the frames' median by more than a third in one frame, and says
# whether the hit words at those pixels differ from the usual ones too (the trace gave another hit) or not (the same
# hit was shaded differently). Saves <folder>/dash-<frame>.png: the radiance (tone mapped) with the off pixels in red.
import os, re, sys, collections
import numpy as np
from PIL import Image
d = sys.argv[1]; prog = sys.argv[2] if len(sys.argv) > 2 else '1069ceb5'
packs = {}
for l in open(os.path.join(d, 'packs.txt')):
    p = l.split()
    if len(p) >= 9: packs[p[0]] = (p[1], int(p[2]), int(p[3]), int(p[4]), int(p[5]), int(p[6]), int(p[7]), int(p[8]))
def raw(name):
    f, at, n, w, h, fmt, pitch, rows = packs[name]
    with open(os.path.join(d, f), 'rb') as fh:
        fh.seek(at); b = fh.read(n)
    if b[:4] == b'PRB1': b = b[n - pitch * rows:] if False else b[len(b) - pitch * rows:]
    bpp = {26: 4, 42: 4, 17: 8, 34: 4, 41: 4, 57: 2, 10: 8}[fmt]
    a = np.frombuffer(b[-pitch * rows:], dtype=np.uint8).reshape(rows, pitch)[:, :w * bpp]
    return a.reshape(rows, w, bpp), fmt
def r11g11b10(a):
    v = a.view('<u4')[..., 0]
    def f(bits, mant):
        e = (bits >> mant) & 31; m = bits & ((1 << mant) - 1)
        return np.where(e == 0, m / (1 << mant) * 2.0 ** -14, (1 + m / (1 << mant)) * 2.0 ** (e.astype(np.float64) - 15))
    return np.stack([f(v & 0x7ff, 6), f((v >> 11) & 0x7ff, 6), f((v >> 22) & 0x3ff, 5)], -1)
execs = collections.OrderedDict(); cur = None
for l in open(os.path.join(d, 'index.txt'), errors='replace'):
    m = re.match(r'exec (\d+) frame (\d+) .* program compute:([0-9a-f]+)', l)
    if m: cur = (int(m.group(2)), m.group(3), {}) if m.group(3).startswith(prog) else None; continue
    if l.startswith('exec ') or l.startswith('frame '): cur = None; continue
    m = re.match(r'\s*copy file (\S+) role (in|out) place compute (\S+) (srv|uav)', l)
    if m and cur:
        cur[2][(m.group(2), m.group(3))] = m.group(1); execs[cur[0]] = cur[2]
frames = sorted(n for n in execs if ('in', 't1+9') in execs[n] and execs[n][('in', 't1+9')] in packs)
print('frames with the resolve recorded:', frames)
rad = {n: r11g11b10(raw(execs[n][('in', 't1+9')])[0]) for n in frames}
words = {k: {n: raw(execs[n][('in', k)])[0] for n in frames if ('in', k) in execs[n] and execs[n][('in', k)] in packs} for k in ('t0+117', 't1+5', 't1+2')}
lum = np.stack([rad[n].sum(-1) for n in frames]); med = np.median(lum, axis=0)
total = collections.Counter()
for i, n in enumerate(frames):
    off = (np.abs(lum[i] - med) > 0.33 * np.maximum(med, 1e-3)) & (med > 0.02)
    line = 'frame %d: off pixels %5.2f%%' % (n, 100 * off.mean())
    for k, per in words.items():
        if n not in per: continue
        st = np.stack([per[m] for m in frames if m in per]); same_all = (st == st[0]).all((0, 3))
        # the usual word: the one most frames have; here: equal to the previous or the next frame's
        j = [m for m in frames if m in per].index(n); others = [st[x] for x in (j - 1, j + 1) if 0 <= x < len(st)]
        differs = np.all([(st[j] != o).any(-1) for o in others], axis=0)
        line += ' | %s differs from both neighbours at %4.1f%% of the off pixels (%4.1f%% of all pixels)' % (k, 100 * differs[off].mean() if off.any() else 0, 100 * differs.mean())
    print(line)
    t = rad[n] / (1 + rad[n]); img = (np.clip(t, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)
    img[off] = (255, 0, 0)
    Image.fromarray(img).resize((img.shape[1] * 2, img.shape[0] * 2), Image.NEAREST).save(os.path.join(d, 'dash-%d.png' % n))
