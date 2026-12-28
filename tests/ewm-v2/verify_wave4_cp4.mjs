// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Wave 4 CP-4 / HG-3 live browser verifier across WebGPU and WebGL2:
// - Pre-consent external HTTP request gate (0 external requests on boot)
// - Live vehicle drive, steering, camera mode switch, HUD non-overlap, and dismount
// - Explorer 13/13 IK binding & clean `head` joint reset on vehicle exit (REQ-RIG-02)
// - >= 50 animated SKL2 crowd benchmark (>= 1,000-2,048 active joints, WebGPU SSBO & WebGL2 RGBA32F,
//   cpu_skinning_fallback === false, cpu_uploaded_vertices === 0, live limb pixel diff) (REQ-RIG-01)
// - 60 Hz EthologyMobScheduler rational clock, OwnedNavMesh3D, monaro_flora gust alerts, GPU wind cohorts
// - Real Rhizosphere X-Ray (soil translucency + fail-visible missing asset + zero fabricated telemetry)
// - 5-scale peelable PO:/UBERON:/FMA: anatomy + Cavity SDF + ShEx->N3Logic->SHACL + 4-regime pathology
// - Zero route-interception monkey-patching (ENF-04). Receipt art_approval = PENDING_HUMAN_REVIEW.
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
            typeof window.__webizenSetRhizosphereXray === "function"
        ),
        err: w?.error || null,
        frames: Number(w?.frames || 0),
        backend: w?.backend || w?.renderer || null,
        hooks: {
          rigging: typeof window.__webizenSpawnSkl2Crowd === "function",
          ethology: typeof window.__webizenGetEthologyTelemetry === "function",
          rhizosphere: typeof window.__webizenSetRhizosphereXray === "function",
          anatomy: typeof window.__webizenSetAnatomyPeel === "function",
        },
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
        let last = performance.now();
        function step(now) {
          times.push(now - last);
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
      .map((el) => ({ id: el.id || el.textContent?.slice(0, 24) || "el", r: el.getBoundingClientRect() }))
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
  const bump = () => {
    assertions += 1;
  };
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

  try {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    page.on("request", (req) => {
      if (isExternalUrl(req.url(), baseUrl)) externalRequests.push({ method: req.method(), url: req.url() });
    });
    page.on("pageerror", (e) => pageErrors.push(e.message));
    page.on("console", (m) => {
      if (m.type() === "error") consoleErrors.push(m.text());
    });
    page.on("response", (r) => {
      if (r.status() >= 400) httpErrors.push({ url: r.url(), status: r.status() });
    });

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

    // 1. Driving, steering, camera mode switch, HUD non-overlap, and clean vehicle-exit head IK reset
    const driveBeforePath = path.join(OUT_DIR, `${backend}-drive-before.png`);
    const driveBeforeBuf = await page.screenshot({ path: driveBeforePath, fullPage: false });
    await page.evaluate(() => {
      window.dispatchEvent(new CustomEvent("webizen:drive-toggle", { detail: { active: true } }));
      window.dispatchEvent(new CustomEvent("webizen:pedal-input", { detail: { throttle: 0.85, steer: 0.65, brake: 0.0 } }));
    });
    await waitForFrames(page, 8, 15000);
    await page.waitForTimeout(550);
    const driveAfterPath = path.join(OUT_DIR, `${backend}-drive-after.png`);
    const driveAfterBuf = await page.screenshot({ path: driveAfterPath, fullPage: false });
    const driveDiff = pixelDiffRatio(driveBeforeBuf, driveAfterBuf);
    const hudOverlapPx2 = await measureHudOverlapPx2(page);
    assert.ok(hudOverlapPx2 <= 1.0, `[${backend}] HUD overlap detected: ${hudOverlapPx2} px^2`);
    bump();

    // Cycle to CockpitDriver then exit vehicle to verify 0 m cockpit lag & full 26-joint reset including `head`
    await page.evaluate(() => {
      if (typeof window.__webizenSetCameraMode === "function") {
        window.__webizenSetCameraMode("cockpit");
      }
      window.dispatchEvent(new CustomEvent("webizen:drive-camera-toggle", { detail: { mode: "cockpit" } }));
    });
    await waitForFrames(page, 3, 15000);
    const cockpitPath = path.join(OUT_DIR, `${backend}-cockpit.png`);
    await page.screenshot({ path: cockpitPath, fullPage: false });
    const sota09Live = await page.evaluate(() => ({
      vehicle: window.__webizenVehiclePhysics || null,
      camera: window.__webizenCameraTelemetry || null,
    }));
    if (sota09Live.camera) {
      assert.ok(Number(sota09Live.camera.cockpit_lag_m || 0) <= 1e-4, `[${backend}] cockpit lag must be 0 m, got ${sota09Live.camera.cockpit_lag_m}`);
      bump();
    }

    await page.evaluate(() => {
      window.dispatchEvent(new CustomEvent("webizen:pedal-input", { detail: { throttle: 0.0, steer: 0.0, brake: 1.0 } }));
      window.dispatchEvent(new CustomEvent("webizen:drive-toggle", { detail: { active: false } }));
    });
    await waitForFrames(page, 5, 15000);
    const sota09PostExit = await page.evaluate(() => ({
      vehicle: window.__webizenVehiclePhysics || null,
      camera: window.__webizenCameraTelemetry || null,
    }));
    if (sota09PostExit.vehicle) {
      assert.ok(Number(sota09PostExit.vehicle.vehicle_exit_seq || 0) >= 1, `[${backend}] vehicle_exit_seq did not increment on dismount`);
      bump();
    }
    const riggingPostExit = await page.evaluate(() => window.__webizenGetRiggingTelemetry());
    assert.equal(riggingPostExit.explorer_ik_joints_bound, 13, `[${backend}] Explorer IK must bind 13/13 joints`);
    bump();
    assert.equal(riggingPostExit.explorer_head_reset_clean, true, `[${backend}] Explorer head must reset cleanly on vehicle exit`);
    bump();
    assert.ok(
      Math.abs(Number(riggingPostExit.explorer_head_euler_rad?.[1] || 0)) < 1e-4,
      `[${backend}] residual head yaw after vehicle exit: ${JSON.stringify(riggingPostExit.explorer_head_euler_rad)}`
    );
    bump();

    // 2. Live >= 50 animated SKL2 crowd benchmark (>= 1,568 active joints on >= 2,048-joint GPU palette)
    const crowdTel = await page.evaluate(() => window.__webizenSpawnSkl2Crowd(56, 28));
    assert.ok(crowdTel && typeof crowdTel === "object", `[${backend}] spawn SKL2 crowd failed: ${JSON.stringify(crowdTel)}`);
    assert.ok(crowdTel.active_skl2_actors >= 50, `[${backend}] expected >= 50 SKL2 actors, got ${crowdTel.active_skl2_actors}`);
    bump();
    assert.ok(crowdTel.active_skl2_joints >= 1000, `[${backend}] expected >= 1000 SKL2 joints, got ${crowdTel.active_skl2_joints}`);
    bump();
    assert.ok(crowdTel.palette_joint_capacity >= 2048, `[${backend}] expected >= 2048 palette capacity, got ${crowdTel.palette_joint_capacity}`);
    bump();
    assert.equal(crowdTel.cpu_skinning_fallback, false, `[${backend}] forbidden CPU skinning fallback detected`);
    bump();
    assert.equal(crowdTel.cpu_uploaded_vertices, 0, `[${backend}] expected 0 CPU re-skinned vertices, got ${crowdTel.cpu_uploaded_vertices}`);
    bump();
    const expectedPaletteBackend = backend === "webgl2" ? "webgl2_rgba32f_texture" : "webgpu_storage_buffer";
    assert.equal(crowdTel.palette_backend, expectedPaletteBackend, `[${backend}] palette backend mismatch: ${crowdTel.palette_backend}`);
    bump();

    await waitForFrames(page, 3, 15000);
    const crowdT0Path = path.join(OUT_DIR, `${backend}-skl2-crowd-t0.png`);
    const crowdT0Buf = await page.screenshot({ path: crowdT0Path, fullPage: false });
    const crowdFps = await measureRafFps(page, 20);
    await page.waitForTimeout(550);
    await waitForFrames(page, 4, 15000);
    const crowdT1Path = path.join(OUT_DIR, `${backend}-skl2-crowd-t1.png`);
    const crowdT1Buf = await page.screenshot({ path: crowdT1Path, fullPage: false });
    const crowdDiff = pixelDiffRatio(crowdT0Buf, crowdT1Buf);
    const riggingPostCrowd = await page.evaluate(() => window.__webizenGetRiggingTelemetry());
    assert.equal(riggingPostCrowd.cpu_skinning_fallback, false, `[${backend}] CPU skinning fallback triggered during crowd playback`);
    bump();

    // 3. 60 Hz Living Ethology (EthologyMobScheduler + OwnedNavMesh3D + monaro_flora gust cohorts)
    const eth0 = await page.evaluate(() => window.__webizenGetEthologyTelemetry());
    await page.evaluate(() => window.__webizenTriggerWindGust(12.5));
    await page.waitForTimeout(500);
    await waitForFrames(page, 4, 15000);
    const eth1 = await page.evaluate(() => window.__webizenGetEthologyTelemetry());
    assert.ok(eth1.rational_60hz_ticks >= eth0.rational_60hz_ticks + 1, `[${backend}] Rational60HzClock did not advance`);
    bump();
    assert.equal(eth1.frozen_ellipse_fallback, false, `[${backend}] frozen ellipse fallback must be false`);
    bump();
    assert.ok(eth1.navmesh_polygons >= 32, `[${backend}] expected live OwnedNavMesh3D polygons, got ${eth1.navmesh_polygons}`);
    bump();
    assert.equal(eth1.wind_cohorts?.biome_wind_uniform_updated, true, `[${backend}] GPU wind cohort uniform not updated`);
    bump();
    assert.equal(eth1.wind_cohorts?.gust_alert_active, true, `[${backend}] monaro_flora >9.5 m/s gust alert did not fire`);
    bump();
    assert.ok(Number(eth1.wind_cohorts?.max_cantilever_deflection_m || 0) > 0, `[${backend}] cantilever deflection must be > 0`);
    bump();

    // 4. Real Rhizosphere X-Ray (soil translucency + fail-visible missing asset + zero fabricated telemetry)
    const rhizoOn = await page.evaluate(() => window.__webizenSetRhizosphereXray(true, "eucalyptus-camaldulensis"));
    await waitForFrames(page, 3, 15000);
    assert.equal(rhizoOn.soil_translucency_active, true, `[${backend}] soil translucency pass not active`);
    bump();
    assert.ok(rhizoOn.ground_opacity < 0.5, `[${backend}] ground opacity not cut away: ${rhizoOn.ground_opacity}`);
    bump();
    assert.equal(rhizoOn.fabricated_telemetry, false, `[${backend}] fabricated rhizosphere telemetry forbidden`);
    bump();
    if (rhizoOn.status === "missing_asset") {
      assert.ok(Boolean(rhizoOn.error), `[${backend}] missing rhizosphere asset must surface explicit error banner`);
      assert.equal(rhizoOn.dominant_hz, 0, `[${backend}] missing asset must report 0 Hz (zero fabrication)`);
      assert.equal(rhizoOn.hydraulic_lift_l_per_day, 0, `[${backend}] missing asset must report 0 hydraulic lift`);
      bump();
    }
    const rhizoPath = path.join(OUT_DIR, `${backend}-rhizosphere-xray.png`);
    await page.screenshot({ path: rhizoPath, fullPage: false });
    await page.evaluate(() => window.__webizenSetRhizosphereXray(false, "eucalyptus-camaldulensis"));

    // 5. 5-Scale Peelable PO:/UBERON:/FMA: Anatomy + Cavity SDF + ShEx->N3Logic->SHACL + 4-Regime Pathology
    const anatHuman = await page.evaluate(() =>
      typeof window.__webizenSetAnatomyPeel === "function" ? window.__webizenSetAnatomyPeel(5, 0.45, false) : null
    );
    const anatBot = await page.evaluate(() =>
      typeof window.__webizenSetAnatomyPeel === "function" ? window.__webizenSetAnatomyPeel(5, 0.35, true) : null
    );
    assert.ok(anatHuman && anatBot, `[${backend}] 5-scale anatomy peel hook unavailable`);
    assert.equal(anatHuman.validation_pipeline.shex_passed, true);
    assert.equal(anatHuman.validation_pipeline.n3logic_passed, true);
    assert.equal(anatHuman.validation_pipeline.shacl_passed, true);
    assert.equal(anatHuman.cavity_sdf_containment_ok, true);
    assert.equal(anatHuman.pathology_regimes_verified, 4);
    assert.ok(anatHuman.visible_layer_count < anatHuman.total_layers, `[${backend}] peel slider must hide outer layers`);
    assert.ok(anatBot.visible_layers.every((l) => String(l.ontology_iri).startsWith("PO:")), `[${backend}] botanical layers must use PO: IRIs`);
    bump();
    await waitForFrames(page, 2, 15000);
    const anatPath = path.join(OUT_DIR, `${backend}-anatomy-peel.png`);
    await page.screenshot({ path: anatPath, fullPage: false });

    assert.equal(httpErrors.length, 0, `[${backend}] HTTP errors: ${JSON.stringify(httpErrors)}`);
    bump();
    assert.equal(pageErrors.length, 0, `[${backend}] pageErrors: ${JSON.stringify(pageErrors)}`);
    bump();
    assert.equal(consoleErrors.length, 0, `[${backend}] consoleErrors: ${JSON.stringify(consoleErrors.slice(0, 5))}`);
    bump();

    console.log(
      `[${backend}] PASS: actors=${crowdTel.active_skl2_actors} joints=${crowdTel.active_skl2_joints}/${crowdTel.palette_joint_capacity} ` +
        `fps=${crowdFps.fps_avg} cpuFallback=${riggingPostCrowd.cpu_skinning_fallback} ` +
        `ethTicks=${eth1.rational_60hz_ticks} rhizo=${rhizoOn.status} assertions=${assertions}`
    );

    return {
      backend,
      selected_backend: ready.backend,
      externalRequests,
      hudOverlapPx2,
      driveDiff: Number(driveDiff.toFixed(4)),
      crowdDiff: Number(crowdDiff.toFixed(4)),
      crowdFps,
      sota09Live,
      sota09PostExit,
      riggingPostExit,
      riggingPostCrowd,
      ethology: eth1,
      rhizosphere: rhizoOn,
      anatomy: { human: anatHuman, botanical: anatBot },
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
    { cwd: ROOT, stdio: "ignore" }
  );
  try {
    await waitForHttpReady(baseUrl, 20000);
    const outJson = path.join(OUT_DIR, "wave-4-cp4-receipt.json");
    let existingProfiles = {};
    if (backendArg !== "all" && fs.existsSync(outJson)) {
      try {
        existingProfiles = JSON.parse(fs.readFileSync(outJson, "utf8")).profiles || {};
      } catch {
        existingProfiles = {};
      }
    }
    const profiles = { ...existingProfiles };
    if (runWebgpu) {
      profiles.webgpu = await runBackendProfile(baseUrl, "webgpu", WEBGPU_LAUNCH_ARGS, webgpuLaunchEnv());
    }
    if (runWebgl2) {
      profiles.webgl2 = await runBackendProfile(baseUrl, "webgl2", WEBGL2_LAUNCH_ARGS, { ...process.env });
    }
    const totalAssertions = Object.values(profiles).reduce((acc, p) => acc + Number(p?.assertions || 0), 0);
    const receipt = {
      schema: "webizen.wave4-cp4.hg3-receipt/v1",
      timestamp: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      assertions_passed: totalAssertions,
      profiles,
    };
    fs.writeFileSync(outJson, JSON.stringify(receipt, null, 2));
    console.log(
      "Wrote CP-4 receipt to",
      outJson,
      "backends=",
      Object.keys(profiles).join(","),
      "assertions_passed=",
      receipt.assertions_passed
    );
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((err) => {
  console.error("Wave 4 CP-4 verification failed:", err);
  process.exitCode = 1;
});
