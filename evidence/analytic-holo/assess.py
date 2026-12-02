import collections, json, math, struct
from pathlib import Path
SITE=Path(__file__).resolve().parents[2]
DESC=struct.Struct('<BBHIIIII')

def sections(data):
    assert data[:4] == b'10d\0'
    start, size = struct.unpack_from('<II',data,56)
    return {row[0]: (row, data[row[3]:row[3]+row[4]]) for row in
            (DESC.unpack_from(data,start+i*DESC.size) for i in range(size))}
    
def mesh(payload):
    flags,_,n,t,*bounds,_ = struct.unpack_from('<HHII6fI',payload)
    mins,maxs = bounds[:3],bounds[3:]
    points = list(struct.iter_unpack('<3H',payload[40:40+6*n]))
    inds = list(struct.iter_unpack('<3H' if flags & 1 else '<3I',payload[40+6*n:]))
    assert len(inds)==t
    return points, inds, mins,maxs

def assess(payload):
    points, tris, mins, maxs = mesh(payload)
    spans = [(b-a)/65535 for a,b in zip(mins,maxs)]
    nodes = {}
    ids = [nodes.setdefault(p, i) for i,p in enumerate(points)]
    parent = list(range(len(points)))
    def root(x):
        while x != parent[x]:
            parent[x] = parent[parent[x]]
            x=parent[x]
        return x
    for a,b,c in tris:
        a,b,c = (root(ids[i]) for i in (a,b,c))
        parent[b]=a
        parent[c]=a
    components=collections.defaultdict(list)
    for triangle in tris:
        components[root(ids[triangle[0]])].append(triangle)
    fits=[]
    for comp in components.values():
        lo, hi = zip(*((min(v),max(v)) for v in zip(*(points[i] for tr in comp for i in tr))))
        expected=[2*math.prod((hi[j]-lo[j])*spans[j] for j in range(3) if j!=i) for i in range(3)]
        actual = [0,0,0]
        all_area, inclined = 0, 0
        for triangle in comp:
            a,b,c=(points[i] for i in triangle)
            u,v=([ (p[i]-a[i])*spans[i] for i in range(3)] for p in (b,c))
            cross=[u[j]*v[k]-u[k]*v[j] for j,k in [(1,2),(2,0),(0,1)]]
            area=math.hypot(*cross)/2
            all_area+=area
            for axis in range(3):
                if a[axis]==b[axis]==c[axis] and a[axis] in (lo[axis],hi[axis]):
                    actual[axis]+=area
                    break
            else:
                inclined+=area
        error=(inclined+sum(abs(e-a) for e,a in zip(expected,actual)))/max(sum(expected),1e-20)
        fitmins=[lo[i]*spans[i]+mins[i] for i in range(3)]
        fitmaxs=[hi[i]*spans[i]+mins[i] for i in range(3)]
        fits.append((error, sum(expected),fitmins,fitmaxs))
    return fits, mins, maxs

if __name__=='__main__':
    entries=json.loads((SITE/'production/holographic-v2/receipt.json').read_text())['website_scene_assets']
    rows=[]
    for entry in entries:
        if entry.get('triangles', 0)<16: continue
        path=SITE/entry['url'].lstrip('/')
        parts=sections(path.read_bytes())
        fit,_,_=assess(parts[1][1])
        error=sum(r[0]*r[1] for r in fit)/max(1e-20,sum(r[1] for r in fit))
        if len(fit)<=64 and entry['triangles']>12*len(fit):
            rows.append((error,len(fit),entry['triangles'],entry['source_url'],entry['url'],tuple(parts)))
    for r in sorted(rows)[:35]:
        print(f'{r[0]:.5f} {r[1]:2} {r[2]:6} {r[3]} {r[5]}')


