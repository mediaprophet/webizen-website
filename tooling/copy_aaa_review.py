# Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
"""Copy a reviewed native proof and its exact runtime dependencies to the website repo.

This is local packaging, not deployment. It retains the homepage HTML but updates
the shared native runtime, styles and publication used by that page.
"""
from pathlib import Path
import hashlib, json, re, shutil, sys, os
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT
files = set()

def add(relative):
    p = (ROOT / relative).resolve()
    if not p.is_relative_to(ROOT) or not p.is_file():
        raise ValueError(f'Invalid source: {relative}')
    files.add(p.relative_to(ROOT).as_posix())

def tree(relative, suffixes=None):
    base = ROOT / relative
    if not base.is_dir():
        return
    for directory, children, names in os.walk(base):
        children[:] = [
            name
            for name in children
            if not name.startswith('target') and name not in ('__pycache__', '.git')
        ]
        for name in names:
            p=Path(directory)/name
            if suffixes is None or p.suffix in suffixes:
                add(p.relative_to(ROOT))

if (ROOT / 'production').exists():
    raise ValueError('Legacy production/ directory must not exist in webizen-website (assets belong in standalone intenteco/* and qualia-poiesis/* repositories)')
if (ROOT / 'packages').exists():
    raise ValueError('Legacy packages/ directory must not exist in webizen-website (assets belong in standalone intenteco/* and qualia-poiesis/* repositories)')
if (ROOT / 'site/realms/public-construct.vibe').exists():
    raise ValueError('Retired site/realms/public-construct.vibe must not exist (use site/realms/public-field-atlas.vibe)')
for directory, children, names in os.walk(ROOT):
    children[:] = [
        name for name in children
        if not name.startswith('target') and name not in ('__pycache__', '.git', '_site', 'node_modules', 'artifacts')
    ]
    for name in names:
        rel_asset = Path(directory, name).relative_to(ROOT).as_posix()
        suffix = Path(name).suffix.lower()
        if suffix == '.f32' and rel_asset.startswith('data/ewm/datasets/regional-packs/'):
            continue
        if suffix in {'.10d', '.hmc', '.glb', '.bin', '.f32'}:
            raise ValueError(f'Forbidden binary asset inside zero-asset webizen-website repo: {rel_asset}')

for r in ['site/index.html','site/cotter/index.html','site/history-beyond-the-limits.html','site/reading.html',
          'site/atlas/index.html','site/atlas/world-expansion.html','site/atlas/ecosystem.css',
          'site/journey/index.html','site/journey/journey.css',
          'site/world/native.css','site/world/field-study.vibe','site/world/terrain-proof.vibe',
          'site/realms/public-field-atlas.vibe','site/realms/field-studio-camp.vibe',
          'site/realms/cotter-community-grounds.vibe','site/realms/heliosphere-tour.vibe',
          'data/ewm/spatial-graph.q42','data/ewm/spatial-directory.q42',
          'data/ewm/catalog.q42','data/ewm/species-catalog.q42','data/ewm/cosmos-catalog.q42',
          'data/ewm/realms/public-field-atlas.q42','data/ewm/realms/field-studio-camp.q42',
          'data/ewm/realms/cotter-community-grounds.q42','data/ewm/realms/heliosphere-tour.q42']:
    add(r)

# Banned simulationist & pre-rename strings (canonical public realm is /realms/public-field-atlas.vibe)
BANNED_SIMULATIONIST_COPY = (
    'Webizen — The living world',
    'A living world of human',
    'Opening the living world',
    'Opening the native living world',
    'You are in the world',
    'Show the world',
    'Read the world',
    'Return to the living world',
    'Return to Living World',
    'Permissive Commons Living World',
    'place-synthesis manifold',
    'The Construct',
    'Open Construct',
    'qualia://construct/',
    '/realms/public-construct.vibe',
    '/data/ewm/construct-graph.q42',
    '/data/ewm/construct-directory.q42',
)
for check_root in (ROOT / 'site', ROOT / 'publication/generated'):
    for p in check_root.rglob('*'):
        if not p.is_file() or p.suffix.lower() not in {'.html', '.json', '.vibe', '.md'}:
            continue
        if 'pkg/native-world' in p.as_posix():
            continue
        txt = p.read_text(encoding='utf-8', errors='ignore')
        for banned in BANNED_SIMULATIONIST_COPY:
            if banned in txt:
                raise ValueError(f'Banned simulationist software copy {banned!r} in {p.relative_to(ROOT)}')

for p in (ROOT/'site/pkg/native-world').iterdir():
    if p.is_file() and p.name != '.gitignore':
        add(p.relative_to(ROOT))
for r in ['native/world-host','native/data-pack-builder','publication/generated',
          'plans/aaa-overhaul']:
    tree(r)
