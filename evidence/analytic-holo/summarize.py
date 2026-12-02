"""Summarize repeated native portal measurements without pooling unrelated trials."""
from collections import defaultdict
import json
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent


def fmt_dash(a,b):
    if a is None or b is None:
        return 'Unavailable'
    return f'{a:.2f} / {b:.2f} ms'


def trial_median(cases, metric, quantile):
    rows=[r for r in cases if r[metric] is not None]
    values=[r[metric][quantile] if metric!='gpu' else r[metric]['forward'][quantile] for r in rows]
    return median(values) if values else None


manifest=json.loads((ROOT/'manifest.json').read_text())
assessments=[]
table=[]
for profile in ('desktop','mobile-profile'):
    record=json.loads((ROOT/f'benchmark.{profile}.json').read_text())
    groups=defaultdict(lambda: defaultdict(list))
    for case in record['cases']:
        if case['side']==14:
            groups[case['id']][case['mode']].append(case)
    assert len(groups)==2 and all(len(pair[mode])==4 for pair in groups.values() for mode in ['mesh','holo'])
    assert len(record['cases'])==28
    settings=record['settings']
    for kind,pair in groups.items():
        original=pair['mesh']
        proxy=pair['holo']
        assert all(r['drawn']==196 and r['receipt']['governance_refused'] is False for r in original+proxy)
        assert all(r['receipt']['field_representation']=='QuantizedMesh' for r in original)
        assert all(r['receipt']['field_representation']=='HolographicMultiSegmentField' for r in proxy)
        assert len({r['receipt']['triangle_count'] for r in original})==1
        assert len({r['receipt']['triangle_count'] for r in proxy})==1
        details={
          'profile': profile, 'pixel_dimensions':[settings['width'],settings['height']],
          'id':kind,'backend':settings['backend'],
          'adapter':record['cases'][0]['diagnostics']['selected_adapter'],
          'mesh':{}, 'holo':{},
        }
        for mode, trials in pair.items():
            for metric in ['interval','submit','gpu']:
                details[mode][metric]={p:trial_median(trials,metric,p) for p in ['p50','p95']}
            details[mode]['seconds_per_load_median']=median(t['loadMs'] for t in trials)/1e3
            details[mode]['triangles_per_instance']=trials[0]['receipt']['triangle_count']
            details[mode]['gpu_submission_triangle_range']=[
                min(t['diagnostics']['mesh_workload']['current_submitted_triangles'] for t in trials),
                max(t['diagnostics']['mesh_workload']['current_submitted_triangles'] for t in trials),
            ]
            details[mode]['four_trial_frame_p95_ms']=[t['interval']['p95'] for t in trials]
            details[mode]['four_trial_gpu_forward_p95_ms']=[
                t['gpu']['forward']['p95'] if t['gpu'] else None for t in trials
            ]
        assessments.append(details)
        table.append((profile, kind, *[
            fmt_dash(details['mesh'][metric][quantile], details['holo'][metric][quantile])
            for metric,quantile in [('interval','p50'),('interval','p95'),('gpu','p50'),('gpu','p95')]
        ]))
report={
 'world_wasm_sha256':'1b84f7fcb38b830e2cfc3587b96bb5828d5e180050df4c03175a520d937aa60e',
 'manifest':manifest,
 'settings': {
    'runs_per_representation':4,'warmup_frames':30,'sampled_frames_per_run':65,
    'instanced_test_count':196,'single_asset_draws_per_profile':12,
    'mobile_hardware_test':False,'topology':'Native QualiaPortal colour-matched raster',
 },
 'stress':assessments,
}
(ROOT/'summary.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')
for row in table:
    print(' | '.join(row))
print('bytes',sum(a['mesh_bytes'] for a in manifest['assets']),sum(a['holo_bytes'] for a in manifest['assets']))
print('triangles',sum(a['mesh_triangles'] for a in manifest['assets']),sum(a['proxy_triangles'] for a in manifest['assets']))

