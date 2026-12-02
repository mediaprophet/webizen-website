import {download, hash, loadAssets} from './assets.mjs';

const canvas=document.querySelector('canvas');
const format='rgba16float';
const clear=[.025,.045,.066,1];
const blend={
  color:{srcFactor:'src-alpha',dstFactor:'one-minus-src-alpha',operation:'add'},
  alpha:{srcFactor:'one',dstFactor:'one-minus-src-alpha',operation:'add'},
};
let gpu, context, depth, surface, width, height, assets;
let cameraBuffer, cameraBind, cameraLayout, nodesLayout, meshLayout;
let post, postBind, modes, current;

const buffer=(data,usage)=>{
  const b=gpu.createBuffer({size:data.byteLength,usage,mappedAtCreation:true});
  new Uint8Array(b.getMappedRange()).set(new Uint8Array(data.buffer,data.byteOffset,data.byteLength));
  b.unmap();
  return b;
};
const sub=(a,b)=>a.map((x,i)=>x-b[i]);
const dot=(a,b)=>a.reduce((s,x,i)=>s+x*b[i],0);
const cross=(a,b)=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const norm=a=>a.map(x=>x/Math.hypot(...a));

function camera(eye,aspect){
  const z=norm(eye), x=norm(cross([0,1,0],z)), y=cross(z,x);
  const v=[x[0],y[0],z[0],0,x[1],y[1],z[1],0,x[2],y[2],z[2],0,-dot(x,eye),-dot(y,eye),-dot(z,eye),1];
  const n=.1, f=200, t=1/Math.tan(.76/2);
  const p=[t/aspect,0,0,0,0,t,0,0,0,0,f/(n-f),-1,0,0,n*f/(n-f),0];
  return Array.from({length:16},(_,i)=>{
    const column=Math.floor(i/4), row=i%4;
    return [0,1,2,3].reduce((sum,k)=>sum+p[k*4+row]*v[column*4+k],0);
  });
}

async function shader(label,code){
  const module=gpu.createShaderModule({label,code});
  const diagnostics=(await module.getCompilationInfo()).messages.filter(m=>m.type==='error');
  if(diagnostics.length) throw new Error(label+': '+diagnostics.map(m=>m.lineNum+': '+m.message).join('\n'));
  return module;
}

function meshSource(standalone) {
  const start=standalone.lastIndexOf('    // Surface normal & Fresnel rim glow');
  const stop=standalone.indexOf('    var out: HoloFragmentOut;',start);
  if(start<0 || stop<0) throw new Error('Cannot identify shared Etalon surface shading');
  const shade=standalone.slice(start,stop)
    .replace('let normal = evaluate_normal(hit_p, node, time);',
      'let normal = normalize(cross(dpdx(input.world_pos), dpdy(input.world_pos)));')
    .replace('let view_dir = -local_rd;', 'let view_dir = normalize(camera._padding0.yzw - input.world_pos);');
  if(shade.includes('evaluate_normal(hit_p')) throw new Error('Raster control must use original triangles');
  return standalone+`
@group(2) @binding(0) var<uniform> source_offset_count: vec4<f32>;
@vertex
fn mesh_vertex(@location(0) local_position: vec3<f32>, @location(1) field_id: u32,
               @builtin(instance_index) instance: u32) -> VertexOutput {
    let base = instance * u32(source_offset_count.w);
    let offset = nodes[base].position_scale.xyz - source_offset_count.xyz;
    var result: VertexOutput;
    result.world_pos = local_position + offset;
    result.clip_position = camera.view_projection * vec4<f32>(result.world_pos, 1.0);
    result.node_index = base + field_id;
    return result;
}
@fragment
fn mesh_fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    let node = nodes[input.node_index];
    let time = camera._padding0.x;
    let hit_p = input.world_pos - node.position_scale.xyz;
`+shade+`
    return vec4<f32>(lens_rgba.rgb, lens_rgba.a * node.emissive_color.a);
}`;
}

const presentation=`
@group(0) @binding(0) var hdr: texture_2d<f32>;
@vertex
fn start(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
  let p=array<vec2<f32>,3>(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));
  return vec4<f32>(p[i],0.,1.);
}
@fragment
fn finish(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
  let rgb=max(vec3<f32>(0.),textureLoad(hdr,vec2<i32>(p.xy),0).rgb);
  return vec4<f32>(pow(rgb/(1.+rgb),vec3<f32>(.454545)),1.);
}`;

