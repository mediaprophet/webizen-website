const {chromium, devices}=require(process.env.WEBIZEN_PLAYWRIGHT || 'playwright-core');
const fs=require('node:fs');
const path=require('node:path');
const URL=process.env.WEBIZEN_BENCH_URL || 'http://127.0.0.1:8872/';
const stage=process.argv[2] || 'smoke';
const profiles=[
 {name:'desktop',width:1280,height:720,webgl:false,options:{viewport:{width:1280,height:720},deviceScaleFactor:1}},
 {name:'mobile-profile',width:780,height:1688,webgl:true,options:{...devices['iPhone 13'],viewport:{width:390,height:844},deviceScaleFactor:2}},
];

(async()=>{
 const browser=await chromium.launch({
   ...(process.env.WEBIZEN_CHROME ? {executablePath:process.env.WEBIZEN_CHROME} : {channel:'chrome'}),
   headless:true,
   args:['--enable-unsafe-webgpu','--ignore-gpu-blocklist','--enable-gpu',
     '--disable-backgrounding-occluded-windows','--disable-background-timer-throttling'],
 });
 try {
  for (const profile of profiles) {
   const page=await browser.newPage(profile.options);
   const errors=[];
   page.on('pageerror', e=>errors.push(e.message));
   page.on('console', m=>{if(m.type()==='error') errors.push(m.text())});
   await page.goto(URL);
   const settings=await page.evaluate(config=>window.prepare(config),profile);
   const cases=[];
   const save=()=>fs.writeFileSync(path.join(__dirname,[stage,profile.name,'json'].join('.')),JSON.stringify({settings,cases,errors},null,2));
   const run=async (id,mode,side,frames,warm,angle=.55)=>{
     const item=await page.evaluate(params=>window.run(params),{id,mode,side,frames,warm,angle});
     if ((mode==='mesh') !== (item.receipt.field_representation==='QuantizedMesh')) throw Error(JSON.stringify(item.receipt));
     cases.push(item);
     save();
     process.stdout.write(JSON.stringify({profile:profile.name,id,mode,side,drawn:item.drawn,tri:item.receipt.triangle_count,
       p95:item.interval.p95,gpu:item.gpu?.forward?.p95,load:item.loadMs,
       gpuName:item.diagnostics.selected_adapter?.name,ts:item.diagnostics.available})+'\n');
   };
   if(stage==='smoke'){
     for(const mode of ['mesh','holo']) await run('camper-canvas-seams',mode,1,15,10);
     for(const mode of ['mesh','holo']) await run('field-studio-laptop-base',mode,12,15,10);
   } else {
     for(const id of settings.assets){
       for(const mode of ['mesh','holo']){
         await run(id,mode,1,24,10);
         await page.locator('#scene').screenshot({path:path.join(__dirname,profile.name+'-'+id+'-'+mode+'.png')});
       }
     }
     for(let repeat=0;repeat<4;repeat++){
       const modes=repeat%2===0?['mesh','holo']:['holo','mesh'];
       for(const id of ['camper-canvas-seams','field-studio-laptop-base']){
         for(const mode of modes) await run(id,mode,14,65,30);
       }
     }
   }
   save();
   await page.close();
  }
 } finally { await browser.close(); }
})().catch(error=>{console.error(error);process.exitCode=1;});



