"""py -3 -I fn.py <rva>...  : the .pdata function (begin,end) holding each rva"""
import sys, struct, bisect
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
pe = PE()
name, va, vsize, raw, rsize, ch = pe.sec(".pdata")
n = vsize // 12
d = pe.m[raw:raw + n*12]
begins = [struct.unpack_from("<I", d, i*12)[0] for i in range(n)]
ends = [struct.unpack_from("<I", d, i*12+4)[0] for i in range(n)]
def find(r):
    i = bisect.bisect_right(begins, r) - 1
    if i >= 0 and begins[i] <= r < ends[i]:
        return begins[i], ends[i]
    return None
if __name__ == "__main__":
    for a in sys.argv[1:]:
        r = int(a, 16)
        f = find(r)
        print(f"{r:#x}: " + (f"{f[0]:#x}..{f[1]:#x} ({f[1]-f[0]:#x} bytes)" if f else "none"))
