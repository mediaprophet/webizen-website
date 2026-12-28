// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Wave 2 CP-2 / HG-1 live browser verification across WebGPU, WebGL2, and 4 viewports.
// Zero route-interception monkey-patching. Captures PNGs + JSON receipt with art_approval=PENDING_HUMAN_REVIEW.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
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
const CHROME_PATH = resolveChromeExecutable();
const OUT_DIR = path.join(ROOT, "artifacts", "overnight-review", "wave-2");

function pngStats(buf) {
  const png = PNG.sync.read(buf);
  const total = png.width * png.height;
  let sum = 0;
  let sumSq = 0;
  const unique = new Set();
  for (let i = 0; i < png.data.length; i += 4) {
    const r = png.data[i];
    const g = png.data[i + 1];
    const b = png.data[i + 2];
    const y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    sum += y;
    sumSq += y * y;
    unique.add((r << 16) | (g << 8) | b);
  }
  const meanLuma = sum / total;
  const stdLuma = Math.sqrt(Math.max(0, sumSq / total - meanLuma * meanLuma));
  return {
    width: png.width,
    height: png.height,
    meanLuma: Number(meanLuma.toFixed(2)),
    stdLuma: Number(stdLuma.toFixed(2)),
    uniqueColors: unique.size,
  };
}

function centerCropStats(buf, x0 = 120, y0 = 180, x1 = 1020, y1 = 650) {
  const png = PNG.sync.read(buf);
  const cx0 = Math.max(0, Math.min(png.width - 1, x0));
  const cy0 = Math.max(0, Math.min(png.height - 1, y0));
  const cx1 = Math.max(cx0 + 1, Math.min(png.width, x1));
  const cy1 = Math.max(cy0 + 1, Math.min(png.height, y1));
  const total = (cx1 - cx0) * (cy1 - cy0);
  let sum = 0;
  let sumSq = 0;
  const unique = new Set();
  for (let y = cy0; y < cy1; y++) {
    for (let x = cx0; x < cx1; x++) {
      const i = (y * png.width + x) * 4;
      const r = png.data[i];
      const g = png.data[i + 1];
      const b = png.data[i + 2];
      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      sum += lum;
      sumSq += lum * lum;
      unique.add((r << 16) | (g << 8) | b);
    }
  }
  const meanLuma = sum / total;
  const stdLuma = Math.sqrt(Math.max(0, sumSq / total - meanLuma * meanLuma));
  return {
    crop: [cx0, cy0, cx1, cy1],
    meanLuma: Number(meanLuma.toFixed(2)),
    stdLuma: Number(stdLuma.toFixed(2)),
    uniqueColors: unique.size,
  };
}

async function waitForWorldReady(page, timeoutMs = 45000) {
  const deadline = Date.now() + timeoutMs;
  let lastState = null;
  while (Date.now() < deadline) {
    const state = await page.evaluate(() => {
      const w = window.__webizenNativeWorld;
      return {
        ready: Boolean(w && Number(w.frames || 0) >= 2 && (w.backend || w.renderer)),
        err: w?.error || null,
        frames: Number(w?.frames || 0),
        backend: w?.backend || w?.renderer || null,
      };
    });
    lastState = state;
    if (state.err) throw new Error(`World error: ${state.err}`);
    if (state.ready) return state;
    await page.waitForTimeout(300);
  }
  throw new Error(`Timed out waiting for __webizenNativeWorld >= 2 frames (last=${JSON.stringify(lastState)})`);
}

async function waitForCatchmentReady(page, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const st = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || {};
      const ss = window.__webizenStreamStats || {};
      const euc = Array.isArray(w.upload?.parts)
        ? w.upload.parts.filter((p) => String(p.id || "").toLowerCase().includes("eucalypt")).length
        : 0;
      const n3 = document.getElementById("qualia-diagnostic-timeline-n3")?.textContent || "";
      return {
        euc,
        partsCount: Array.isArray(w.upload?.parts) ? w.upload.parts.length : 0,
        workerActive: Boolean(ss.worker_active),
        workerScope: ss.worker_scope || null,
        hasN3: n3.includes("ShaderBound"),
      };
    });
    if (st.workerActive && st.workerScope === "WorkerGlobalScope" && st.euc >= 2 && st.hasN3) return st;
    await page.waitForTimeout(400);
  }
  return page.evaluate(() => {
    const w = window.__webizenNativeWorld || {};
    const ss = window.__webizenStreamStats || {};
    const euc = Array.isArray(w.upload?.parts)
      ? w.upload.parts.filter((p) => String(p.id || "").toLowerCase().includes("eucalypt")).length
      : 0;
    const n3 = document.getElementById("qualia-diagnostic-timeline-n3")?.textContent || "";
    return {
      euc,
      partsCount: Array.isArray(w.upload?.parts) ? w.upload.parts.length : 0,
      workerActive: Boolean(ss.worker_active),
      workerScope: ss.worker_scope || null,
      hasN3: n3.includes("ShaderBound"),
    };
  });
}