for row in json.loads((ROOT/'evidence/aaa-data/handoff.json').read_text(encoding="utf-8"))['files']:
    p=ROOT/row['relative_path']
    if hashlib.sha256(p.read_bytes()).hexdigest()!=row['sha256']:
        raise ValueError(f'Data handoff changed: {p}')
    add(row['relative_path'])
for row in json.loads((ROOT/'tooling/native-host/production-handoff.json').read_text(encoding='utf-8'))['files']:
    p=ROOT/row['path']
    if hashlib.sha256(p.read_bytes()).hexdigest()!=row['sha256']:
        raise ValueError(f'Production handoff changed: {p}')
    add(row['path'])
for r in ['data/publications/aaa/terrain-model-v2/scene.json']:
    scene=json.loads((ROOT/r).read_text(encoding="utf-8"))
    for asset in scene['assets']+scene.get('textures',[]):
        if not isinstance(asset,dict) or 'url' not in asset: continue
        if asset['url'].startswith(('/intenteco/', '/poiesis/')):
            continue
        rel=asset['url'].lstrip('/')
        if hashlib.sha256((ROOT/rel).read_bytes()).hexdigest()!=asset['sha256']:
            raise ValueError(f'Scene dependency changed: {rel}')
        add(rel)
        for key in ('recipe', 'provenance_receipt', 'material_namespace_receipt'):
            link=asset.get(key)
            if isinstance(link,str) and link.startswith('/'):
                add(link.lstrip('/'))
for r in ['tooling','tests']:
    tree(r,{'.rs','.toml','.lock','.py','.ps1','.vibe','.md','.json','.cjs','.mjs'})
for r in ['evidence/aaa-browser','evidence/aaa-full-browser','evidence/aaa-terrain-browser',
          'evidence/aaa-art','evidence/aaa-data','evidence/aaa-field','evidence/aaa-performance',
          'evidence/aaa-instanced-browser','evidence/aaa-production-http','evidence/aaa-production-browser']:
    tree(r,{'.json','.md','.png'})
add('evidence/AAA-IMPLEMENTATION-REVIEW.md')
def pin(relative,digest):
    if hashlib.sha256((ROOT/relative).read_bytes()).hexdigest()!=digest:
        raise ValueError(f'Publication pin changed: {relative}')
identity_text = (ROOT/'site/pkg/native-world/runtime-identity.q42.yaml').read_text(encoding="utf-8")
m_url = re.search(r'(?m)^wasm:\s*\n(?:[ \t]+[^\n]*\n)*?[ \t]+url:\s*["\']?([^"\'\s#]+)["\']?', identity_text)
m_sha = re.search(r'(?m)^wasm:\s*\n(?:[ \t]+[^\n]*\n)*?[ \t]+sha256:\s*["\']?([0-9a-fA-F]{64})["\']?', identity_text)
m_loader = re.search(r'(?m)^generated_loader_sha256:\s*["\']?([0-9a-fA-F]{64})["\']?', identity_text)
if not (m_url and m_sha and m_loader):
    raise ValueError('Failed to parse site/pkg/native-world/runtime-identity.q42.yaml')
pin('site'+m_url.group(1), m_sha.group(1))
pin('site/pkg/native-world/webizen_world.js', m_loader.group(1))
current=json.loads((ROOT/'publication/generated/current.json').read_text(encoding="utf-8"))
pin('publication/generated/'+current['q42'],current['sha256'])
if '--check' in sys.argv:
    print(json.dumps({'preflight':True,'files':len(files),'bytes':sum((ROOT/r).stat().st_size for r in files)}))
    raise SystemExit(0)
receipt=[]
backup=DEST/'evidence'/'prior-local-files'/datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
for rel in sorted(files):
    src=ROOT/rel; dst=(DEST/rel).resolve()
    if not dst.is_relative_to(DEST): raise ValueError('Destination escaped repository')
    dst.parent.mkdir(parents=True,exist_ok=True)
    digest=hashlib.sha256(src.read_bytes()).hexdigest()
    if not dst.exists() or hashlib.sha256(dst.read_bytes()).hexdigest()!=digest:
        if dst.exists():
            saved=backup/rel
            saved.parent.mkdir(parents=True,exist_ok=True)
            shutil.copy2(dst,saved)
        shutil.copy2(src,dst)
    if hashlib.sha256(dst.read_bytes()).hexdigest()!=digest: raise ValueError(rel)
    receipt.append({'path':rel,'bytes':src.stat().st_size,'sha256':digest})
result={'schema':'webizen.local-proof-copy/v1','destination':str(DEST),
        'homepage_html_replaced':False,'shared_homepage_dependencies_updated':True,
        'external_publication':False,'previous_files_backup':str(backup),'files':receipt}
for base in [ROOT,DEST]:
    (base/'evidence/aaa-local-copy.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'files':len(receipt),'bytes':sum(x['bytes'] for x in receipt),'destination':str(DEST)}))
