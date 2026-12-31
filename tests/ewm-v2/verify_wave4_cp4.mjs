// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Wave 4 CP-4 / HG-3 live browser verifier across WebGPU and WebGL2 (zero vacuous skips, zero route mocks):
// - Pre-consent external HTTP request gate (0 external requests on boot)
// - 64 Hz physics (__webizenPhysicsTelemetry: total_substeps > 0, bvh_triangles > 0)
// - Live 6-DOF vehicle driving (__webizenVehiclePhysics: last_substeps > 0, drive_simulation_vibe_evaluated,
//   speed_kmh > 0, wheel spin/steer, driveDiff > 0.002), 0 m cockpit lag (__webizenCameraTelemetry), dismount
// - Explorer 13/13 IK & clean `head` reset on vehicle exit (explorer_vehicle_exit_resets >= 1)
// - >= 50 animated SKL2 crowd benchmark (WebGPU SSBO & WebGL2 RGBA32F 256x32, gpu_skinning_active === true,
//   cpu_skinning_fallback === false, cpu_uploaded_vertices === 0, crowdDiff > 0.0005, live FPS asserted)
// - Pure RAF-driven 60 Hz EthologyMobScheduler, real DEM OwnedNavMesh3D, monaro_flora gusts, GPU wind uploads
// - Real Rhizosphere X-Ray: BOTH negative missing-asset fail-visible path AND positive VerifiedSha256 mount
// - Live GPU-wired 5-scale peelable PO:/UBERON:/FMA: anatomy (applied_to_portal === true)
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
const OUT_DIR = path.join(ROOT, "artifacts", "overnight-review", "wave-4");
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
    const txt = fs.readFileSync(path.join(dir, name), "utf8");
    const count = (txt.match(/raw\.githubusercontent\.com/g) || []).length;
    if (count > 0) hits.push({ file: `data/ewm/cartridges/${name}`, count });
  }
  return hits;
}

function recordCheck(waveResults, name, passed, detail) {
  waveResults.push({ check: name, passed: Boolean(passed), detail });
  if (!passed) {
    if (STRICT_MODE) assert.fail(`[STRICT] ${name}: ${detail}`);
    else console.error(`[WAVE0-OPEN-FAILURE] ${name}: ${detail}`);
  }
}

// Real local in-repo eucalyptus-camaldulensis subterranean rhizosphere.10d (5,945 root tris) + .emf (0 external HTTP).
const LOCAL_RHIZO_10D_URL = "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-rhizosphere.10d";
const LOCAL_RHIZO_10D_SHA256 = "8eab281cbc594118419e18795923db7c8217ea6042e0f1da09fc87e91a57926e";
const LOCAL_RHIZO_EMF_URL = "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis-field.emf";

function isExternalUrl(rawUrl, baseUrl) {
  try {
    const u = new URL(rawUrl);
    if (u.protocol === "data:" || u.protocol === "blob:" || u.protocol === "about:") return false;
    return u.origin !== new URL(baseUrl).origin;
  } catch {
    return false;
  }
}

function pixelDiffRatio(bufA, bufB) {
  const a = PNG.sync.read(bufA);
  const b = PNG.sync.read(bufB);
  const w = Math.min(a.width, b.width);
  const h = Math.min(a.height, b.height);
  let diff = 0;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const ia = (y * a.width + x) * 4;
      const ib = (y * b.width + x) * 4;
      const d =
        Math.abs(a.data[ia] - b.data[ib]) +
        Math.abs(a.data[ia + 1] - b.data[ib + 1]) +
        Math.abs(a.data[ia + 2] - b.data[ib + 2]);
      if (d > 10) diff += 1;
    }
  }
  return w * h > 0 ? diff / (w * h) : 0;
}

async function waitForWorldReady(page, timeoutMs = 60000) {
  const deadline = Date.now() + timeoutMs;
  let last = null;
  while (Date.now() < deadline) {
    const state = await page.evaluate(() => {
      const w = window.__webizenNativeWorld;
      return {
        ready: Boolean(
          w &&
            Number(w.frames || 0) >= 2 &&
            (w.backend || w.renderer) &&
            typeof window.__webizenSpawnSkl2Crowd === "function" &&
            typeof window.__webizenGetEthologyTelemetry === "function" &&
            typeof window.__webizenSetRhizosphereXray === "function" &&
            typeof window.__webizenMountRhizosphereVerified === "function" &&
            typeof window.__webizenSetAnatomyPeel === "function"
        ),
        err: w?.error || null,
        frames: Number(w?.frames || 0),
        backend: w?.backend || w?.renderer || null,
      };
    });
    last = state;
    if (state.err) throw new Error(`World error: ${state.err}`);
    if (state.ready) return state;
    await page.waitForTimeout(250);
  }
  throw new Error(`Timed out waiting for world & Wave 4 hooks (last=${JSON.stringify(last)})`);
}