async function measureHudOverlap(page) {
  return page.evaluate(() => {
    const selectors = [
      "body > header",
      "#native-explore-dock",
      "#webizen-explorer-bar",
      "#native-mode-bar",
      "#native-compass-scale",
      "#native-minimap",
      "#native-help-toggle",
      "#native-world-status",
      "#native-touch-joystick",
      "#native-time-bar",
      "#native-controls",
      "#native-asset-pill",
      "#native-vehicle-cluster",
      "#native-fallback",
      "#native-play-toolbox",
    ];
    const visible = [];
    for (const sel of selectors) {
      const el = document.querySelector(sel);
      if (!el) continue;
      const cs = getComputedStyle(el);
      if (cs.display === "none" || cs.visibility === "hidden" || Number(cs.opacity) === 0) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 2 || r.height < 2) continue;
      visible.push({ sel, l: r.left, t: r.top, r: r.right, b: r.bottom });
    }
    const pairs = [];
    let totalOverlapPx2 = 0;
    for (let i = 0; i < visible.length; i++) {
      for (let j = i + 1; j < visible.length; j++) {
        const a = visible[i];
        const b = visible[j];
        const elA = document.querySelector(a.sel);
        const elB = document.querySelector(b.sel);
        if (elA && elB && (elA.contains(elB) || elB.contains(elA))) continue;
        const w = Math.max(0, Math.min(a.r, b.r) - Math.max(a.l, b.l));
        const h = Math.max(0, Math.min(a.b, b.b) - Math.max(a.t, b.t));
        const area = w * h;
        if (area > 1) {
          totalOverlapPx2 += area;
          pairs.push({ a: a.sel, b: b.sel, areaPx2: Math.round(area) });
        }
      }
    }
    return { totalOverlapPx2: Math.round(totalOverlapPx2), pairs, visibleCount: visible.length };
  });
}

