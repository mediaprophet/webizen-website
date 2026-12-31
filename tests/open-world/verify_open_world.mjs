// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
/*
 * Webizen Open-World — Independent Dual-Backend (WebGPU + WebGL2) End-to-End QA Gate (OW-14 / GATE-05)
 */

import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const {
  REPO_ROOT,
  WEBGL2_LAUNCH_ARGS,
  WEBGPU_LAUNCH_ARGS,
  computePngBufferDiffRatio,
  resolveChromeExecutable,
  resolvePlaywright,
  resolvePythonCommand,
  webgpuLaunchEnv,
  withOptionalWorldServer,
} = require("../_portable_playwright.cjs");
const playwright = resolvePlaywright();

const SITE_DIR = fs.existsSync(path.join(REPO_ROOT, "_site", "index.html"))
  ? path.join(REPO_ROOT, "_site")
  : path.join(REPO_ROOT, "site");
const EVIDENCE_DIR = path.join(REPO_ROOT, "evidence", "open-world");
const CHROME_PATH = resolveChromeExecutable();
const DRIVE_DIFF_RATIO_THRESHOLD = 0.005;
const MIN_HARDWARE_FPS = 60;
const GATE_WAVE0 = process.argv.includes("--gate-wave0");
const STRICT_MODE = !GATE_WAVE0;
const SOFTWARE_ADAPTER_RE = /swiftshader|llvmpipe|softpipe|subzero/i;

function computeWasmSha256(wasmPath) {
  if (!fs.existsSync(wasmPath)) {
    throw new Error(`Missing WASM artifact: ${wasmPath}`);
  }
  return crypto.createHash("sha256").update(fs.readFileSync(wasmPath)).digest("hex");
}

function scanCartridgesForRawGithub() {
  const dir = path.join(REPO_ROOT, "data", "ewm", "cartridges");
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

function recordWaveCheck(waveResults, name, passed, detail) {
  waveResults.push({ check: name, passed: Boolean(passed), detail });
  if (!passed && GATE_WAVE0) {
    console.error(`[WAVE0-OPEN-FAILURE] ${name}: ${detail}`);
  }
}

async function probeHardwareAndMetrics(page) {
  return page.evaluate(async () => {
    let webglRenderer = "";
    try {
      const tmp = document.createElement("canvas");
      const gl = tmp.getContext("webgl2");
      if (gl) {
        const dbg = gl.getExtension("WEBGL_debug_renderer_info");
        webglRenderer = dbg
          ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "")
          : String(gl.getParameter(gl.RENDERER) || "");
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
          webgpuAdapter = [info.vendor, info.architecture, info.device, info.description]
            .filter(Boolean)
            .join(" ");
        }
      }
    } catch {
      webgpuAdapter = "";
    }
    const w = window.__webizenNativeWorld || {};
    const reported = String(w.gpu_adapter || w.adapter || w.graphics_initialisation?.adapter || "");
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
    const rig =
      typeof window.__webizenGetRiggingTelemetry === "function"
        ? window.__webizenGetRiggingTelemetry()
        : null;
    return {
      adapterString: [reported, webgpuAdapter, webglRenderer].filter(Boolean).join(" | "),
      fps_avg: Number((1000 / Math.max(0.1, avgMs)).toFixed(1)),
      cooked_10d_meshes: Number(
        w.upload?.cooked_10d_meshes ?? w.cooked_10d_meshes ?? w.scene?.cooked_10d_meshes ?? 0
      ),
      palette_uploads: Number(rig?.palette_uploads ?? w.palette_uploads ?? w.scene?.palette_uploads ?? 0),
      m64_cells: Number(
        w.m64_cells ?? w.upload?.m64_cells ?? w.scene?.m64_cells ?? w.ewm_catchment?.m64_cells ?? 0
      ),
      bone_stretch: Number(
        rig?.max_bone_stretch ?? rig?.bone_length_stretch ?? w.max_bone_stretch ?? 0
      ),
      field_guide_count: Number(
        window.__webizenFieldGuide?.entries?.length ??
          w.field_guide?.count ??
          w.species_catalog_count ??
          0
      ),
    };
  });
}

fs.mkdirSync(EVIDENCE_DIR, { recursive: true });

function attachMonitors(page, origin) {
  const telemetry = {
    consoleErrors: [],
    consoleWarnings: [],
    pageErrors: [],
    httpErrors: [],
    externalRequests: [],
    totalRequests: 0,
  };

  page.on("console", (msg) => {
    const type = msg.type();
    const text = msg.text();
    if (type === "error") {
      telemetry.consoleErrors.push(text);
    } else if (type === "warning") {
      telemetry.consoleWarnings.push(text);
    }
  });

  page.on("pageerror", (err) => {
    telemetry.pageErrors.push(String(err));
  });

  page.on("request", (req) => {
    telemetry.totalRequests += 1;
    const url = req.url();
    if (
      !url.startsWith(origin) &&
      !url.startsWith("data:") &&
      !url.startsWith("blob:") &&
      !url.startsWith("about:")
    ) {
      telemetry.externalRequests.push({
        url,
        method: req.method(),
        resourceType: req.resourceType(),
      });
    }
  });

  page.on("response", (res) => {
    const status = res.status();
    if (status >= 400) {
      telemetry.httpErrors.push({
        url: res.url(),
        status,
        statusText: res.statusText(),
      });
    }
  });

  return telemetry;
}

function rectsOverlap(a, b, tolerance = 2) {
  if (!a || !b) return false;
  return !(
    a.x + a.width <= b.x + tolerance ||
    b.x + b.width <= a.x + tolerance ||
    a.y + a.height <= b.y + tolerance ||
    b.y + b.height <= a.y + tolerance
  );
}

async function runUnmodifiedBootGate(browser, origin, requestedBackend = "webgl2") {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  const mon = attachMonitors(page, origin);
  const t0 = Date.now();
  try {
    await page.goto(`${origin}/?backend=${encodeURIComponent(requestedBackend)}`, {
      waitUntil: "domcontentloaded",
      timeout: 15000,
    });
    const dclMs = Date.now() - t0;
    const alive = await page.evaluate(() => ({
      readyState: document.readyState,
      radarMounted: Boolean(document.getElementById("webizen-hud-radar-root")),
      touchMounted: Boolean(document.getElementById("webizen-touch-controls-root")),
    }));
    const passed =
      mon.consoleErrors.length === 0 &&
      mon.pageErrors.length === 0 &&
      mon.httpErrors.length === 0 &&
      mon.externalRequests.length === 0;
    return {
      passed,
      requested_backend: requestedBackend,
      dclMs,
      alive,
      telemetry: mon,
    };
  } catch (err) {
    return {
      passed: false,
      requested_backend: requestedBackend,
      elapsedMs: Date.now() - t0,
      error: String(err?.message || err),
      telemetry: mon,
    };
  } finally {
    await context.close();
  }
}

