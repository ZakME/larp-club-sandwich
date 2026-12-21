"""py -3 -I cfgrefs.py <fn rva>... : memory operands in the function whose displacement falls in the
structure's render-side (0x2b0..0x41f) or update-side (0x140..0x2af) config, grouped by config offset."""
import sys
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
import capstone
from capstone import x86_const as X
import fn as F
pe = PE()
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64); md.detail = True
for a in sys.argv[1:]:
    r = int(a, 16)
    f = F.find(r)
    print(f"=== fn {f[0]:#x}..{f[1]:#x}")
    code = pe.read(f[0], f[1]-f[0])
    for ins in md.disasm(code, f[0]):
        for o in ins.operands:
            if o.type == X.X86_OP_MEM and o.mem.base not in (0, X.X86_REG_RIP, X.X86_REG_RSP, X.X86_REG_RBP) and o.mem.index == 0:
                d = o.mem.disp
                if 0x2b0 <= d < 0x420:
                    print(f"  R cfg+{d-0x2b0:#05x}  {ins.address:08x} {ins.mnemonic} {ins.op_str}")
                elif 0x140 <= d < 0x2b0 and len(sys.argv) and "-u" in sys.argv:
                    print(f"  U cfg+{d-0x140:#05x}  {ins.address:08x} {ins.mnemonic} {ins.op_str}")
