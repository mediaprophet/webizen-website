# webizen-website — Agent Coordination & Licensing Guide

## Intellectual Property & Licensing Notice

**Copyright (c) 2026 Timothy Charles Holborn**  
**https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com**  
**License:** Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)  
Full terms: [`LICENSE`](LICENSE) and [Creative Commons Legal Code](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode).

Honor attribution, moral rights (UDHR Article 27(2) / ICESCR Article 15(1)(c)), and non-commercial terms. Use human-rights vocabulary (**human rights**, **human dignity**, **human agency**, **natural person**, **moral and material interests of the author**, **sanctuary / selfhood**, and **Permissive Commons**).

---

## Verification & Browser Auditing (Zero Playwright / Zero JS Eval)

Do **not** introduce, extend, or reach for **Playwright**, Node `.mjs` browser scripts, or `verify_corpus_hmc.py` for new checks. Use **`synth-audit`** (or `synth audit ...` / MCP `synth_audit_*`), which is installed on `PATH` and runs JavaScript-free pure-CDP browser checks, streaming container preflight, and 4-stage ShEx + N3Logic + SHACL conformance driven by VibeScript (`.vibe`):

- **Container & hygiene preflight:**
  ```powershell
  synth-audit preflight data/ewm/cartridges --json
  ```
- **4-stage fail-closed conformance (`all|hmc|vibe|spec|licensing`):**
  ```powershell
  synth-audit conform data/ewm/cartridges --shapes all --json
  ```
- **Single-URL pure-CDP browser check (hardware GPU, zero external egress, fail-fast):**
  ```powershell
  synth-audit check http://127.0.0.1:8800/?ewm=1&backend=webgpu --backend webgpu --wait-selector canvas --assert-scene --zero-egress --fail-fast
  ```
- **Ported `ewm-v2` VibeScript suites** (`C:\github\synth\crates\synth-audit\suites\ewm-v2\`):
  ```powershell
  synth-audit vibe C:\github\synth\crates\synth-audit\suites\ewm-v2\verify_dual_backend.vibe --base-dir C:\github\webizen-website --allow-root C:\github\eco-intent --allow-root C:\github\poiesis --allow-root C:\github\humancentrichealth
  synth-audit run C:\github\synth\crates\synth-audit\suites\ewm-v2 --base-dir C:\github\webizen-website --allow-root C:\github\eco-intent --allow-root C:\github\poiesis --allow-root C:\github\humancentrichealth --workers 2
  ```
- **MCP tools (when connected to updated `synth` MCP):** `synth_audit_preflight`, `synth_audit_conform`, `synth_audit_browser_check`, `synth_audit_vibe`, `synth_audit_run_suite`, `synth_audit_drivers`, `synth_audit_capabilities`, `synth_audit_codebase`.

Legacy `tests/ewm-v2/*.mjs` scripts remain temporarily as migration references until live dual-run receipt parity is confirmed on every suite.

### Optional Read-Only Telemetry Contract
To expose GPU adapter negotiation, frame-timing histograms, SKL2 GPU skinning counters, physics substeps, and LRU evictions without JavaScript evaluation, emit a `<script id="webizen-audit-telemetry" type="application/json">` element matching schema `webizen.audit-telemetry/v1` (read via `audit.browser.read_telemetry_contract`).