async function waitForWorldBoot(page, timeoutMs = 75000) {
  const t0 = Date.now();
  await page.waitForFunction(
    () => {
      const nw = window.__webizenNativeWorld;
      return Boolean(nw && Number(nw.frames) >= 1);
    },
    null,
    { timeout: timeoutMs }
  );
  const firstFrameWallMs = Date.now() - t0;

  // Allow loader fade-out if still finishing
  await page
    .waitForFunction(() => !document.getElementById("creation-loader"), null, { timeout: 6000 })
    .catch(async () => {
      const skip = page.locator("#creation-loader .cl-skip");
      if (await skip.isVisible().catch(() => false)) {
        await skip.click();
        await page.waitForTimeout(450);
      }
    });

  await page.waitForTimeout(500);

  const bootSnapshot = await page.evaluate(() => ({
    bootPhases: window.__webizenBootPhases || null,
    nativeWorld: window.__webizenNativeWorld
      ? {
          frames: window.__webizenNativeWorld.frames,
          backend: window.__webizenNativeWorld.backend || null,
          renderer: window.__webizenNativeWorld.renderer || null,
          selected_backend:
            window.__webizenNativeWorld.backend || window.__webizenNativeWorld.renderer || null,
          upload: window.__webizenNativeWorld.upload || null,
        }
      : null,
    statusText: document.getElementById("native-world-status")?.textContent || "",
    canvasSize: (() => {
      const c = document.getElementById("native-world");
      return c ? { width: c.width, height: c.height, rect: c.getBoundingClientRect().toJSON() } : null;
    })(),
    loaderStillPresent: Boolean(document.getElementById("creation-loader")),
  }));

  return { firstFrameWallMs, bootSnapshot };
}