async function createMode(id,source){
  const mesh=id==='mesh';
  const program=await shader(id,source);
  return gpu.createRenderPipelineAsync({
    label:id,
    layout:gpu.createPipelineLayout({bindGroupLayouts:mesh?[cameraLayout,nodesLayout,meshLayout]:[cameraLayout,nodesLayout]}),
    vertex:{
      module:program,entryPoint:mesh?'mesh_vertex':'vertex_main',
      buffers:mesh?[{arrayStride:16,attributes:[{shaderLocation:0,offset:0,format:'float32x3'},
                                                {shaderLocation:1,offset:12,format:'uint32'}]}]:[],
    },
    fragment:{module:program,entryPoint:mesh?'mesh_fragment':'fragment_main',targets:[{format,blend}]},
    primitive:{topology:'triangle-list',frontFace:'ccw',cullMode:id==='embedded'?'none':'back'},
    depthStencil:{format:'depth32float',depthWriteEnabled:id!=='standalone',depthCompare:'less-equal'},
  });
}

window.prepare=async cfg=>{
  const adapter=await navigator.gpu?.requestAdapter({powerPreference:cfg.powerPreference || 'high-performance'});
  if(cfg.expectedVendor && adapter?.info.vendor!==cfg.expectedVendor) throw new Error('Unexpected WebGPU adapter '+JSON.stringify({vendor:adapter?.info.vendor,architecture:adapter?.info.architecture}));
  if(!adapter?.features.has('timestamp-query')) throw new Error('WebGPU timestamp-query unavailable');
  gpu=await adapter.requestDevice({requiredFeatures:['timestamp-query']});
  gpu.addEventListener('uncapturederror',e=>console.error(e.error.message));
  width=cfg.width;
  height=cfg.height;
  canvas.width=width;
  canvas.height=height;
  const outputFormat=navigator.gpu.getPreferredCanvasFormat();
  context=canvas.getContext('webgpu');
  context.configure({device:gpu,format:outputFormat,alphaMode:'opaque'});
  const [standalone,spectral,embedded]=await Promise.all(
    ['holographic_standalone.wgsl','spectral.wgsl','holographic.wgsl'].map(f=>download('./shaders/'+f)));
  const decoder=new TextDecoder();
  const embeddedSource=decoder.decode(spectral)+decoder.decode(embedded);
  const standaloneSource=decoder.decode(standalone);
  const sources={standalone:standaloneSource,embedded:embeddedSource,mesh:meshSource(standaloneSource)};
  const stages=GPUShaderStage.VERTEX|GPUShaderStage.FRAGMENT;
  const uniform={visibility:stages,buffer:{type:'uniform'}};
  cameraLayout=gpu.createBindGroupLayout({entries:[{binding:0,...uniform},{binding:1,...uniform}]});
  nodesLayout=gpu.createBindGroupLayout({entries:[{binding:0,visibility:stages,buffer:{type:'read-only-storage'}}]});
  meshLayout=gpu.createBindGroupLayout({entries:[{binding:0,...uniform}]});
  cameraBuffer=gpu.createBuffer({size:128,usage:GPUBufferUsage.UNIFORM|GPUBufferUsage.COPY_DST});
  const observer=buffer(new Float32Array(32),GPUBufferUsage.UNIFORM);
  cameraBind=gpu.createBindGroup({layout:cameraLayout,entries:[
    {binding:0,resource:{buffer:cameraBuffer}},{binding:1,resource:{buffer:observer}},
  ]});
  modes=Object.fromEntries(await Promise.all(Object.entries(sources).map(async ([id,s])=>[id,await createMode(id,s)])));
  surface=gpu.createTexture({size:[width,height],format,usage:GPUTextureUsage.RENDER_ATTACHMENT|GPUTextureUsage.TEXTURE_BINDING|GPUTextureUsage.COPY_SRC});
  depth=gpu.createTexture({size:[width,height],format:'depth32float',usage:GPUTextureUsage.RENDER_ATTACHMENT});
  const postShader=await shader('common display pass',presentation);
  post=gpu.createRenderPipeline({
    layout:'auto',
    vertex:{module:postShader,entryPoint:'start'},
    fragment:{module:postShader,entryPoint:'finish',targets:[{format:outputFormat}]},
  });
  postBind=gpu.createBindGroup({layout:post.getBindGroupLayout(0),entries:[{binding:0,resource:surface.createView()}]});
  const data=await loadAssets();
  assets=Object.fromEntries(Object.entries(data).map(([id,asset])=>[id,prepareMesh(asset)]));
  const {vendor,architecture,device,description,isFallbackAdapter}=adapter.info;
  return {width,height,backend:'WebGPU',vendor,architecture,device,description,isFallbackAdapter,
    userAgent:navigator.userAgent,shaders:{standalone:await hash(standalone),spectral:await hash(spectral),embedded:await hash(embedded)},
    assets:Object.fromEntries(Object.entries(assets).map(([id,a])=>[id,{triangles:a.indices.length/3,fields:a.fields.length,originalDigests:a.originalDigests}]))};
};

