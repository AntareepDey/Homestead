"""Dump all mesh parts of a Blender 5 .blend as triangles: per corner pos(3f) uv(2f) -> raw f32 file."""
import os, sys, struct; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from blend import Blend
from array import array
b = Blend(sys.argv[1]); out = open(sys.argv[2], 'wb'); uvname = sys.argv[3] if len(sys.argv) > 3 else 'UVMap'
AT = b.tlen[b.types.index('Attribute')]
tot = 0
for blk in b.blocks:
    if blk[0] != 'ME': continue
    o = blk[5]
    def data(ptr):
        x = b.block(ptr, o); return b.d[x[5]:x[5] + x[3]]
    attrs = {}
    so = o + b.layout('Mesh')['attribute_storage'][2]
    ptr, n = struct.unpack_from('<Qi', b.d, so)
    ab = b.block(ptr, o)
    for i in range(n):
        ao = ab[5] + i * AT
        name = data(b.get('Attribute', ao, 'name')).split(b'\0')[0].decode()
        if b.get('Attribute', ao, 'storage_type') != 0: continue
        arr = b.block(b.get('Attribute', ao, 'data'), o)
        attrs[name] = data(b.get('AttributeArray', arr[5], 'data'))
    pos = array('f', attrs['position']); cv = array('i', attrs['.corner_vert']); uv = array('f', attrs[uvname])
    po = array('i', data(b.get('Mesh', o, 'poly_offset_indices')))
    assert len(pos) // 3 == b.get('Mesh', o, 'totvert') and len(cv) == b.get('Mesh', o, 'totloop'), (len(pos), len(cv))
    buf = array('f')
    for f in range(len(po) - 1):
        a, e = po[f], po[f + 1]
        for k in range(a + 1, e - 1):  # fan
            for c in (a, k, k + 1):
                v = cv[c]; buf.extend(pos[3*v:3*v+3]); buf.extend(uv[2*c:2*c+2])
    buf.tofile(out); tot += len(buf) // 15
    print(b.get('ID', o, 'name'), 'tris', len(buf) // 15, 'uv0', uv[:4], 'diff uvmaps', {k: attrs[k] == attrs['UVMap'] for k in attrs if k.startswith('UVMap')})
print('total tris', tot)