async function runProfile1Desktop(browser, origin, requestedBackend = "webgl2") {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  const mon = attachMonitors(page, origin);
  const result = {
    name: `Profile 1 — Desktop ${requestedBackend.toUpperCase()} Open World (1440x900)`,
    requested_backend: requestedBackend,
    url: `${origin}/?backend=${encodeURIComponent(requestedBackend)}`,
    checks: {},
    screenshots: [],
  };

  try {
    const navT0 = Date.now();
    await page.goto(result.url, { waitUntil: "domcontentloaded", timeout: 25000 });
    const dclMs = Date.now() - navT0;
    const { firstFrameWallMs, bootSnapshot } = await waitForWorldBoot(page, 75000);
    result.timings = {
      dclMs,
      navToFirstFrameMs: Date.now() - navT0,
      dclToFirstFrameMs: firstFrameWallMs,
      bootPhasesFirstFrameMs: bootSnapshot.bootPhases?.firstFrameMs ?? null,
    };
    result.bootSnapshot = bootSnapshot;
    const selectedBackend = bootSnapshot.nativeWorld?.selected_backend || null;
    result.selected_backend = selectedBackend;
    result.checks.selectedBackendMatchesRequested = selectedBackend === requestedBackend;

    result.checks.bootZeroExternalRequests = mon.externalRequests.length === 0;
    result.checks.bootPhasesInitialized = Boolean(
      bootSnapshot.bootPhases &&
        Array.isArray(bootSnapshot.bootPhases.phases) &&
        bootSnapshot.bootPhases.phases.length > 0
    );
    result.checks.firstFrameRendered = Boolean(
      bootSnapshot.nativeWorld && Number(bootSnapshot.nativeWorld.frames) >= 1
    );

    // Check radar HUD
    const radarCheck = await page.evaluate(() => {
      const root = document.getElementById("webizen-hud-radar-root");
      if (!root) return { present: false };
      const rect = root.getBoundingClientRect().toJSON();
      const canvas = root.querySelector(".whud-radar-canvas");
      const cRect = canvas ? canvas.getBoundingClientRect().toJSON() : null;
      let nonEmptyPixels = 0;
      if (canvas && canvas.width > 0 && canvas.height > 0) {
        const ctx = canvas.getContext("2d");
        const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
        for (let i = 3; i < data.length; i += 16) {
          if (data[i] > 0) nonEmptyPixels += 1;
        }
      }
      return {
        present: true,
        visible: rect.width > 40 && rect.height > 40,
        rect,
        canvasWidth: canvas?.width || 0,
        canvasHeight: canvas?.height || 0,
        canvasRect: cRect,
        nonEmptyPixels,
      };
    });
    result.checks.radarVisibleAndRendering = Boolean(
      radarCheck.present && radarCheck.visible && radarCheck.nonEmptyPixels > 0
    );
    result.radarDetails = radarCheck;

    // Press F to enter drive mode, capture before-drive PNG, hold W to drive, and verify pixel displacement
    await page.locator("#native-world").click({ position: { x: 720, y: 450 } });
    const camBeforeDrive = await page.evaluate(() => {
      const c = window.__webizenNativeWorld?.camera;
      return c ? { yaw: Number(c.yaw), pitch: Number(c.pitch), zoom: Number(c.zoom), target: Array.isArray(c.target) ? [...c.target] : null } : null;
    });
    const beforeDriveBuf = await page.screenshot({ fullPage: false });
    const vehBefore = await page.evaluate(() =>
      window.__webizenVehicleState ? structuredClone(window.__webizenVehicleState) : null
    );
    await page.keyboard.press("f");
    await page.waitForTimeout(450);
    await page.keyboard.down("w");
    await page.waitForTimeout(1600);
    const vehWhileDriving = await page.evaluate(() =>
      window.__webizenVehicleState ? structuredClone(window.__webizenVehicleState) : null
    );
    await page.keyboard.up("w");
    await page.waitForTimeout(250);
    const vehAfter = await page.evaluate(() =>
      window.__webizenVehicleState ? structuredClone(window.__webizenVehicleState) : null
    );
    const driveModeSnapshot = await page.evaluate(() => {
      const w = window.__webizenNativeWorld || {};
      const c = w.camera;
      return {
        mode: w.movement_mode || w.mode || (document.getElementById("native-mode-drive")?.getAttribute("aria-pressed") === "true" ? "drive" : "unknown"),
        camera: c ? { yaw: Number(c.yaw), pitch: Number(c.pitch), zoom: Number(c.zoom), target: Array.isArray(c.target) ? [...c.target] : null } : null,
      };
    });

    const distMoved =
      vehBefore && vehAfter && Number.isFinite(vehBefore.x) && Number.isFinite(vehAfter.x)
        ? Math.hypot(vehAfter.x - vehBefore.x, vehAfter.z - vehBefore.z)
        : 0;
    const isDrivingNow = Boolean(
      vehWhileDriving?.driving || vehWhileDriving?.active || vehAfter?.driving || vehAfter?.active
    );
    const peakSpeed = Math.max(
      Math.abs(Number(vehWhileDriving?.speed_kmh || 0)),
      Math.abs(Number(vehAfter?.speed_kmh || 0))
    );

    const shotName = `01-desktop-${requestedBackend}-woodland-driving.png`;
    const ss01 = path.join(EVIDENCE_DIR, shotName);
    const afterDriveBuf = await page.screenshot({ path: ss01, fullPage: false });
    const driveDiffRatio = Number(computePngBufferDiffRatio(beforeDriveBuf, afterDriveBuf).toFixed(5));

    result.vehicleDriveCheck = {
      vehBefore,
      vehWhileDriving,
      vehAfter,
      driveModeSnapshot,
      isDrivingNow,
      peakSpeedKmh: Math.round(peakSpeed * 100) / 100,
      distMovedM: Math.round(distMoved * 100) / 100,
      diff_ratio: driveDiffRatio,
    };
    const camAfterDrive = driveModeSnapshot.camera;
    const camDeltaTarget =
      camBeforeDrive && camAfterDrive && Array.isArray(camBeforeDrive.target) && Array.isArray(camAfterDrive.target)
        ? Math.hypot(
            camAfterDrive.target[0] - camBeforeDrive.target[0],
            camAfterDrive.target[1] - camBeforeDrive.target[1],
            camAfterDrive.target[2] - camBeforeDrive.target[2]
          )
        : 0;
    result.checks.driveStateModeIsDrive = driveModeSnapshot.mode === "drive";
    result.checks.liveCameraTelemetryUpdated = Boolean(camBeforeDrive && camAfterDrive && camDeltaTarget > 1e-4);
    result.checks.driveModeAndMotion = Boolean(isDrivingNow && (peakSpeed > 0.1 || distMoved > 0.1));
    result.checks.drivePixelDisplacement = driveDiffRatio >= DRIVE_DIFF_RATIO_THRESHOLD;
    result.screenshots.push(shotName);

    // Press M to open Fullscreen Interactive Map
    await page.keyboard.press("m");
    await page.waitForSelector("#webizen-world-map-modal:not([hidden])", { timeout: 5000 });
    await page.waitForTimeout(450);

    const mapCheck = await page.evaluate(() => {
      const modal = document.getElementById("webizen-world-map-modal");
      const canvas = modal?.querySelector(".wmap-canvas");
      const places = modal?.querySelectorAll(".wmap-place-card")?.length || 0;
      const layersSlot = document.getElementById("webizen-map-layers-slot");
      const layerText = layersSlot?.textContent?.trim() || "";
      const layerInputs = layersSlot?.querySelectorAll("input, button").length || 0;
      const geoState = window.__webizenGeoLayers?.getState?.() || null;
      return {
        open: Boolean(modal && !modal.hidden),
        canvasWidth: canvas?.width || 0,
        canvasHeight: canvas?.height || 0,
        placesCount: places,
        layersSlotMounted: Boolean(layersSlot && layerInputs > 0),
        layersSlotInputs: layerInputs,
        layersSlotPreview: layerText.slice(0, 180),
        geoLayersCount: geoState?.layers?.length || 0,
        defaultExternalConsent: geoState?.default_external_consent || null,
        externalLayersEnabledOnBoot: (geoState?.layers || []).filter(
          (l) => l.scope === "external" && l.enabled
        ).length,
      };
    });
    result.mapCheck = {
      ...mapCheck,
      totalExternalRequestsAtMapOpen: mon.externalRequests.length,
    };
    result.checks.fullscreenMapAndLayers = Boolean(
      mapCheck.open &&
        mapCheck.canvasWidth > 200 &&
        mapCheck.placesCount >= 4 &&
        mapCheck.layersSlotMounted &&
        mapCheck.externalLayersEnabledOnBoot === 0 &&
        mon.externalRequests.length === 0
    );

    const ss02 = path.join(EVIDENCE_DIR, "02-desktop-fullscreen-map-layers.png");
    await page.screenshot({ path: ss02 });
    result.screenshots.push("02-desktop-fullscreen-map-layers.png");

    // Close map via Esc
    await page.keyboard.press("Escape");
    await page.waitForFunction(
      () => document.getElementById("webizen-world-map-modal")?.hidden === true,
      null,
      { timeout: 3000 }
    );
    result.checks.mapClosedViaEsc = true;

    // Open Civics.au Welfare Decision UI
    await page.locator("#webizen-civics-launcher").click();
    await page.waitForSelector("#webizen-civics-panel:not([hidden])", { timeout: 5000 });
    await page.waitForSelector('#webizen-civics-panel [data-role-id="person-rebuilding"]', {
      timeout: 5000,
    });

    // 1. Person Rebuilding role, select rig passat-b7-jayco, make decision choice
    await page.locator('#webizen-civics-panel [data-role-id="person-rebuilding"]').click();
    await page.waitForTimeout(150);
    await page
      .locator('#webizen-civics-panel select[data-civics-field="rig"]')
      .selectOption("passat-b7-jayco");
    await page.waitForTimeout(150);

    const personBeforeText = await page.locator("#webizen-civics-panel .wciv-scopes-grid").textContent();
    await page.locator('#webizen-civics-panel [data-choice-id="rig-passat-jayco"]').click();
    await page.waitForSelector("#webizen-civics-panel .wciv-receipt", { timeout: 5000 });
    await page.waitForTimeout(250);

    const personAfterCheck = await page.evaluate(() => {
      const panel = document.getElementById("webizen-civics-panel");
      const receipt = panel?.querySelector(".wciv-receipt")?.textContent?.trim() || "";
      const scopes = [...(panel?.querySelectorAll(".wciv-scope-card") || [])].map((el) =>
        el.textContent.replace(/\s+/g, " ").trim()
      );
      const rawLs = localStorage.getItem("webizen.civics-welfare.life-chapter-role.v1");
      const parsed = rawLs ? JSON.parse(rawLs) : null;
      return {
        receipt,
        scopes,
        cashAud: parsed?.ledgers?.person?.cash_aud ?? null,
        weeklyExpensesAud: parsed?.ledgers?.person?.weekly_expenses_aud ?? null,
        eventLogLen: parsed?.event_log?.length ?? 0,
      };
    });

    result.civicsPersonCheck = {
      beforeScopesPreview: personBeforeText?.replace(/\s+/g, " ").trim(),
      ...personAfterCheck,
    };
    result.checks.civicsPersonDecisionAndBudget = Boolean(
      personAfterCheck.receipt.includes("Receipt #") &&
        personAfterCheck.scopes.length === 3 &&
        personAfterCheck.cashAud === 950 &&
        personAfterCheck.eventLogLen >= 1
    );

    await page.evaluate(() => {
      const scroller = document.querySelector("#webizen-civics-panel .wciv-scroll");
      if (scroller) scroller.scrollTop = scroller.scrollHeight * 0.45;
    });
    await page.waitForTimeout(150);
    const ss03 = path.join(EVIDENCE_DIR, "03-civics-welfare-person-decision.png");
    await page.screenshot({ path: ss03 });
    result.screenshots.push("03-civics-welfare-person-decision.png");

    // 2. Switch to Council / Government Officer role
    await page.evaluate(() => {
      const scroller = document.querySelector("#webizen-civics-panel .wciv-scroll");
      if (scroller) scroller.scrollTop = 0;
    });
    await page.locator('#webizen-civics-panel [data-role-id="council-officer"]').click();
    await page.waitForSelector('#webizen-civics-panel [data-choice-id="admit-separated-series"]', {
      timeout: 5000,
    });
    await page.locator('#webizen-civics-panel [data-choice-id="admit-separated-series"]').click();
    await page.waitForSelector('#webizen-civics-panel [data-choice-id="approve-full-hub"]', {
      timeout: 5000,
    });
    await page.waitForTimeout(200);

    const councilOptionsCheck = await page.evaluate(() => {
      const panel = document.getElementById("webizen-civics-panel");
      const approveCard = panel
        ?.querySelector('[data-choice-id="approve-full-hub"]')
        ?.closest(".wciv-choice-card");
      const refuseCard = panel
        ?.querySelector('[data-choice-id="refuse-defer"]')
        ?.closest(".wciv-choice-card");
      return {
        approveVisible: Boolean(approveCard),
        refuseVisible: Boolean(refuseCard),
        approveText: approveCard?.textContent?.replace(/\s+/g, " ").trim() || "",
        refuseText: refuseCard?.textContent?.replace(/\s+/g, " ").trim() || "",
      };
    });

    await page.locator('#webizen-civics-panel [data-choice-id="approve-full-hub"]').click();
    await page.waitForTimeout(350);

    const councilAfterCheck = await page.evaluate(() => {
      const panel = document.getElementById("webizen-civics-panel");
      const receipt = panel?.querySelector(".wciv-receipt")?.textContent?.trim() || "";
      const scopes = [...(panel?.querySelectorAll(".wciv-scope-card") || [])].map((el) =>
        el.textContent.replace(/\s+/g, " ").trim()
      );
      const rawLs = localStorage.getItem("webizen.civics-welfare.life-chapter-role.v1");
      const parsed = rawLs ? JSON.parse(rawLs) : null;
      return {
        receipt,
        scopes,
        roleId: parsed?.role_id,
        capexRemaining: parsed?.ledgers?.project?.council_capex_remaining_aud,
        waitlist: parsed?.ledgers?.project?.waitlist_households,
        availableBays: parsed?.ledgers?.community?.available_bays,
        eventLogLen: parsed?.event_log?.length ?? 0,
      };
    });

    await page.evaluate(() => {
      const scroller = document.querySelector("#webizen-civics-panel .wciv-scroll");
      if (scroller) scroller.scrollTop = scroller.scrollHeight * 0.45;
    });
    await page.waitForTimeout(150);
    const ss04 = path.join(EVIDENCE_DIR, "04-civics-welfare-council-decision.png");
    await page.screenshot({ path: ss04 });
    result.screenshots.push("04-civics-welfare-council-decision.png");

    // Verify Council decision persistence across page.reload()
    await page.reload({ waitUntil: "domcontentloaded", timeout: 25000 });
    await waitForWorldBoot(page, 75000);
    await page.locator("#webizen-civics-launcher").click();
    await page.waitForSelector("#webizen-civics-panel:not([hidden])", { timeout: 5000 });
    await page.waitForTimeout(250);

    const councilPersisted = await page.evaluate(() => {
      const rawLs = localStorage.getItem("webizen.civics-welfare.life-chapter-role.v1");
      const parsed = rawLs ? JSON.parse(rawLs) : null;
      const panelText = document.getElementById("webizen-civics-panel")?.textContent || "";
      return {
        roleId: parsed?.role_id,
        capexRemaining: parsed?.ledgers?.project?.council_capex_remaining_aud,
        waitlist: parsed?.ledgers?.project?.waitlist_households,
        eventLogLen: parsed?.event_log?.length ?? 0,
        panelHasUpdatedCapex: panelText.includes("$400,000") || panelText.includes("400,000"),
      };
    });

    result.civicsCouncilCheck = {
      options: councilOptionsCheck,
      after: councilAfterCheck,
      persistedAfterReload: councilPersisted,
    };
    result.checks.civicsCouncilBothOptionsAndPersistence = Boolean(
      councilOptionsCheck.approveVisible &&
        councilOptionsCheck.refuseVisible &&
        /capex/i.test(councilOptionsCheck.approveText) &&
        /waitlist/i.test(councilOptionsCheck.refuseText) &&
        councilAfterCheck.capexRemaining === 400000 &&
        councilPersisted.roleId === "council-officer" &&
        councilPersisted.capexRemaining === 400000 &&
        councilPersisted.eventLogLen >= 2
    );

    // Close Civics panel
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);

    // Press P to open Pack Switcher -> switch to qualiadb-showcase
    await page.keyboard.press("p");
    await page.waitForSelector(".ow-modal:not([hidden])", { timeout: 5000 });
    await page.waitForTimeout(300);

    const showcaseBtn = page
      .locator(".ow-modal .ow-card", { hasText: "qualiadb-showcase" })
      .locator("button");
    await showcaseBtn.click();
    await page.waitForTimeout(400);

    // Close Pack Switcher, press Q to open QualiaDB Live Workbench
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);
    await page.keyboard.press("q");
    await page.waitForSelector('.ow-modal:not([hidden]) h2:has-text("QualiaDB Live Workbench")', {
      timeout: 5000,
    });
    await page.waitForTimeout(400);

    const sparqlCheck = await page.evaluate(() => {
      const meta = document.querySelector(".ow-modal .ow-meta")?.textContent || "";
      const rows = document.querySelectorAll(".ow-modal .ow-table tbody tr").length;
      return { meta, rows };
    });

    // Tab 2: SHACL & Deontic Sandbox (fail closed if native.css global `header` intercepts clicks)
    const shaclTab = page.locator('.ow-modal .ow-tab:has-text("SHACL")');
    await shaclTab.click({ timeout: 3000 });
    result.checks.owModalHeaderDoesNotInterceptTabs = true;
    await page.waitForTimeout(200);
    await page.locator('.ow-modal button:has-text("Load Invalid Collapsed Graph")').click();
    await page.waitForTimeout(150);
    const shaclInvalidText = await page.locator(".ow-modal .ow-notice").textContent();
    await page.locator('.ow-modal button:has-text("Load Valid Graph")').click();
    await page.waitForTimeout(150);
    await page.locator('.ow-modal button:has-text("Emit Receipt")').click();
    await page.waitForTimeout(200);

    // Tab 3: Solar & Thermal Twin
    const solarTab = page.locator('.ow-modal .ow-tab:has-text("Solar")');
    await solarTab.click();
    await page.waitForTimeout(200);
    const solarText = await page.locator(".ow-modal .ow-notice").textContent();
    await page.locator('.ow-modal button:has-text("Log Solar Twin Snapshot")').click();
    await page.waitForTimeout(200);

    // Close Workbench, press P -> switch to ecopunk-biosphere
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);
    await page.keyboard.press("p");
    await page.waitForSelector(".ow-modal:not([hidden])", { timeout: 5000 });
    await page.waitForTimeout(250);
    const ecoBtn = page
      .locator(".ow-modal .ow-card", { hasText: "ecopunk-biosphere" })
      .locator("button");
    await ecoBtn.click();
    await page.waitForTimeout(400);

    // Close modal, press B to open Binoculars/Scanner and log a species
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);
    await page.keyboard.press("b");
    await page.waitForSelector(".ow-scanner:not([hidden])", { timeout: 5000 });
    await page.waitForTimeout(300);
    const scannerPrimaryText = await page.locator(".ow-scanner-hud").textContent();
    const logSpeciesBtn = page.locator('.ow-scanner-hud button:has-text("Log Observation")');
    if (await logSpeciesBtn.isVisible()) {
      await logSpeciesBtn.click();
      await page.waitForTimeout(250);
    }

    // Close scanner, press J to open Field Journal
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);
    await page.keyboard.press("j");
    await page.waitForSelector('.ow-modal:not([hidden]) h2:has-text("Field Journal")', {
      timeout: 5000,
    });
    await page.waitForTimeout(350);

    const journalBeforeReload = await page.evaluate(() => {
      const ctrl = window.__webizenJournalUI;
      return {
        state: ctrl?.getJournalState?.() || null,
        modalSub: document.querySelector(".ow-modal .ow-modal-sub")?.textContent || "",
      };
    });

    const ss05 = path.join(EVIDENCE_DIR, "05-pack-switcher-showcase-journal.png");
    await page.screenshot({ path: ss05 });
    result.screenshots.push("05-pack-switcher-showcase-journal.png");

    // Verify Field Journal persistence across reload
    await page.reload({ waitUntil: "domcontentloaded", timeout: 25000 });
    await waitForWorldBoot(page, 75000);
    await page.keyboard.press("j");
    await page.waitForSelector('.ow-modal:not([hidden]) h2:has-text("Field Journal")', {
      timeout: 5000,
    });
    await page.waitForTimeout(350);

    const journalAfterReload = await page.evaluate(() => {
      const ctrl = window.__webizenJournalUI;
      return {
        state: ctrl?.getJournalState?.() || null,
        modalSub: document.querySelector(".ow-modal .ow-modal-sub")?.textContent || "",
      };
    });

    result.packShowcaseJournalCheck = {
      sparqlCheck,
      shaclInvalidText: shaclInvalidText?.trim() || "",
      solarText: solarText?.trim() || "",
      scannerHasSpecies: /Eucalyptus|Ornithorhynchus|Macropus|Vombatus|Dicksonia|Acacia/i.test(
        scannerPrimaryText || ""
      ),
      journalBeforeReload: {
        activePack: journalBeforeReload.state?.active_pack_id,
        scannedSpeciesCount: journalBeforeReload.state?.scanned_species?.length || 0,
        receiptsCount: journalBeforeReload.state?.receipts?.length || 0,
        modalSub: journalBeforeReload.modalSub,
      },
      journalAfterReload: {
        activePack: journalAfterReload.state?.active_pack_id,
        scannedSpeciesCount: journalAfterReload.state?.scanned_species?.length || 0,
        receiptsCount: journalAfterReload.state?.receipts?.length || 0,
        modalSub: journalAfterReload.modalSub,
      },
    };

    result.checks.workbenchScannerJournalPersistence = Boolean(
      sparqlCheck.rows > 0 &&
        /REFUSED/i.test(shaclInvalidText || "") &&
        /Solar Output/i.test(solarText || "") &&
        result.packShowcaseJournalCheck.scannerHasSpecies &&
        result.packShowcaseJournalCheck.journalAfterReload.scannedSpeciesCount >= 1 &&
        result.packShowcaseJournalCheck.journalAfterReload.receiptsCount >= 2 &&
        result.packShowcaseJournalCheck.journalAfterReload.activePack === "ecopunk-biosphere"
    );

    const gpuProbe = await probeHardwareAndMetrics(page);
    result.gpuProbe = gpuProbe;
    result.waveResults = [];
    const hwOk = !SOFTWARE_ADAPTER_RE.test(gpuProbe.adapterString);
    const fpsOk = gpuProbe.fps_avg >= MIN_HARDWARE_FPS;
    const cookedOk = gpuProbe.cooked_10d_meshes > 0;
    const paletteOk = gpuProbe.palette_uploads > 0;
    const m64Ok = gpuProbe.m64_cells > 0;
    const boneOk = gpuProbe.bone_stretch > 0 && gpuProbe.bone_stretch <= 1.15;
    const guideOk = gpuProbe.field_guide_count > 0;
    recordWaveCheck(result.waveResults, `${requestedBackend}:hardware_adapter`, hwOk, `adapter=${gpuProbe.adapterString || "unknown"}`);
    recordWaveCheck(result.waveResults, `${requestedBackend}:fps_60`, fpsOk, `fps_avg=${gpuProbe.fps_avg} < ${MIN_HARDWARE_FPS}`);
    recordWaveCheck(result.waveResults, `${requestedBackend}:cooked_10d_meshes`, cookedOk, `cooked_10d_meshes=${gpuProbe.cooked_10d_meshes}`);
    recordWaveCheck(result.waveResults, `${requestedBackend}:palette_uploads`, paletteOk, `palette_uploads=${gpuProbe.palette_uploads}`);
    recordWaveCheck(result.waveResults, `${requestedBackend}:m64_cells`, m64Ok, `m64_cells=${gpuProbe.m64_cells}`);
    recordWaveCheck(result.waveResults, `${requestedBackend}:bone_stretch`, boneOk, `bone_stretch=${gpuProbe.bone_stretch}`);
    recordWaveCheck(result.waveResults, `${requestedBackend}:field_guide_populated`, guideOk, `field_guide_count=${gpuProbe.field_guide_count}`);
    if (STRICT_MODE) {
      result.checks.hardwareGpuAdapter = hwOk;
      result.checks.fpsAtLeast60 = fpsOk;
      result.checks.cooked10dMeshesPositive = cookedOk;
      result.checks.paletteUploadsPositive = paletteOk;
      result.checks.m64CellsPositive = m64Ok;
      result.checks.boneStretchWithin115 = boneOk;
      result.checks.fieldGuidePopulated = guideOk;
    }

    result.checks.zeroConsoleErrors = mon.consoleErrors.length === 0;
    result.checks.zeroPageErrors = mon.pageErrors.length === 0;
    result.checks.zeroHttpErrors = mon.httpErrors.length === 0;
    result.checks.zeroExternalRequestsTotal = mon.externalRequests.length === 0;
    result.telemetry = mon;
    result.passed = Object.values(result.checks).every(Boolean);
  } catch (err) {
    result.error = String(err?.stack || err);
    result.telemetry = mon;
    result.passed = false;
  } finally {
    await context.close();
  }
  return result;
}

