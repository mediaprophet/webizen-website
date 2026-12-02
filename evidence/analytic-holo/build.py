"""Seal box-field variants of six website assets for the QualiaPortal A/B."""
from hashlib import sha256
import json
from pathlib import Path
import struct

from assess import SITE, DESC, sections, assess

ROOT = Path(__file__).resolve().parent
ASSETS = {
    'camper-step':'vintage-windup-camper--step',
    'camper-canvas-seams':'vintage-windup-camper--canvas-seam',
    'camper-ochre-trim':'vintage-windup-camper--ochre',
    'camper-red-lenses':'vintage-windup-camper--red-lens',
    'camper-amber-lenses':'vintage-windup-camper--amber-lens',
    'field-studio-laptop-base':'field-studio-operator-laptop',
}
FIELD = struct.Struct('<QHHQIIQQI')
CRC_TABLE = []
for byte in range(256):
    remainder = byte
    for _ in range(8):
        remainder = (remainder >> 1) ^ (0x82F63B78 if remainder & 1 else 0)
    CRC_TABLE.append(remainder)


def crc32c(data):
    value = 0xFFFFFFFF
    for byte in data:
        value = (value >> 8) ^ CRC_TABLE[(value ^ byte) & 0xFF]
    return value ^ 0xFFFFFFFF


def align(data, size):
    data.extend(b'\0' * (-len(data) % size))


def field_payload(source, fits, mins, maxs):
    header = bytearray(source[:64])
    struct.pack_into('<HH', header, 8, len(fits), 0)
    header[12:16] = bytes((1, 32, header[14], 0))
    struct.pack_into('<7f', header, 16, *mins, *maxs, 0)
    segments = bytearray()
    errors = []
    for _, _, lo, hi in sorted(fits, key=lambda fit: fit[2]):
        segment = bytearray(source[64:128])
        origin = [(a+b)/2 for a,b in zip(lo,hi)]
        extent = [(b-a)/2 for a,b in zip(lo,hi)]
        assert min(extent) >= 0.001, extent
        struct.pack_into('<3eBBh2eh', segment, 0, *origin, 0, 0, 0, extent[0], extent[2], 0)
        struct.pack_into('<e', segment, 24, extent[1])
        segment[32:48] = b'\0'*16
        segments.extend(segment)
        stored_origin = struct.unpack_from('<3e', segment, 0)
        stored_x,stored_z = struct.unpack_from('<2e', segment, 10)
        stored_y, = struct.unpack_from('<e', segment, 24)
        for a,b,c,r in zip(lo,hi,stored_origin,(stored_x,stored_y,stored_z)):
            errors.extend((abs(a-(c-r)),abs(b-(c+r))))
    struct.pack_into('<I', header, 56, crc32c(segments))
    struct.pack_into('<I', header, 60, crc32c(header[:60]))
    return bytes(header + segments), max(errors) if len(fits)>1 else 0


def proxy(legacy, parts, fits, mins, maxs):
    original_sidecar = parts[8][1]
    old_mid = parts[15][1]
    code, _, size, _ = struct.unpack_from('<HHII',old_mid,4)
    assert (code,size)==(2,len(old_mid))
    mid = bytearray(old_mid[:112])
    # The selected representation changes the envelope digest. The stable entity ID stays the same.
    mid[15] = 0
    mid[96:112] = b'\0'*16
    sidecar=bytearray()
    declared = 0
    extent_error = None
    for offset in range(112,len(old_mid),FIELD.size):
        field = list(FIELD.unpack_from(old_mid,offset))
        if field[1] not in (0x304,0x305,0x306): continue
        assert field[4]==8
        payload=original_sidecar[field[6]:field[6]+field[7]]
        if field[1]==0x306:
            assert payload.startswith(b'HOLO')
            payload, extent_error = field_payload(payload,fits,mins,maxs)
        align(sidecar,64 if field[1]==0x306 else 1)
        field[6:8]=[len(sidecar),len(payload)]
        sidecar.extend(payload)
        mid.extend(FIELD.pack(*field))
        declared+=1
    assert declared>=3 and b'CBLD' in sidecar and extent_error is not None
    struct.pack_into('<IH',mid,8,len(mid),declared)
    payloads=[(7,parts[7][1]),(8,bytes(sidecar)),(15,bytes(mid))]
    output = bytearray(legacy[:64])
    struct.pack_into('<III',output,52,0,64,len(payloads))
    output.extend(b'\0' * (DESC.size * len(payloads)))
    for i,(kind, payload) in enumerate(payloads):
        alignment = parts[kind][0][1]
        align(output,(1,4,16,64)[alignment])
        DESC.pack_into(output,64+i*DESC.size,kind,alignment,0,len(output),len(payload),0,0,crc32c(payload))
        output.extend(payload)
    struct.pack_into('<I',output,52,crc32c(output))
    return output, extent_error


def write_once(path, data):
    if path.exists():
        assert path.read_bytes()==data
        return
    with path.open('xb') as output:
        output.write(data)


def main():
    originals = json.loads((SITE / 'production/holographic-v2/receipt.json').read_text())['website_scene_assets']
    by_name = {Path(entry['source_url']).stem:entry for entry in originals}
    folder=ROOT/'assets'
    folder.mkdir(exist_ok=True)
    manifest=[]
    for name, filename in ASSETS.items():
        mesh=by_name[filename]
        data=(SITE/mesh['url'][1:]).read_bytes()
        assert sha256(data).hexdigest()==mesh['sha256']
        parts=sections(data)
        fit,minimum,maximum=assess(parts[1][1])
        assert max(box[0] for box in fit)<.012
        result,error=proxy(data,parts,fit,minimum,maximum)
        digest=sha256(result).hexdigest()
        leaf=f'{name}-{digest[:12]}.10d'
        write_once(folder / leaf,result)
        manifest.append({
            'id':name,'mesh':mesh['url'],'holo':'./assets/'+leaf,
            'mesh_sha256':mesh['sha256'],'holo_sha256':digest,
            'mesh_bytes':len(data),'holo_bytes':len(result),
            'mesh_triangles':mesh['triangles'],'proxy_triangles':12*len(fit),
            'max_box_surface_error_ratio':max(box[0] for box in fit),
            'max_proxy_face_coordinate_error_m':error,
            'bounds_m':[minimum,maximum],
            'scope':'Experimental same-colour geometry A/B. Original mesh materials are not carried by the portal HOLO proxy.'
        })
    write_once(ROOT/'manifest.json',(json.dumps({'assets':manifest},indent=2)+'\n').encode())
    for item in manifest:
        print(item['id'],item['mesh_triangles'],item['proxy_triangles'],item['mesh_bytes'],item['holo_bytes'],item['max_proxy_face_coordinate_error_m'])

if __name__=='__main__':
    main()

