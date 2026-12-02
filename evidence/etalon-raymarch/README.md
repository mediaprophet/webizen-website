# Etalon raymarch versus the original meshes

23 November 2026

Two original Webizen 10D triangle meshes and their analytic box fields were loaded by SHA-256 from the earlier HOLO benchmark. This test ran Etalon’s unmodified standalone WGSL and its embedded holographic WGSL with its spectral include. The two raymarch modes used the culling, blend and depth settings of their respective Etalon pipeline wrappers. The production world assets and runtime were not altered.

The mesh control submits the original indexed triangles and uses Etalon’s standalone surface shading after the ray hit. It gets surface positions and face normals from rasterization. The three modes share camera, object placement, lighting inputs, HDR target, depth target and display pass. The embedded shader has its own surface shading. There is no scene or network work in the timed frames.

Each workload ran six trials per representation with all six execution orders. Each trial discarded 20 warm-up frames and recorded 48 frames. The draw time comes from WebGPU timestamp queries. Frame latency starts before JavaScript encodes the draw and ends when the GPU queue has finished the draw and the common display pass. One frame is in flight at a time. This is not an in-game FPS measurement.

The two resolutions were 1280 × 720 and a phone-shaped 780 × 1688. Both used the same Windows hardware via Chrome WebGPU. The portrait run does not measure handset performance or the WebGL2 fallback.

| Resolution | Workload | p95 GPU draw, ms | p95 synchronized frame, ms | Silhouette overlap |
|---|---|---:|---:|---:|
| 1280 × 720 | Camper canvas seams × 1 | 0.116 → 0.335 → 0.591 | 13.950 → 14.845 → 15.242 | 90.8% / 90.8% |
| 1280 × 720 | Camper canvas seams × 196 | 0.275 → 2.528 → 4.682 | 14.617 → 15.827 → 17.425 | 90.2% / 90.2% |
| 1280 × 720 | Laptop base × 1 | 0.390 → 0.649 → 1.772 | 14.713 → 15.147 → 15.980 | 99.2% / 99.2% |
| 1280 × 720 | Laptop base × 196 | 2.569 → 3.942 → 6.979 | 16.415 → 18.215 → 18.457 | 99.3% / 99.3% |
| 780 × 1688 | Camper canvas seams × 1 | 0.118 → 0.336 → 0.597 | 14.832 → 15.608 → 15.123 | 91.0% / 91.0% |
| 780 × 1688 | Camper canvas seams × 196 | 0.246 → 3.439 → 5.246 | 15.115 → 16.602 → 19.123 | 91.1% / 91.0% |
| 780 × 1688 | Laptop base × 1 | 0.428 → 0.607 → 1.166 | 17.558 → 15.498 → 16.765 | 99.1% / 99.1% |
| 780 × 1688 | Laptop base × 196 | 0.725 → 2.460 → 5.103 | 16.575 → 18.282 → 18.022 | 99.1% / 99.1% |

Timings show the median per-trial p95 in the order mesh → Etalon standalone → Etalon embedded. Silhouette overlap shows standalone / embedded intersection-over-union against the mesh image.

Both raymarch modes spent more GPU time across all eight workloads. Synchronized frame latency had some trial-to-trial variation and showed no repeatable improvement. The original quantized mesh payloads used for both controls were checked byte-for-byte against their legacy source files.

The source shader digests, adapter identity, raw per-frame timings and workload counts are retained in the JSON receipts.

To reproduce from this directory, run the loopback server with Python. It serves the exact WGSL from the sibling Etalon checkout. The runner requires Node, Playwright Core, Chrome and a WebGPU adapter that exposes timestamp queries.

~~~powershell
python -B server.py ../.. 8873
~~~

In a second terminal in this directory:

~~~powershell
node run.cjs benchmark
python -B summarize.py
~~~
