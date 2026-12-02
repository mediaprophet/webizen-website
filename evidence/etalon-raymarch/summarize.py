"""Verify and summarize repeated Etalon/WebGPU render timings."""
from pathlib import Path
from statistics import median
import json
import sys
sys.stdout.reconfigure(encoding="utf-8")

HERE=Path(__file__).resolve().parent
N_TRIALS=6
MODES=['mesh','standalone','embedded']
PROFILES=['desktop','portrait']
names={'camper-canvas-seams':'Camper canvas seams','field-studio-laptop-base':'Laptop base'}
settings={}
rows=[]
for profile in PROFILES:
    raw=json.loads((HERE/f'benchmark.{profile}.json').read_text())
    assert not raw['issues'],raw['issues']
    assert len(raw['cases'])==4
    settings[profile]={'browser':raw['browserVersion'],**raw['settings']}
    for case in raw['cases']:
        workload=case['workload']
        coverage=case['coverage']
        assert coverage['mesh']['iou']==1
        assert len(case['trials'])==N_TRIALS*len(MODES)
        summary={}
        ratios={}
        for mode in MODES:
            samples=sorted((row for row in case['trials'] if row['mode']==mode),key=lambda row:row['trial'])
            assert [row['trial'] for row in samples]==list(range(N_TRIALS))
            assert all(len(row['drawMs'])==48 and len(row['frameMs'])==48 for row in samples)
            assert coverage[mode]['foreground']>0 and coverage[mode]['iou']>.60
            summary[mode]={k:{q:median(row[k][q] for row in samples) for q in ['p50','p95']} for k in ['draw','frame','cpu']}
            baseline=sorted((row for row in case['trials'] if row['mode']=='mesh'),key=lambda row:row['trial'])
            ratios[mode]={k:[row[k]['p95']/base[k]['p95'] for row,base in zip(samples,baseline)] for k in ['draw','frame']}
        rows.append({'profile':profile,**workload,'coverage':coverage,'timings_ms':summary,'paired_p95_ratios':ratios})
assert settings['desktop']['shaders']==settings['portrait']['shaders']
report={'schema':'webizen.etalon-raymarch-ab/v1','settings':settings,'workloads':rows}
(HERE/'summary.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')


def measurement(values,kind):
    return ' → '.join(f'{values[mode][kind]["p95"]:.3f}' for mode in MODES)


def percent(values):
    return ' / '.join(f'{100*values[mode]["iou"]:.1f}%' for mode in MODES[1:])


lines=[
    '# Etalon raymarch versus the original meshes',
    '',
    '23 November 2026',
    '',
    'Two original Webizen 10D triangle meshes and their analytic box fields were loaded by SHA-256 from the earlier HOLO benchmark. This test ran Etalon’s unmodified standalone WGSL and its embedded holographic WGSL with its spectral include. The two raymarch modes used the culling, blend and depth settings of their respective Etalon pipeline wrappers. The production world assets and runtime were not altered.',
    '',
    'The mesh control submits the original indexed triangles and uses Etalon’s standalone surface shading after the ray hit. It gets surface positions and face normals from rasterization. The three modes share camera, object placement, lighting inputs, HDR target, depth target and display pass. The embedded shader has its own surface shading. There is no scene or network work in the timed frames.',
    '',
    'Each workload ran six trials per representation with all six execution orders. Each trial discarded 20 warm-up frames and recorded 48 frames. The draw time comes from WebGPU timestamp queries. Frame latency starts before JavaScript encodes the draw and ends when the GPU queue has finished the draw and the common display pass. One frame is in flight at a time. This is not an in-game FPS measurement.',
    '',
    'The two resolutions were 1280 × 720 and a phone-shaped 780 × 1688. Both used the same Windows hardware via Chrome WebGPU. The portrait run does not measure handset performance or the WebGL2 fallback.',
    '',
    '| Resolution | Workload | p95 GPU draw, ms | p95 synchronized frame, ms | Silhouette overlap |',
    '|---|---|---:|---:|---:|',
]
for row in rows:
    resolution='1280 × 720' if row['profile']=='desktop' else '780 × 1688'
    title=names[row['id']]+' × '+str(row['count'])
    result=[resolution,title,measurement(row['timings_ms'],'draw'),measurement(row['timings_ms'],'frame'),percent(row['coverage'])]
    lines.append('| '+' | '.join(result)+' |')
lines+= [
    '',
    'Timings show the median per-trial p95 in the order mesh → Etalon standalone → Etalon embedded. Silhouette overlap shows standalone / embedded intersection-over-union against the mesh image.',
    '',
    'Both raymarch modes spent more GPU time across all eight workloads. Synchronized frame latency had some trial-to-trial variation and showed no repeatable improvement. The original quantized mesh payloads used for both controls were checked byte-for-byte against their legacy source files.',
    '',
    'The source shader digests, adapter identity, raw per-frame timings and workload counts are retained in the JSON receipts.',
    '',
    'To reproduce from this directory, run the loopback server with Python. It serves the exact WGSL from the sibling Etalon checkout. The runner requires Node, Playwright Core, Chrome and a WebGPU adapter that exposes timestamp queries.',
    '',
    '~~~powershell',
    'python -B server.py ../.. 8873',
    '~~~',
    '',
    'In a second terminal in this directory:',
    '',
    '~~~powershell',
    'node run.cjs benchmark',
    'python -B summarize.py',
    '~~~',
    '',
]
(HERE/'README.md').write_text('\n'.join(lines),encoding='utf8')
print('\n'.join(line for line in lines if line.startswith('|')))


