"""py -3 -I refrange.py <lo> <hi> : RIP-relative references (instruction-decoded) into [lo,hi)"""
import sys
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
import numpy as np, capstone
import fn as F
pe = PE(); md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
lo, hi = int(sys.argv[1],16), int(sys.argv[2],16)
name, va, vsize, raw, rsize, ch = pe.sec(".text")
buf = np.frombuffer(pe.m, dtype=np.uint8, count=rsize, offset=raw)
n = rsize - 4
d = (buf[0:n].astype(np.int64) | (buf[1:n+1].astype(np.int64) << 8) | (buf[2:n+2].astype(np.int64) << 16) | (buf[3:n+3].astype(np.int64) << 24))
d = np.where(d >= 2**31, d - 2**32, d)
pos = np.arange(n, dtype=np.int64) + va
seen = {}
for tail in range(0, 6):
    t = pos + 4 + tail + d
    idx = np.nonzero((t >= lo) & (t < hi))[0]
    for i in idx:
        dpos = int(va + i)
        for back in range(1, 10):
            s = dpos - back
            ins = next(md.disasm(pe.read(s, back + 4 + tail), s), None)
            if ins and ins.size == back + 4 + tail and "rip" in ins.op_str:
                # prefer longest valid decode (with prefixes)
                if dpos not in seen or s < seen[dpos][0]:
                    seen[dpos] = (s, ins.bytes.hex(), ins.mnemonic, ins.op_str, int(t[i]))
for dpos in sorted(seen):
    s, b, m, o, t = seen[dpos]
    f = F.find(s)
    print(f"{s:08x}  -> {t:#x}  {b:<24} {m} {o}" + (f"   [fn {f[0]:#x}]" if f else ""))
