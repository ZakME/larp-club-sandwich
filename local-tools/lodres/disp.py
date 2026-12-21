"""py -3 -I disp.py <disp32 hex> [w]  : instructions in .text whose memory operand has this displacement
   (w = only those that write to it)."""
import sys, struct
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
import capstone
from capstone import x86_const as X
import fn as F
pe = PE()
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64); md.detail = True
disp = int(sys.argv[1], 16)
only_w = len(sys.argv) > 2 and sys.argv[2] == "w"
pat = struct.pack("<I", disp)
name, va, vsize, raw, rsize, ch = pe.sec(".text")
pos = raw
seen = set()
while True:
    i = pe.m.find(pat, pos, raw + rsize)
    if i < 0: break
    pos = i + 1
    r = va + i - raw
    for back in range(2, 9):
        s = r - back
        ins = next(md.disasm(pe.read(s, 16), s), None)
        if not ins or s + ins.size < r + 4 or s + ins.size > r + 8: continue
        ok = False
        for o in ins.operands:
            if o.type == X.X86_OP_MEM and o.mem.disp == disp and o.mem.base not in (0, X.X86_REG_RIP, X.X86_REG_RSP, X.X86_REG_RBP):
                if only_w and not (o.access & capstone.CS_AC_WRITE): continue
                ok = True
        if ok and s not in seen:
            seen.add(s)
            f = F.find(s)
            print(f"{s:08x}  {ins.bytes.hex():<26} {ins.mnemonic} {ins.op_str}   [fn {f[0]:#x}]" if f else f"{s:08x}  {ins.bytes.hex():<26} {ins.mnemonic} {ins.op_str}")
            break
