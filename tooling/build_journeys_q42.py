"""Build the Q42 atlas projection from the editable journey file."""
from pathlib import Path
import hashlib
import json
import re
import subprocess
import sys

URI="https://webizen.au/journeys/"
REL="https://webizen.au/relation/"
DCT="http://purl.org/dc/terms/"
LABEL="http://www.w3.org/2000/01/rdf-schema#label"
ID=re.compile(r"^[a-z0-9-]+$")
NUMBER=re.compile(r"^-?\d+(?:\.\d+)?$")

def build(root, helper):
    assets=root/"data/ewm"
    source=assets/"journeys.json"
    config=json.loads(source.read_text(encoding="utf-8"))
    assert config["schema"]=="webizen.driving-map/v1"
    triples=set()
    def fact(s,p,o):
        triples.add((s,p if p.startswith("http") else REL+p,str(o)))
    def node(group,key):
        if not ID.fullmatch(key): raise ValueError(f"Invalid {group} ID")
        return URI+group+"/"+key
    def coordinates(uri,frame,xy):
        x,y=xy
        fact(uri,"coordinateFrame",frame)
        fact(uri,"ordinateX",str(x))
        fact(uri,"ordinateY",str(y))
    catalogue=URI+"catalogue"
    fact(catalogue,LABEL,config["title"])
    fact(catalogue,"schema",config["schema"])
    fact(catalogue,"overlayJoin","geography edition + geography level + stable area identifier")
    fact(catalogue,"overlayGeometryFrame","EPSG:4326, GeoJSON longitude latitude")
    for map in config["maps"]:
        m=node("map",map["id"])
        fact(catalogue,"hasMap",m)
        fact(m,LABEL,map["title"])
        fact(m,"coordinateFrame",map["frame"])
        for key,value in zip(("minX","minY","maxX","maxY"),map["bounds"]):
            fact(m,key,str(value))
        for p in map["places"]:
            fact(m,"hasPlace",node("place",p))
        if "region" in map:
            fact(m,"driveRegion",map["region"])
        if "routeLayer" in map:
            route_layer=root/map["routeLayer"].lstrip("/")
            fact(m,"routeGeometry",map["routeLayer"])
            fact(m,"routeSha256",hashlib.sha256(route_layer.read_bytes()).hexdigest())
        if map.get("roads"):
            layer=root/map["roads"].lstrip("/")
            raw=layer.read_bytes()
            roads=json.loads(raw)
            uri=URI+"layer/act-roads"
            fact(m,"hasLayer",uri)
            fact(uri,"mapLayerUrl",map["roads"])
            fact(uri,"layerSha256",hashlib.sha256(raw).hexdigest())
            fact(uri,DCT+"source",roads["source"]["dataset"])
            fact(uri,DCT+"rights",roads["source"]["attribution"])
            for feature in roads["features"]:
                road=URI+"road-segment/"+str(feature["id"])
                fact(uri,"hasSegment",road)
                fact(road,LABEL,feature["properties"]["name"])
                fact(road,"sourceObjectId",str(feature["id"]))
    for overlay in config.get("overlays", []):
        layer=node("layer",overlay["id"])
        fact(node("map",overlay["map"]),"hasLayer",layer)
        fact(layer,LABEL,overlay["title"])
        fact(layer,"mapLayerUrl",overlay["url"])
        if overlay.get("valueField"):
            fact(layer,"valueField",overlay["valueField"])
        for key in ("geographyEdition","geographyLevel","areaIdField","unit","period","queryVault"):
            if key in overlay:
                fact(layer,key,overlay[key])
    for place in config["places"]:
        p=node("place",place["id"])
        fact(p,LABEL,place["title"])
        fact(p,"placeKind",place["kind"])
        if "parking" in place:
            coordinates(p,"local-enu-m",place["parking"])
            fact(p,"arrivalRadiusM",str(place["radius"]))
            fact(p,"activityCentreState","playable model")
            if place.get("driveRegion"):
                fact(p,"driveRegion",place["driveRegion"])
            if "coordinates" in place:
                fact(p,"longitude",str(place["coordinates"][0]))
                fact(p,"latitude",str(place["coordinates"][1]))
        else:
            coordinates(p,"EPSG:4326",place["coordinates"])
            fact(p,"activityCentreState","public reference")
        story=node("story",place["id"])
        fact(p,"hasStory",story)
        fact(story,LABEL,place["story"]["title"])
        for index,text in enumerate(place["story"]["paragraphs"],1):
            paragraph=story+"/paragraph/"+str(index)
            fact(story,"hasParagraph",paragraph)
            fact(paragraph,"index",str(index))
            fact(paragraph,"text",text)
        if "asset" in place["story"]:
            asset=place["story"]["asset"]
            fact(story,"hasArtefact",asset["iri"])
            fact(asset["iri"],"assetOwner",asset["owner"])
            fact(asset["iri"],"assetSha256",asset["sha256"])
        for evidence in place.get("sources",[]):
            fact(p,DCT+"source",evidence["url"])
    route=URI+"route/drivable-corridor"
    fact(catalogue,"hasRoute",route)
    fact(route,"startsAt",node("place",config["drive"]["origin"]))
    for index,point in enumerate(config["drive"]["waypoints"],1):
        waypoint=route+"/waypoint/"+str(index)
        fact(route,"hasWaypoint",waypoint)
        fact(waypoint,"index",str(index))
        coordinates(waypoint,"local-enu-m",point)
    triples=sorted(triples)
    def turtle(term):
        if term.startswith(("https://","http://","urn:")): return "<"+term+">"
        if NUMBER.fullmatch(term):return term
        return json.dumps(term,ensure_ascii=False)
    n3=assets/"journeys.n3"
    n3.write_text("\n".join(" ".join(turtle(term) for term in row)+" ." for row in triples)+"\n",encoding="utf-8")
    q42=assets/"journeys.q42"
    with __import__("tempfile").TemporaryDirectory(prefix="journeys-q42-") as temp:
        path=Path(temp)/"triples.json"
        path.write_text(json.dumps(triples,ensure_ascii=False),encoding="utf-8")
        compiled=Path(temp)/"journeys.q42"
        subprocess.run([str(helper),"build",str(path),str(compiled)],check=True,timeout=90)
        checked=subprocess.run([str(helper),"inspect",str(compiled)],check=True,capture_output=True,text=True,encoding="utf-8",timeout=90)
        result=json.loads(checked.stdout)
        if result["total_quins"]!=len(triples):
            raise ValueError("Q42 measure differs from the authored projection")
        q42.write_bytes(compiled.read_bytes())
    receipt={"schema":"webizen.journey-build/v1","source":"data/ewm/journeys.json",
        "source_sha256":hashlib.sha256(source.read_bytes()).hexdigest(),
        "projection":"data/ewm/journeys.q42","projection_sha256":hashlib.sha256(q42.read_bytes()).hexdigest(),
        "quins":len(triples),"maps":len(config["maps"]),"places":len(config["places"])}
    (assets/"journeys.receipt.json").write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf8")
    print(json.dumps(receipt))
if __name__=="__main__":
    root=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path(__file__).resolve().parents[1]
    helper=Path(sys.argv[2]).resolve() if len(sys.argv)>2 else root/"adapters/qualiadb/q42_web.exe"
    build(root,helper)

