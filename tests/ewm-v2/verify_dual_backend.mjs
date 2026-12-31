// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Dual-backend EWM v2 browser verification (Desktop WebGPU + Desktop WebGL2 + Mobile WebGL2).
// Enforces selected_backend === requested_backend (GATE-02, MOCK-08), non-empty WebGL2 GPU upload (MOCK-07),
// zero console/page/HTTP>=400 errors across all URLs (GATE-01), before/after input pixel-diff >= threshold,
// evictLru() afterEvicted > beforeEvicted (GATE-04), uncapped RGB + Shannon entropy (MOCK-09),
// and assertions_passed >= 1 receipt output (ENF-03, ENF-05).
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";

const require = createRequire(import.meta.url);
const {
  REPO_ROOT: ROOT,
  WEBGL2_LAUNCH_ARGS,
  WEBGPU_LAUNCH_ARGS,
  computePngBufferDiffRatio,
  resolveChromeExecutable,
  resolvePlaywright,
  resolvePngJs,
  resolvePythonCommand,
  reserveEphemeralPort,
  waitForHttpReady,
  webgpuLaunchEnv,
} = require("../_portable_playwright.cjs");

const { chromium } = resolvePlaywright();
const { PNG } = resolvePngJs();
const EVIDENCE_DIR = path.join(ROOT, "evidence", "ewm-v2");
const CHROME_PATH = resolveChromeExecutable();
const DIFF_RATIO_THRESHOLD = 0.005;
const MIN_HARDWARE_FPS = 60;
const GATE_WAVE0 = process.argv.includes("--gate-wave0");
const STRICT_MODE = !GATE_WAVE0;
const SOFTWARE_ADAPTER_RE = /swiftshader|llvmpipe|softpipe|subzero/i;

function computeWasmSha256() {
  const wasmPath = path.join(ROOT, "site", "pkg", "native-world", "webizen_world_bg.wasm");
  assert.ok(fs.existsSync(wasmPath), `Missing WASM artifact: ${wasmPath}`);
  return crypto.createHash("sha256").update(fs.readFileSync(wasmPath)).digest("hex");
}

function scanCartridgesForRawGithub() {
  const dir = path.join(ROOT, "data", "ewm", "cartridges");
  if (!fs.existsSync(dir)) return [];
  const hits = [];
  for (const name of fs.readdirSync(dir)) {
    if (!name.endsWith(".yaml")) continue;
    const fp = path.join(dir, name);
    const txt = fs.readFileSync(fp, "utf8");
    const count = (txt.match(/raw\.githubusercontent\.com/g) || []).length;
    if (count > 0) hits.push({ file: `data/ewm/cartridges/${name}`, count });
  }
  return hits;
}

function isExternalUrl(rawUrl, baseUrl) {
  try {
    const u = new URL(rawUrl);
    if (u.protocol === "data:" || u.protocol === "blob:" || u.protocol === "about:") return false;
    return u.origin !== new URL(baseUrl).origin;
  } catch {
    return false;
  }
}

function recordCheck(waveResults, name, passed, detail) {
  const entry = { check: name, passed: Boolean(passed), detail };
  waveResults.push(entry);
  if (!passed) {
    if (STRICT_MODE) {
      assert.fail(`[STRICT] ${name}: ${detail}`);
    } else {
      console.error(`[WAVE0-OPEN-FAILURE] ${name}: ${detail}`);
    }
  }
}

function analyzePngBuffer(buf, label) {
  const png = PNG.sync.read(buf);
  const totalPixels = png.width * png.height;
  assert.ok(totalPixels > 0, `Empty PNG dimensions for ${label}`);

  let sumLuma = 0;
  let sumSq = 0;
  let nonZeroAlpha = 0;
  const uniqueRgb = new Set();
  const bucketCounts = new Map();

  for (let i = 0; i < png.data.length; i += 4) {
    const r = png.data[i];
    const g = png.data[i + 1];
    const b = png.data[i + 2];
    const a = png.data[i + 3];
    if (a > 0) nonZeroAlpha++;
    const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    sumLuma += luma;
    sumSq += luma * luma;
    uniqueRgb.add((r << 16) | (g << 8) | b);
    const bucket12 = ((r >> 4) << 8) | ((g >> 4) << 4) | (b >> 4);
    bucketCounts.set(bucket12, (bucketCounts.get(bucket12) || 0) + 1);
  }

  const meanLuma = sumLuma / totalPixels;
  const variance = Math.max(0, sumSq / totalPixels - meanLuma * meanLuma);
  const stdLuma = Math.sqrt(variance);

  let entropyBits = 0;
  for (const count of bucketCounts.values()) {
    const p = count / totalPixels;
    if (p > 0) {
      entropyBits -= p * Math.log2(p);
    }
  }

  return {
    width: png.width,
    height: png.height,
    bytes: buf.length,
    meanLuma: Number(meanLuma.toFixed(2)),
    stdLuma: Number(stdLuma.toFixed(2)),
    shannonEntropyBits: Number(entropyBits.toFixed(3)),
    uniqueColors: uniqueRgb.size,
    nonZeroAlphaRatio: Number((nonZeroAlpha / totalPixels).toFixed(4)),
  };
}