async function runDesktopProfile(baseUrl, backend, launchArgs, launchEnv) {
  let assertions = 0;
  const bump = () => { assertions += 1; };
  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: launchArgs,
    env: launchEnv,
  });
  const consoleErrors = [];
  const pageErrors = [];
  const httpErrors = [];
  try {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    await page.addInitScript(() => {
      if (typeof GPUAdapter !== "undefined" && GPUAdapter.prototype.requestDevice) {
        const origReq = GPUAdapter.prototype.requestDevice;
        GPUAdapter.prototype.requestDevice = async function (...args) {
          const dev = await origReq.apply(this, args);
          window.__cp2LastGpuDevice = dev;
          return dev;
        };
      }
    });
    page.on("pageerror", (e) => pageErrors.push(e.message));
    page.on("console", (m) => {
      if (m.type() === "error") consoleErrors.push(m.text());
    });
    page.on("response", (r) => {
      if (r.status() >= 400) httpErrors.push({ url: r.url(), status: r.status() });
    });

    const url = `${baseUrl}/?backend=${backend}`;
    await page.goto(url, { waitUntil: "domcontentloaded", timeout: 45000 });
    await waitForWorldReady(page, 60000);
    await waitForCatchmentReady(page, 75000);
    await page.waitForTimeout(1200);

    const shot1440 = await page.screenshot({
      path: path.join(OUT_DIR, `${backend}-1440x900.png`),
      fullPage: false,
    });
    const stats1440 = pngStats(shot1440);
    const info = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || {};
      const ss = window.__webizenStreamStats || {};
      const sp = window.__webizenShaderPipeline || w.shader_pipeline || {};
      const pill = document.getElementById("native-asset-pill");
      const pillHidden = !pill || getComputedStyle(pill).display === "none" || pill.hidden;
      const n3El = document.getElementById("qualia-diagnostic-timeline-n3");
      const n3Text = n3El ? n3El.textContent || "" : "";
      const instCount = Number(w.instances?.source_instances ?? w.instances?.placed_instances ?? 0);
      const partIds = Array.isArray(w.upload?.parts) ? w.upload.parts.map((p) => String(p.id || "")) : [];
      const eucalyptusCount = partIds.filter((id) => id.toLowerCase().includes("eucalypt")).length;
      const statusText = document.getElementById("native-world-status")?.textContent || "";
      const bodyText = document.body?.innerText || "";
      return {
        selected_backend: w.backend || w.renderer || null,
        worker_scope: ss.worker_scope || null,
        worker_active: Boolean(ss.worker_active),
        worker_status: ss.worker_status || "",
        hasWorkerActiveText: bodyText.includes("Web Worker: active") || ss.worker_active === true,
        shader_pipeline: sp,
        pillHidden,
        n3Text,
        instCount,
        partIds,
        eucalyptusCount,
        statusText,
        vibeHud: window.__webizenVibeHudLayout || null,
        cameraBefore: w.camera || null,
        shadowFlag: Boolean(sp.shadows_active || sp.sun_shadow_wgsl || sp.shadows_enabled || w.presentation_settings?.soft_directional_shadows !== false),
      };
    });

    assert.equal(httpErrors.length, 0, `[${backend}] HTTP errors: ${JSON.stringify(httpErrors)}`); bump();
    assert.equal(pageErrors.length, 0, `[${backend}] pageErrors: ${JSON.stringify(pageErrors)}`); bump();
    assert.equal(consoleErrors.length, 0, `[${backend}] consoleErrors: ${JSON.stringify(consoleErrors.slice(0, 5))}`); bump();
    assert.equal(info.selected_backend, backend, `[${backend}] backend mismatch: ${info.selected_backend}`); bump();
    assert.equal(info.worker_scope, "WorkerGlobalScope", `[${backend}] worker_scope expected WorkerGlobalScope, got ${info.worker_scope}`); bump();
    assert.equal(info.worker_active, true, `[${backend}] worker_active must be true`); bump();
    assert.ok(info.eucalyptusCount >= 2 && info.partIds.length >= 6, `[${backend}] expected streamed eucalyptusCount >= 2 & partIds >= 6, got euc=${info.eucalyptusCount} parts=${info.partIds.length}`); bump();
    assert.ok(stats1440.meanLuma >= 20 && stats1440.stdLuma > 8 && stats1440.uniqueColors >= 256,
      `[${backend}] non-daylight/flat frame: ${JSON.stringify(stats1440)}`); bump();
    assert.ok(info.pillHidden, `[${backend}] #native-asset-pill must be hidden without ?diag=1`); bump();
    assert.ok(info.shadowFlag, `[${backend}] shadows expected enabled`); bump();
    assert.equal(info.vibeHud?.engine, "vibescript-0.2", `[${backend}] VibeScript HUD layout missing: ${JSON.stringify(info.vibeHud)}`); bump();
    assert.ok(Number(info.vibeHud?.patch_count || 0) >= 20, `[${backend}] VibeScript HUD patch_count too low: ${JSON.stringify(info.vibeHud)}`); bump();

    const boundMatches = info.n3Text.match(/<qualia:\/\/diagnostics\/event\/\d+>\s+a\s+diag:ShaderBound[\s\S]*?\s\./g) || [];
    assert.ok(boundMatches.length > 0, `[${backend}] #qualia-diagnostic-timeline-n3 missing ShaderBound entries`); bump();
    if (backend === "webgl2") {
      const badWgsl = boundMatches.filter((line) => line.includes(".wgsl") && !line.includes("glsl_es300"));
      assert.equal(badWgsl.length, 0, `[webgl2] ShaderBound leaked .wgsl: ${JSON.stringify(badWgsl)}`); bump();
      const badArchetypes = (info.n3Text.match(/diag:shaderPipeline\s+"[^"]*"/g) || []).filter((s) => s.includes(".wgsl") && !s.includes("glsl_es300"));
      assert.equal(badArchetypes.length, 0, `[webgl2] ResidentArchetype leaked .wgsl: ${JSON.stringify(badArchetypes)}`); bump();
      assert.equal(info.shader_pipeline.mesh_wgsl, false, `[webgl2] shader_pipeline.mesh_wgsl must be false on WebGL2`); bump();
    } else {
      assert.equal(info.shader_pipeline.mesh_wgsl, true, `[webgpu] shader_pipeline.mesh_wgsl must be true on WebGPU`); bump();
    }

    const overlap1440 = await measureHudOverlap(page);
    assert.equal(overlap1440.totalOverlapPx2, 0, `[${backend}] 1440x900 HUD overlap: ${JSON.stringify(overlap1440)}`); bump();

    // Test 1024x768 overlap + save PNG
    await page.setViewportSize({ width: 1024, height: 768 });
    await page.waitForTimeout(500);
    await page.screenshot({ path: path.join(OUT_DIR, `${backend}-1024x768.png`), fullPage: false });
    const overlap1024 = await measureHudOverlap(page);
    assert.equal(overlap1024.totalOverlapPx2, 0, `[${backend}] 1024x768 HUD overlap: ${JSON.stringify(overlap1024)}`); bump();
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.waitForTimeout(300);

    // Clean view toggle hides drawers/minimap
    const cleanBtn = page.locator("#native-clean-view-toggle");
    if ((await cleanBtn.count()) > 0) {
      await cleanBtn.click();
      await page.waitForTimeout(250);
      const cleanActive = await page.evaluate(() => document.documentElement.classList.contains("clean-view"));
      assert.equal(cleanActive, true, `[${backend}] clean-view class did not activate`); bump();
      await cleanBtn.click();
      await page.waitForTimeout(200);
    }

    // Q descend, E once, Right-Drag camera look, then close any opened toolbox with Escape
    await page.mouse.move(720, 450);
    const beforeLook = await page.screenshot({ fullPage: false });
    await page.mouse.down({ button: "right" });
    await page.mouse.move(860, 420, { steps: 6 });
    await page.mouse.up({ button: "right" });
    await page.keyboard.down("q");
    await page.waitForTimeout(450);
    await page.keyboard.up("q");
    await page.keyboard.press("e");
    await page.waitForTimeout(450);
    const afterLook = await page.screenshot({ fullPage: false });
    const inputDiff = Number(computePngBufferDiffRatio(beforeLook, afterLook).toFixed(5));
    assert.ok(inputDiff >= 0.002, `[${backend}] Q/E/Right-Drag diff too small: ${inputDiff}`); bump();
    await page.keyboard.press("Escape");
    await page.waitForTimeout(250);
    await page.evaluate(() => {
      const tb = document.getElementById("native-play-toolbox");
      if (tb && !tb.hidden) {
        const closeBtn = tb.querySelector("button[aria-label*='Close'], button.close, .close-btn");
        if (closeBtn) closeBtn.click();
        else tb.setAttribute("hidden", "");
      }
    });
    await page.waitForTimeout(150);

    // Context-loss fault injection & recovery check
    let recoveryCheck = { injected: false, recovered: false, refCellPanic: false };
    const framesBeforeLoss = await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
    const recoveryBefore = await page.evaluate(async (activeBackend) => {
      const c = document.getElementById("native-world");
      if (!c) return { ok: false, reason: "no-canvas" };
      if (activeBackend === "webgpu" && window.__cp2LastGpuDevice && typeof window.__cp2LastGpuDevice.destroy === "function") {
        window.__cp2LastGpuDevice.destroy();
        return { ok: true, mode: "webgpu-device-destroy" };
      }
      if (activeBackend === "webgl2") {
        const gl = c.getContext("webgl2");
        if (gl) {
          const ext = gl.getExtension("WEBGL_lose_context");
          if (ext) {
            ext.loseContext();
            await new Promise((r) => setTimeout(r, 400));
            ext.restoreContext();
            return { ok: true, mode: "webgl2" };
          }
        }
      }
      c.dispatchEvent(new Event("webglcontextlost", { bubbles: true, cancelable: true }));
      await new Promise((r) => setTimeout(r, 250));
      c.dispatchEvent(new Event("webglcontextrestored", { bubbles: true }));
      return { ok: true, mode: "event" };
    }, backend);
    recoveryCheck.injected = recoveryBefore.ok;
    for (let i = 0; i < 6; i++) {
      await page.mouse.move(620 + i * 30, 420 + (i % 2) * 18);
      await page.waitForTimeout(150);
    }
    const recDeadline = Date.now() + 90000;
    let recoveredFrames = framesBeforeLoss;
    while (Date.now() < recDeadline) {
      const st = await page.evaluate(() => ({
        frames: Number(window.__webizenNativeWorld?.frames || 0),
        recovering: Boolean(window.__webizenGraphics?.recovery_in_flight),
      }));
      recoveredFrames = st.frames;
      if (!st.recovering && st.frames >= framesBeforeLoss + 2) break;
      await page.waitForTimeout(400);
    }
    const afterRecBuf = await page.screenshot({
      path: path.join(OUT_DIR, `${backend}-post-recovery.png`),
      fullPage: false,
    });
    const recStats = pngStats(afterRecBuf);
    const recCenter = centerCropStats(afterRecBuf, 120, 180, 1020, 650);
    const overlapPostRecovery = await measureHudOverlap(page);
    const refCellPanic = pageErrors.concat(consoleErrors).some((s) =>
      String(s).toLowerCase().includes("already borrowed") || String(s).toLowerCase().includes("refcell")
    );
    recoveryCheck = {
      injected: recoveryBefore.ok,
      mode: recoveryBefore.mode || null,
      framesBeforeLoss,
      recoveredFrames,
      refCellPanic,
      overlapPostRecovery,
      postRecoveryStats: recStats,
      postRecoveryCenter: recCenter,
      recovered:
        !refCellPanic &&
        recoveredFrames >= framesBeforeLoss + 2 &&
        recCenter.stdLuma > 8 &&
        recCenter.uniqueColors >= 500,
    };
    assert.equal(refCellPanic, false, `[${backend}] RefCell borrow panic after context loss!`); bump();
    assert.equal(pageErrors.length, 0, `[${backend}] post-recovery pageErrors: ${JSON.stringify(pageErrors)}`); bump();
    assert.equal(consoleErrors.length, 0, `[${backend}] post-recovery consoleErrors: ${JSON.stringify(consoleErrors.slice(0, 5))}`); bump();
    assert.ok(recoveredFrames >= framesBeforeLoss + 2, `[${backend}] RAF froze after recovery: ${framesBeforeLoss} -> ${recoveredFrames}`); bump();
    assert.equal(overlapPostRecovery.totalOverlapPx2, 0, `[${backend}] post-recovery HUD overlap: ${JSON.stringify(overlapPostRecovery)}`); bump();
    assert.equal(recoveryCheck.recovered, true, `[${backend}] flat/empty 3D center after recovery: ${JSON.stringify(recCenter)}`); bump();

    return {
      backend,
      stats1440,
      info,
      overlap1440,
      overlap1024,
      inputDiff,
      recoveryCheck,
      httpErrors,
      pageErrors,
      consoleErrors: consoleErrors.slice(0, 10),
      assertions,
    };
  } finally {
    await browser.close();
  }
}

