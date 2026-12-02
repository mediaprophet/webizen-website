# Webizen HOLO proxy benchmark

23 November 2026

Six existing Webizen meshes were rebuilt as analytic box fields in mesh-free 10D v2 envelopes. The original geometry totalled 844 triangles and the runtime proxies used 240. The asset files fell from 400,512 bytes to 154,144 bytes, a 61.5% reduction.

| Asset | Mesh → proxy triangles | Mesh → HOLO file bytes |
|---|---:|---:|
| Camper step | 16 → 12 | 39,424 → 13,616 |
| Camper canvas seams | 144 → 108 | 71,360 → 25,840 |
| Camper ochre trim | 80 → 60 | 52,736 → 17,328 |
| Camper red lenses | 32 → 24 | 55,168 → 24,176 |
| Camper amber lenses | 32 → 24 | 55,168 → 24,176 |
| Field studio laptop base | 540 → 12 | 126,656 → 49,008 |

The controlled test used the shipped QualiaPortal WebAssembly runtime. A mesh-free field generated 12 raster triangles per box. The benchmark did not invoke Etalon’s separate holographic raymarch pipeline. Both variants used an identical solid colour, camera, lighting and canvas resolution within each profile. Shadows and ambient occlusion were disabled. I reviewed the captured silhouettes. The laptop proxy simplifies the bevel. The field envelope retains the inherited provenance and semantic metadata. It excludes mesh-specific materials and textures. The world still uses the source assets.

Desktop Chrome used WebGPU at 1280 × 720. The mobile profile used Chrome’s iPhone 13 viewport, forced WebGL2 and rendered at 780 × 1688. Both ran on the same Windows laptop with an NVIDIA GeForce RTX 5070 Laptop GPU. The mobile profile has no handset GPU or thermal measurement. GPU pass timestamps were available only in WebGPU.

All six pairs were drawn individually in each profile. The repeated test measured each of two representative assets at 196 instances. Each variant ran four times per profile in alternating order, with 30 warm-up frames and 65 sampled frames per run. The timings shown are medians of the four per-run percentiles. Browser frame intervals include scheduling and host overhead. The forward GPU pass records GPU work independently on WebGPU.

| Profile | Asset | Browser frame p50 | Browser frame p95 | Forward GPU p50 | Forward GPU p95 |
|---|---|---:|---:|---:|---:|
| Desktop WebGPU | Camper canvas seams | 12.18 → 12.11 ms | 17.07 → 19.23 ms | 0.20 → 0.19 ms | 0.33 → 0.29 ms |
| Desktop WebGPU | Laptop base | 11.79 → 12.31 ms | 16.70 → 18.71 ms | 0.72 → 0.27 ms | 1.33 → 0.35 ms |
| Mobile-profile WebGL2 | Camper canvas seams | 8.30 → 10.09 ms | 18.56 → 29.07 ms | Unavailable | Unavailable |
| Mobile-profile WebGL2 | Laptop base | 8.33 → 8.43 ms | 14.89 → 18.53 ms | Unavailable | Unavailable |

The laptop proxy reduced measured desktop forward-pass GPU time at 196 instances. Browser frame intervals did not show a comparable improvement and the mobile-profile p95 regressed in these runs. The camper proxy reduced asset size, with small and variable desktop GPU timing differences.

The isolated benchmark host stops the main world bootstrap before the production Q42 publication is loaded. The expected missing-publication and favicon messages remain in the raw logs. The benchmark directly creates the QualiaPortal surface and verifies both the backend and decoded geometry representation.

In this directory, start the local benchmark server with Python. Playwright Core and Chrome are required for the automated runs. The runner supports WEBIZEN_PLAYWRIGHT and WEBIZEN_CHROME for nonstandard installation paths.

~~~powershell
python -B server.py ../.. 8872
~~~

In a second terminal in this directory, run the replay and summary.

~~~powershell
node run.cjs benchmark
python -B summarize.py
~~~

Run the asset builder with Python to replay the six deterministic seals.

~~~powershell
python -B build.py
~~~