async function runProfile2Cotter(browser, origin, requestedBackend = "webgl2") {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  const mon = attachMonitors(page, origin);
  const result = {
    name: `Profile 2 — Desktop ${requestedBackend.toUpperCase()} Cotter Drive Entry (1440x900)`,
    requested_backend: requestedBackend,
    url: `${origin}/cotter/?backend=${encodeURIComponent(requestedBackend)}`,
    checks: {},
    screenshots: [],
  };

  try {
    const navT0 = Date.now();
    await page.goto(result.url, { waitUntil: "domcontentloaded", timeout: 25000 });
    const dclMs = Date.now() - navT0;
    const { firstFrameWallMs, bootSnapshot } = await waitForWorldBoot(page, 75000);
    result.timings = {
      dclMs,
      navToFirstFrameMs: Date.now() - navT0,
      dclToFirstFrameMs: firstFrameWallMs,
      bootPhasesFirstFrameMs: bootSnapshot.bootPhases?.firstFrameMs ?? null,
    };
    result.bootSnapshot = bootSnapshot;
    const selectedBackend = bootSnapshot.nativeWorld?.selected_backend || null;
    result.selected_backend = selectedBackend;

    const radarVisible = await page.evaluate(() => {
      const r = document.getElementById("webizen-hud-radar-root");
      if (!r) return false;
      const b = r.getBoundingClientRect();
      return b.width > 40 && b.height > 40;
    });

    await page.locator("#native-world").click({ position: { x: 640, y: 450 } });
    const beforeDriveBuf = await page.screenshot({ fullPage: false });
    const vehBefore = await page.evaluate(() =>
      window.__webizenVehicleState ? structuredClone(window.__webizenVehicleState) : null
    );
    await page.keyboard.press("f");
    await page.waitForTimeout(450);
    await page.keyboard.down("w");
    await page.waitForTimeout(1600);
    const vehWhileDriving = await page.evaluate(() =>
      window.__webizenVehicleState ? structuredClone(window.__webizenVehicleState) : null
    );
    await page.keyboard.up("w");
    await page.waitForTimeout(250);
    const vehAfter = await page.evaluate(() =>
      window.__webizenVehicleState ? structuredClone(window.__webizenVehicleState) : null
    );

    const distMoved =
      vehBefore && vehAfter && Number.isFinite(vehBefore.x) && Number.isFinite(vehAfter.x)
        ? Math.hypot(vehAfter.x - vehBefore.x, vehAfter.z - vehBefore.z)
        : 0;
    const isDrivingNow = Boolean(
      vehWhileDriving?.driving || vehWhileDriving?.active || vehAfter?.driving || vehAfter?.active
    );
    const peakSpeed = Math.max(
      Math.abs(Number(vehWhileDriving?.speed_kmh || 0)),
      Math.abs(Number(vehAfter?.speed_kmh || 0))
    );

    const shotName = `06-cotter-${requestedBackend}-drive-entry.png`;
    const ss06 = path.join(EVIDENCE_DIR, shotName);
    const afterDriveBuf = await page.screenshot({ path: ss06, fullPage: false });
    const driveDiffRatio = Number(computePngBufferDiffRatio(beforeDriveBuf, afterDriveBuf).toFixed(5));

    result.vehicleDriveCheck = {
      vehBefore,
      vehWhileDriving,
      vehAfter,
      isDrivingNow,
      peakSpeedKmh: Math.round(peakSpeed * 100) / 100,
      distMovedM: Math.round(distMoved * 100) / 100,
      diff_ratio: driveDiffRatio,
    };
    result.screenshots.push(shotName);

    result.checks.selectedBackendMatchesRequested = selectedBackend === requestedBackend;
    result.checks.firstFrameRendered = Boolean(
      bootSnapshot.nativeWorld && Number(bootSnapshot.nativeWorld.frames) >= 1
    );
    result.checks.radarVisible = radarVisible;
    result.checks.driveModeAndMotion = Boolean(isDrivingNow && (peakSpeed > 0.1 || distMoved > 0.1));
    result.checks.drivePixelDisplacement = driveDiffRatio >= DRIVE_DIFF_RATIO_THRESHOLD;
    result.checks.zeroHttpErrors = mon.httpErrors.length === 0;
    result.checks.zeroConsoleErrors = mon.consoleErrors.length === 0;
    result.checks.zeroPageErrors = mon.pageErrors.length === 0;
    result.checks.zeroExternalRequests = mon.externalRequests.length === 0;
    result.telemetry = mon;
    result.passed = Object.values(result.checks).every(Boolean);
  } catch (err) {
    result.error = String(err?.stack || err);
    result.telemetry = mon;
    result.passed = false;
  } finally {
    await context.close();
  }
  return result;
}