async function waitForFrames(page, minDelta = 3, timeoutMs = 15000) {
  const start = await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const cur = await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
    if (cur >= start + minDelta) return cur;
    await page.waitForTimeout(100);
  }
  return await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
}

async function measureRafFps(page, sampleFrames = 20) {
  return await page.evaluate(
    (n) =>
      new Promise((resolve) => {
        const times = [];
        let last = null;
        function step(now) {
          if (last !== null) {
            times.push(now - last);
          }
          last = now;
          if (times.length >= n) {
            const avgMs = times.reduce((a, b) => a + b, 0) / times.length;
            const maxMs = Math.max(...times);
            resolve({
              frames: times.length,
              avg_ms: Number(avgMs.toFixed(2)),
              max_ms: Number(maxMs.toFixed(2)),
              fps_avg: Number((1000 / Math.max(0.1, avgMs)).toFixed(1)),
              fps_min: Number((1000 / Math.max(0.1, maxMs)).toFixed(1)),
            });
          } else {
            requestAnimationFrame(step);
          }
        }
        requestAnimationFrame(step);
      }),
    sampleFrames
  );
}

async function measureHudOverlapPx2(page) {
  return await page.evaluate(() => {
    const nodes = Array.from(document.querySelectorAll(".native-pill, #native-world-status, #native-mode-bar button"))
      .map((el) => ({ r: el.getBoundingClientRect() }))
      .filter((x) => x.r.width > 1 && x.r.height > 1);
    let overlap = 0;
    for (let i = 0; i < nodes.length; i++) {
      for (let j = i + 1; j < nodes.length; j++) {
        const a = nodes[i].r;
        const b = nodes[j].r;
        const dx = Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left));
        const dy = Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
        overlap += dx * dy;
      }
    }
    return Number(overlap.toFixed(1));
  });
}

