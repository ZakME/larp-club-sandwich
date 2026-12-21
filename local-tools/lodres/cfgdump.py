"""Follow straight-line code that fills a config block through one base register and print
what it stores at each offset. Constants loaded from the image are read from the file.

py -3 -I cfgdump.py <start rva> <base reg> [stop rva ...]
Calls are skipped (rax unknown afterwards); unconditional jmps are followed; conditional
jumps are NOT followed (printed).
"""
import struct
import sys

sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
import capstone
from capstone import x86_const as X
from pe import PE

pe = PE()
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
md.detail = True

GP64 = {}
for names in (("rax", "eax", "ax", "al"), ("rcx", "ecx", "cx", "cl"), ("rdx", "edx", "dx", "dl"),
              ("rbx", "ebx", "bx", "bl"), ("rsi", "esi", "si", "sil"), ("rdi", "edi", "di", "dil"),
              ("r8", "r8d", "r8w", "r8b"), ("r9", "r9d", "r9w", "r9b"), ("r10", "r10d", "r10w", "r10b"),
              ("r11", "r11d", "r11w", "r11b")):
    for n, size in zip(names, (8, 4, 2, 1)):
        GP64[n] = (names[0], size)


def fmt(b):
    out = []
    if b is None:
        return "?"
    if len(b) % 4 == 0 and len(b) >= 4:
        fs = struct.unpack("<%df" % (len(b) // 4), b)
        is_ = struct.unpack("<%di" % (len(b) // 4), b)
        parts = []
        for f, i, k in zip(fs, is_, range(len(fs))):
            raw = b[k * 4:k * 4 + 4]
            if i == 0:
                parts.append("0")
            elif abs(i) < 0x10000:
                parts.append(f"int {i}")
            elif 1e-6 < abs(f) < 1e9:
                parts.append(f"{f:g}f")
            else:
                parts.append("0x" + raw[::-1].hex())
        return "[" + ", ".join(parts) + "]"
    return b.hex(" ")


def run(start, base, stops=()):
    regs = {}  # name -> bytes or None
    vec = {}
    stores = {}
    pc = start
    steps = 0
    while steps < 400:
        steps += 1
        if pc in stops:
            print(f"  (stopped at {pc:#x})")
            break
        code = pe.read(pc, 16)
        ins = next(md.disasm(code, pc))
        m = ins.mnemonic
        ops = ins.operands
        nxt = pc + ins.size

        def memaddr(o):
            if o.mem.base == X.X86_REG_RIP:
                return ("rip", nxt + o.mem.disp)
            if o.mem.base and ins.reg_name(o.mem.base) == base and o.mem.index == 0:
                return ("base", o.mem.disp)
            return ("other", None)

        def getval(o, size):
            if o.type == X.X86_OP_IMM:
                return (o.imm & ((1 << (size * 8)) - 1)).to_bytes(size, "little")
            if o.type == X.X86_OP_REG:
                n = ins.reg_name(o.reg)
                if n in GP64:
                    full, sz = GP64[n]
                    v = regs.get(full)
                    return None if v is None else v[:sz]
                if n.startswith(("xmm", "ymm")):
                    v = vec.get(n[1:])
                    return None if v is None else v[:size]
            if o.type == X.X86_OP_MEM:
                kind, a = memaddr(o)
                if kind == "rip":
                    return pe.read(a, size)
            return None

        def store(off, val, size, note=""):
            stores[off] = (size, val, pc, note)

        if m == "ret":
            print(f"  (ret at {pc:#x})")
            break
        if m == "jmp":
            if ops[0].type == X.X86_OP_IMM:
                pc = ops[0].imm
                continue
            print(f"  (indirect jmp at {pc:#x})")
            break
        if m.startswith("j"):
            print(f"  (conditional {m} {ins.op_str} at {pc:#x}: not taken here)")
            pc = nxt
            continue
        if m == "call":
            print(f"  (call {ins.op_str} at {pc:#x}; rax, xmm0 unknown after)")
            regs["rax"] = None
            vec["mm0"] = None
            pc = nxt
            continue
        handled = False
        if m in ("mov", "movabs") and len(ops) == 2:
            d, s = ops
            if d.type == X.X86_OP_REG:
                n = ins.reg_name(d.reg)
                if n in GP64:
                    full, sz = GP64[n]
                    v = getval(s, sz)
                    if v is None:
                        regs[full] = None
                    elif sz >= 4:
                        regs[full] = v.ljust(8, b"\0")
                    else:
                        old = regs.get(full)
                        regs[full] = None if old is None else v + old[sz:]
                        if old is None:
                            # keep the low part known
                            regs[full] = v + b"\0" * (8 - sz)
                            regs[full + "_partial"] = True
                    handled = True
            elif d.type == X.X86_OP_MEM:
                kind, a = memaddr(d)
                if kind == "base":
                    store(a, getval(s, d.size), d.size)
                    handled = True
                elif kind == "rip":
                    print(f"  global {a:#x} <- {fmt(getval(s, d.size)) if d.size >= 4 else getval(s, d.size)} (at {pc:#x})")
                    handled = True
        elif m == "xor" and ops[0].type == X.X86_OP_REG and ops[1].type == X.X86_OP_REG and ops[0].reg == ops[1].reg:
            n = ins.reg_name(ops[0].reg)
            if n in GP64:
                regs[GP64[n][0]] = b"\0" * 8
                handled = True
        elif m in ("vxorps", "vpxor") and ops[1].reg == ops[2].reg:
            vec[ins.reg_name(ops[0].reg)[1:]] = b"\0" * 32
            handled = True
        elif m == "vbroadcastss":
            d, s = ops
            v = getval(s, 4)
            vec[ins.reg_name(d.reg)[1:]] = None if v is None else v * 8
            handled = True
        elif m in ("vmovaps", "vmovups", "vmovdqa", "vmovdqu", "vmovsd", "vmovss", "vmovlps", "vmovq", "vmovd") and len(ops) == 2:
            d, s = ops
            width = {"vmovsd": 8, "vmovss": 4, "vmovlps": 8, "vmovq": 8, "vmovd": 4}.get(m)
            if d.type == X.X86_OP_REG:
                n = ins.reg_name(d.reg)
                w = width or (32 if n.startswith("ymm") else 16)
                v = getval(s, w)
                vec[n[1:]] = None if v is None else v.ljust(32, b"\0")
                handled = True
            elif d.type == X.X86_OP_MEM:
                kind, a = memaddr(d)
                n = ins.reg_name(s.reg)
                w = width or (32 if n.startswith("ymm") else 16)
                if kind == "base":
                    store(a, getval(s, w), w)
                    handled = True
                elif kind == "rip":
                    print(f"  global {a:#x} <- {fmt(getval(s, w))} (at {pc:#x})")
                    handled = True
        elif m == "vinsertps":
            vec[ins.reg_name(ops[0].reg)[1:]] = None
            print(f"  ({m} {ins.op_str} at {pc:#x}: result unknown)")
            handled = True
        elif m in ("vzeroupper", "nop", "push", "pop", "sub", "add", "test", "cmp", "lea"):
            if m == "lea":
                n = ins.reg_name(ops[0].reg)
                if n in GP64:
                    regs[GP64[n][0]] = None
            handled = True
        if not handled:
            print(f"  (unhandled {pc:#x}: {m} {ins.op_str})")
            for o in ops[:1]:
                if o.type == X.X86_OP_REG:
                    n = ins.reg_name(o.reg)
                    if n in GP64:
                        regs[GP64[n][0]] = None
                    elif n[1:] in vec:
                        vec[n[1:]] = None
        pc = nxt
    # flatten to byte map, later stores win (already in order)
    for off in sorted(stores):
        size, val, at, note = stores[off]
        if val is None:
            txt = "?"
        elif size in (1, 2):
            txt = "bytes " + val.hex(" ")
        else:
            txt = fmt(val)
        print(f"  +{off:#05x} ({size:2d})  {txt:<60}  at {at:#x}")
    return stores


if __name__ == "__main__":
    a = sys.argv[1:]
    run(int(a[0], 16), a[1], tuple(int(x, 16) for x in a[2:]))
