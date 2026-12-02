// Read only the native payloads required for this benchmark from verified 10D v2 files.
export const hash = async bytes => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)),
  b=>b.toString(16).padStart(2,'0')).join('');
export async function download(url, digest) {
  const response=await fetch(url);
  if (!response.ok) throw new Error(url+' '+response.status);
  const bytes=await response.arrayBuffer();
  if (digest && await hash(bytes)!==digest) throw new Error('Digest mismatch '+url);
  return bytes;
}
function section(asset,type) {
  const bytes=new DataView(asset);
  if(bytes.getUint32(0,true)!==0x00643031 || bytes.getUint16(4,true)!==2) {
    throw new Error('Expected 10D v2');
  }
  const offset=bytes.getUint32(56,true);
  const count=bytes.getUint32(60,true);
  for(let i=0;i<count;i++){
    const at=offset+i*24;
    if(bytes.getUint8(at)===type){
      return new DataView(asset,bytes.getUint32(at+4,true),bytes.getUint32(at+8,true));
    }
  }
  throw new Error('Missing section '+type);
}
const vec=(view,offset)=>Array.from({length:3},(_,i)=>view.getFloat32(offset+4*i,true));
function box(lo,hi) {
  return {center:lo.map((x,i)=>(x+hi[i])/2), half:lo.map((x,i)=>(hi[i]-x)/2)};
}
function half(view,at) {
  const word=view.getUint16(at,true);
  const fraction=(word&1023)/1024;
  const exponent=(word>>10)&31;
  if(exponent===31) throw new Error('Non-finite field coordinate');
  return (word>>15?-1:1)*(exponent?2**(exponent-15)*(1+fraction):2**(-14)*fraction);
}
function decodeMesh(asset) {
  const mesh=section(asset,1);
  const vertexCount=mesh.getUint32(4,true);
  const indexCount=3*mesh.getUint32(8,true);
  const small=(mesh.getUint16(0,true)&1)!==0;
  const lo=vec(mesh,12), hi=vec(mesh,24);
  const span=lo.map((v,i)=>hi[i]-v);
  const positions=new Float32Array(vertexCount*3);
  for(let i=0;i<positions.length;i++){
    positions[i]=lo[i%3]+span[i%3]*mesh.getUint16(40+i*2,true)/65535;
  }
  const start=40+positions.length*2;
  const indices=new Uint32Array(indexCount);
  for(let i=0;i<indexCount;i++){
    indices[i]=small?mesh.getUint16(start+i*2,true):mesh.getUint32(start+i*4,true);
  }
  return {positions,indices,bounds:box(lo,hi)};
}
function decodeHolo(asset) {
  const identity=section(asset,15);
  if(identity.getUint32(0,true)!==0x3244494d) throw new Error('Expected MID2');
  const count=identity.getUint16(12,true);
  for(let i=0;i<count;i++){
    const at=112+i*48;
    if(identity.getUint16(at+8,true)!==0x0306) continue;
    if(identity.getUint32(at+20,true)!==8) throw new Error('Expected HOLO sidecar');
    const sidecar=section(asset,8);
    const holo=new DataView(asset,sidecar.byteOffset+Number(identity.getBigUint64(at+28,true)),
      Number(identity.getBigUint64(at+36,true)));
    if(holo.getUint32(0,true)!==0x4f4c4f48 || holo.getUint8(15)!==0) throw new Error('Expected HOLO rounded box field');
    const count=holo.getUint16(8,true);
    if(count===1) return [box(vec(holo,16),vec(holo,28))];
    return Array.from({length:count},(_,i)=>{
      const start=64+64*i;
      return {center:[0,2,4].map(o=>half(holo,start+o)),half:[10,24,12].map(o=>half(holo,start+o))};
    });
  }
  throw new Error('Missing HOLO field');
}
export async function loadAssets() {
  const root='/evidence/analytic-holo/';
  const manifest=JSON.parse(new TextDecoder().decode(await download(root+'manifest.json')));
  const names=['camper-canvas-seams','field-studio-laptop-base'];
  return Object.fromEntries(await Promise.all(names.map(async name=>{
    const asset=manifest.assets.find(a=>a.id===name);
    if(!asset) throw new Error('Missing asset '+name);
    const [meshData,holoData]=await Promise.all([
      download(asset.mesh,asset.mesh_sha256),
      download(new URL(asset.holo,new URL(root,location.origin)),asset.holo_sha256),
    ]);
    const mesh=decodeMesh(meshData);
    const fields=decodeHolo(holoData);
    const scale=.8/Math.max(...mesh.bounds.half);
    for(let i=0;i<mesh.positions.length;i++){
      mesh.positions[i]=(mesh.positions[i]-mesh.bounds.center[i%3])*scale;
    }
    for(const field of fields){
      field.center=field.center.map((v,i)=>(v-mesh.bounds.center[i])*scale);
      field.half=field.half.map(v=>v*scale);
    }
    if(mesh.indices.length!==3*asset.mesh_triangles || fields.length*12!==asset.proxy_triangles){
      throw new Error('Receipt geometry mismatch '+name);
    }
    return [name,{...mesh,fields,originalDigests:[asset.mesh_sha256,asset.holo_sha256]}];
  })));
}