async function runBackendProfile(baseUrl, backend, launchArgs, launchEnv) {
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
  const externalRequests = [];
  const waveResults = [];

  try {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    page.on("request", (req) => {
      if (isExternalUrl(req.url(), baseUrl)) externalRequests.push({ method: req.method(), url: req.url() });
    });
    page.on("pageerror", (e) => pageErrors.push(e.message));
    page.on("console", (m) => { if (m.type() === "error") consoleErrors.push(m.text()); });
    page.on("response", (r) => { if (r.status() >= 400) httpErrors.push({ url: r.url(), status: r.status() }); });

    await page.goto(`${baseUrl}/?backend=${backend}&region=cotter`, {
      waitUntil: "domcontentloaded",
      timeout: 45000,
    });
    const ready = await waitForWorldReady(page, 60000);
    await page.waitForTimeout(600);
    assert.equal(externalRequests.length, 0, `[${backend}] pre-consent external requests: ${JSON.stringify(externalRequests)}`);
    bump();
    assert.equal(ready.backend, backend, `[${backend}] backend mismatch: ${ready.backend}`);
    bump();
    await waitForFrames(page, 4, 15000);

    // 1. Live camera deltas without ?diag=1 + 6-DOF vehicle driving, steering, wheel articulation, camera lag, HUD overlap & dismount
    const camBeforeDrive = await page.evaluate(() => {
      const c = window.__webizenNativeWorld?.camera;
      return c ? { yaw: Number(c.yaw), pitch: Number(c.pitch), zoom: Number(c.zoom), target: Array.isArray(c.target) ? [...c.target] : null } : null;
    });
    const driveBeforePath = path.join(OUT_DIR, `${backend}-drive-before.png`);
    const driveBeforeBuf = await page.screenshot({ path: driveBeforePath, fullPage: false });
    await page.evaluate(() => {
      window.dispatchEvent(new CustomEvent("webizen:drive-toggle", { detail: { active: true } }));
      if (typeof window.__webizenDriveInput === "function") {
        window.__webizenDriveInput({ active: true, camp_deployed: false, throttle: 0.85, brake: 0.0, steer: -0.75, handbrake: false });
      }
      window.dispatchEvent(new CustomEvent("webizen:pedal-input", { detail: { throttle: 0.85, steer: -0.75, brake: 0.0 } }));
    });
    await waitForFrames(page, 10, 15000);
    await page.waitForTimeout(650);
    const driveModeState = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || {};
      const c = w.camera;
      return {
        mode: w.movement_mode || w.mode || (document.getElementById("native-mode-drive")?.getAttribute("aria-pressed") === "true" ? "drive" : "unknown"),
        camera: c ? { yaw: Number(c.yaw), pitch: Number(c.pitch), zoom: Number(c.zoom), target: Array.isArray(c.target) ? [...c.target] : null } : null,
      };
    });
    assert.equal(driveModeState.mode, "drive", `[${backend}] expected driveState.mode === "drive", got ${driveModeState.mode}`);
    bump();
    const driveCamDelta =
      camBeforeDrive &&
      driveModeState.camera &&
      Array.isArray(camBeforeDrive.target) &&
      Array.isArray(driveModeState.camera.target)
        ? Math.hypot(
            driveModeState.camera.target[0] - camBeforeDrive.target[0],
            driveModeState.camera.target[1] - camBeforeDrive.target[1],
            driveModeState.camera.target[2] - camBeforeDrive.target[2]
          ) +
          Math.abs(driveModeState.camera.yaw - camBeforeDrive.yaw) +
          Math.abs(driveModeState.camera.pitch - camBeforeDrive.pitch) +
          Math.abs(driveModeState.camera.zoom - camBeforeDrive.zoom)
        : 0;
    recordCheck(
      waveResults,
      `${backend}:drive_camera_delta`,
      driveCamDelta > 1e-4,
      `driveCamDelta=${driveCamDelta}`
    );
    const driveAfterPath = path.join(OUT_DIR, `${backend}-drive-after.png`);
    const driveAfterBuf = await page.screenshot({ path: driveAfterPath, fullPage: false });
    const driveDiff = pixelDiffRatio(driveBeforeBuf, driveAfterBuf);
    assert.ok(driveDiff > 0.002, `[${backend}] expected visible drive pixel diff > 0.002, got ${driveDiff.toFixed(4)}`);
    bump();

    const hudOverlapPx2 = await measureHudOverlapPx2(page);
    assert.ok(hudOverlapPx2 <= 1.0, `[${backend}] HUD overlap detected: ${hudOverlapPx2} px^2`);
    bump();

    // Cycle to CockpitDriver and strictly assert SOTA-09 vehicle & camera telemetry (no silent skips!)
    await page.evaluate(() => {
      if (typeof window.__webizenSetCameraMode === "function") window.__webizenSetCameraMode("cockpit");
      window.dispatchEvent(new CustomEvent("webizen:drive-camera-toggle", { detail: { mode: "cockpit" } }));
    });
    await waitForFrames(page, 4, 15000);
    const cockpitPath = path.join(OUT_DIR, `${backend}-cockpit.png`);
    await page.screenshot({ path: cockpitPath, fullPage: false });

    const sota09Live = await page.evaluate(() => ({
      vehicle: window.__webizenVehiclePhysics || null,
      camera: window.__webizenCameraTelemetry || null,
    }));
    assert.ok(sota09Live.vehicle, `[${backend}] missing window.__webizenVehiclePhysics`);
    assert.ok(Number(sota09Live.vehicle.last_substeps || 0) > 0, `[${backend}] vehicle 64Hz substeps must be > 0`);
    assert.equal(sota09Live.vehicle.drive_simulation_vibe_evaluated, true, `[${backend}] drive-simulation.vibe not evaluated`);
    assert.ok(Number(sota09Live.vehicle.speed_kmh || 0) > 0.1, `[${backend}] vehicle speed_kmh must be > 0.1, got ${sota09Live.vehicle.speed_kmh}`);
    const wheelsMoved = Array.isArray(sota09Live.vehicle.wheels) &&
      sota09Live.vehicle.wheels.some((w) => Math.abs(Number(w.spin_rad || 0)) > 1e-3 || Math.abs(Number(w.steer_rad || 0)) > 1e-3);
    assert.ok(wheelsMoved, `[${backend}] expected wheel spin_rad or steer_rad articulation`);
    bump();
    assert.ok(sota09Live.camera, `[${backend}] missing window.__webizenCameraTelemetry`);
    assert.ok(Number(sota09Live.camera.cockpit_lag_m || 0) <= 1e-4, `[${backend}] cockpit lag must be 0 m, got ${sota09Live.camera.cockpit_lag_m}`);
    assert.equal(typeof sota09Live.camera.reverse_z_infinite, "boolean", `[${backend}] reverse_z_infinite must be boolean`);
    if (backend === "webgpu") {
      assert.equal(sota09Live.camera.reverse_z_infinite, true, `[${backend}] WebGPU must report reverse_z_infinite === true`);
    }
    bump();

    // Dismount vehicle -> assert vehicle_exit_seq >= 1, Explorer 13/13 IK, explorer_vehicle_exit_resets >= 1 & clean head reset
    await page.evaluate(() => {
      if (typeof window.__webizenDriveInput === "function") window.__webizenDriveInput({ throttle: 0.0, brake: 1.0, steer: 0.0, handbrake: false });
      window.dispatchEvent(new CustomEvent("webizen:pedal-input", { detail: { throttle: 0.0, steer: 0.0, brake: 1.0 } }));
      if (typeof window.__webizenDismountVehicle === "function") {
        window.__webizenDismountVehicle();
      } else {
        window.dispatchEvent(new CustomEvent("webizen:drive-toggle", { detail: { active: false } }));
      }
    });
    await waitForFrames(page, 5, 15000);
    // Step on foot briefly to exercise 64 Hz CharacterPhysicsEngine (`total_substeps > 0`).
    await page.keyboard.down("KeyW");
    await waitForFrames(page, 6, 15000);
    await page.waitForTimeout(350);
    await page.keyboard.up("KeyW");
    await waitForFrames(page, 3, 15000);

    const sota09PostExit = await page.evaluate(() => ({
      vehicle: window.__webizenVehiclePhysics || null,
      camera: window.__webizenCameraTelemetry || null,
      physics: window.__webizenPhysicsTelemetry || null,
    }));
    assert.ok(sota09PostExit.vehicle && Number(sota09PostExit.vehicle.vehicle_exit_seq || 0) >= 1, `[${backend}] vehicle_exit_seq did not increment`);
    bump();
    assert.ok(sota09PostExit.physics, `[${backend}] missing window.__webizenPhysicsTelemetry`);
    assert.ok(Number(sota09PostExit.physics.total_substeps || 0) > 0, `[${backend}] 64 Hz physics total_substeps must be > 0`);
    assert.equal(sota09PostExit.physics.legacy_substring_cylinders_retired, true, `[${backend}] legacy substring cylinders must be retired`);
    bump();

    const riggingPostExit = await page.evaluate(() => window.__webizenGetRiggingTelemetry());
    assert.equal(riggingPostExit.explorer_ik_joints_bound, 13, `[${backend}] Explorer IK must bind 13/13 joints`);
    assert.ok(Number(riggingPostExit.explorer_vehicle_exit_resets || 0) >= 1, `[${backend}] explorer_vehicle_exit_resets must be >= 1`);
    assert.equal(riggingPostExit.explorer_head_reset_clean, true, `[${backend}] Explorer head must reset cleanly on exit`);
    assert.ok(Math.abs(Number(riggingPostExit.explorer_head_euler_rad?.[1] || 0)) < 1e-4, `[${backend}] residual head yaw after exit`);
    bump();

    // 2. >= 50 animated SKL2 crowd benchmark (WebGPU SSBO & WebGL2 RGBA32F, zero CPU fallback, real limb pixel diff & FPS)
    const crowdTel = await page.evaluate(() => window.__webizenSpawnSkl2Crowd(56, 28));
    assert.ok(crowdTel && typeof crowdTel === "object", `[${backend}] spawn SKL2 crowd failed: ${JSON.stringify(crowdTel)}`);
    assert.ok(crowdTel.active_skl2_actors >= 50, `[${backend}] expected >= 50 SKL2 actors, got ${crowdTel.active_skl2_actors}`);
    assert.ok(crowdTel.active_skl2_joints >= 1000, `[${backend}] expected >= 1000 SKL2 joints, got ${crowdTel.active_skl2_joints}`);
    assert.equal(crowdTel.palette_joint_capacity, 4096, `[${backend}] expected unified 4096 palette capacity, got ${crowdTel.palette_joint_capacity}`);
    assert.equal(crowdTel.gpu_skinning_active, true, `[${backend}] real GPU skinning must be active`);
    assert.equal(crowdTel.cpu_skinning_fallback, false, `[${backend}] forbidden CPU skinning fallback detected`);
    assert.equal(crowdTel.cpu_uploaded_vertices, 0, `[${backend}] expected 0 CPU re-skinned vertices, got ${crowdTel.cpu_uploaded_vertices}`);
    if (backend === "webgl2") {
      assert.equal(crowdTel.palette_backend, "webgl2_rgba32f_texture", `[${backend}] expected webgl2_rgba32f_texture, got ${crowdTel.palette_backend}`);
      const dimsKey = Array.isArray(crowdTel.palette_tex_dims) ? crowdTel.palette_tex_dims.join("x") : "";
      assert.ok(dimsKey === "256x64" || dimsKey === "256x32", `[${backend}] expected 256x64 or 256x32 RGBA32F bone texture, got ${dimsKey}`);
    } else {
      assert.ok(
        crowdTel.palette_backend === "webgpu_storage_buffer" || crowdTel.palette_backend === "webgpu_ssbo",
        `[${backend}] unexpected WebGPU palette backend: ${crowdTel.palette_backend}`
      );
    }
    bump();

    await waitForFrames(page, 3, 15000);
    const crowdT0Path = path.join(OUT_DIR, `${backend}-skl2-crowd-t0.png`);
    const crowdT0Buf = await page.screenshot({ path: crowdT0Path, fullPage: false });
    const adapterString = await page.evaluate(async () => {
      let webglRenderer = "";
      try {
        const tmp = document.createElement("canvas");
        const gl = tmp.getContext("webgl2");
        if (gl) {
          const dbg = gl.getExtension("WEBGL_debug_renderer_info");
          webglRenderer = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "") : String(gl.getParameter(gl.RENDERER) || "");
        }
      } catch { webglRenderer = ""; }
      let webgpuAdapter = "";
      try {
        if (navigator.gpu) {
          const ad = await navigator.gpu.requestAdapter();
          const info = ad?.info || null;
          if (info) webgpuAdapter = [info.vendor, info.architecture, info.device, info.description].filter(Boolean).join(" ");
        }
      } catch { webgpuAdapter = ""; }
      const w = window.__webizenNativeWorld || {};
      const reported = String(w.gpu_adapter || w.adapter || w.graphics_initialisation?.adapter || "");
      return [reported, webgpuAdapter, webglRenderer].filter(Boolean).join(" | ");
    });
    const isSoftwareRasterizer = SOFTWARE_ADAPTER_RE.test(adapterString);
    const crowdFps = {
      ...(await measureRafFps(page, 24)),
      adapter_string: adapterString,
      software_rasterizer: isSoftwareRasterizer,
      min_fps_threshold: MIN_HARDWARE_FPS,
    };
    recordCheck(waveResults, `${backend}:hardware_adapter`, !isSoftwareRasterizer, `adapter=${adapterString || "unknown"}`);
    recordCheck(
      waveResults,
      `${backend}:crowd_fps_60`,
      crowdFps.frames === 24 && crowdFps.fps_avg >= MIN_HARDWARE_FPS,
      `fps_avg=${crowdFps.fps_avg} < ${MIN_HARDWARE_FPS}`
    );
    bump();
    await page.waitForTimeout(600);
    await waitForFrames(page, 5, 15000);
    const crowdT1Path = path.join(OUT_DIR, `${backend}-skl2-crowd-t1.png`);
    const crowdT1Buf = await page.screenshot({ path: crowdT1Path, fullPage: false });
    const crowdDiff = pixelDiffRatio(crowdT0Buf, crowdT1Buf);
    assert.ok(crowdDiff > 0.0005, `[${backend}] SKL2 crowd frames look frozen (crowdDiff=${crowdDiff.toFixed(5)})`);
    bump();
    const riggingPostCrowd = await page.evaluate(() => window.__webizenGetRiggingTelemetry());
    assert.equal(riggingPostCrowd.gpu_skinning_active, true, `[${backend}] GPU skinning dropped during crowd playback`);
    assert.equal(riggingPostCrowd.cpu_skinning_fallback, false, `[${backend}] CPU skinning fallback triggered`);
    bump();

    // 3. Pure RAF-driven 60 Hz Living Ethology + real DEM OwnedNavMesh3D + monaro_flora gust + live GPU wind upload
    const eth0 = await page.evaluate(() => window.__webizenGetEthologyTelemetry());
    await page.evaluate(() => window.__webizenTriggerWindGust(12.5));
    await page.waitForTimeout(650);
    await waitForFrames(page, 6, 15000);
    const eth1 = await page.evaluate(() => window.__webizenGetEthologyTelemetry());
    assert.ok(
      eth1.rational_60hz_ticks >= eth0.rational_60hz_ticks + 10,
      `[${backend}] Rational60HzClock did not advance via RAF loop (t0=${eth0.rational_60hz_ticks}, t1=${eth1.rational_60hz_ticks})`
    );
    assert.equal(eth1.frozen_ellipse_fallback, false, `[${backend}] frozen ellipse fallback must be false`);
    assert.equal(eth1.navmesh_built_from_live_dem, true, `[${backend}] OwnedNavMesh3D must be built from live DEM`);
    assert.ok(eth1.navmesh_polygons >= 32, `[${backend}] expected live OwnedNavMesh3D polygons, got ${eth1.navmesh_polygons}`);
    assert.equal(eth1.wind_cohorts?.biome_wind_uniform_updated, true, `[${backend}] live GPU wind uniform not uploaded to QualiaPortal`);
    assert.ok(Number(eth1.wind_cohorts?.gpu_wind_uploads || 0) >= 1, `[${backend}] expected >= 1 GPU wind upload`);
    assert.equal(eth1.wind_cohorts?.gust_alert_active, true, `[${backend}] monaro_flora >9.5 m/s gust alert did not fire`);
    assert.ok(Number(eth1.wind_cohorts?.max_cantilever_deflection_m || 0) > 0, `[${backend}] cantilever deflection must be > 0`);
    bump();

    // 4. Real Rhizosphere X-Ray: BOTH negative missing-asset fail-visible AND positive VerifiedSha256 mount
    const preCutawayBuf = await page.screenshot({ fullPage: false });
    const rhizoNeg = await page.evaluate(() => window.__webizenSetRhizosphereXray(true, "nonexistent-missing-taxon"));
    await waitForFrames(page, 2, 15000);
    assert.equal(rhizoNeg.soil_translucency_active, true, `[${backend}] soil translucency not active`);
    assert.ok(Math.abs(Number(rhizoNeg.ground_opacity) - 0.28) < 0.01, `[${backend}] cutaway opacity mismatch: ${rhizoNeg.ground_opacity}`);
    assert.equal(rhizoNeg.fabricated_telemetry, false, `[${backend}] fabricated rhizosphere telemetry forbidden`);
    assert.equal(rhizoNeg.status, "missing_asset", `[${backend}] expected missing_asset status, got ${rhizoNeg.status}`);
    assert.ok(Boolean(rhizoNeg.error), `[${backend}] missing rhizosphere asset must surface explicit error`);
    assert.equal(rhizoNeg.dominant_hz, 0, `[${backend}] missing asset must report 0 Hz`);
    assert.equal(rhizoNeg.hydraulic_lift_l_per_day, 0, `[${backend}] missing asset must report 0 hydraulic lift`);
    bump();

    await page.evaluate(
      ([u10d, sha, uemf]) => window.__webizenMountRhizosphereVerified("cotter-root-probe", u10d, sha, uemf),
      [LOCAL_RHIZO_10D_URL, LOCAL_RHIZO_10D_SHA256, LOCAL_RHIZO_EMF_URL]
    );
    const rhizoDeadline = Date.now() + 10000;
    let rhizoPos = null;
    while (Date.now() < rhizoDeadline) {
      rhizoPos = await page.evaluate(() => window.__webizenGetRhizosphereTelemetry());
      if (rhizoPos?.slug === "cotter-root-probe" && (rhizoPos.status === "resident" || rhizoPos.status === "decode_error" || rhizoPos.status === "missing_asset")) {
        break;
      }
      await page.waitForTimeout(150);
    }
    assert.ok(rhizoPos && rhizoPos.status === "resident", `[${backend}] positive verified rhizosphere mount failed: ${JSON.stringify(rhizoPos)}`);
    assert.equal(rhizoPos.sha256_verified, true, `[${backend}] positive rhizosphere mount must be SHA-256 verified`);
    assert.equal(rhizoPos.fabricated_telemetry, false);
    assert.ok(Number(rhizoPos.root_triangles || 0) > 0, `[${backend}] expected decoded root triangles > 0`);
    assert.ok(Number(rhizoPos.emf_cells || 0) > 0, `[${backend}] expected decoded EMF cells > 0`);
    bump();
    await waitForFrames(page, 3, 15000);
    const rhizoPath = path.join(OUT_DIR, `${backend}-rhizosphere-xray.png`);
    const rhizoBuf = await page.screenshot({ path: rhizoPath, fullPage: false });
    const rhizoDiff = pixelDiffRatio(preCutawayBuf, rhizoBuf);
    const rhizoOff = await page.evaluate(() => window.__webizenSetRhizosphereXray(false, "cotter-root-probe"));
    assert.equal(rhizoOff.status, "inactive", `[${backend}] rhizosphere toggle-off did not deactivate`);
    bump();

    // 5. Live GPU-wired 5-Scale Peelable PO:/UBERON:/FMA: Anatomy (verify PO: botanical first, then keep human X-ray mounted)
    const anatBot = await page.evaluate(() => window.__webizenSetAnatomyPeel(5, 0.35, true));
    assert.ok(anatBot.visible_layers.every((l) => String(l.ontology_iri).startsWith("PO:")), `[${backend}] botanical layers must use PO: IRIs`);
    const anatHuman = await page.evaluate(() => window.__webizenSetAnatomyPeel(5, 0.45, false));
    assert.equal(anatHuman.applied_to_portal, true, `[${backend}] anatomy peel must mutate QualiaPortal`);
    assert.ok(Number(anatHuman.portal_cutaway_opacity) < 0.99, `[${backend}] anatomy peel must reduce portal cutaway opacity`);
    assert.equal(anatHuman.validation_pipeline.shex_passed, true);
    assert.equal(anatHuman.validation_pipeline.n3logic_passed, true);
    assert.equal(anatHuman.validation_pipeline.shacl_passed, true);
    assert.equal(anatHuman.cavity_sdf_containment_ok, true);
    assert.equal(anatHuman.pathology_regimes_verified, 4);
    assert.ok(anatHuman.visible_layer_count < anatHuman.total_layers, `[${backend}] peel slider must hide outer layers`);
    const anatDeadline = Date.now() + 8000;
    let anatLive = anatHuman;
    while (Date.now() < anatDeadline) {
      anatLive = await page.evaluate(() => window.__webizenAnatomyTelemetry);
      if (anatLive?.xray_mesh_mounted === true) break;
      await page.waitForTimeout(150);
    }
    assert.equal(anatLive?.xray_mesh_mounted, true, `[${backend}] homo-sapiens-anatomy-xray.10d slot did not mount: ${JSON.stringify(anatLive)}`);
    bump();
    await waitForFrames(page, 4, 15000);
    const anatPath = path.join(OUT_DIR, `${backend}-anatomy-peel.png`);
    const anatBuf = await page.screenshot({ path: anatPath, fullPage: false });
    const anatDiff = pixelDiffRatio(preCutawayBuf, anatBuf);
    assert.ok(
      Math.max(rhizoDiff, anatDiff) > 0.0005,
      `[${backend}] rhizosphere cutaway / anatomy peel produced zero visual change (rhizoDiff=${rhizoDiff.toFixed(5)}, anatDiff=${anatDiff.toFixed(5)})`
    );
    bump();
    await page.evaluate(() => window.__webizenSetAnatomyPeel(5, 1.0, false));

    // Wave 1-4 strict runtime metrics (cooked 10D, palette uploads, m64 cells, bone stretch, Field Guide)
    const runtimeMetrics = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || {};
      const rig = typeof window.__webizenGetRiggingTelemetry === "function" ? window.__webizenGetRiggingTelemetry() : null;
      return {
        cooked_10d_meshes: Number(w.upload?.cooked_10d_meshes ?? w.cooked_10d_meshes ?? w.scene?.cooked_10d_meshes ?? 0),
        palette_uploads: Number(rig?.palette_uploads ?? w.palette_uploads ?? w.scene?.palette_uploads ?? 0),
        m64_cells: Number(w.m64_cells ?? w.upload?.m64_cells ?? w.scene?.m64_cells ?? w.ewm_catchment?.m64_cells ?? 0),
        bone_stretch: Number(rig?.max_bone_stretch ?? rig?.bone_length_stretch ?? w.max_bone_stretch ?? 0),
        field_guide_count: Number(window.__webizenFieldGuide?.entries?.length ?? w.field_guide?.count ?? w.species_catalog_count ?? 0),
        pending_rig_setters: w.realism_rig?.pending_upstream_portal_setters ?? null,
        applied_rig_count: Array.isArray(w.realism_rig?.applied_portal_fields) ? w.realism_rig.applied_portal_fields.length : 0,
      };
    });
    recordCheck(waveResults, `${backend}:cooked_10d_meshes`, runtimeMetrics.cooked_10d_meshes > 0, `cooked_10d_meshes=${runtimeMetrics.cooked_10d_meshes}`);
    recordCheck(waveResults, `${backend}:palette_uploads`, runtimeMetrics.palette_uploads > 0, `palette_uploads=${runtimeMetrics.palette_uploads}`);
    recordCheck(waveResults, `${backend}:m64_cells`, runtimeMetrics.m64_cells > 0, `m64_cells=${runtimeMetrics.m64_cells}`);
    recordCheck(waveResults, `${backend}:bone_stretch`, runtimeMetrics.bone_stretch > 0 && runtimeMetrics.bone_stretch <= 1.15, `bone_stretch=${runtimeMetrics.bone_stretch}`);
    recordCheck(waveResults, `${backend}:field_guide_populated`, runtimeMetrics.field_guide_count > 0, `field_guide_count=${runtimeMetrics.field_guide_count}`);
    recordCheck(waveResults, `${backend}:realism_rig_zero_pending`, Array.isArray(runtimeMetrics.pending_rig_setters) && runtimeMetrics.pending_rig_setters.length === 0 && runtimeMetrics.applied_rig_count >= 12, `applied=${runtimeMetrics.applied_rig_count} pending=${JSON.stringify(runtimeMetrics.pending_rig_setters)}`);

    // Final end-of-run zero-egress check (after all mode changes and streaming settles)
    assert.equal(
      externalRequests.length,
      0,
      `[${backend}] external requests detected at end of run: ${JSON.stringify(externalRequests.slice(0, 10))}`
    );
    bump();

    assert.equal(httpErrors.length, 0, `[${backend}] HTTP errors: ${JSON.stringify(httpErrors)}`);
    assert.equal(pageErrors.length, 0, `[${backend}] pageErrors: ${JSON.stringify(pageErrors)}`);
    assert.equal(consoleErrors.length, 0, `[${backend}] consoleErrors: ${JSON.stringify(consoleErrors.slice(0, 5))}`);
    bump();

    console.log(
      `[${backend}] PASS: actors=${crowdTel.active_skl2_actors} joints=${crowdTel.active_skl2_joints}/${crowdTel.palette_joint_capacity} ` +
        `fps=${crowdFps.fps_avg} crowdDiff=${crowdDiff.toFixed(4)} driveDiff=${driveDiff.toFixed(4)} ` +
        `rhizoDiff=${rhizoDiff.toFixed(4)} anatDiff=${anatDiff.toFixed(4)} ` +
        `ethTicks=${eth0.rational_60hz_ticks}->${eth1.rational_60hz_ticks} rhizo=${rhizoPos.status}(${rhizoPos.root_triangles}t/${rhizoPos.emf_cells}c) assertions=${assertions}`
    );

    return {
      backend,
      selected_backend: ready.backend,
      externalRequests,
      hudOverlapPx2,
      camBeforeDrive,
      driveModeState,
      driveCamDelta: Number(driveCamDelta.toFixed(6)),
      runtimeMetrics,
      waveResults,
      driveDiff: Number(driveDiff.toFixed(4)),
      crowdDiff: Number(crowdDiff.toFixed(4)),
      rhizoDiff: Number(rhizoDiff.toFixed(4)),
      anatDiff: Number(anatDiff.toFixed(4)),
      crowdFps,
      sota09Live,
      sota09PostExit,
      riggingPostExit,
      riggingPostCrowd,
      ethology: eth1,
      rhizosphere: { negative: rhizoNeg, positive: rhizoPos, inactive: rhizoOff },
      anatomy: { human: anatLive, botanical: anatBot },
      screenshots: {
        driveBefore: path.relative(ROOT, driveBeforePath),
        driveAfter: path.relative(ROOT, driveAfterPath),
        cockpit: path.relative(ROOT, cockpitPath),
        skl2CrowdT0: path.relative(ROOT, crowdT0Path),
        skl2CrowdT1: path.relative(ROOT, crowdT1Path),
        rhizosphereXray: path.relative(ROOT, rhizoPath),
        anatomyPeel: path.relative(ROOT, anatPath),
      },
      httpErrors,
      pageErrors,
      consoleErrors: consoleErrors.slice(0, 10),
      assertions,
    };
  } finally {
    await browser.close();
  }
}

