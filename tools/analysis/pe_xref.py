"""Disassemble the code around references to given strings in a 32-bit PE.

usage: pe_xref.py file.exe [--before N] [--after N] (string | 0xVA) ...
"""
import argparse
import struct

import capstone
import pefile

ap = argparse.ArgumentParser()
ap.add_argument("exe")
ap.add_argument("needles", nargs="+")
ap.add_argument("--before", type=int, default=0x100)
ap.add_argument("--after", type=int, default=0x100)
args = ap.parse_args()

pe = pefile.PE(args.exe, fast_load=True)
pe.parse_data_directories([pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])
base = pe.OPTIONAL_HEADER.ImageBase
image = pe.get_memory_mapped_image()
text = next(s for s in pe.sections if s.Name.startswith(b".text"))
lo = text.VirtualAddress
hi = lo + text.Misc_VirtualSize
imports = {
    i.address: (i.name or b"?").decode()
    for d in getattr(pe, "DIRECTORY_ENTRY_IMPORT", [])
    for i in d.imports
}
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
md.skipdata = True
print("machine", hex(pe.FILE_HEADER.Machine), "base", hex(base))


def describe(op):
    """Annotate an operand address with its string or import name."""
    out = []
    for tok in op.replace("[", " ").replace("]", " ").replace(",", " ").split():
        if not tok.startswith("0x"):
            continue
        va = int(tok, 16)
        if va in imports:
            out.append(imports[va])
            continue
        rva = va - base
        if not hi <= rva < len(image) - 4:
            continue
        raw = image[rva : rva + 120]
        wide = raw.decode("utf-16le", "replace").split("\0")[0]
        narrow = raw.split(b"\0")[0]
        if len(wide) > 3 and wide.isascii() and wide.isprintable():
            out.append(repr(wide))
        elif len(narrow) > 3 and narrow.isascii():
            out.append(repr(narrow.decode()))
    return "  ; " + ", ".join(out) if out else ""


def dump(start, end):
    for ins in md.disasm(image[start:end], base + start):
        print(f"{ins.address:08x} {ins.mnemonic} {ins.op_str}{describe(ins.op_str)}")


def func_start(rva):
    """Walk back to the previous int3 padding."""
    i = rva
    while i > lo and image[i - 3 : i] != b"\xcc\xcc\xcc":
        i -= 1
    return i


for n in args.needles:
    if n.startswith("0x"):
        start = int(n, 16) - base
        print(f"\n===== {n}")
        end = image.find(b"\xcc\xcc\xcc", start)
        dump(start, min(end, start + args.after * 8))
        continue
    for enc in (n.encode("utf-16le"), n.encode()):
        pos = image.find(enc)
        while pos >= 0:
            ref = struct.pack("<I", base + pos)
            at = image.find(ref, lo, hi)
            while at >= 0:
                fs = func_start(at)
                print(f"\n===== {n!r} va={base+pos:#x} ref={base+at:#x} func={base+fs:#x}")
                dump(max(fs, at - args.before), at + args.after)
                at = image.find(ref, at + 1, hi)
            pos = image.find(enc, pos + 1)