async function runMobileProfile(baseUrl, width, height, tag) {
  let assertions = 0;
  const bump = () => { assertions += 1; };
  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: WEBGL2_LAUNCH_ARGS,
    env: { ...process.env },
  });
  const pageErrors = [];
  const httpErrors = [];
  try {
    const ctx = await browser.newContext({
      viewport: { width, height },
      deviceScaleFactor: 2,
      isMobile: true,
      hasTouch: true,
    });
    const page = await ctx.newPage();
    page.on("pageerror", (e) => pageErrors.push(e.message));
    page.on("response", (r) => {
      if (r.status() >= 400) httpErrors.push({ url: r.url(), status: r.status() });
    });
    await page.goto(`${baseUrl}/?backend=webgl2`, { waitUntil: "domcontentloaded", timeout: 45000 });
    await waitForWorldReady(page, 90000);
    await page.waitForTimeout(2000);
    const shot = await page.screenshot({ path: path.join(OUT_DIR, `mobile-${tag}.png`), fullPage: false });
    const stats = pngStats(shot);
    const overlap = await measureHudOverlap(page);
    const mobileButtons = await page.evaluate(() => {
      const sound = document.getElementById("native-sound-toggle");
      const clean = document.getElementById("native-clean-view-toggle");
      const vis = (el) => {
        if (!el) return false;
        const cs = getComputedStyle(el);
        const r = el.getBoundingClientRect();
        return (
          cs.display !== "none" &&
          cs.visibility !== "hidden" &&
          r.width >= 16 &&
          r.height >= 16 &&
          r.left >= 0 &&
          r.top >= 0 &&
          r.right <= window.innerWidth + 1 &&
          r.bottom <= window.innerHeight + 1
        );
      };
      const dock = document.getElementById("native-explore-dock");
      const exp = document.getElementById("webizen-explorer-bar");
      const dockOverflow = dock ? dock.scrollWidth - dock.clientWidth : 0;
      const expOverflow = exp ? exp.scrollWidth - exp.clientWidth : 0;
      return {
        soundVisible: vis(sound),
        cleanVisible: vis(clean),
        dockOverflow,
        expOverflow,
        vibeHud: window.__webizenVibeHudLayout || null,
        hasVibeStylesheet: Boolean(document.getElementById("webizen-vibe-stylesheet")),
        legacyStyleCount: ["native-v034-hud-layout", "webizen-v034r7-responsive", "history-dossier-responsive-style", "native-asset-hud-style"]
          .filter((id) => Boolean(document.getElementById(id))).length,
      };
    });
    assert.equal(httpErrors.length, 0, `[mobile-${tag}] HTTP errors: ${JSON.stringify(httpErrors)}`); bump();
    assert.equal(pageErrors.length, 0, `[mobile-${tag}] pageErrors: ${JSON.stringify(pageErrors)}`); bump();
    assert.equal(overlap.totalOverlapPx2, 0, `[mobile-${tag}] HUD overlap: ${JSON.stringify(overlap)}`); bump();
    assert.equal(mobileButtons.soundVisible, true, `[mobile-${tag}] Sound button clipped/hidden: ${JSON.stringify(mobileButtons)}`); bump();
    assert.equal(mobileButtons.cleanVisible, true, `[mobile-${tag}] Clean View button clipped/hidden: ${JSON.stringify(mobileButtons)}`); bump();
    assert.equal(mobileButtons.vibeHud?.engine, "vibescript-0.2", `[mobile-${tag}] VibeScript HUD layout missing: ${JSON.stringify(mobileButtons.vibeHud)}`); bump();
    assert.ok(Number(mobileButtons.vibeHud?.patch_count || 0) >= 20, `[mobile-${tag}] VibeScript HUD patch_count too low: ${JSON.stringify(mobileButtons.vibeHud)}`); bump();
    assert.ok(Number(mobileButtons.vibeHud?.stylesheet_rules || 0) >= 25, `[mobile-${tag}] VibeScript stylesheet_rules too low: ${JSON.stringify(mobileButtons.vibeHud)}`); bump();
    assert.equal(mobileButtons.hasVibeStylesheet, true, `[mobile-${tag}] Missing #webizen-vibe-stylesheet`); bump();
    assert.equal(mobileButtons.legacyStyleCount, 0, `[mobile-${tag}] Found legacy hardcoded <style> tags`); bump();
    assert.ok(mobileButtons.dockOverflow <= 2 && mobileButtons.expOverflow <= 2,
      `[mobile-${tag}] horizontal bar clipping detected: ${JSON.stringify(mobileButtons)}`); bump();
    return { tag, width, height, stats, overlap, mobileButtons, httpErrors, pageErrors, assertions };
  } finally {
    await browser.close();
  }
}

