"""Compare hardware-pinned measurements of the same WebGPU workloads."""
import json
from pathlib import Path
from statistics import median
import sys

sys.stdout.reconfigure(encoding='utf-8')
ROOT=Path(__file__).resolve().parent
MODES=['mesh','standalone','embedded']
VENDORS=['intel','nvidia']
DEVICE_ID={'intel':('8086','a788'),'nvidia':('10de','2d58')}
raw={vendor:json.loads((ROOT/f'benchmark.{vendor}.json').read_text()) for vendor in VENDORS}
dxgi=json.loads((ROOT/'dxgi-adapters.json').read_text(encoding='utf-8-sig'))
adapters={}
for vendor,receipt in raw.items():
    assert not receipt['issues'],receipt['issues']
    assert len(receipt['cases'])==4
    settings=receipt['settings']
    assert settings['vendor']==vendor and settings['backend']=='WebGPU'
    assert settings['isFallbackAdapter'] is False
    assert settings['width']==1280 and settings['height']==720
    vendor_id,device_id=DEVICE_ID[vendor]
    selected=[d for d in dxgi if d['luid']==settings['dxgiId'] and not d['software']]
    assert len(selected)==1 and (selected[0]['vendor'],selected[0]['device'])==(vendor_id,device_id)
    adapters[vendor]={**selected[0],'chrome':receipt['browserVersion'],'webgpu':settings}
assert raw['intel']['settings']['shaders']==raw['nvidia']['settings']['shaders']
assert raw['intel']['settings']['assets']==raw['nvidia']['settings']['assets']
assert raw['intel']['browserVersion']==raw['nvidia']['browserVersion']

rows=[]
for intel,nvidia in zip(raw['intel']['cases'],raw['nvidia']['cases']):
    load=intel['workload']
    assert load==nvidia['workload']
    result={'workload':load,'coverage':{v:item['coverage'] for v,item in zip(VENDORS,[intel,nvidia])},
            'statistics_ms':{}}
    for vendor,case in zip(VENDORS,[intel,nvidia]):
        result['statistics_ms'][vendor]={}
        for mode in MODES:
            trials=[t for t in case['trials'] if t['mode']==mode]
            assert sorted(t['trial'] for t in trials)==list(range(6))
            assert all(len(t['drawMs'])==48 and len(t['frameMs'])==48 for t in trials)
            assert case['coverage'][mode]['foreground']>0 and case['coverage'][mode]['iou']>.60
            result['statistics_ms'][vendor][mode]={
                event:{quantile:median(t[event][quantile] for t in trials) for quantile in ['p50','p95']}
                for event in ['draw','frame']
            }
    rows.append(result)
report={'schema':'webizen.webgpu-adapter-ab/v1','adapters':adapters,'results':rows}
(ROOT/'summary.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')

def table_values(row, vendor, event, quantile):
    return ' / '.join(f'{row["statistics_ms"][vendor][mode][event][quantile]:.2f}' for mode in MODES)

def ratio(row,mode):
    cards=row['statistics_ms']
    return cards['intel'][mode]['draw']['p50']/cards['nvidia'][mode]['draw']['p50']

lines=[
 '# Intel UHD versus NVIDIA RTX 5070 Laptop in WebGPU',
 '',
 'The same Chrome build evaluated both adapters at 1280 × 720. Each isolated Chrome process was pinned to one Windows graphics adapter by its DXGI LUID. The page verified the vendor on the actual WebGPU adapter before requesting a device with timestamp queries. The source asset and shader hashes matched between the two runs. Both adapters rendered the same workload and no software adapter participated.',
 '',
 'Per adapter there were six trials per mode and workload, executing all six mode orders. Each trial used 20 warm-up frames and 48 measured frames. The numbers are medians of the per-trial percentiles. GPU draw time is measured by timestamp queries. Synchronized frame latency includes JavaScript submission and completion of both the draw and the common display pass.',
 '',
 '| Workload | Intel GPU p50, ms | NVIDIA GPU p50, ms | Intel frame p95, ms | NVIDIA frame p95, ms |',
 '|---|---:|---:|---:|---:|',
]
labels={'camper-canvas-seams':'Camper canvas seams','field-studio-laptop-base':'Laptop base'}
for row in rows:
    workload=row['workload']
    label=labels[workload['id']]+' × '+str(workload['count'])
    fields=[label]+[table_values(row,v,event,quantile)
                    for event,quantile in [('draw','p50'),('frame','p95')] for v in VENDORS]
    lines.append('| '+' | '.join(fields)+' |')
slow=[ratio(row,mode) for row in rows for mode in MODES]
draw_comparisons=[
    row['statistics_ms'][vendor][mode]['draw']['p50'] > row['statistics_ms'][vendor]['mesh']['draw']['p50']
    for row in rows for vendor in VENDORS for mode in MODES[1:]
]
lines+=['','Values within each cell are original mesh / Etalon standalone raymarch / Etalon embedded raymarch.','',
 f'The Intel adapter took {min(slow):.1f}–{max(slow):.1f} times as long for the median GPU draw across these workloads and modes. Raymarch drew slower than the mesh in {sum(draw_comparisons)} of {len(draw_comparisons)} within-adapter comparisons.',
 '',
 'Chrome’s Windows adapter selection uses the supplied LUID for its ANGLE D3D11 display. WebGPU’s vendor and timestamp feature were verified independently in the benchmark. [Chromium adapter selection](https://chromium.googlesource.com/chromium/src/+/ca2ff6192d3ab2ec8b18b2a42328d531b44c4aba/ui/gl/gl_surface_egl.cc).',
 '',
 'The test isolates the renderer and synchronizes one frame at a time. The results represent hardware and driver behavior through Chrome WebGPU. They exclude game simulation, asset streaming, power and thermals.',
 '',
 '## Replay',
 '',
 'Start the loopback server from this directory.',
 '',
 '~~~powershell',
 'python -B server.py ../../.. 8874',
 '~~~',
 '',
 'In another terminal in this directory, enumerate the current LUIDs and run the benchmark for each adapter. LUIDs can change across boots.',
 '',
 '~~~powershell',
 '$env:WEBIZEN_BENCH_URL = "http://127.0.0.1:8874/"',
 'python -B dxgi-adapters.py | Set-Content -Encoding utf8 dxgi-adapters.json',
 '$graphicsAdapters = Get-Content -Raw dxgi-adapters.json | ConvertFrom-Json',
 '$vendorIds = @{intel = "8086"; nvidia = "10de"}',
 'foreach ($backendVendor in "intel", "nvidia") {',
 '    $env:WEBIZEN_EXPECT_VENDOR = $backendVendor',
 '    $env:WEBIZEN_ADAPTER_LUID = ($graphicsAdapters | Where-Object vendor -eq $vendorIds[$backendVendor]).luid',
 '    node run.cjs benchmark',
 '}',
 'python -B summarize.py',
 '~~~',
 '',
 'Chrome, Playwright Core and Python are required. The runner accepts WEBIZEN_PLAYWRIGHT and WEBIZEN_CHROME for custom install paths.',
 '']
(ROOT/'README.md').write_text('\n'.join(lines),encoding='utf8')
print('\n'.join(line for line in lines if line.startswith('|')))
for row in rows: print(row['workload']['id'],row['workload']['count'],*(round(ratio(row,m),3) for m in MODES))


