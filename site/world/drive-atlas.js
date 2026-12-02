// Presentation for the existing QualiaPortal drive controller and local vehicle telemetry.
const atlas=document.querySelector("#drive-atlas");
const referenceOnly=atlas.dataset.mode==="reference";
const region=atlas.dataset.region||"woodland";
const launchRegion=p=>!referenceOnly&&p?.driveRegion==="cotter"&&region!=="cotter";
const onRoad=p=>pair(p?.parking)&&(p.driveRegion||"woodland")===region;
const requestedStop=new URLSearchParams(location.search).get("stop");
const resource=url=>referenceOnly?"./"+url.split("/").at(-1):url;
const select=atlas.querySelector("select");
const canvas=atlas.querySelector("canvas");
const pins=atlas.querySelector(".atlas-pins");
const stops=atlas.querySelector(".atlas-places");
const layerOptions=atlas.querySelector(".atlas-layers");
const status=atlas.querySelector(".atlas-status");
const guidance=atlas.querySelector(".atlas-guidance");
const start=atlas.querySelector(".atlas-start");
const park=atlas.querySelector(".atlas-park");
const read=atlas.querySelector(".atlas-read");
const dialog=document.querySelector("#drive-story");
const send=(type,detail)=>window.dispatchEvent(new CustomEvent("webizen:"+type,{detail}));
const pair=p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite);
const safeUrl=p=>typeof p==="string"&&/^\/(?:data\/ewm\/maps|production\/(?:journeys|cotter-drive))\/[a-z0-9._/-]+$/i.test(p)&&!p.includes("..");
const dist=(v,p)=>Math.hypot(v.x-p[0],v.z-p[1]);
const text=(el,value)=>{if(el.textContent!==value)el.textContent=value;};
const car=()=>{const v=window.__webizenVehicleState;return v&&[v.x,v.z,v.speed_kmh].every(Number.isFinite)?v:null;};
const local="local-enu-m";
let config,byId,map,selected,target,braking=false,generation=0;
let projections=new Map(),routePaths=null,dirty=true;
let lastPosition="";

