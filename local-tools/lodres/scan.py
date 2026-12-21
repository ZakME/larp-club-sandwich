import sys, struct
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
import numpy as np
pe = PE()
# search data sections for i32 sequence 64,64,16,256 at +0x68,+0x6c,+0x70,+0x74 and 32,32,8,128
for pat in ([64,64,16,256],[32,32,8,128]):
    b = struct.pack("<4i", *pat)
    for name, va, vsize, raw, rsize, ch in pe.secs:
        if name not in (".rdata", ".data"): continue
        start = raw
        while True:
            i = pe.m.find(b, start, raw+rsize)
            if i < 0: break
            print(pat, name, hex(pe.rva(i)))
            start = i+1
# also as immediates in code: mov dword [reg+0x68], 0x40
