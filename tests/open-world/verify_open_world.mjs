#!/usr/bin/env node
/*
 * Webizen Open-World — Independent 4-Profile End-to-End QA Gate (OW-14)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 */

import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const playwright = require(
  "C:/Users/Hp/AppData/Local/npm-cache/_npx/9833c18b2d85bc59/node_modules/playwright-core"
);

const REPO_ROOT = "C:/github/webizen-website";
const SITE_DIR = path.join(REPO_ROOT, "_site");
const EVIDENCE_DIR = path.join(REPO_ROOT, "evidence", "open-world");
const CHROME_PATH = "C:/Program Files/Google/Chrome/Application/chrome.exe";

fs.mkdirSync(EVIDENCE_DIR, { recursive: true });

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".ttl": "text/plain; charset=utf-8",
  ".n3": "text/plain; charset=utf-8",
  ".vibe": "text/plain; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".md": "text/markdown; charset=utf-8",
  ".q42": "application/octet-stream",
  ".10d": "application/octet-stream",
  ".hmc": "application/octet-stream",
  ".f32": "application/octet-stream",
  ".bin": "application/octet-stream",
  ".glb": "model/gltf-binary",
};

function startStaticServer(rootDir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      try {
        const parsed = new URL(req.url || "/", "http://127.0.0.1");
        let pathname = decodeURIComponent(parsed.pathname);
        if (pathname.endsWith("/")) pathname += "index.html";
        let fullPath = path.normalize(path.join(rootDir, pathname));
        if (!fullPath.startsWith(path.normalize(rootDir))) {
          res.writeHead(403, { "Content-Type": "text/plain" });
          res.end("Forbidden");
          return;
        }
        if (fs.existsSync(fullPath) && fs.statSync(fullPath).isDirectory()) {
          fullPath = path.join(fullPath, "index.html");
        }
        if (!fs.existsSync(fullPath)) {
          res.writeHead(404, {
            "Content-Type": "text/plain",
            "Cross-Origin-Opener-Policy": "same-origin",
            "Cross-Origin-Embedder-Policy": "require-corp",
          });
          res.end(`Not Found: ${pathname}`);
          return;
        }
        const ext = path.extname(fullPath).toLowerCase();
        const mime = MIME_TYPES[ext] || "application/octet-stream";
        const stat = fs.statSync(fullPath);
        res.writeHead(200, {
          "Content-Type": mime,
          "Content-Length": stat.size,
          "Cross-Origin-Opener-Policy": "same-origin",
          "Cross-Origin-Embedder-Policy": "require-corp",
          "Cross-Origin-Resource-Policy": "same-origin",
          "Cache-Control": "no-cache",
        });
        if (req.method === "HEAD") {
          res.end();
          return;
        }
        fs.createReadStream(fullPath).pipe(res);
      } catch (err) {
        res.writeHead(500, { "Content-Type": "text/plain" });
        res.end(String(err));
      }
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port, origin: `http://127.0.0.1:${addr.port}` });
    });
  });
}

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

/**
 * Fault-isolation route used ONLY if unmodified boot fails due to the known P0
 * `MutationObserver` self-mutation infinite microtask loop in `touch-controls.js`.
 * Keeps 100% of `touch-controls.js` active while ignoring self-mutations inside `root`/`optInBtn`.
 */
async function installTouchControlsLoopIsolation(page) {
  const touchPath = path.join(SITE_DIR, "world", "touch-controls.js");
  const raw = fs.readFileSync(touchPath, "utf8");
  const target = "new window.MutationObserver(() => syncLayoutClearance())";
  const replacement =
    "new window.MutationObserver((records) => { if (records.every((r) => root.contains(r.target) || (optInBtn && optInBtn.contains(r.target)))) return; syncLayoutClearance(); })";
  if (!raw.includes(target)) {
    throw new Error("Expected MutationObserver line not found in touch-controls.js");
  }
  const patched = raw.replace(target, replacement);
  await page.route("**/world/touch-controls.js", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/javascript; charset=utf-8",
      headers: {
        "Cross-Origin-Resource-Policy": "same-origin",
      },
      body: patched,
    })
  );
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

