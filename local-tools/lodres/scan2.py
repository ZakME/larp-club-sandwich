import sys, struct, re
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
pe = PE()
name, va, vsize, raw, rsize, ch = pe.sec(".text")
data = pe.m[raw:raw+rsize]
# mov dword [reg+0x74], 0x100  : c7 4x 74 00 01 00 00 ; or with rsp SIB c7 44 24 74 ...
for m in re.finditer(rb"\xc7[\x40-\x47]\x74\x00\x01\x00\x00", data):
    print("mov [r+0x74],0x100 at", hex(va+m.start()))
for m in re.finditer(rb"\xc7[\x40-\x47]\x74\x80\x00\x00\x00", data):
    print("mov [r+0x74],0x80 at", hex(va+m.start()))