function prepareMesh(asset){
  const n=asset.positions.length/3;
  const vertexData=new ArrayBuffer(n*16);
  const positions=new Float32Array(vertexData);
  const fields=new Uint32Array(vertexData);
  for(let i=0;i<n;i++){
    const p=Array.from(asset.positions.subarray(i*3,i*3+3));
    positions.set(p,i*4);
    let min=Infinity, selected=0;
    for(let j=0;j<asset.fields.length;j++){
      const node=asset.fields[j];
      const q=sub(p,node.center).map((x,k)=>Math.abs(x)-node.half[k]);
      const d=Math.abs(Math.hypot(...q.map(x=>Math.max(0,x)))+Math.min(0,Math.max(...q)));
      if(d<min){min=d;selected=j;}
    }
    fields[i*4+3]=selected;
  }
  return {...asset,vertex:buffer(new Uint8Array(vertexData),GPUBufferUsage.VERTEX),
    index:buffer(asset.indices,GPUBufferUsage.INDEX)};
}

window.setCase=({id,side})=>{
  current?.nodeBuffer.destroy();
  current?.meshUniform.destroy();
  const asset=assets[id];
  const count=side*side;
  const nodeCount=count*asset.fields.length;
  const nodes=new Float32Array(nodeCount*24);
  for(let i=0;i<count;i++){
    const x=(i%side-(side-1)/2)*1.95;
    const z=(Math.floor(i/side)-(side-1)/2)*1.95;
    for(let j=0;j<asset.fields.length;j++){
      const {center,half}=asset.fields[j];
      nodes.set([
        center[0]+x,center[1],center[2]+z,Math.hypot(...half),
        ...half,1,      // Etalon RoundedBox primitive
        1,.55,.28,.8,  // frequency, amplitude, phase, curvature
        0,0,0,.45,     // opaque surface and cellular detail
        0,0,0,0,
        .78,.65,.48,1,
      ],(i*asset.fields.length+j)*24);
    }
  }
  const nodeBuffer=buffer(nodes,GPUBufferUsage.STORAGE);
  const nodesBind=gpu.createBindGroup({layout:nodesLayout,entries:[{binding:0,resource:{buffer:nodeBuffer}}]});
  const meshUniform=buffer(new Float32Array([...asset.fields[0].center,asset.fields.length]),GPUBufferUsage.UNIFORM);
  const meshBind=gpu.createBindGroup({layout:meshLayout,entries:[{binding:0,resource:{buffer:meshUniform}}]});
  const aspect=width/height;
  const span=(side===1?2.65:side*2.25)*Math.max(1,1/aspect);
  const eye=[.56,.50,.66].map(x=>x*span);
  const c=new Float32Array(32);
  c.set(camera(eye,aspect));
  c[18]=span;
  c.set([0,...eye],20);
  gpu.queue.writeBuffer(cameraBuffer,0,c);
  current={asset,nodeBuffer,nodesBind,meshUniform,meshBind,count,nodeCount,id,side};
  return {id,side,count,nodeCount,originalTriangles:count*asset.indices.length/3,proxyTriangles:nodeCount*12};
};

