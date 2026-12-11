"""Lists the imported and delay-loaded DLLs of a Windows executable (release check for DLL planting).
Usage: python scripts/pe-imports.py <file.exe>"""
import struct, sys

b = open(sys.argv[1], 'rb').read()
pe = struct.unpack_from('<I', b, 0x3c)[0]
nsec = struct.unpack_from('<H', b, pe + 6)[0]
optsz = struct.unpack_from('<H', b, pe + 20)[0]
opt = pe + 24
dd = opt + 112

def rva2off(r):
    s = opt + optsz
    for i in range(nsec):
        sz, va = struct.unpack_from('<II', b, s + i * 40 + 8)
        raw = struct.unpack_from('<I', b, s + i * 40 + 20)[0]
        if va <= r < va + max(sz, 1):
            return r - va + raw

def names(idx, step, nameoff):
    rva = struct.unpack_from('<I', b, dd + idx * 8)[0]
    out = []
    if not rva:
        return out
    o = rva2off(rva)
    while b[o:o + step] != b'\0' * step:
        n = struct.unpack_from('<I', b, o + nameoff)[0]
        no = rva2off(n)
        out.append(b[no:b.index(b'\0', no)].decode())
        o += step
    return out

print('imports:', ' '.join(names(1, 20, 12)))
print('delay:  ', ' '.join(names(13, 32, 4)))
