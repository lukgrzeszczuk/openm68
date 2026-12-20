"""Small Cortex-M4 firmware explorer (load address 0x1000, or FW_BASE).

usage: fw.py image.bin dis START [END]   disassemble (END defaults to +0x200)
       fw.py image.bin refs VALUE...     literal-pool / movw+movt references
       fw.py image.bin calls ADDR...     direct callers (bl / b.w)
       fw.py image.bin switches [MIN]    functions comparing one register with
                                         many constants, plus tbb/tbh tables
       fw.py image.bin hex START LEN     hex dump
"""
import collections
import os
import struct
import sys

import capstone

BASE = int(os.environ.get('FW_BASE', '0x1000'), 0)
data = open(sys.argv[1], "rb").read()
md = capstone.Cs(
    capstone.CS_ARCH_ARM, capstone.CS_MODE_THUMB | capstone.CS_MODE_MCLASS
)
md.skipdata = True


def u32(va):
    off = va - BASE
    return struct.unpack_from("<I", data, off)[0] if 0 <= off <= len(data) - 4 else None


def code(start, end):
    return md.disasm(data[start - BASE : end - BASE], start)


def note(ins):
    """Resolve pc-relative loads to their literal (and string, if any)."""
    if not ins.mnemonic.startswith("ldr") or "[pc" not in ins.op_str:
        return None
    tail = ins.op_str.split("[pc")[1].strip(" ,]")
    off = int(tail.lstrip("#"), 0) if tail else 0
    return u32(((ins.address + 4) & ~3) + off)


def show(ins):
    lit = note(ins)
    extra = ""
    if lit is not None:
        extra = f"  ; ={lit:#x}"
        off = lit - BASE
        if 0x200 <= off < len(data):
            s = data[off : off + 48].split(b"\0")[0]
            if len(s) > 4 and s.isascii() and s.decode().isprintable():
                extra += f" {s.decode()!r}"
    print(f"{ins.address:06x} {ins.mnemonic} {ins.op_str}{extra}")


def table(ins):
    """Decode tbb/tbh jump tables; the size comes from the first target."""
    wide = ins.mnemonic.startswith("tbh")
    pos = ins.address + 4
    base, out, limit = pos, [], None
    while limit is None or pos < limit:
        off = pos - BASE
        if off + 2 > len(data):
            break
        v = struct.unpack_from("<H", data, off)[0] if wide else data[off]
        t = base + 2 * v
        out.append(t)
        limit = t if limit is None else min(limit, t)
        pos += 2 if wide else 1
    return out, pos


def dis(start, end):
    pc = start
    while pc < end:
        jumped = False
        for ins in code(pc, end):
            show(ins)
            if ins.mnemonic.startswith(("tbb", "tbh")):
                t, pos = table(ins)
                for i, a in enumerate(t):
                    print(f"         case {i:#04x} -> {a:06x}")
                pc, jumped = (pos + 1) & ~1, True
                break
            if ins.mnemonic == 'ldr.w' and ins.op_str.startswith('pc, [r2, r3, lsl #2'):
                pos = (ins.address + 4 + 3) & ~3
                first, i = None, 0
                while first is None or pos < first:
                    a = u32(pos)
                    if a is None or not a & 1:
                        break
                    first = min(first or a & ~1, a & ~1)
                    print(f'         case +{i:#04x} -> {a & ~1:06x}')
                    pos, i = pos + 4, i + 1
                pc, jumped = pos, True
                break
        if not jumped:
            return


cmd, rest = sys.argv[2], [int(x, 0) for x in sys.argv[3:]]
end_va = BASE + len(data)

if cmd == "dis":
    dis(rest[0], rest[1] if len(rest) > 1 else rest[0] + 0x200)
elif cmd == "hex":
    for a in range(rest[0], rest[0] + rest[1], 16):
        print(f"{a:06x}", data[a - BASE : a - BASE + 16].hex(" "))
elif cmd == "refs":
    for v in rest:
        for off in range(0, len(data) - 3, 2):
            if struct.unpack_from("<I", data, off)[0] in (v, v | 1):
                print(f"{v:#x} literal at {off+BASE:06x}")
elif cmd == "calls":
    want = set(rest)
    for start in (BASE + 0x200, BASE + 0x202):
        for ins in code(start, end_va):
            if ins.mnemonic in ("bl", "b.w", "b") and ins.op_str.startswith("#"):
                if int(ins.op_str[1:], 0) in want:
                    print(f"{ins.address:06x} {ins.mnemonic} {ins.op_str}")
        break
elif cmd == "switches":
    least = rest[0] if rest else 8
    func, seen = BASE + 0x200, collections.defaultdict(lambda: collections.defaultdict(list))
    for ins in code(BASE + 0x200, end_va):
        if ins.mnemonic.startswith("push") and "lr" in ins.op_str:
            func = ins.address
        elif ins.mnemonic.startswith("cmp") and ", #" in ins.op_str and ins.op_str.count(",") == 1:
            reg, imm = ins.op_str.split(", ", 1)
            seen[func][reg].append(int(imm.lstrip("#"), 0))
        elif ins.mnemonic.startswith(("tbb", "tbh")):
            print(f"func {func:06x} table at {ins.address:06x} {ins.mnemonic} cases={len(table(ins)[0])}")
    for f, regs in seen.items():
        for reg, vals in regs.items():
            if len(set(vals)) >= least:
                print(f"func {f:06x} {reg}: {[hex(v) for v in vals]}")