async function runProfile3Mobile(browser, origin, requestedBackend = "webgl2") {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
    deviceScaleFactor: 2,
  });
  const page = await context.newPage();
  const mon = attachMonitors(page, origin);
  const result = {
    name: `Profile 3 — Mobile Touch Viewport (390x844, ${requestedBackend.toUpperCase()})`,
    requested_backend: requestedBackend,
    url: `${origin}/?backend=${encodeURIComponent(requestedBackend)}`,
    checks: {},
    screenshots: [],
  };

  try {
    const navT0 = Date.now();
    await page.goto(result.url, { waitUntil: "domcontentloaded", timeout: 25000 });
    const dclMs = Date.now() - navT0;
    const { firstFrameWallMs, bootSnapshot } = await waitForWorldBoot(page, 75000);
    result.timings = {
      dclMs,
      navToFirstFrameMs: Date.now() - navT0,
      dclToFirstFrameMs: firstFrameWallMs,
      bootPhasesFirstFrameMs: bootSnapshot.bootPhases?.firstFrameMs ?? null,
    };
    result.bootSnapshot = bootSnapshot;
    const selectedBackend = bootSnapshot.nativeWorld?.selected_backend || null;
    result.selected_backend = selectedBackend;
    result.checks.selectedBackendMatchesRequested = selectedBackend === requestedBackend;

    const layoutMetrics = await page.evaluate(() => {
      const touchRoot = document.getElementById("webizen-touch-controls-root");
      const radar = document.getElementById("webizen-hud-radar-root");
      const walkPad = touchRoot?.querySelector('[data-role="walk-pad"]');
      const actionBar = touchRoot?.querySelector(".wtouch-action-bar");
      const civicsLauncher = document.getElementById("webizen-civics-launcher");
      const owDock = document.getElementById("ow-dock");
      const getRect = (el) => {
        if (!el) return null;
        const cs = getComputedStyle(el);
        if (cs.display === "none" || cs.visibility === "hidden" || el.hidden) return null;
        const r = el.getBoundingClientRect();
        return r.width > 0 && r.height > 0 ? r.toJSON() : null;
      };
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const scale = 2;
      const gw = Math.ceil(vw / scale);
      const gh = Math.ceil(vh / scale);
      const grid = new Uint8Array(gw * gh);
      const chromeSelectors = [
        "#native-mode-bar",
        "#native-explore-dock",
        "#webizen-explorer-bar",
        "#webizen-hud-radar-root",
        "#webizen-civics-launcher",
        "#ow-dock",
        '#webizen-touch-controls-root [data-role="walk-pad"]',
        "#webizen-touch-controls-root .wtouch-action-bar",
        "#native-world-status",
        ".native-pill",
      ];
      for (const sel of chromeSelectors) {
        for (const el of document.querySelectorAll(sel)) {
          const r = getRect(el);
          if (!r) continue;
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
        touchActiveClass: document.documentElement.classList.contains("webizen-touch-active"),
        coarsePointerMatch: window.matchMedia("(pointer: coarse)").matches,
        scrollWidth: document.documentElement.scrollWidth,
        innerWidth: vw,
        innerHeight: vh,
        horizontalOverflowPx: Math.max(0, document.documentElement.scrollWidth - vw),
        hudChromeAreaRatio: Number((covered / grid.length).toFixed(4)),
        rects: {
          radar: getRect(radar),
          walkPad: getRect(walkPad),
          actionBar: getRect(actionBar),
          civicsLauncher: getRect(civicsLauncher),
          owDock: getRect(owDock),
        },
      };
    });

    const overlapRadarWalkPad = rectsOverlap(layoutMetrics.rects.radar, layoutMetrics.rects.walkPad);
    const overlapRadarActionBar = rectsOverlap(layoutMetrics.rects.radar, layoutMetrics.rects.actionBar);
    const overlapWalkPadActionBar = rectsOverlap(
      layoutMetrics.rects.walkPad,
      layoutMetrics.rects.actionBar
    );
    const overlapRadarCivics = rectsOverlap(
      layoutMetrics.rects.radar,
      layoutMetrics.rects.civicsLauncher
    );

    result.mobileLayout = {
      ...layoutMetrics,
      overlaps: {
        radarVsWalkPad: overlapRadarWalkPad,
        radarVsActionBar: overlapRadarActionBar,
        walkPadVsActionBar: overlapWalkPadActionBar,
        radarVsCivicsLauncher: overlapRadarCivics,
      },
    };

    const ss07 = path.join(EVIDENCE_DIR, "07-mobile-touch-viewport.png");
    await page.screenshot({ path: ss07 });
    result.screenshots.push("07-mobile-touch-viewport.png");

    // Tap Map button on touch controls
    const mapBtn = page.locator('#webizen-touch-controls-root [data-action="map"]');
    await mapBtn.tap();
    await page.waitForSelector("#webizen-world-map-modal:not([hidden])", { timeout: 5000 });
    await page.waitForTimeout(300);

    const mapOpenOnTouch = await page.evaluate(() => {
      const m = document.getElementById("webizen-world-map-modal");
      return Boolean(m && !m.hidden && m.getBoundingClientRect().width > 200);
    });

    result.checks.touchControlsMountedAndVisible = Boolean(
      layoutMetrics.touchActiveClass && layoutMetrics.rects.walkPad && layoutMetrics.rects.actionBar
    );
    result.checks.noRadarTouchOverlap = !overlapRadarWalkPad && !overlapRadarActionBar;
    result.checks.zeroHorizontalOverflow = layoutMetrics.horizontalOverflowPx <= 1;
    result.waveResults = [];
    const chromeOk = layoutMetrics.hudChromeAreaRatio < 0.25;
    recordWaveCheck(
      result.waveResults,
      `mobile:${requestedBackend}:hud_chrome_lt_25pct`,
      chromeOk,
      `hudChromeAreaRatio=${layoutMetrics.hudChromeAreaRatio}`
    );
    if (STRICT_MODE) {
      result.checks.mobileHudChromeLt25Pct = chromeOk;
    }
    result.checks.touchMapButtonOpensMap = mapOpenOnTouch;
    result.checks.zeroHttpErrors = mon.httpErrors.length === 0;
    result.checks.zeroConsoleErrors = mon.consoleErrors.length === 0;
    result.checks.zeroPageErrors = mon.pageErrors.length === 0;
    result.checks.zeroExternalRequests = mon.externalRequests.length === 0;
    result.telemetry = mon;
    result.passed = Object.values(result.checks).every(Boolean);
  } catch (err) {
    result.error = String(err?.stack || err);
    result.telemetry = mon;
    result.passed = false;
  } finally {
    await context.close();
  }
  return result;
}

