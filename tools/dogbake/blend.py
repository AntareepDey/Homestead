"""Minimal reader for Blender 5 .blend files (v1 header, large BHead, per-ID pointer ids). Stdlib only (Python 3.14+)."""
import struct, sys
class Blend:
    def __init__(s, path):
        d = open(path, 'rb').read()
        if d[:4] == b'\x28\xb5\x2f\xfd':  # Blender saves zstd-compressed by default
            import compression.zstd
            d = compression.zstd.decompress(d)
        s.d = d
        assert d[:7] == b'BLENDER'
        # v1 header: BLENDER17-01v0502 -> header size 17, large bhead
        s.hsz = int(d[7:9]); s.blocks = []; o = s.hsz
        while o < len(d):
            code, sdna, old, ln, nr = struct.unpack_from('<4siQqq', d, o); o += 32
            s.blocks.append((code.rstrip(b'\0').decode('latin1'), sdna, old, ln, nr, o)); o += ln
            if code == b'ENDB': break
        dna = next(b for b in s.blocks if b[0] == 'DNA1'); s.parse_sdna(dna[5])
        s.byold = {b[2]: b for b in s.blocks}
        s.local = {}  # per-ID pointer maps: Blender 4+ writes pointer ids that are only unique within one ID
        cur = None
        for b in s.blocks:
            if b[0] != 'DATA': cur = {}; s.local[b[5]] = cur
            cur.setdefault(b[2], b)
        s.owner = {}
        own = None
        for b in s.blocks:
            if b[0] != 'DATA': own = b[5]
            s.owner[b[5]] = own
    def parse_sdna(s, o):
        d = s.d; start = o; assert d[o:o+4] == b"SDNA"; o += 4
        def names(tag):
            nonlocal o
            assert d[o:o+4] == tag, (d[o:o+4], tag); o += 4
            n, = struct.unpack_from('<i', d, o); o += 4; out = []
            for _ in range(n):
                e = d.index(b'\0', o); out.append(d[o:e].decode()); o = e + 1
            return out
        def align():
            nonlocal o; o = start + ((o - start + 3) & ~3)
        s.names = names(b'NAME'); align(); s.types = names(b'TYPE'); align()
        assert d[o:o+4] == b'TLEN'; o += 4
        s.tlen = struct.unpack_from('<%dh' % len(s.types), d, o); o += 2 * len(s.types); align()
        assert d[o:o+4] == b'STRC'; o += 4
        n, = struct.unpack_from('<i', d, o); o += 4; s.structs = []
        for _ in range(n):
            t, nf = struct.unpack_from('<hh', d, o); o += 4
            f = []
            for _ in range(nf):
                ft, fn = struct.unpack_from('<hh', d, o); o += 4; f.append((s.types[ft], s.names[fn]))
            s.structs.append((s.types[t], f))
        s.sidx = {t: i for i, (t, _) in enumerate(s.structs)}
    def fsize(s, t, n):
        if n.startswith('*') or n.startswith('(*'): base = 8
        else: base = s.tlen[s.types.index(t)]
        mul = 1
        for a in n.split('[')[1:]: mul *= int(a.rstrip(']'))
        return base * mul
    def layout(s, st):
        out, o = {}, 0
        for t, n in s.structs[s.sidx[st]][1]:
            key = n.lstrip('*').split('[')[0].replace('(', '').replace(')', '')
            out[key] = (t, n, o); o += s.fsize(t, n)
        return out
    def get(s, st, base, field):
        t, n, o = s.layout(st)[field]; o += base
        if n.startswith('*'): return struct.unpack_from('<Q', s.d, o)[0]
        fmt = {'int': 'i', 'float': 'f', 'short': 'h', 'char': 'b', 'uchar': 'B', 'int64_t': 'q', 'uint64_t': 'Q', 'int8_t': 'b', 'uint8_t': 'B', 'int16_t': 'h', 'uint16_t': 'H', 'uint32_t': 'I', 'int32_t': 'i', 'double': 'd'}
        if '[' in n and t == 'char': return s.d[o:o + s.fsize(t, n)].split(b'\0')[0].decode('latin1')
        if '[' in n: return struct.unpack_from('<%d%s' % (s.fsize(t, n) // s.tlen[s.types.index(t)], fmt[t]), s.d, o)
        return struct.unpack_from('<' + fmt[t], s.d, o)[0]
    def block(s, ptr, at=None): return s.local[s.owner[at]].get(ptr) if at is not None else s.byold.get(ptr)
if __name__ == "__main__":  # debug: list blocks and the Mesh struct
    b = Blend(sys.argv[1])
    from collections import Counter
    print(Counter(x[0] for x in b.blocks).most_common(30))
    for blk in b.blocks:
        if blk[0] in ('ME', 'OB', 'IM', 'MA'):
            print(blk[0], b.structs[blk[1]][0], blk[3], b.get(b.structs[blk[1]][0], blk[5], 'id') if False else '')
    print([f for f in b.structs[b.sidx['Mesh']][1]])