function assertRealRenderedScene(label, shot, bumpAssertion) {
  assert.equal(shot.nonZeroAlphaRatio, 1, `[${label}] transparent/unrendered canvas pixels detected`);
  bumpAssertion();
  assert.ok(
    shot.uniqueColors >= 256,
    `[${label}] insufficient RGB colour diversity (${shot.uniqueColors} < 256; solid clear-color or blank canvas)`
  );
  bumpAssertion();
  assert.ok(
    shot.stdLuma > 8.0,
    `[${label}] luma standard deviation too low (${shot.stdLuma} <= 8.0; flat clear-screen)`
  );
  bumpAssertion();
  assert.ok(
    shot.shannonEntropyBits >= 2.5,
    `[${label}] 12-bit colour Shannon entropy too low (${shot.shannonEntropyBits} < 2.5 bits)`
  );
  bumpAssertion();
  assert.ok(
    shot.meanLuma >= 8.0 && shot.meanLuma <= 248.0,
    `[${label}] mean luma out of plausible shaded range (${shot.meanLuma})`
  );
  bumpAssertion();
}

async function runProfile({
  name,
  baseUrl,
  requestedBackend,
  launchArgs,
  launchEnv,
  contextOptions,
  screenshotName,
  interactMobile = false,
}) {
  let assertionsPassed = 0;
  const bump = () => {
    assertionsPassed += 1;
  };

  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: launchArgs,
    env: launchEnv,
  });

  const consoleLogs = [];
  const pageErrors = [];
  const allResponses = [];
  const httpErrors = [];
  const externalRequests = [];
  const waveResults = [];

  try {
    const context = await browser.newContext(contextOptions);
    const page = await context.newPage();

    page.on("request", (req) => {
      if (isExternalUrl(req.url(), baseUrl)) {
        externalRequests.push({ method: req.method(), url: req.url() });
      }
    });
    page.on("console", (msg) => {
      consoleLogs.push({ type: msg.type(), text: msg.text() });
    });
    page.on("pageerror", (err) => {
      pageErrors.push(String(err));
    });
    page.on("response", (res) => {
      const u = res.url();
      const entry = {
        url: u.startsWith(baseUrl) ? u.slice(baseUrl.length) || "/" : u,
        status: res.status(),
        contentRange: res.headers()["content-range"] || null,
        acceptRanges: res.headers()["accept-ranges"] || null,
      };
      allResponses.push(entry);
      if (entry.status >= 400) {
        httpErrors.push(entry);
      }
    });

    const timeoutParam = requestedBackend === "webgpu" ? "&webgpu-timeout=10000" : "";
    const targetUrl = `${baseUrl}/?ewm=1&backend=${encodeURIComponent(requestedBackend)}${timeoutParam}`;
    await page.goto(targetUrl, { waitUntil: "domcontentloaded", timeout: 45000 });

    await page.waitForFunction(
      () => {
        const w = window.__webizenNativeWorld;
        if (!w) return false;
        if (w.error) return true;
        const activeBackend = w.backend || w.renderer || null;
        const frames = Number(w.webgl2?.framesRendered ?? w.frames ?? w.frame_timing?.sample_count ?? 0);
        const meshes = Number(w.webgl2?.meshesUploaded ?? w.upload?.assets_loaded ?? 0);
        const placements = Number(
          w.webgl2?.placementsSubmitted ?? w.instances?.source_instances ?? w.upload?.parts?.length ?? 0
        );
        if (activeBackend === "webgl2") {
          return frames >= 4 && meshes > 0 && placements > 0;
        }
        if (activeBackend === "webgpu") {
          return frames >= 4 && meshes > 0;
        }
        return false;
      },
      undefined,
      { timeout: 90000 }
    );

    await page.waitForTimeout(1000);

    // 1. Capture BEFORE-input canvas PNG + live camera state without ?diag=1
    const beforeStem = screenshotName.replace(/\.png$/i, "-before.png");
    const beforePath = path.join(EVIDENCE_DIR, beforeStem);
    const beforeBuf = await page.screenshot({ path: beforePath, fullPage: false });
    const beforeStats = analyzePngBuffer(beforeBuf, `${name}:before`);
    const camBefore = await page.evaluate(() => {
      const c = window.__webizenNativeWorld?.camera;
      return c ? { yaw: Number(c.yaw), pitch: Number(c.pitch), zoom: Number(c.zoom), target: Array.isArray(c.target) ? [...c.target] : null } : null;
    });

    // 2. Dispatch genuine camera + locomotion/vehicle input inside the active viewport on #native-world
    const vp = page.viewportSize() || { width: 1280, height: 720 };
    const dragX = Math.round(vp.width * 0.5);
    const dragY = Math.round(vp.height * 0.5);
    const dragDx = Math.max(40, Math.round(vp.width * 0.14));
    await page.locator("#native-world").focus();
    await page.keyboard.down("ArrowRight");
    await page.keyboard.down("w");
    await page.mouse.move(dragX, dragY);
    await page.mouse.down();
    await page.mouse.move(Math.min(vp.width - 10, dragX + dragDx), Math.max(10, dragY - 40), { steps: 10 });
    await page.mouse.up();
    await page.mouse.wheel(0, -180);
    await page.waitForTimeout(900);
    await page.keyboard.up("w");
    await page.keyboard.up("ArrowRight");
    await page.waitForTimeout(500);

    // 3. Capture AFTER-input canvas PNG and verify diff_ratio >= threshold (GATE-04)
    const afterPath = path.join(EVIDENCE_DIR, screenshotName);
    const afterBuf = await page.screenshot({ path: afterPath, fullPage: false });
    const screenshotStats = analyzePngBuffer(afterBuf, `${name}:after`);
    const diff_ratio = Number(computePngBufferDiffRatio(beforeBuf, afterBuf).toFixed(5));
    const camAfter = await page.evaluate(() => {
      const c = window.__webizenNativeWorld?.camera;
      return c ? { yaw: Number(c.yaw), pitch: Number(c.pitch), zoom: Number(c.zoom), target: Array.isArray(c.target) ? [...c.target] : null } : null;
    });
    const cameraDeltas = camBefore && camAfter && Array.isArray(camBefore.target) && Array.isArray(camAfter.target)
      ? {
          yaw: Math.abs(camAfter.yaw - camBefore.yaw),
          pitch: Math.abs(camAfter.pitch - camBefore.pitch),
          zoom: Math.abs(camAfter.zoom - camBefore.zoom),
          target: Math.hypot(
            camAfter.target[0] - camBefore.target[0],
            camAfter.target[1] - camBefore.target[1],
            camAfter.target[2] - camBefore.target[2]
          ),
        }
      : { yaw: 0, pitch: 0, zoom: 0, target: 0 };

    // Sample hardware rAF FPS and GPU adapter identity
    const gpuProbe = await page.evaluate(async () => {
      let webglRenderer = "";
      try {
        const tmp = document.createElement("canvas");
        const gl = tmp.getContext("webgl2");
        if (gl) {
          const dbg = gl.getExtension("WEBGL_debug_renderer_info");
          webglRenderer = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "") : String(gl.getParameter(gl.RENDERER) || "");
        }
      } catch {
        webglRenderer = "";
      }
      let webgpuAdapter = "";
      try {
        if (navigator.gpu) {
          const ad = await navigator.gpu.requestAdapter();
          const info = ad?.info || null;
          if (info) {
            webgpuAdapter = [info.vendor, info.architecture, info.device, info.description].filter(Boolean).join(" ");
          }
        }
      } catch {
        webgpuAdapter = "";
      }
      const w = window.__webizenNativeWorld || {};
      const reportedAdapter = String(w.gpu_adapter || w.adapter || w.graphics_initialisation?.adapter || "");
      const times = [];
      let last = null;
      await new Promise((resolve) => {
        function step(now) {
          if (last !== null) times.push(now - last);
          last = now;
          if (times.length >= 24) resolve();
          else requestAnimationFrame(step);
        }
        requestAnimationFrame(step);
      });
      const avgMs = times.reduce((a, b) => a + b, 0) / Math.max(1, times.length);
      const rig = typeof window.__webizenGetRiggingTelemetry === "function" ? window.__webizenGetRiggingTelemetry() : null;
      return {
        adapterString: [reportedAdapter, webgpuAdapter, webglRenderer].filter(Boolean).join(" | "),
        fps_avg: Number((1000 / Math.max(0.1, avgMs)).toFixed(1)),
        avg_ms: Number(avgMs.toFixed(2)),
        cooked_10d_meshes: Number(w.upload?.cooked_10d_meshes ?? w.cooked_10d_meshes ?? w.scene?.cooked_10d_meshes ?? 0),
        palette_uploads: Number(rig?.palette_uploads ?? w.palette_uploads ?? w.scene?.palette_uploads ?? 0),
        m64_cells: Number(w.m64_cells ?? w.upload?.m64_cells ?? w.scene?.m64_cells ?? w.ewm_catchment?.m64_cells ?? 0),
        bone_stretch: Number(rig?.max_bone_stretch ?? rig?.bone_length_stretch ?? w.max_bone_stretch ?? 0),
        field_guide_count: Number(window.__webizenFieldGuide?.entries?.length ?? w.field_guide?.count ?? w.species_catalog_count ?? 0),
      };
    });

    // 4. Exercise LRU eviction contract: afterEvicted > beforeEvicted (GATE-04)
    const eviction = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || {};
      const ewm = window.__webizenEwm || {};
      const g2 = window.__webizenWebGl2State || {};
      const readCount = () =>
        Number(
          w.evicted_count ??
            w.ewm_evicted_total ??
            ewm.evictedCount ??
            g2.evictedCount ??
            w.webgl2?.evictedCount ??
            0
        );
      const beforeEvicted = readCount();
      const evictFn =
        (typeof w.evictLru === "function" && (() => w.evictLru())) ||
        (typeof ewm.evictLru === "function" && (() => ewm.evictLru())) ||
        (typeof g2.evictLru === "function" && (() => g2.evictLru())) ||
        null;
      let invokedReturn = null;
      if (evictFn) {
        invokedReturn = evictFn();
      }
      const afterEvicted = Number(
        typeof invokedReturn === "number" && invokedReturn > beforeEvicted
          ? invokedReturn
          : readCount()
      );
      return {
        supported: Boolean(evictFn),
        beforeEvicted,
        afterEvicted,
      };
    });

    let mobileChecks = null;
    if (interactMobile) {
      mobileChecks = await page.evaluate(() => {
        const joy = document.getElementById("native-touch-joystick");
        const bar = document.getElementById("native-mode-bar");
        const canvas = document.getElementById("native-world");
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        const scale = 2;
        const gw = Math.ceil(vw / scale);
        const gh = Math.ceil(vh / scale);
        const grid = new Uint8Array(gw * gh);
        const selectors = [
          "#native-mode-bar",
          "#native-explore-dock",
          "#webizen-explorer-bar",
          "#webizen-hud-radar-root",
          "#webizen-civics-launcher",
          "#ow-dock",
          "#native-touch-joystick",
          "#native-world-status",
          ".native-pill",
        ];
        for (const sel of selectors) {
          for (const el of document.querySelectorAll(sel)) {
            const cs = window.getComputedStyle(el);
            if (cs.display === "none" || cs.visibility === "hidden" || el.hidden || Number(cs.opacity) === 0) continue;
            const r = el.getBoundingClientRect();
            if (r.width <= 1 || r.height <= 1) continue;
            const x0 = Math.max(0, Math.floor(r.left / scale));
            const y0 = Math.max(0, Math.floor(r.top / scale));
            const x1 = Math.min(gw, Math.ceil(r.right / scale));
            const y1 = Math.min(gh, Math.ceil(r.bottom / scale));
            for (let y = y0; y < y1; y++) {
              const row = y * gw;
              for (let x = x0; x < x1; x++) grid[row + x] = 1;
            }
          }
        }
        let covered = 0;
        for (let i = 0; i < grid.length; i++) covered += grid[i];
        return {
          hasTouchJoystick: Boolean(joy),
          hasModeBar: Boolean(bar),
          canvasRect: canvas ? canvas.getBoundingClientRect().toJSON() : null,
          innerWidth: vw,
          innerHeight: vh,
          hudChromeAreaRatio: Number((covered / grid.length).toFixed(4)),
        };
      });
    }

    const state = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || null;
      const g = window.__webizenGraphics || w?.graphics_initialisation || null;
      const webgl2State = window.__webizenWebGl2State || null;
      const selected_backend = w?.backend || w?.renderer || null;
      const meshesUploaded = Number(w?.webgl2?.meshesUploaded ?? w?.upload?.assets_loaded ?? 0);
      const placementsSubmitted = Number(
        w?.webgl2?.placementsSubmitted ?? w?.instances?.source_instances ?? w?.upload?.parts?.length ?? 0
      );
      const framesRendered = Number(w?.webgl2?.framesRendered ?? w?.frames ?? w?.frame_timing?.sample_count ?? 0);
      return {
        error: w?.error || null,
        selected_backend,
        backend: selected_backend,
        tier: w?.graphics_tier || w?.device_tier || g?.tier || null,
        reason: g?.reason || null,
        ewmStreaming: w?.ewm_streaming ?? null,
        ewmCacheName: w?.ewm_cache_name ?? null,
        ewmAdmittedTotal: w?.ewm_admitted_total ?? w?.upload?.assets_loaded ?? null,
        ewmFirstPaintIds: Array.isArray(w?.ewm_first_paint_ids) ? w.ewm_first_paint_ids.length : null,
        webgl2:
          w?.webgl2 ||
          (selected_backend === "webgl2"
            ? { meshesUploaded, placementsSubmitted, framesRendered }
            : null),
        webgl2MeshCount: webgl2State ? webgl2State.meshes.size : meshesUploaded,
        webgl2PlacementCount: webgl2State ? webgl2State.placements.length : placementsSubmitted,
        frameSamples: Math.max(Number(w?.frame_timing?.sample_count ?? 0), framesRendered),
        ewmCatchment: w?.ewm_catchment || null,
      };
    });

    const errorConsoles = consoleLogs.filter((c) => c.type === "error");
    const errorConsoleCount = errorConsoles.length;
    const selected_backend = state.selected_backend;
    const requested_backend = requestedBackend;

    // Strict fail-closed assertions (GATE-01, GATE-02, GATE-04, MOCK-07..10, ENF-03, ENF-05)
    assert.ok(
      !state.error,
      `[${name}] window.__webizenNativeWorld.error reported fatal failure: ${state.error}`
    );
    bump();
    assert.deepEqual(pageErrors, [], `[${name}] uncaught page errors: ${pageErrors.join("; ")}`);
    bump();
    assert.equal(
      errorConsoleCount,
      0,
      `[${name}] console.error count=${errorConsoleCount}: ${JSON.stringify(errorConsoles.slice(0, 5))}`
    );
    bump();
    assert.equal(
      httpErrors.length,
      0,
      `[${name}] HTTP >= 400 responses: ${JSON.stringify(httpErrors.slice(0, 10))}`
    );
    bump();
    assert.equal(
      selected_backend,
      requested_backend,
      `[${name}] selected_backend (${selected_backend}) !== requested_backend (${requested_backend})`
    );
    bump();

    assertRealRenderedScene(`${name}:before`, beforeStats, bump);
    assertRealRenderedScene(`${name}:after`, screenshotStats, bump);

    assert.ok(
      diff_ratio >= DIFF_RATIO_THRESHOLD,
      `[${name}] post-input framebuffer diff_ratio (${diff_ratio}) < ${DIFF_RATIO_THRESHOLD}`
    );
    bump();

    // Live camera deltas without ?diag=1
    assert.ok(camBefore && camAfter, `[${name}] live window.__webizenNativeWorld.camera missing without ?diag=1`);
    assert.ok(
      cameraDeltas.yaw > 1e-4 && cameraDeltas.pitch > 1e-4 && cameraDeltas.zoom > 1e-4 && cameraDeltas.target > 1e-4,
      `[${name}] expected live camera yaw/pitch/zoom/target deltas without ?diag=1, got ${JSON.stringify(cameraDeltas)}`
    );
    bump();

    // Hardware adapter & 60 FPS floor (strict fail-closed on SwiftShader/llvmpipe)
    const isSoftware = SOFTWARE_ADAPTER_RE.test(gpuProbe.adapterString);
    recordCheck(waveResults, `${name}:hardware_adapter`, !isSoftware, `adapter=${gpuProbe.adapterString || "unknown"}`);
    recordCheck(waveResults, `${name}:fps_60`, gpuProbe.fps_avg >= MIN_HARDWARE_FPS, `fps_avg=${gpuProbe.fps_avg} < ${MIN_HARDWARE_FPS}`);
    recordCheck(waveResults, `${name}:cooked_10d_meshes`, gpuProbe.cooked_10d_meshes > 0, `cooked_10d_meshes=${gpuProbe.cooked_10d_meshes}`);
    recordCheck(waveResults, `${name}:palette_uploads`, gpuProbe.palette_uploads > 0, `palette_uploads=${gpuProbe.palette_uploads}`);
    recordCheck(waveResults, `${name}:m64_cells`, gpuProbe.m64_cells > 0, `m64_cells=${gpuProbe.m64_cells}`);
    recordCheck(waveResults, `${name}:bone_stretch`, gpuProbe.bone_stretch > 0 && gpuProbe.bone_stretch <= 1.15, `bone_stretch=${gpuProbe.bone_stretch}`);
    recordCheck(waveResults, `${name}:field_guide_populated`, gpuProbe.field_guide_count > 0, `field_guide_count=${gpuProbe.field_guide_count}`);
    if (interactMobile && mobileChecks) {
      recordCheck(
        waveResults,
        `${name}:mobile_hud_chrome_lt_25pct`,
        mobileChecks.hudChromeAreaRatio < 0.25,
        `hudChromeAreaRatio=${mobileChecks.hudChromeAreaRatio}`
      );
    }

    assert.equal(
      eviction.supported,
      true,
      `[${name}] evictLru() hook missing on active runtime`
    );
    bump();
    assert.ok(
      eviction.afterEvicted > eviction.beforeEvicted,
      `[${name}] evictLru() did not advance evicted count (${eviction.beforeEvicted} -> ${eviction.afterEvicted})`
    );
    bump();

    if (requested_backend === "webgl2") {
      assert.ok(
        (state.webgl2?.meshesUploaded ?? 0) > 0,
        `[${name}] meshesUploaded === 0 on WebGL2 profile (MOCK-07)`
      );
      bump();
      assert.ok(
        (state.webgl2?.placementsSubmitted ?? 0) > 0,
        `[${name}] placementsSubmitted === 0 on WebGL2 profile (MOCK-07)`
      );
      bump();
    } else {
      assert.ok((state.frameSamples ?? 0) >= 4, `[${name}] expected >= 4 WebGPU frames`);
      bump();
    }

    assert.equal(
      externalRequests.length,
      0,
      `[${name}] external requests detected at end of run: ${JSON.stringify(externalRequests.slice(0, 10))}`
    );
    bump();

    const status206 = allResponses.filter((r) => r.status === 206).length;
    const status200 = allResponses.filter((r) => r.status === 200).length;

    return {
      profile: name,
      requested_backend,
      ...state,
      diff_ratio,
      cameraDeltas,
      gpuProbe,
      waveResults,
      externalRequests,
      eviction,
      mobileChecks,
      beforeScreenshot: beforeStem,
      screenshot: screenshotName,
      screenshotStats,
      networkSummary: {
        totalTracked: allResponses.length,
        status200,
        status206,
        httpErrors,
      },
      pageErrors,
      errorConsoleCount,
      errorConsoleSamples: errorConsoles.slice(0, 10),
      assertions_passed: assertionsPassed,
    };
  } finally {
    await browser.close();
  }
}