async function runUnmodifiedBootGate(browser, origin) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  const mon = attachMonitors(page, origin);
  const t0 = Date.now();
  try {
    await page.goto(`${origin}/?backend=webgl2`, {
      waitUntil: "domcontentloaded",
      timeout: 10000,
    });
    const dclMs = Date.now() - t0;
    const alive = await page.evaluate(() => ({
      readyState: document.readyState,
      radarMounted: Boolean(document.getElementById("webizen-hud-radar-root")),
      touchMounted: Boolean(document.getElementById("webizen-touch-controls-root")),
    }));
    return {
      passed: true,
      dclMs,
      alive,
      telemetry: mon,
    };
  } catch (err) {
    return {
      passed: false,
      elapsedMs: Date.now() - t0,
      error: String(err?.message || err),
      diagnosis:
        "P0 main-thread infinite microtask loop in site/world/touch-controls.js (lines 739-753 & 984-999): MutationObserver observes document.body subtree style/class/hidden attributes and synchronously calls syncLayoutClearance(), which mutates root.style.setProperty(...) and optInBtn.style.setProperty(...) on every delivery, freezing the renderer thread before DOMContentLoaded or WASM boot.",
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

async function runProfile1Desktop(browser, origin, isolateTouchLoop) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  if (isolateTouchLoop) await installTouchControlsLoopIsolation(page);
  const mon = attachMonitors(page, origin);
  const result = {
    name: "Profile 1 — Desktop WebGL2 Open World (1440x900)",
    url: `${origin}/?backend=webgl2`,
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

    // Press F to enter drive mode and hold W to drive
    await page.locator("#native-world").click({ position: { x: 720, y: 450 } });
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

    result.vehicleDriveCheck = {
      vehBefore,
      vehWhileDriving,
      vehAfter,
      isDrivingNow,
      peakSpeedKmh: Math.round(peakSpeed * 100) / 100,
      distMovedM: Math.round(distMoved * 100) / 100,
    };
    result.checks.driveModeAndMotion = Boolean(isDrivingNow && (peakSpeed > 0.1 || distMoved > 0.1));

    const ss01 = path.join(EVIDENCE_DIR, "01-desktop-woodland-driving.png");
    await page.screenshot({ path: ss01 });
    result.screenshots.push("01-desktop-woodland-driving.png");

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
    const nonEwmExternalRequests = mon.externalRequests.filter(
      (r) => !/\/intenteco\//i.test(r.url)
    );
    result.mapCheck = {
      ...mapCheck,
      nonEwmExternalRequestsCount: nonEwmExternalRequests.length,
      totalExternalRequestsAtMapOpen: mon.externalRequests.length,
    };
    result.checks.fullscreenMapAndLayers = Boolean(
      mapCheck.open &&
        mapCheck.canvasWidth > 200 &&
        mapCheck.placesCount >= 4 &&
        mapCheck.layersSlotMounted &&
        mapCheck.externalLayersEnabledOnBoot === 0 &&
        nonEwmExternalRequests.length === 0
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

    // Tab 2: SHACL & Deontic Sandbox (explicitly check if native.css global `header` intercepts clicks!)
    const shaclTab = page.locator('.ow-modal .ow-tab:has-text("SHACL")');
    let modalHeaderInterceptedClick = false;
    try {
      await shaclTab.click({ timeout: 3000 });
    } catch (clickErr) {
      if (/intercepts pointer events/i.test(String(clickErr))) {
        modalHeaderInterceptedClick = true;
        await shaclTab.dispatchEvent("click");
      } else {
        throw clickErr;
      }
    }
    result.checks.owModalHeaderDoesNotInterceptTabs = !modalHeaderInterceptedClick;
    await page.waitForTimeout(200);
    await page.locator('.ow-modal button:has-text("Load Invalid Collapsed Graph")').click({ force: modalHeaderInterceptedClick });
    await page.waitForTimeout(150);
    const shaclInvalidText = await page.locator(".ow-modal .ow-notice").textContent();
    await page.locator('.ow-modal button:has-text("Load Valid Graph")').click({ force: modalHeaderInterceptedClick });
    await page.waitForTimeout(150);
    await page.locator('.ow-modal button:has-text("Emit Receipt")').click({ force: modalHeaderInterceptedClick });
    await page.waitForTimeout(200);

    // Tab 3: Solar & Thermal Twin
    const solarTab = page.locator('.ow-modal .ow-tab:has-text("Solar")');
    if (modalHeaderInterceptedClick) {
      await solarTab.dispatchEvent("click");
    } else {
      await solarTab.click();
    }
    await page.waitForTimeout(200);
    const solarText = await page.locator(".ow-modal .ow-notice").textContent();
    await page.locator('.ow-modal button:has-text("Log Solar Twin Snapshot")').dispatchEvent("click");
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
    if (modalHeaderInterceptedClick) {
      await ecoBtn.dispatchEvent("click");
    } else {
      await ecoBtn.click();
    }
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

async function runProfile2Cotter(browser, origin, isolateTouchLoop) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  if (isolateTouchLoop) await installTouchControlsLoopIsolation(page);
  const mon = attachMonitors(page, origin);
  const result = {
    name: "Profile 2 — Desktop Cotter Drive Entry (1440x900)",
    url: `${origin}/cotter/?backend=webgl2`,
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

    const radarVisible = await page.evaluate(() => {
      const r = document.getElementById("webizen-hud-radar-root");
      if (!r) return false;
      const b = r.getBoundingClientRect();
      return b.width > 40 && b.height > 40;
    });

    await page.locator("#native-world").click({ position: { x: 640, y: 450 } });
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

    result.vehicleDriveCheck = {
      vehBefore,
      vehWhileDriving,
      vehAfter,
      isDrivingNow,
      peakSpeedKmh: Math.round(peakSpeed * 100) / 100,
      distMovedM: Math.round(distMoved * 100) / 100,
    };

    const ss06 = path.join(EVIDENCE_DIR, "06-cotter-drive-entry.png");
    await page.screenshot({ path: ss06 });
    result.screenshots.push("06-cotter-drive-entry.png");

    result.checks.firstFrameRendered = Boolean(
      bootSnapshot.nativeWorld && Number(bootSnapshot.nativeWorld.frames) >= 1
    );
    result.checks.radarVisible = radarVisible;
    result.checks.driveModeAndMotion = Boolean(isDrivingNow && (peakSpeed > 0.1 || distMoved > 0.1));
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

async function runProfile3Mobile(browser, origin, isolateTouchLoop) {
  const context = await browser.newContext({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    isMobile: true,
    deviceScaleFactor: 2,
  });
  const page = await context.newPage();
  if (isolateTouchLoop) await installTouchControlsLoopIsolation(page);
  const mon = attachMonitors(page, origin);
  const result = {
    name: "Profile 3 — Mobile Touch Viewport (390x844, hasTouch)",
    url: `${origin}/?backend=webgl2`,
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
      return {
        touchActiveClass: document.documentElement.classList.contains("webizen-touch-active"),
        coarsePointerMatch: window.matchMedia("(pointer: coarse)").matches,
        scrollWidth: document.documentElement.scrollWidth,
        innerWidth: window.innerWidth,
        horizontalOverflowPx: Math.max(0, document.documentElement.scrollWidth - window.innerWidth),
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
      "python",
      [path.join(REPO_ROOT, "tooling", "add_world_content.py"), "check-all"],
      { encoding: "utf8", timeout: 30000 }
    );
    contentCheck = JSON.parse(out.trim());
  } catch (err) {
    contentCheck = { status: "ERROR", error: String(err) };
  }

  const wasmPath = path.join(SITE_DIR, "pkg", "native-world", "webizen_world_bg.wasm");
  const wasmStat = fs.existsSync(wasmPath) ? fs.statSync(wasmPath) : null;

  const { server, port, origin } = await startStaticServer(SITE_DIR);
  let browser = null;
  let unmodifiedBootGate = null;
  let isolateTouchLoop = false;
  const profiles = {};

  try {
    browser = await playwright.chromium.launch({
      executablePath: CHROME_PATH,
      headless: true,
      args: [
        "--enable-unsafe-webgpu",
        "--ignore-gpu-blocklist",
        "--enable-webgl",
        "--enable-webgl2",
      ],
    });

    console.log("Step 0: Testing unmodified _site boot...");
    unmodifiedBootGate = await runUnmodifiedBootGate(browser, origin);
    console.log(`  unmodified_boot_gate: ${unmodifiedBootGate.passed ? "PASS" : "FAIL"}`);
    if (!unmodifiedBootGate.passed) {
      isolateTouchLoop = true;
      console.log(
        "  Isolating touch-controls.js MutationObserver self-mutation loop in-memory for 4-profile deep QA..."
      );
    }

    console.log("Step 1: Running Profile 1 (Desktop WebGL2)...");
    profiles.profile1_desktop = await runProfile1Desktop(browser, origin, isolateTouchLoop);
    console.log(`  profile1_desktop: ${profiles.profile1_desktop.passed ? "PASS" : "FAIL"}`);

    console.log("Step 2: Running Profile 2 (Cotter Drive)...");
    profiles.profile2_cotter = await runProfile2Cotter(browser, origin, isolateTouchLoop);
    console.log(`  profile2_cotter: ${profiles.profile2_cotter.passed ? "PASS" : "FAIL"}`);

    console.log("Step 3: Running Profile 3 (Mobile Touch)...");
    profiles.profile3_mobile = await runProfile3Mobile(browser, origin, isolateTouchLoop);
    console.log(`  profile3_mobile: ${profiles.profile3_mobile.passed ? "PASS" : "FAIL"}`);

    console.log("Step 4: Running Profile 4 (No-JS Reading Fallback)...");
    profiles.profile4_reading = await runProfile4ReadingFallback(browser, origin);
    console.log(`  profile4_reading: ${profiles.profile4_reading.passed ? "PASS" : "FAIL"}`);
  } finally {
    if (browser) await browser.close();
    await new Promise((res) => server.close(res));
  }

  const allProfilesPassed = Object.values(profiles).every((p) => p.passed);
  const overallUnmodifiedGatePassed = Boolean(unmodifiedBootGate?.passed && allProfilesPassed);

  const summary = {
    schema: "webizen.open-world.qa-gate/v1",
    started_at: startedAt,
    completed_at: new Date().toISOString(),
    server_port: port,
    wasm_artifact: wasmStat
      ? {
          path: "_site/pkg/native-world/webizen_world_bg.wasm",
          bytes: wasmStat.size,
          mtime_iso: wasmStat.mtime.toISOString(),
        }
      : null,
    content_validator: contentCheck,
    unmodified_boot_gate: unmodifiedBootGate,
    touch_controls_isolation_applied: isolateTouchLoop,
    all_profiles_passed_after_isolation: allProfilesPassed,
    overall_unmodified_gate_passed: overallUnmodifiedGatePassed,
    profiles,
  };

  const outJsonPath = path.join(EVIDENCE_DIR, "qa-results.json");
  fs.writeFileSync(outJsonPath, JSON.stringify(summary, null, 2), "utf8");
  console.log(
    JSON.stringify(
      {
        overall_unmodified_gate_passed: overallUnmodifiedGatePassed,
        touch_controls_isolation_applied: isolateTouchLoop,
        all_profiles_passed_after_isolation: allProfilesPassed,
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
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