async function main() {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const port = await reserveEphemeralPort();
  const baseUrl = `http://127.0.0.1:${port}`;
  const server = spawn(resolvePythonCommand(), [path.join(ROOT, "tooling", "world_server.py"), "--port", String(port), "--static-only"], {
    cwd: ROOT,
    stdio: "ignore",
  });
  try {
    await waitForHttpReady(baseUrl, 20000);
    const webgpu = await runDesktopProfile(baseUrl, "webgpu", WEBGPU_LAUNCH_ARGS, webgpuLaunchEnv());
    const webgl2 = await runDesktopProfile(baseUrl, "webgl2", WEBGL2_LAUNCH_ARGS, { ...process.env });
    const mobPort = await runMobileProfile(baseUrl, 390, 844, "390x844");
    const mobLand = await runMobileProfile(baseUrl, 844, 390, "844x390");
    const receipt = {
      schema: "webizen.wave2-cp2.hg1-receipt/v1",
      timestamp: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      assertions_passed: webgpu.assertions + webgl2.assertions + mobPort.assertions + mobLand.assertions,
      profiles: { webgpu, webgl2, mobile_portrait: mobPort, mobile_landscape: mobLand },
    };
    const outJson = path.join(OUT_DIR, "wave-2-cp2-receipt.json");
    fs.writeFileSync(outJson, JSON.stringify(receipt, null, 2));
    console.log("Wrote CP-2 receipt to", outJson, "assertions_passed=", receipt.assertions_passed);
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((err) => {
  console.error("Wave 2 CP-2 verification failed:", err);
  process.exitCode = 1;
});