async function main() {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const backendArg = process.argv.find((a) => a.startsWith("--backend="))?.split("=")[1] || "all";
  const runWebgpu = backendArg === "all" || backendArg === "webgpu";
  const runWebgl2 = backendArg === "all" || backendArg === "webgl2";
  assert.ok(runWebgpu || runWebgl2, `Invalid --backend=${backendArg}`);

  const port = await reserveEphemeralPort();
  const baseUrl = `http://127.0.0.1:${port}`;
  const server = spawn(
    resolvePythonCommand(),
    [path.join(ROOT, "tooling", "world_server.py"), "--port", String(port), "--static-only"],
    {
      cwd: ROOT,
      env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" },
      stdio: "ignore",
    }
  );
  try {
    await waitForHttpReady(baseUrl, 20000);
    const outJson = path.join(OUT_DIR, "wave-4-cp4-receipt.json");
    let existingProfiles = {};
    if (backendArg !== "all" && fs.existsSync(outJson)) {
      try { existingProfiles = JSON.parse(fs.readFileSync(outJson, "utf8")).profiles || {}; } catch { existingProfiles = {}; }
    }
    const profiles = { ...existingProfiles };
    if (runWebgpu) profiles.webgpu = await runBackendProfile(baseUrl, "webgpu", WEBGPU_LAUNCH_ARGS, webgpuLaunchEnv());
    if (runWebgl2) profiles.webgl2 = await runBackendProfile(baseUrl, "webgl2", WEBGL2_LAUNCH_ARGS, { ...process.env });
    const totalAssertions = Object.values(profiles).reduce((acc, p) => acc + Number(p?.assertions || 0), 0);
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
      ...Object.values(profiles).flatMap((p) => (p?.waveResults || []).filter((r) => !r.passed)),
    ];
    const receipt = {
      schema: "webizen.wave4-cp4.hg3-receipt/v1",
      timestamp: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      wasm_sha256,
      gate_wave0_mode: GATE_WAVE0,
      strict_mode: STRICT_MODE,
      min_hardware_fps: MIN_HARDWARE_FPS,
      raw_github_cartridge_hits: rawGithubCartridgeHits,
      wave_checks: rootWaveResults,
      wave_failures,
      assertions_passed: totalAssertions,
      profiles,
    };
    fs.writeFileSync(outJson, JSON.stringify(receipt, null, 2));
    console.log("Wrote CP-4 receipt to", outJson, "backends=", Object.keys(profiles).join(","), "assertions_passed=", receipt.assertions_passed);
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((err) => {
  console.error("Wave 4 CP-4 verification failed:", err);
  process.exitCode = 1;
});
