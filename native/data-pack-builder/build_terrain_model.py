# Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
from pathlib import Path
import importlib.util,sys,json,hashlib,shutil,subprocess,math
import argparse,os
ROOT=Path(__file__).resolve().parents[2]
WORKSPACE=Path(os.environ.get('WEBIZEN_WORKSPACE_ROOT',str(ROOT.parent)))
ap=argparse.ArgumentParser(description='Build portable terrain 10d model')
ap.add_argument('--source-dir',default=os.environ.get('WEBIZEN_DEM_DIR',str(ROOT/'data/ewm/datasets/regional-packs/cotter')))
ap.add_argument('--out-dir',default=os.environ.get('WEBIZEN_OUT_DIR',str(ROOT/'data/publications/aaa/terrain-model-v2')))
ap.add_argument('--region',default=os.environ.get('WEBIZEN_REGION','cotter'))
ap.add_argument('--synth-bin',default=os.environ.get('WEBIZEN_SYNTH_BIN',str(WORKSPACE/'synth'/'target-prod'/'debug'/('synth.exe' if os.name=='nt' else 'synth'))))
CLI_ARGS,_=ap.parse_known_args()
OUT=Path(CLI_ARGS.out_dir);OUT.mkdir(parents=True,exist_ok=True)
SOURCE=Path(CLI_ARGS.source_dir);EVID=ROOT/'evidence/aaa-data'
sys.path.insert(0,str(ROOT/'production'));sys.path.insert(0,str(ROOT/'production/native-world'))
from native_bridge import SynthBridge
spec=importlib.util.spec_from_file_location('retained_native_glb',ROOT/'production/native-world/build.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
mesh=json.loads((SOURCE/'mesh-inspection-fixed.json').read_text());hf=json.loads((SOURCE/'heightfield.json').read_text())
pos=[v for row in mesh['positions'] for v in row];ind=mesh['indices']
scale=1/30;ground=min(hf['values_m']);t={'id':f'{CLI_ARGS.region}-reference-model','translation':[0,-ground*scale,0],'rotation':[-math.sqrt(.5),0,0,math.sqrt(.5)],'scale':[scale]*3}
group={'parts':[{'positions':pos,'indices':ind}],'material':0,'instances':[t]}
material={'name':'Neutral relief material; not observed landcover','doubleSided':True,'pbrMetallicRoughness':{'baseColorFactor':[.38,.34,.27,1],'metallicFactor':0,'roughnessFactor':.94}}
inputpath=OUT/'reference-terrain-model.glb';inputpath.write_bytes(module.glb(group,[material]))
source="""requires [capability("capability.invoke")];
let terrain=capability.invoke("hypermedia.manifold.import_mesh",{input:"terrain.glb",format:"glb"});
let model=capability.invoke("hypermedia.manifold.compile_10d_pbr",{mesh:terrain,topology:false});
let mut asset={files:[{key:"reference-terrain-model.10d",resource:model}]};
"""
(OUT/'reference-terrain-model.vibe').write_text(source,encoding='utf-8')
bridge=SynthBridge(OUT)
try:
 result=bridge.produce(source,'terrain-model',inputs=[{'key':'terrain.glb','kind':'glb','path':str(inputpath)}])
 assert result['receipt']['strict_replay_verified']
 native=next(x for x in result['receipt']['resources'] if x['key'].endswith('.10d'))
 raw=OUT/'reference-terrain-model.unattested.10d';shutil.copyfile(native['path'],raw)
 dest=OUT/'reference-terrain-model.10d';assert not dest.exists()
 admit_bin=ROOT/'native/data-pack-builder/target/debug'/('terrain-admit.exe' if os.name=='nt' else 'terrain-admit')
 admission=json.loads(subprocess.run([str(admit_bin),str(raw),str(SOURCE/'reference-terrain.10d'),str(dest)],check=True,capture_output=True).stdout)
 record={'schema':'webizen.native-terrain-model/v1','id':f'{CLI_ARGS.region}-public-reference-model','title':f'{CLI_ARGS.region} reference landscape, 1:30 scale model','not_personal_campsite':True,'source_sha256':sha(SOURCE/'reference-terrain.10d'),'source_bundle_sha256':sha(SOURCE/'source-tiles.qdem'),'native_import_input_sha256':sha(inputpath),'recipe_sha256':sha(OUT/'reference-terrain-model.vibe'),'native_transform':t,'scale_denominator':30,'vertical_exaggeration':1,'height_range_source_m':[min(hf['values_m']),max(hf['values_m'])],'production':result,'admission':admission,'asset':{'id':f'{CLI_ARGS.region}-reference-terrain','url':'/data/publications/aaa/terrain-model-v2/'+dest.name,'sha256':sha(dest),'bytes':dest.stat().st_size,'colour':[1,1,1,1],'vertices':admission['vertices'],'triangles':admission['triangles']}}
 (OUT/'model-manifest.json').write_text(json.dumps(record,indent=2),encoding='utf-8');(EVID/'terrain-model-v2-production.json').write_text(json.dumps(record,indent=2),encoding='utf-8')
 scene={'schema':'webizen.native-world/v1','authored_frame':True,'units':'display metres,1:30 source metres','up':'+Y','assets':[record['asset']],'vertex_count':admission['vertices'],'triangle_count':admission['triangles'],'totals':{'assets':1,'bytes':dest.stat().st_size,'vertices':admission['vertices'],'triangles':admission['triangles']},'camera':{'position':[60,55,74],'target':[0,2,0]},'data_source':record['title']}
 (OUT/'scene.json').write_text(json.dumps(scene,indent=2),encoding='utf-8')
 if Path(CLI_ARGS.synth_bin).exists():
  subprocess.run([CLI_ARGS.synth_bin,'preview','--asset',str(dest),'--out',str(EVID/'terrain-model-v2-preview')],check=True)
 print(json.dumps({'scene':str(OUT/'scene.json'),'asset':record['asset']}))
finally:bridge.close()
