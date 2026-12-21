"""Cross-check LOD_RANGE_SITES in rtultra.rs against the executable: instruction bytes, the table each
loads, that the table is stored once to the expected settings offset, and who else references it."""
import re, struct, sys
sys.path.insert(0, r"D:\larp-sw\local-tools\lodres")
from pe import PE
import capstone
from capstone import x86_const as X
pe = PE()
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64); md.detail = True
src = open(r"D:\larp-sw\source\crates\larp-hle\src\rtultra.rs", encoding="utf-8").read()
rows = re.findall(r"lod_site\((0x[0-9A-Fa-f_]+), \[([^\]]+)\], \[([^\]]+)\], (\d)\)", src)
assert len(rows) == 15, len(rows)
want_off = {3: 0x90, 2: 0xb0, 4: 0xc0}
ok = True
for rva, code, stock, lanes in rows:
    rva = int(rva.replace("_", ""), 16)
    code = bytes(int(x, 16) for x in code.split(","))
    stock = [float(x) for x in stock.split(",")]
    lanes = int(lanes)
    got = pe.read(rva, 8)
    ins = next(md.disasm(got, rva))
    disp = struct.unpack("<i", code[4:])[0]
    t = rva + 8 + disp
    vec = list(struct.unpack("<4f", pe.read(t, 16)))
    # follow until the loaded register is stored through rdi or overwritten
    reg = ins.reg_name(ins.operands[0].reg)
    stores = []
    pc = rva + 8
    for _ in range(40):
        i2 = next(md.disasm(pe.read(pc, 16), pc))
        ops = i2.operands
        if len(ops) == 2 and ops[1].type == X.X86_OP_REG and i2.reg_name(ops[1].reg) == reg and ops[0].type == X.X86_OP_MEM:
            stores.append((i2.reg_name(ops[0].mem.base), ops[0].mem.disp, i2.mnemonic, pc))
        elif len(ops) >= 1 and ops[0].type == X.X86_OP_REG and i2.reg_name(ops[0].reg) == reg:
            break
        if i2.mnemonic in ("jmp", "ret", "call"):
            break
        pc += i2.size
    good = (got == code and ins.size == 8 and ins.mnemonic == "vmovaps" and "rip" in ins.op_str and vec == stock
            and len(stores) == 1 and stores[0][0] == "rdi" and stores[0][1] == want_off[lanes] and stores[0][2] == "vmovaps"
            and t % 16 == 0)
    ok &= good
    print(f"{'OK ' if good else 'BAD'} {rva:#x} {got.hex(' ')} {ins.mnemonic} {ins.op_str} -> {t:#x} {vec} stored {[(b, hex(d), m, hex(a)) for b, d, m, a in stores]} lanes {lanes}")
print("ALL OK" if ok else "MISMATCH")