function draw(mode,encoder,stamp){
  const pass=encoder.beginRenderPass({
    colorAttachments:[{view:surface.createView(),clearValue:clear,loadOp:'clear',storeOp:'store'}],
    depthStencilAttachment:{view:depth.createView(),depthClearValue:1,depthLoadOp:'clear',depthStoreOp:'store'},
    timestampWrites:stamp,
  });
  pass.setPipeline(modes[mode]);
  pass.setBindGroup(0,cameraBind);
  pass.setBindGroup(1,current.nodesBind);
  if(mode==='mesh'){
    pass.setBindGroup(2,current.meshBind);
    pass.setVertexBuffer(0,current.asset.vertex);
    pass.setIndexBuffer(current.asset.index,'uint32');
    pass.drawIndexed(current.asset.indices.length,current.count);
  }else{
    pass.draw(36,current.nodeCount);
  }
  pass.end();
}
function present(encoder){
  const pass=encoder.beginRenderPass({
    colorAttachments:[{view:context.getCurrentTexture().createView(),clearValue:clear,loadOp:'clear',storeOp:'store'}],
  });
  pass.setPipeline(post);
  pass.setBindGroup(0,postBind);
  pass.draw(3);
  pass.end();
}
function describe(values){
  const sorted=[...values].sort((a,b)=>a-b);
  const q=p=>sorted[Math.ceil(sorted.length*p)-1];
  return {n:values.length,p50:q(.5),p95:q(.95),min:sorted[0],max:sorted.at(-1)};
}

window.measure=async ({mode,frames=48,warm=20})=>{
  const queries=gpu.createQuerySet({type:'timestamp',count:frames*2});
  const resolve=gpu.createBuffer({size:frames*16,usage:GPUBufferUsage.QUERY_RESOLVE|GPUBufferUsage.COPY_SRC});
  const read=gpu.createBuffer({size:frames*16,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
  const cpu=[],sync=[];
  for(let i=-warm;i<frames;i++){
    const t=performance.now();
    const encoder=gpu.createCommandEncoder();
    const stamp=i<0?undefined:{querySet:queries,beginningOfPassWriteIndex:i*2,endOfPassWriteIndex:i*2+1};
    draw(mode,encoder,stamp);
    present(encoder);
    gpu.queue.submit([encoder.finish()]);
    if(i>=0)cpu.push(performance.now()-t);
    await gpu.queue.onSubmittedWorkDone();
    if(i>=0)sync.push(performance.now()-t);
  }
  const encoder=gpu.createCommandEncoder();
  encoder.resolveQuerySet(queries,0,frames*2,resolve,0);
  encoder.copyBufferToBuffer(resolve,0,read,0,frames*16);
  gpu.queue.submit([encoder.finish()]);
  await read.mapAsync(GPUMapMode.READ);
  const stamp=new BigUint64Array(read.getMappedRange());
  const drawMs=Array.from({length:frames},(_,i)=>Number(stamp[2*i+1]-stamp[2*i])/1e6);
  read.unmap();
  queries.destroy(); resolve.destroy(); read.destroy();
  if(drawMs.some(ms=>ms<0||ms>5000)||!drawMs.some(ms=>ms>0)) throw new Error('Invalid GPU timestamps');
  return {mode,id:current.id,side:current.side,draw:describe(drawMs),cpu:describe(cpu),frame:describe(sync),drawMs,frameMs:sync};
};

window.capture=async mode=>{
  const bytesPerRow=Math.ceil(width*8/256)*256;
  const capture=gpu.createBuffer({size:bytesPerRow*height,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
  const encoder=gpu.createCommandEncoder();
  draw(mode,encoder);
  present(encoder);
  encoder.copyTextureToBuffer({texture:surface},{buffer:capture,bytesPerRow,rowsPerImage:height},[width,height]);
  gpu.queue.submit([encoder.finish()]);
  await capture.mapAsync(GPUMapMode.READ);
  const view=new Uint16Array(capture.getMappedRange());
  const baseline=Array.from(view.slice(0,3));
  const mask=new Uint8Array(width*height);
  let foreground=0;
  for(let y=0;y<height;y++)for(let x=0;x<width;x++){
    const index=y*bytesPerRow/2+x*4;
    if(Math.max(...baseline.map((b,k)=>Math.abs(view[index+k]-b)))>24){mask[y*width+x]=1;foreground++;}
  }
  capture.unmap(); capture.destroy();
  if(foreground===0 || foreground===mask.length) throw new Error('Invalid rendered image '+mode);
  current.mask??={};
  current.mask[mode]=mask;
  const mesh=current.mask.mesh;
  let both=0, either=0;
  if(mesh) for(let i=0;i<mesh.length;i++){both+=mesh[i]&mask[i];either+=mesh[i]|mask[i];}
  return {foreground,pixels:mask.length,iou:mesh?both/either:null};
};