async function runProfile4ReadingFallback(browser, origin) {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    javaScriptEnabled: false,
  });
  const page = await context.newPage();
  const mon = attachMonitors(page, origin);
  const result = {
    name: "Profile 4 — No-GPU / No-JS Reading Fallback (/publication/reading.html)",
    url: `${origin}/publication/reading.html`,
    checks: {},
    screenshots: [],
  };

  try {
    const res = await page.goto(result.url, { waitUntil: "load", timeout: 15000 });
    const status = res?.status() || 0;
    const h1Text = await page.locator("h1").first().textContent();
    const sectionCount = await page.locator("main section").count();
    const bodyChars = (await page.locator("body").textContent())?.trim().length || 0;

    result.readingDetails = {
      httpStatus: status,
      h1Text: h1Text?.trim() || "",
      sectionCount,
      bodyChars,
    };

    result.checks.http200 = status === 200;
    result.checks.readableContent = Boolean(h1Text && sectionCount >= 5 && bodyChars > 1000);
    result.checks.zeroBrokenAssets = mon.httpErrors.length === 0;
    result.checks.zeroExternalRequests = mon.externalRequests.length === 0;
    result.telemetry = mon;
    result.passed = Object.values(result.checks).every(Boolean);
  } catch (err) {
    result.error = String(err?.stack || err);
    result.telemetry = mon;
    result.passed = false;
  } finally {
    await context.close();
  }
  return result;
}

