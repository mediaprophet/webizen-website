import init, {
  QualiaPortal, portal_init_with_backend, portal_gpu_backend,
} from '/pkg/native-world/webizen_world.js';

const canvas = document.querySelector('#scene');
const next = () => new Promise(resolve => requestAnimationFrame(resolve));
const quantile = (values, p) => [...values].sort((a,b)=>a-b)[Math.max(0, Math.ceil(values.length*p)-1)];
const describe = values => ({n:values.length, p50:quantile(values,.5), p95:quantile(values,.95)});
let portal;
let manifest;

async function bytes(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error('Asset fetch failed: '+url+' '+response.status);
  return new Uint8Array(await response.arrayBuffer());
}

window.prepare = async ({width,height,webgl}) => {
  canvas.width=width;
  canvas.height=height;
  await init();
  await portal_init_with_backend(canvas,webgl);
  const backend=portal_gpu_backend();
  if (backend !== (webgl?'webgl2':'webgpu')) throw new Error('Unexpected backend '+backend);
  portal = new QualiaPortal(canvas);
  portal.set_gpu_pass_timing_enabled(true);
  portal.set_clear_color(.04,.05,.06,1);
  portal.set_lighting(.3,1,.4,.95,.55);
  portal.set_shadows_enabled(false);
  portal.set_screen_space_ao_enabled(false);
  manifest = await (await fetch('./manifest.json')).json();
  for (const asset of manifest.assets) {
    asset.meshBytes = await bytes(asset.mesh);
    asset.holoBytes = await bytes(asset.holo);
  }
  return {backend, assets:manifest.assets.map(a=>a.id), width, height, userAgent:navigator.userAgent};
};

function arrange(side, step) {
  if (side === 1) return {drawn:1, focus:[0,0,0], zoom:3.15};
  const count=side*side;
  const transforms=new Float32Array(count*16);
  const ids=new Uint32Array(count*2);
  const records=new Uint8Array(count*portal.mesh_instance_record_stride());
  for (let i=0;i<count;i++) {
    const x=(i%side-(side-1)/2)*step;
    const z=(Math.floor(i/side)-(side-1)/2)*step;
    transforms.set([1,0,0,0, 0,1,0,0, 0,0,1,0, x,0,z,1],i*16);
    ids[i*2]=i+1;
  }
  portal.pack_mesh_instance_records(transforms,ids,records);
  const drawn=portal.set_mesh_instances(portal.mesh_instance_record_version(),records);
  if (drawn!==count) throw new Error('Instancing incomplete: '+drawn+' != '+count);
  return {drawn, focus:[0,0,0], zoom:side*step*1.8};
}

window.run = async ({id,mode,side,frames=45,warm=14,angle=.55}) => {
  const asset=manifest.assets.find(a=>a.id===id);
  if (!asset) throw new Error('Unknown asset '+id);
  const data=asset[mode+'Bytes'];
  const start=performance.now();
  const receipt=portal.load_10d_colored(data,.72,.55,.28,1);
  const loadMs=performance.now()-start;
  if (!receipt.triangle_count || receipt.governance_refused || portal.tier()!==2) throw new Error(JSON.stringify(receipt));
  const view=arrange(side,1.95);
  portal.set_camera_target(angle,.56,view.zoom,...view.focus);
  let previous=await next();
  const intervals=[], submit=[], gpu=[];
  let lastGpuFrame=-1;
  for(let i=0;i<warm+frames;i++) {
    const stamp=await next();
    const delta=stamp-previous;
    previous=stamp;
    const begin=performance.now();
    portal.tick(canvas,delta);
    const elapsed=performance.now()-begin;
    if(i>=warm){
      intervals.push(delta);
      submit.push(elapsed);
      if(i%3===0) {
        const sample=portal.gpu_pass_timings();
        if (sample.gpu_duration_measured && sample.latest_frame!==lastGpuFrame) {
          lastGpuFrame=sample.latest_frame;
          gpu.push(sample.pass_ms);
        }
      }
    }
  }
  const diagnostics=portal.gpu_pass_timings();
  return {id,mode,side,loadMs,drawn:view.drawn,receipt,interval:describe(intervals),submit:describe(submit),
    gpu:gpu.length ? {total:describe(gpu.map(s=>s.total)),forward:describe(gpu.map(s=>s.forward_scene))}:null,
    diagnostics};
};


