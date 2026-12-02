"""Retrieve a small western ACT road map from the ACT Government public service."""
import json
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import Request, urlopen
import sys
ROOT=Path(sys.argv[1])
layer='https://services1.arcgis.com/E5n4f1VY84i0xSjy/ArcGIS/rest/services/ACTGOV_ROAD_CENTRELINES/FeatureServer/0'
item='https://www.arcgis.com/sharing/rest/content/items/9fb78ff6f8b74efe8720d05b333ebaba'
def get(url,query):
    request=Request(url+'?'+urlencode(query),headers={'User-Agent':'Webizen field atlas local build','Accept':'application/json'})
    with urlopen(request,timeout=24) as res:
        data=json.load(res)
    if 'error' in data: raise ValueError(data['error'])
    return data
meta=get(layer,{'f':'json'})
info=get(item,{'f':'json'})
fields={row['name'] for row in meta['fields']}
name=next((f for f in ('ROAD_NAME','FULL_NAME','NAME','ROADNAME') if f in fields),None)
if name is None:
    raise SystemExit('Public road service fields '+','.join(sorted(fields)))
roads=('COTTER ROAD','PADDYS RIVER ROAD',"PADDY'S RIVER ROAD",'TIDBINBILLA ROAD','TIDBINBILLA RESERVE ROAD','URIARRA ROAD','MOUNT STROMLO ROAD','OPPERMAN AVENUE','DAVE MCINNES ROAD','BRINDABELLA ROAD','CORIN ROAD','JOHN GORTON DRIVE')
raw=get(layer+'/query',{
    'f':'geojson','where':"UPPER("+name+") IN ("+','.join("'"+road.replace("'","''")+"'" for road in roads)+")",
    'geometry':'148.88,-35.54,149.05,-35.27','geometryType':'esriGeometryEnvelope','inSR':4326,
    'outSR':4326,'spatialRel':'esriSpatialRelIntersects','outFields':'OBJECTID,'+name,
    'returnGeometry':'true','maxAllowableOffset':0.00008,'geometryPrecision':6,'resultRecordCount':1000,
})
if raw.get('exceededTransferLimit'):raise SystemExit('Public road sample was truncated')
features=[]
def point(p):
    return isinstance(p,list) and len(p)>=2 and 148 < p[0] < 150 and -36 < p[1] < -34
for f in raw['features']:
    g=f['geometry']
    lines=[g['coordinates']] if g['type']=='LineString' else g['coordinates'] if g['type']=='MultiLineString' else []
    if not lines or not all(all(point(p) for p in line) for line in lines):
        raise ValueError('Unexpected road geometry')
    props=f['properties']
    features.append({'type':'Feature','id':props['OBJECTID'],'properties':{'name':props[name]},'geometry':g})
if not features: raise ValueError('No public road segments returned')
license_text=info.get('licenseInfo','')
if 'creativecommons.org/licenses/by/4.0' not in license_text.lower() and 'creative commons attribution 4.0' not in license_text.lower():
    print('Licence needs review:',license_text[:420])
data={'type':'FeatureCollection','source':{'dataset':layer,'attribution':'ACT Government, ACTmapi','item':item,
      'scope':'Named public links within western ACT viewport','licence':license_text.strip()},'features':features}
(ROOT/'data/ewm/maps/western-act-roads.geojson').write_text(json.dumps(data,ensure_ascii=False,separators=(',',':'))+'\n',encoding='utf8')
print(len(features),sorted({f['properties']['name'] for f in features}))

