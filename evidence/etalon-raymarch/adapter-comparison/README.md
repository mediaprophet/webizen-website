# Intel UHD versus NVIDIA RTX 5070 Laptop in WebGPU

The same Chrome build evaluated both adapters at 1280 × 720. Each isolated Chrome process was pinned to one Windows graphics adapter by its DXGI LUID. The page verified the vendor on the actual WebGPU adapter before requesting a device with timestamp queries. The source asset and shader hashes matched between the two runs. Both adapters rendered the same workload and no software adapter participated.

Per adapter there were six trials per mode and workload, executing all six mode orders. Each trial used 20 warm-up frames and 48 measured frames. The numbers are medians of the per-trial percentiles. GPU draw time is measured by timestamp queries. Synchronized frame latency includes JavaScript submission and completion of both the draw and the common display pass.

| Workload | Intel GPU p50, ms | NVIDIA GPU p50, ms | Intel frame p95, ms | NVIDIA frame p95, ms |
|---|---:|---:|---:|---:|
| Camper canvas seams × 1 | 1.56 / 6.92 / 12.92 | 0.10 / 0.32 / 0.55 | 17.18 / 18.91 / 25.17 | 13.28 / 13.76 / 13.90 |
| Camper canvas seams × 196 | 4.34 / 25.58 / 49.33 | 0.25 / 1.18 / 2.27 | 17.99 / 37.72 / 61.71 | 13.53 / 16.11 / 20.41 |
| Laptop base × 1 | 6.07 / 10.30 / 19.39 | 0.39 / 0.63 / 1.15 | 18.65 / 22.27 / 31.62 | 14.65 / 14.74 / 15.90 |
| Laptop base × 196 | 13.57 / 22.87 / 42.78 | 0.76 / 1.36 / 2.59 | 26.11 / 35.33 / 55.23 | 14.51 / 13.20 / 14.36 |

Values within each cell are original mesh / Etalon standalone raymarch / Etalon embedded raymarch.

The Intel adapter took 15.2–23.3 times as long for the median GPU draw across these workloads and modes. Raymarch drew slower than the mesh in 16 of 16 within-adapter comparisons.

Chrome’s Windows adapter selection uses the supplied LUID for its ANGLE D3D11 display. WebGPU’s vendor and timestamp feature were verified independently in the benchmark. [Chromium adapter selection](https://chromium.googlesource.com/chromium/src/+/ca2ff6192d3ab2ec8b18b2a42328d531b44c4aba/ui/gl/gl_surface_egl.cc).

The test isolates the renderer and synchronizes one frame at a time. The results represent hardware and driver behavior through Chrome WebGPU. They exclude game simulation, asset streaming, power and thermals.

## Replay

Start the loopback server from this directory.

~~~powershell
python -B server.py ../../.. 8874
~~~

In another terminal in this directory, enumerate the current LUIDs and run the benchmark for each adapter. LUIDs can change across boots.

~~~powershell
$env:WEBIZEN_BENCH_URL = "http://127.0.0.1:8874/"
python -B dxgi-adapters.py | Set-Content -Encoding utf8 dxgi-adapters.json
$graphicsAdapters = Get-Content -Raw dxgi-adapters.json | ConvertFrom-Json
$vendorIds = @{intel = "8086"; nvidia = "10de"}
foreach ($backendVendor in "intel", "nvidia") {
    $env:WEBIZEN_EXPECT_VENDOR = $backendVendor
    $env:WEBIZEN_ADAPTER_LUID = ($graphicsAdapters | Where-Object vendor -eq $vendorIds[$backendVendor]).luid
    node run.cjs benchmark
}
python -B summarize.py
~~~

Chrome, Playwright Core and Python are required. The runner accepts WEBIZEN_PLAYWRIGHT and WEBIZEN_CHROME for custom install paths.