function validated(d){
  if(d.schema!=="webizen.driving-map/v1"||!Array.isArray(d.places)||!Array.isArray(d.maps)||
     !d.maps.length||d.maps.length>16||d.places.length>100||
     !Array.isArray(d.drive?.waypoints)||d.drive.waypoints.length<2||!d.drive.waypoints.every(pair)){
    throw Error("The journey file has an unsupported structure.");
  }
  const places=new Map();
  for(const p of d.places){
    if(typeof p.id!=="string"||places.has(p.id)||typeof p.title!=="string"||
       typeof p.story?.title!=="string"||!Array.isArray(p.story.paragraphs)||
       !p.story.paragraphs.every(t=>typeof t==="string")||
       (p.parking&&(!pair(p.parking)||!(p.radius>0&&p.radius<=40)))||
       (!p.parking&&!pair(p.coordinates))) throw Error("A place has invalid details.");
    places.set(p.id,p);
  }
  for(const m of d.maps){
    const key=m.frame===local?"parking":"coordinates";
    if(![local,"EPSG:4326"].includes(m.frame)||!Array.isArray(m.bounds)||m.bounds.length!==4||
       !m.bounds.every(Number.isFinite)||m.bounds[0]>=m.bounds[2]||m.bounds[1]>=m.bounds[3]||
       !Array.isArray(m.places)||!m.places.length||!m.places.every(id=>pair(places.get(id)?.[key]))||
       (m.roads&&!safeUrl(m.roads))||(m.routeLayer&&!safeUrl(m.routeLayer))) throw Error("A map has invalid details.");
  }
  if(!places.get(d.drive.origin)?.parking) throw Error("The drive origin is missing.");
  return places;
}
function mapProjection(view){
  const [west,south,east,north]=map.bounds;
  const geographic=map.frame!==local;
  const aspect=geographic?Math.cos((south+north)*Math.PI/360):1;
  const scale=.9*Math.min(view.width/((east-west)*aspect),view.height/(north-south));
  const midX=(east+west)/2,midY=(north+south)/2;
  return ([x,y])=>[.5+(x-midX)*aspect*scale/view.width,
                  .5+(y-midY)*(geographic?-1:1)*scale/view.height];
}
function subpath(ctx,points,project){
  if(!Array.isArray(points)||!points.length||!points.every(pair))return false;
  points.forEach((point,i)=>{
    const [x,y]=project(point);
    if(i)ctx.lineTo(x*canvas.width,y*canvas.height);
    else ctx.moveTo(x*canvas.width,y*canvas.height);
  });
  return true;
}
function line(ctx,points,project){
  ctx.beginPath();
  if(subpath(ctx,points,project))ctx.stroke();
}
function polygon(ctx,rings,project){
  if(!Array.isArray(rings))return;
  ctx.beginPath();
  for(const ring of rings)if(subpath(ctx,ring,project))ctx.closePath();
  ctx.fill("evenodd");
  ctx.stroke();
}
function trace(ctx,geometry,areas,project){
  if(!geometry)return;
  const {type,coordinates}=geometry;
  if(type==="LineString")line(ctx,coordinates,project);
  if(type==="MultiLineString"&&Array.isArray(coordinates))coordinates.forEach(points=>line(ctx,points,project));
  if(areas&&type==="Polygon")polygon(ctx,coordinates,project);
  if(areas&&type==="MultiPolygon"&&Array.isArray(coordinates))coordinates.forEach(rings=>polygon(ctx,rings,project));
}
function draw(v){
  if(!atlas.open||!map)return;
  const rect=canvas.getBoundingClientRect();
  if(!rect.width||!rect.height)return;
  const project=mapProjection(rect),scale=Math.min(devicePixelRatio||1,2);
  canvas.width=Math.round(rect.width*scale);
  canvas.height=Math.round(rect.height*scale);
  const ctx=canvas.getContext("2d"),w=canvas.width,h=canvas.height;
  ctx.fillStyle="#162820";ctx.fillRect(0,0,w,h);
  ctx.strokeStyle="#2a4137";ctx.lineWidth=scale;
  for(let i=1;i<8;i++){
    ctx.beginPath();ctx.moveTo(w*i/8,0);ctx.lineTo(w*i/8,h);ctx.stroke();
  }
  for(let i=1;i<5;i++){
    ctx.beginPath();ctx.moveTo(0,h*i/5);ctx.lineTo(w,h*i/5);ctx.stroke();
  }
  for(const [id,{geo,layer}] of projections){
    ctx.strokeStyle=id==="roads"?"#899c89":"#9dd5dd";
    ctx.fillStyle="rgba(134,205,219,.22)";
    ctx.lineWidth=scale;
    for(const feature of geo.features){
      if(layer?.valueField&&Array.isArray(layer.breaks)&&Array.isArray(layer.colors)){
        const value=feature.properties?.[layer.valueField];
        const index=layer.breaks.findIndex(limit=>Number.isFinite(value)&&value<limit);
        ctx.fillStyle=Number.isFinite(value)?layer.colors[index<0?layer.breaks.length:index]||"#8aa5ac55":"#51645855";
      }
      trace(ctx,feature.geometry,id!=="roads",project);
    }
  }
  if(map.frame===local){
    ctx.lineCap="round";ctx.lineJoin="round";
    const paths=map.routeLayer?Object.values(routePaths||{}):[config.drive.waypoints];
    for(const path of paths){
      ctx.lineWidth=7*scale;ctx.strokeStyle="#0b1712";line(ctx,path,project);
      ctx.lineWidth=2.5*scale;ctx.strokeStyle="#dfb779";line(ctx,path,project);
    }
    if(v&&(map.region||"woodland")===region){
      const [x,y]=project([v.x,v.z]);
      ctx.beginPath();ctx.arc(x*w,y*h,5*scale,0,Math.PI*2);
      ctx.fillStyle="#a6edd1";ctx.fill();ctx.strokeStyle="#10231b";ctx.stroke();
    }
  }
  for(const pin of pins.children){
    const p=byId.get(pin.dataset.place);
    const [x,y]=project(map.frame===local?p.parking:p.coordinates);
    pin.hidden=x<0||x>1||y<0||y>1;
    pin.style.left=x*100+"%";pin.style.top=y*100+"%";
  }
  dirty=false;
}
function choose(place){
  selected=place;
  for(const b of [...pins.children,...stops.children])b.setAttribute("aria-pressed",String(b.dataset.place===place.id));
  refresh();
}
async function projection(url){
  const response=await fetch(resource(url),{cache:"no-cache"});
  if(!response.ok)throw Error("Map layer unavailable.");
  const value=await response.json();
  if(value.type!=="FeatureCollection"||!Array.isArray(value.features)||value.features.length>10000){
    throw Error("Invalid map layer.");
  }
  return value;
}
async function showMap(){
  map=config.maps.find(m=>m.id===select.value);
  const request=++generation;
  projections.clear();
  routePaths=null;
  canvas.parentElement.dataset.frame=map.frame;
  uiHasError();
  layerOptions.replaceChildren();
  pins.replaceChildren();
  stops.replaceChildren();
  for(const id of map.places){
    const p=byId.get(id);
    const button=document.createElement("button");
    button.type="button";button.textContent=p.title;button.dataset.place=id;
    button.addEventListener("click",()=>choose(p));stops.append(button);
    {
      const pin=document.createElement("button");
      pin.type="button";pin.dataset.place=id;pin.title=p.title;
      pin.setAttribute("aria-label",p.title+" map marker");
      pin.addEventListener("click",()=>choose(p));pins.append(pin);
    }
  }
  for(const layer of config.overlays||[]){
    if(layer.map!==map.id||!safeUrl(layer.url))continue;
    const checkbox=document.createElement("input"),label=document.createElement("label");
    checkbox.type="checkbox";label.append(checkbox,document.createTextNode(layer.title));layerOptions.append(label);
    checkbox.addEventListener("change",async()=>{
      if(!checkbox.checked){projections.delete(layer.id);dirty=true;if(referenceOnly)draw();return;}
      try{
        const geo=await projection(layer.url);
        if(request===generation&&checkbox.checked){projections.set(layer.id,{geo,layer});dirty=true;if(referenceOnly)draw();}
      }catch{checkbox.checked=false;}
    });
  }
  dirty=true;
  choose(byId.get(map.places.includes(requestedStop)?requestedStop:map.places[0]));
  if(map.routeLayer){
    try{
      const response=await fetch(resource(map.routeLayer),{cache:"no-cache"});
      if(!response.ok)throw Error("Could not load regional road geometry.");
      const paths=await response.json();
      if(Object.values(paths).some(p=>!Array.isArray(p)||p.length>4096||!p.every(pair)))throw Error("Invalid route geometry.");
      if(request===generation){routePaths=paths;dirty=true;if(referenceOnly)draw();}
    }catch{
      if(request===generation)uiHasError(map.routeLayer);
    }
  }
  if(map.roads){
    try{
      const geo=await projection(map.roads);
      if(request===generation){projections.set("roads",{geo});dirty=true;if(referenceOnly)draw();}
    }catch{
      if(request===generation)uiHasError(map.roads);
    }
  }
}
function uiHasError(url){
  atlas.querySelector(".atlas-layer-note").textContent=url?"Road layer unavailable.":map?.attribution||"";
}
function refresh(){
  if(!selected)return;
  const v=car(),road=onRoad(selected),launch=launchRegion(selected);
  const meters=v&&road?dist(v,selected.parking):Infinity;
  const near=meters<=selected.radius;
  const slow=v&&Math.abs(v.speed_kmh)<1.4;
  text(atlas.querySelector(".atlas-destination"),selected.title);
  text(status,referenceOnly?selected.kind:road?(near?(slow&&!v.active?"Parked in the arrival area":"In the arrival area"):
    (v?Math.round(meters)+" m to the parking area":"Waiting for the car")):selected.kind);
  start.hidden=referenceOnly||(!road&&!launch);start.disabled=!launch&&(!v||!window.__webizenNativeWorld);
  text(start,launch?"Open Cotter drive":"Drive to this place");
  park.hidden=referenceOnly||!road||!near||!v?.active;
  park.disabled=Boolean(braking);
  read.disabled=!referenceOnly&&(launch||(road&&(!near||!slow||v.active)));
  if(braking&&slow){
    if(dist(v,braking.parking)<=braking.radius)send("drive-toggle",{active:false});
    send("pedal-input",{brake:0,handbrake:false});
    braking=false;
  }
  if(target&&v?.active){
    const direct=dist(v,target.parking);
    const path=routePaths?.[target.id];
    let guide=target.parking,remaining=direct;
    if(path?.length){
      const at=path.reduce((best,p,i)=>dist(v,p)<dist(v,path[best])?i:best,0);
      guide=path[Math.min(path.length-1,at+6)];
      remaining=dist(v,path[at]);
      for(let i=at+1;i<path.length;i++)remaining+=Math.hypot(path[i][0]-path[i-1][0],path[i][1]-path[i-1][1]);
    }else if(!map.routeLayer){
      const west=target.parking[0]<v.x;
      const points=config.drive.waypoints;
      guide=(west?points.findLast(p=>p[0]<v.x-10&&p[0]>target.parking[0]+8):
                  points.find(p=>p[0]>v.x+10&&p[0]<target.parking[0]-8))||target.parking;
    }
    const dx=guide[0]-v.x,dz=guide[1]-v.z;
    const direction=Math.abs(dx)>=Math.abs(dz)?dx>=0?"east":"west":dz>=0?"south":"north";
    const speed=Math.round(Math.abs(v.speed_kmh))+" km/h";
    const distance=remaining>=1000?(remaining/1000).toFixed(1)+" km":Math.round(remaining)+" m";
    text(guidance,direct<=target.radius?"Arrival area · brake or choose Park here":
      direct<65?"Parking ahead · slow down · "+speed:
      target.title+" · "+distance+" · head "+direction+" · "+speed);
  }else{
    text(guidance,road?"WASD or arrow keys to drive. Space to brake.":launch?"Follow Cotter Road from the Field Studio gateway.":(selected.kind==="Public reference"?"Public reference for future modelling.":""));
  }
  const position=v&&map.frame===local?[v.x,v.z].map(x=>Math.round(x*2)).join(","):"";
  if(atlas.open&&(dirty||position!==lastPosition)){draw(v);lastPosition=position;}
}
start.addEventListener("click",()=>{
  if(launchRegion(selected)){
    const url=new URL("./cotter/",location.href);
    const backend=new URLSearchParams(location.search).get("backend");
    if(backend==="webgpu"||backend==="webgl2")url.searchParams.set("backend",backend);
    url.searchParams.set("stop",selected.id);
    window.location.assign(url);
    return;
  }
  if(!car()||!onRoad(selected))return;
  target=selected;braking=false;
  send("pedal-input",{throttle:0,brake:0,steer:0,handbrake:false});
  send("drive-toggle",{active:true});
  document.querySelector("#native-world").focus({preventScroll:true});
  refresh();
});
park.addEventListener("click",()=>{
  const v=car();
  if(!v?.active||!onRoad(selected)||dist(v,selected.parking)>selected.radius)return;
  braking=selected;
  send("pedal-input",{throttle:0,brake:1,steer:0,handbrake:true});
  refresh();
});
read.addEventListener("click",()=>{
  if(read.disabled||!selected)return;
  const {story,sources}=selected;
  dialog.querySelector("h2").textContent=story.title;
  const body=dialog.querySelector(".atlas-story-body");
  body.replaceChildren();
  for(const paragraph of story.paragraphs){
    const p=document.createElement("p");p.textContent=paragraph;body.append(p);
  }
  const links=(sources||[]).filter(link=>typeof link?.url==="string"&&link.url.startsWith("https://"));
  if(safeUrl(story.asset?.preview)){
    const image=document.createElement("img");
    image.className="atlas-asset-preview";image.src=resource(story.asset.preview);image.alt=story.asset.alt||"Campsite waymarker model";
    body.append(image);
  }
  if(safeUrl(story.asset?.url))links.unshift(story.asset);
  for(const link of links){
    const p=document.createElement("p"),a=document.createElement("a");
    a.href=safeUrl(link.url)?resource(link.url):link.url;a.textContent=link.title;p.append(a);body.append(p);
  }
  dialog.showModal();
});
select.addEventListener("change",()=>{uiHasError();void showMap();});
atlas.addEventListener("toggle",()=>{
  if(atlas.open){dirty=true;refresh();}
  else if(car()?.active)document.querySelector("#native-world").focus({preventScroll:true});
});
new ResizeObserver(()=>{dirty=true;if(referenceOnly&&map)draw();}).observe(canvas);

async function openCatalogue(){
  const response=await fetch(resource("/data/ewm/journeys.json"),{cache:"no-cache"});
  if(!response.ok)throw Error("The editable journey file is unavailable.");
  config=await response.json();
  byId=validated(config);
  for(const map of config.maps.filter(map=>region!=="cotter"||map.region==="cotter")){
    const option=document.createElement("option");option.value=map.id;option.textContent=map.title;
    select.append(option);
  }
  if(referenceOnly)select.value=config.maps.find(m=>m.frame==="EPSG:4326")?.id||select.value;
  await showMap();
  if(!referenceOnly)setInterval(refresh,180);
}
openCatalogue().catch(error=>text(status,error.message));

