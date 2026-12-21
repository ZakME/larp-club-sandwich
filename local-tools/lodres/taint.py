"""py -3 -I taint.py : for every caller of the config getters, list config offsets read through the
returned pointer (linear best-effort tracking of rax and its register/stack copies)."""
import sys, struct
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
import numpy as np
import capstone
from capstone import x86_const as X
import fn as F
pe = PE()
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64); md.detail = True
GETTERS = [0x4db8000, 0x7b5750, 0x4f2b4a0, 0x3282510, 0x32857f0]
name, va, vsize, raw, rsize, ch = pe.sec(".text")
buf = np.frombuffer(pe.m, dtype=np.uint8, count=rsize, offset=raw)
n = rsize - 5
d = (buf[1:n+1].astype(np.uint32) | (buf[2:n+2].astype(np.uint32) << 8) | (buf[3:n+3].astype(np.uint32) << 16) | (buf[4:n+4].astype(np.uint32) << 24))
pos = np.arange(n, dtype=np.uint32) + np.uint32(va)
sites = []
for g in GETTERS:
    ok = (d == (np.uint32(g) - pos - np.uint32(5))) & (buf[0:n] == 0xE8)
    sites += [(int(va + i), g) for i in np.nonzero(ok)[0]]
sites.sort()
def canon(r):
    return {"eax":"rax","ecx":"rcx","edx":"rdx","ebx":"rbx","esi":"rsi","edi":"rdi","ebp":"rbp","r8d":"r8","r9d":"r9","r10d":"r10","r11d":"r11","r12d":"r12","r13d":"r13","r14d":"r14","r15d":"r15"}.get(r, r)
VOL = {"rax","rcx","rdx","r8","r9","r10","r11"}
for site, g in sites:
    f = F.find(site)
    if not f: continue
    code = pe.read(site + 5, f[1] - site - 5)
    tainted = {"rax"}
    slots = set()
    out = []
    for ins in md.disasm(code, site + 5):
        m = ins.mnemonic; ops = ins.operands
        # reads through tainted regs
        for o in ops:
            if o.type == X.X86_OP_MEM and o.mem.base and canon(ins.reg_name(o.mem.base)) in tainted and o.mem.index == 0 and m != "lea":
                out.append((o.mem.disp, ins.address, m, ins.op_str))
        if m == "call":
            tainted -= VOL
            if ops and ops[0].type == X.X86_OP_IMM and ops[0].imm in GETTERS:
                tainted.add("rax")
        elif m == "ret":
            break
        elif len(ops) == 2 and ops[0].type == X.X86_OP_REG:
            dst = canon(ins.reg_name(ops[0].reg))
            if m == "mov" and ops[1].type == X.X86_OP_REG and canon(ins.reg_name(ops[1].reg)) in tainted and ops[1].size == 8:
                tainted.add(dst)
            elif m == "mov" and ops[1].type == X.X86_OP_MEM and ops[1].mem.base == X.X86_REG_RSP and ops[1].mem.disp in slots and ops[1].size == 8:
                tainted.add(dst)
            elif dst in tainted and m not in ("cmp", "test", "vucomiss", "vcomiss", "bt"):
                tainted.discard(dst)
        elif len(ops) == 2 and ops[0].type == X.X86_OP_MEM and ops[0].mem.base == X.X86_REG_RSP and m == "mov":
            if ops[1].type == X.X86_OP_REG and canon(ins.reg_name(ops[1].reg)) in tainted:
                slots.add(ops[0].mem.disp)
            else:
                slots.discard(ops[0].mem.disp)
        if ins.address - site > 0x1800:
            break
    if out:
        print(f"== call at {site:#x} (getter {g:#x}) in fn {f[0]:#x}")
        for disp, a, m, s in out:
            print(f"   cfg+{disp:#05x}  {a:08x} {m} {s}")
