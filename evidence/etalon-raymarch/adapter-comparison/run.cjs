const fs=require('node:fs');
const path=require('node:path');
const {chromium,devices}=require(process.env.WEBIZEN_PLAYWRIGHT || 'playwright-core');
const endpoint=process.env.WEBIZEN_BENCH_URL || 'http://127.0.0.1:8873/';
const kind=process.argv[2] || 'smoke';
const profiles=[
 {name:'desktop',width:1280,height:720,options:{viewport:{width:1280,height:720}}},
 {name:'portrait',width:780,height:1688,options:{...devices['iPhone 13'],viewport:{width:390,height:844},deviceScaleFactor:2}},
];
const expectedVendor=process.env.WEBIZEN_EXPECT_VENDOR;
const adapterLuid=process.env.WEBIZEN_ADAPTER_LUID;
if(!expectedVendor || !adapterLuid) throw Error('Set WEBIZEN_EXPECT_VENDOR and WEBIZEN_ADAPTER_LUID');
const allModes=['mesh','standalone','embedded'];
const rotates=[['mesh','standalone','embedded'],['embedded','mesh','standalone'],
               ['standalone','embedded','mesh'],['mesh','embedded','standalone'],
               ['standalone','mesh','embedded'],['embedded','standalone','mesh']];

(async()=>{
 const browser=await chromium.launch({
   ...(process.env.WEBIZEN_CHROME?{executablePath:process.env.WEBIZEN_CHROME}:{channel:'chrome'}),
   headless:true,
   args:['--enable-unsafe-webgpu','--ignore-gpu-blocklist','--enable-gpu',
         '--use-angle=d3d11','--use-adapter-luid='+adapterLuid,'--disable-backgrounding-occluded-windows','--disable-background-timer-throttling'],
 });
 try {
  for(const profile of profiles.slice(0,1)){
   const page=await browser.newPage(profile.options);
   const issues=[];
   page.on('pageerror',e=>issues.push(e.message));
   page.on('console',m=>{if(m.type()==='error'&&!m.text().includes('404'))issues.push(m.text())});
   await page.goto(endpoint);
   await page.waitForFunction(()=>typeof window.prepare==='function',null,{timeout:15000});
   const settings=await page.evaluate(p=>window.prepare(p),{...profile,expectedVendor,powerPreference:expectedVendor==='intel'?'low-power':'high-performance'});
   const cdp=await browser.newBrowserCDPSession();
   const system=await cdp.send('SystemInfo.getInfo');
   settings.dxgiId=adapterLuid; settings.chromeGpuDevices=system.gpu.devices; settings.angleRenderer=system.gpu.auxAttributes?.glRenderer;
   console.log(JSON.stringify(settings));
   if(settings.isFallbackAdapter===true) throw Error('A hardware GPU is required');
   const result={browserVersion:browser.version(),settings,cases:[],issues};
   const save=()=>fs.writeFileSync(path.join(__dirname,kind+'.'+expectedVendor+'.json'),JSON.stringify(result,null,2));
   for(const id of Object.keys(settings.assets)){
    if(kind==='smoke'&&id!=='field-studio-laptop-base')continue;
    for(const side of (kind==='smoke'?[1]:[1,14])){
     const workload=await page.evaluate(c=>window.setCase(c),{id,side});
     const entry={workload,coverage:{},trials:[]};
     result.cases.push(entry);
     for(const mode of allModes){
      entry.coverage[mode]=await page.evaluate(mode=>window.capture(mode),mode);
      if(issues.length) throw Error(issues.join('\n'));
      console.log(JSON.stringify({profile:profile.name,id,side,mode,coverage:entry.coverage[mode]}));
      if(kind!=='smoke'){
       await page.locator('canvas').screenshot({path:path.join(__dirname,[expectedVendor,id,side,mode].join('-')+'.png')});
      }
     }
     for(const [trial,order] of (kind==='smoke'?rotates.slice(0,1):rotates).entries()){
      for(const mode of order){
       const timing=await page.evaluate(config=>window.measure(config),
           {mode,frames:kind==='smoke'?12:48,warm:kind==='smoke'?6:20});
       if(issues.length) throw Error(issues.join('\n'));
       entry.trials.push({trial,...timing});
       console.log(JSON.stringify({profile:profile.name,id,side,trial,mode,gpu50:timing.draw.p50,
         gpu95:timing.draw.p95,frame50:timing.frame.p50,frame95:timing.frame.p95}));
       save();
      }
     }
    }
   }
   await page.close();
  }
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});


