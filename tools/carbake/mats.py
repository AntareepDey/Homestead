"""Dump the car's material colours from the Blender 2.93 .blend (the OBJ came without its .mtl).
Old-format reader: 12-byte header, 24-byte BHead, globally unique pointers. Stdlib only.
  python3 -I mats.py 10-Car.blend"""
import os, sys, struct
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'dogbake'))
from blend import Blend
class Old(Blend):
    def __init__(s, path):
        d = s.d = open(path, 'rb').read()
        assert d[:12] == b'BLENDER-v293'
        s.blocks = []; o = 12
        while o < len(d):
            code, ln, old, sdna, nr = struct.unpack_from('<4siQii', d, o); o += 24
            s.blocks.append((code.rstrip(b'\0').decode('latin1'), sdna, old, ln, nr, o)); o += ln
            if code == b'ENDB': break
        s.parse_sdna(next(b for b in s.blocks if b[0] == 'DNA1')[5])
        s.byold = {b[2]: b for b in s.blocks}
    def block(s, ptr, at=None): return s.byold.get(ptr)
b = Old(sys.argv[1])
def lst(base, st, field):  # ListBase -> block offsets
    p = b.get('ListBase', base + b.layout(st)[field][2], 'first'); out = []
    while p:
        blk = b.block(p); out.append(blk[5]); p = b.get('Link', blk[5], 'next')
    return out
for blk in b.blocks:
    if blk[0] != 'MA': continue
    o = blk[5]
    name = b.get('ID', o, 'name')[2:]
    print(f"{name:24s} viewport rgb {[round(x,3) for x in (b.get('Material',o,'r'),b.get('Material',o,'g'),b.get('Material',o,'b'))]} metal {b.get('Material',o,'metallic'):.2f} rough {b.get('Material',o,'roughness'):.2f}")
    nt = b.get('Material', o, 'nodetree')
    if not nt: continue
    for n in lst(b.block(nt)[5], 'bNodeTree', 'nodes'):
        idn = b.get('bNode', n, 'idname')
        if idn in ('NodeFrame', 'NodeReroute', 'ShaderNodeOutputMaterial'): continue
        vals = []
        for sk in lst(n, 'bNode', 'inputs'):
            dv = b.get('bNodeSocket', sk, 'default_value'); typ = b.get('bNodeSocket', sk, 'idname')
            linked = b.get('bNodeSocket', sk, 'link') != 0
            if not dv or linked: continue
            dvo = b.block(dv)[5]; nm = b.get('bNodeSocket', sk, 'name')
            if typ == 'NodeSocketColor': v = [round(x, 3) for x in b.get('bNodeSocketValueRGBA', dvo, 'value')]
            elif typ.startswith('NodeSocketFloat'): v = round(b.get('bNodeSocketValueFloat', dvo, 'value'), 3)
            elif typ.startswith('NodeSocketVector'): v = [round(x, 3) for x in b.get('bNodeSocketValueVector', dvo, 'value')]
            else: continue
            if nm in ('Base Color','Metallic','Roughness','Transmission','Alpha','Emission','Emission Strength','Clearcoat','Clearcoat Roughness','IOR','Color','Color1','Color2','Fac','Strength','Scale','Location','Rotation'): vals.append((nm, v))
        img = b.get('bNode', n, 'id')
        extra = ''
        if img and idn == 'ShaderNodeTexImage': extra = ' img=' + b.get('ID', b.block(img)[5], 'name')[2:]
        for sk in lst(n, 'bNode', 'outputs'):
            pass
        print('    ', idn, b.get('bNode', n, 'name'), vals, extra)

    for l in lst(b.block(nt)[5], 'bNodeTree', 'links'):
        fn, fs, tn, ts = (b.get('bNodeLink', l, k) for k in ('fromnode','fromsock','tonode','tosock'))
        nm = lambda p, st, f: b.get(st, b.block(p)[5], f)
        print('      link', nm(fn,'bNode','name'), '.', nm(fs,'bNodeSocket','name'), '->', nm(tn,'bNode','name'), '.', nm(ts,'bNodeSocket','name'))