async function main() {
  fs.mkdirSync(EVIDENCE_DIR, { recursive: true });
  const port = Number(process.env.WEBIZEN_EWM_V2_PORT || (await reserveEphemeralPort()));
  const baseUrl = `http://127.0.0.1:${port}`;
  const serverArgs = [path.join(ROOT, "tooling", "world_server.py"), "--port", String(port)];
  if (process.env.WEBIZEN_WITH_SYNTH !== "1") {
    serverArgs.push("--static-only");
  }
  const server = spawn(resolvePythonCommand(), serverArgs, {
    cwd: ROOT,
    env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" },
    stdio: ["ignore", "pipe", "pipe"],
  });

  let serverStderr = "";
  server.stderr.on("data", (d) => {
    serverStderr += d.toString();
  });

  try {
    await waitForHttpReady(baseUrl, 20000);

    // 1. Desktop WebGPU (Vulkan / Lavapipe fallback; strict selected_backend === "webgpu")
    const p1 = await runProfile({
      name: "desktop-webgpu",
      baseUrl,
      requestedBackend: "webgpu",
      launchArgs: WEBGPU_LAUNCH_ARGS,
      launchEnv: webgpuLaunchEnv(),
      contextOptions: { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 },
      screenshotName: "01-desktop-webgpu.png",
    });

    // 2. Desktop Forced WebGL2 (`--disable-features=WebGPU` + `&backend=webgl2`)
    const p2 = await runProfile({
      name: "desktop-webgl2",
      baseUrl,
      requestedBackend: "webgl2",
      launchArgs: WEBGL2_LAUNCH_ARGS,
      launchEnv: { ...process.env },
      contextOptions: { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 },
      screenshotName: "02-desktop-webgl2.png",
    });

    // 3. Mobile Emulation Forced WebGL2 (390x844, DPR 2, hasTouch: true)
    const p3 = await runProfile({
      name: "mobile-webgl2",
      baseUrl,
      requestedBackend: "webgl2",
      launchArgs: WEBGL2_LAUNCH_ARGS,
      launchEnv: { ...process.env },
      contextOptions: {
        viewport: { width: 390, height: 844 },
        deviceScaleFactor: 2,
        isMobile: true,
        hasTouch: true,
        userAgent:
          "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36",
      },
      screenshotName: "03-mobile-webgl2.png",
      interactMobile: true,
    });

    const totalAssertions = p1.assertions_passed + p2.assertions_passed + p3.assertions_passed;
    assert.ok(totalAssertions >= 1, "Expected assertions_passed >= 1");

    const wasm_sha256 = computeWasmSha256();
    const rawGithubCartridgeHits = scanCartridgesForRawGithub();
    const rootWaveResults = [];
    recordCheck(
      rootWaveResults,
      "cartridges:zero_raw_githubusercontent",
      rawGithubCartridgeHits.length === 0,
      `hits=${JSON.stringify(rawGithubCartridgeHits)}`
    );
    const wave_failures = [
      ...rootWaveResults.filter((r) => !r.passed),
      ...p1.waveResults.filter((r) => !r.passed),
      ...p2.waveResults.filter((r) => !r.passed),
      ...p3.waveResults.filter((r) => !r.passed),
    ];

    const report = {
      schema: "webizen.ewm-v2.dual-backend-receipt/v1",
      timestamp: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      wasm_sha256,
      gate_wave0_mode: GATE_WAVE0,
      strict_mode: STRICT_MODE,
      min_hardware_fps: MIN_HARDWARE_FPS,
      raw_github_cartridge_hits: rawGithubCartridgeHits,
      wave_checks: rootWaveResults,
      wave_failures,
      serverUrl: baseUrl,
      assertions_passed: totalAssertions,
      profiles: [p1, p2, p3],
    };
    const outPath = path.join(EVIDENCE_DIR, "telemetry.json");
    fs.writeFileSync(outPath, JSON.stringify(report, null, 2));
    console.log("Wrote telemetry to", outPath);
    for (const p of report.profiles) {
      console.log(
        `[${p.profile}] backend=${p.selected_backend} diff=${p.diff_ratio} evicted=${p.eviction.beforeEvicted}->${p.eviction.afterEvicted} assertions=${p.assertions_passed} 206=${p.networkSummary.status206}`
      );
    }
  } finally {
    server.kill("SIGTERM");
    if (serverStderr) {
      fs.writeFileSync(path.join(EVIDENCE_DIR, "server-stderr.log"), serverStderr.slice(-16000));
    }
  }
}

main().catch((err) => {
  console.error("EWM v2 dual-backend verification failed:", err);
  process.exitCode = 1;
});
