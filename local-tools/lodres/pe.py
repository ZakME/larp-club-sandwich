"""Read-only helpers over the game executable: RVA <-> file offset, disassembly, scans.

Usage: py -3 -I pe.py <cmd> ...
  sections
  dis <rva> [bytes]            linear disassembly
  func <rva> [maxbytes]        disassembly until a ret followed by padding (rough)
  hex <rva> [n]
  f32 <rva> [n]   i32 <rva> [n]   u8 <rva> [n]
  refs <rva> [...]             RIP-relative references to these RVAs in .text
  calls <rva>                  call/jmp rel32 sites that target this RVA
  disp <hex disp32> [mnemonic filter]   instructions in .text with this displacement (slow)
"""
import mmap
import struct
import sys

EXE = r"D:\Downloads\xsxdmphome\game_scarlett_master.exe"


class PE:
    def __init__(self, path=EXE):
        self.f = open(path, "rb")
        self.m = mmap.mmap(self.f.fileno(), 0, access=mmap.ACCESS_READ)
        m = self.m
        e = struct.unpack_from("<I", m, 0x3C)[0]
        assert m[e:e + 4] == b"PE\0\0"
        nsec = struct.unpack_from("<H", m, e + 6)[0]
        opt = struct.unpack_from("<H", m, e + 20)[0]
        self.image_base = struct.unpack_from("<Q", m, e + 24 + 24)[0]
        s = e + 24 + opt
        self.secs = []
        for i in range(nsec):
            name = m[s:s + 8].rstrip(b"\0").decode("latin1")
            vsize, va, rsize, raw = struct.unpack_from("<IIII", m, s + 8)
            ch = struct.unpack_from("<I", m, s + 36)[0]
            self.secs.append((name, va, vsize, raw, rsize, ch))
            s += 40

    def off(self, rva):
        for name, va, vsize, raw, rsize, ch in self.secs:
            if va <= rva < va + max(vsize, rsize):
                if rva - va >= rsize:
                    return None
                return raw + rva - va
        return None

    def rva(self, off):
        for name, va, vsize, raw, rsize, ch in self.secs:
            if raw <= off < raw + rsize:
                return va + off - raw
        return None

    def read(self, rva, n):
        o = self.off(rva)
        if o is None:
            return None
        return self.m[o:o + n]

    def sec(self, name):
        for s in self.secs:
            if s[0] == name:
                return s
        return None

    def exec_secs(self):
        return [s for s in self.secs if s[5] & 0x20000000]


def dis(pe, rva, n, stop_at_ret=False):
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = False
    data = pe.read(rva, n)
    out = []
    for ins in md.disasm(data, rva):
        out.append(ins)
        if stop_at_ret and ins.mnemonic in ("ret", "int3"):
            nxt = ins.address + ins.size - rva
            if data[nxt:nxt + 1] in (b"\xcc", b"") or ins.mnemonic == "int3":
                break
    return out


def show(inss):
    for i in inss:
        print(f"{i.address:08x}  {i.bytes.hex():<24} {i.mnemonic} {i.op_str}")


def refs(pe, targets):
    """RIP-relative disp32 references: scan every byte position in exec sections for a
    disp32 that, taken with an instruction end 0..5 bytes after it, lands on a target."""
    import numpy as np
    hits = {t: [] for t in targets}
    for name, va, vsize, raw, rsize, ch in pe.exec_secs():
        buf = np.frombuffer(pe.m, dtype=np.uint8, count=rsize, offset=raw)
        n = rsize - 4
        d = (buf[0:n].astype(np.uint32) | (buf[1:n + 1].astype(np.uint32) << 8)
             | (buf[2:n + 2].astype(np.uint32) << 16) | (buf[3:n + 3].astype(np.uint32) << 24))
        pos = np.arange(n, dtype=np.uint32) + np.uint32(va)
        for t in targets:
            for tail in range(0, 6):
                want = (np.uint32(t) - pos - np.uint32(4 + tail))
                idx = np.nonzero(d == want)[0]
                for i in idx:
                    hits[t].append((int(va + i), tail))
    return hits


def main():
    pe = PE()
    a = sys.argv[1:]
    cmd = a[0]
    if cmd == "sections":
        print(f"image base {pe.image_base:#x}")
        for s in pe.secs:
            print(f"{s[0]:<10} va {s[1]:#010x} vsize {s[2]:#010x} raw {s[3]:#010x} rsize {s[4]:#010x} ch {s[5]:#x}")
    elif cmd == "dis":
        show(dis(pe, int(a[1], 16), int(a[2], 0) if len(a) > 2 else 0x100))
    elif cmd == "func":
        show(dis(pe, int(a[1], 16), int(a[2], 0) if len(a) > 2 else 0x2000, True))
    elif cmd == "hex":
        r = int(a[1], 16)
        n = int(a[2], 0) if len(a) > 2 else 64
        d = pe.read(r, n)
        for i in range(0, n, 16):
            print(f"{r + i:08x}  {d[i:i + 16].hex(' ')}")
    elif cmd in ("f32", "i32", "u8", "u64"):
        r = int(a[1], 16)
        n = int(a[2], 0) if len(a) > 2 else 16
        fmt, sz = {"f32": ("<f", 4), "i32": ("<i", 4), "u8": ("<B", 1), "u64": ("<Q", 8)}[cmd]
        d = pe.read(r, n * sz)
        if d is None:
            print("not in file (uninitialized data)")
            return
        for i in range(n):
            v = struct.unpack_from(fmt, d, i * sz)[0]
            raw = d[i * sz:i * sz + sz].hex()
            print(f"{r + i * sz:08x} (+{i * sz:#05x})  {raw}  {v}")
    elif cmd == "refs":
        ts = [int(x, 16) for x in a[1:]]
        h = refs(pe, ts)
        import capstone
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        for t in ts:
            print(f"== refs to {t:#x}")
            seen = set()
            for dpos, tail in sorted(h[t]):
                # find an instruction start in the 1..9 bytes before the disp that decodes
                # to end exactly at dpos+4+tail and mentions rip
                for back in range(1, 10):
                    start = dpos - back
                    data = pe.read(start, back + 4 + tail)
                    ins = next(md.disasm(data, start), None)
                    if ins and ins.size == back + 4 + tail and "rip" in ins.op_str:
                        if start not in seen:
                            seen.add(start)
                            print(f"  {start:08x}  {ins.bytes.hex():<24} {ins.mnemonic} {ins.op_str}")
                        break
    elif cmd == "calls":
        import numpy as np
        t = int(a[1], 16)
        for name, va, vsize, raw, rsize, ch in pe.exec_secs():
            buf = np.frombuffer(pe.m, dtype=np.uint8, count=rsize, offset=raw)
            n = rsize - 5
            d = (buf[1:n + 1].astype(np.uint32) | (buf[2:n + 2].astype(np.uint32) << 8)
                 | (buf[3:n + 3].astype(np.uint32) << 16) | (buf[4:n + 4].astype(np.uint32) << 24))
            pos = np.arange(n, dtype=np.uint32) + np.uint32(va)
            ok = (d == (np.uint32(t) - pos - np.uint32(5))) & ((buf[0:n] == 0xE8) | (buf[0:n] == 0xE9))
            for i in np.nonzero(ok)[0]:
                print(f"  {va + int(i):08x}  {'call' if buf[i] == 0xE8 else 'jmp'}")


if __name__ == "__main__":
    main()