async function main() {
  const startedAt = new Date().toISOString();
  let contentCheck = null;
  try {
    const out = execFileSync(
      resolvePythonCommand(),
      [path.join(REPO_ROOT, "tooling", "add_world_content.py"), "check-all"],
      { encoding: "utf8", timeout: 30000 }
    );
    contentCheck = JSON.parse(out.trim());
  } catch (err) {
    contentCheck = { status: "ERROR", error: String(err) };
  }

  const wasmPath = path.join(SITE_DIR, "pkg", "native-world", "webizen_world_bg.wasm");
  const wasmStat = fs.existsSync(wasmPath) ? fs.statSync(wasmPath) : null;
  const wasm_sha256 = computeWasmSha256(wasmPath);
  const rawGithubCartridgeHits = scanCartridgesForRawGithub();
  const rootWaveResults = [];
  recordWaveCheck(
    rootWaveResults,
    "cartridges:zero_raw_githubusercontent",
    rawGithubCartridgeHits.length === 0,
    `hits=${JSON.stringify(rawGithubCartridgeHits)}`
  );

  let unmodifiedBootGate = null;
  let serverPort = 0;
  const profiles = {};

  await withOptionalWorldServer(process.env.WEBIZEN_URL || null, async (origin, port) => {
    serverPort = port;
    let webgpuBrowser = null;
    let webgl2Browser = null;
    try {
      webgpuBrowser = await playwright.chromium.launch({
        executablePath: CHROME_PATH,
        headless: true,
        args: WEBGPU_LAUNCH_ARGS,
        env: webgpuLaunchEnv(),
      });
      webgl2Browser = await playwright.chromium.launch({
        executablePath: CHROME_PATH,
        headless: true,
        args: WEBGL2_LAUNCH_ARGS,
      });

      console.log("Step 0: Testing unmodified site boot (WebGPU + WebGL2)...");
      const bootWebgpu = await runUnmodifiedBootGate(webgpuBrowser, origin, "webgpu");
      const bootWebgl2 = await runUnmodifiedBootGate(webgl2Browser, origin, "webgl2");
      unmodifiedBootGate = {
        passed: Boolean(bootWebgpu.passed && bootWebgl2.passed),
        webgpu: bootWebgpu,
        webgl2: bootWebgl2,
      };
      console.log(`  unmodified_boot_gate: ${unmodifiedBootGate.passed ? "PASS" : "FAIL"}`);

      console.log("Step 1a: Running Desktop WebGPU Open World...");
      profiles.profile0_webgpu_desktop = await runProfile1Desktop(webgpuBrowser, origin, "webgpu");
      console.log(`  profile0_webgpu_desktop: ${profiles.profile0_webgpu_desktop.passed ? "PASS" : "FAIL"}`);

      console.log("Step 1b: Running Desktop WebGPU Cotter Drive...");
      profiles.profile0_webgpu_cotter = await runProfile2Cotter(webgpuBrowser, origin, "webgpu");
      console.log(`  profile0_webgpu_cotter: ${profiles.profile0_webgpu_cotter.passed ? "PASS" : "FAIL"}`);

      console.log("Step 2: Running Profile 1 (Desktop WebGL2)...");
      profiles.profile1_desktop = await runProfile1Desktop(webgl2Browser, origin, "webgl2");
      console.log(`  profile1_desktop: ${profiles.profile1_desktop.passed ? "PASS" : "FAIL"}`);

      console.log("Step 3: Running Profile 2 (Cotter Drive WebGL2)...");
      profiles.profile2_cotter = await runProfile2Cotter(webgl2Browser, origin, "webgl2");
      console.log(`  profile2_cotter: ${profiles.profile2_cotter.passed ? "PASS" : "FAIL"}`);

      console.log("Step 4: Running Profile 3 (Mobile Touch WebGL2)...");
      profiles.profile3_mobile = await runProfile3Mobile(webgl2Browser, origin, "webgl2");
      console.log(`  profile3_mobile: ${profiles.profile3_mobile.passed ? "PASS" : "FAIL"}`);

      console.log("Step 5: Running Profile 4 (No-JS Reading Fallback)...");
      profiles.profile4_reading = await runProfile4ReadingFallback(webgl2Browser, origin);
      console.log(`  profile4_reading: ${profiles.profile4_reading.passed ? "PASS" : "FAIL"}`);
    } finally {
      if (webgpuBrowser) await webgpuBrowser.close();
      if (webgl2Browser) await webgl2Browser.close();
    }
  });

  const allProfilesPassed = Object.values(profiles).every((p) => p.passed);
  const strictCartridgeOk = rawGithubCartridgeHits.length === 0;
  const overallUnmodifiedGatePassed = Boolean(
    unmodifiedBootGate?.passed && allProfilesPassed && (!STRICT_MODE || strictCartridgeOk)
  );
  const assertionsPassed = Object.values(profiles).reduce(
    (acc, p) => acc + Object.values(p.checks || {}).filter(Boolean).length,
    0
  );
  const wave_failures = [
    ...rootWaveResults.filter((r) => !r.passed),
    ...Object.values(profiles).flatMap((p) => (p?.waveResults || []).filter((r) => !r.passed)),
  ];

  const summary = {
    schema: "webizen.open-world.qa-gate/v1",
    started_at: startedAt,
    completed_at: new Date().toISOString(),
    art_approval: "PENDING_HUMAN_REVIEW",
    wasm_sha256,
    gate_wave0_mode: GATE_WAVE0,
    strict_mode: STRICT_MODE,
    min_hardware_fps: MIN_HARDWARE_FPS,
    raw_github_cartridge_hits: rawGithubCartridgeHits,
    wave_checks: rootWaveResults,
    wave_failures,
    server_port: serverPort,
    assertions_passed: assertionsPassed,
    wasm_artifact: wasmStat
      ? {
          path: "site/pkg/native-world/webizen_world_bg.wasm",
          bytes: wasmStat.size,
          mtime_iso: wasmStat.mtime.toISOString(),
          sha256: wasm_sha256,
        }
      : null,
    content_validator: contentCheck,
    unmodified_boot_gate: unmodifiedBootGate,
    touch_controls_isolation_applied: false,
    all_profiles_passed: allProfilesPassed,
    overall_unmodified_gate_passed: overallUnmodifiedGatePassed,
    profiles,
  };

  const outJsonPath = path.join(EVIDENCE_DIR, "qa-results.json");
  fs.writeFileSync(outJsonPath, JSON.stringify(summary, null, 2), "utf8");
  console.log(
    JSON.stringify(
      {
        overall_unmodified_gate_passed: overallUnmodifiedGatePassed,
        all_profiles_passed: allProfilesPassed,
        outJsonPath,
        content_validator: contentCheck,
      },
      null,
      2
    )
  );
  for (const [key, p] of Object.entries(profiles)) {
    console.log(`\n[${p.passed ? "PASS" : "FAIL"}] ${key}: ${p.name}`);
    console.log("  checks:", JSON.stringify(p.checks));
    if (p.timings) console.log("  timings:", JSON.stringify(p.timings));
    if (p.error) console.log("  error:", p.error);
    if (p.telemetry?.consoleErrors?.length) console.log("  consoleErrors:", p.telemetry.consoleErrors);
    if (p.telemetry?.pageErrors?.length) console.log("  pageErrors:", p.telemetry.pageErrors);
    if (p.telemetry?.httpErrors?.length) console.log("  httpErrors:", p.telemetry.httpErrors);
    if (p.telemetry?.externalRequests?.length) console.log("  externalRequests:", p.telemetry.externalRequests);
  }
  if (!overallUnmodifiedGatePassed) {
    throw new Error("Open-world QA gate failed (see evidence/open-world/qa-results.json)");
  }
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
