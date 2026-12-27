// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Reduced-motion mobile viewport and no-WebGL/WebGPU fallback qualification on /lab/ (MOCK-11, ENF-03).
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {
  NO_GPU_LAUNCH_ARGS,
  REPO_ROOT,
  WEBGL2_LAUNCH_ARGS,
  resolveChromeExecutable,
  resolvePlaywright,
  withOptionalWorldServer,
} = require("../_portable_playwright.cjs");

const { chromium } = resolvePlaywright();

(async () => {
  const executablePath = resolveChromeExecutable();
  const preferredBase = process.env.WEBIZEN_URL || "http://127.0.0.1:8800";
  let assertionsPassed = 0;
  const bump = () => {
    assertionsPassed += 1;
  };

  await withOptionalWorldServer(preferredBase, async (baseUrl) => {
    const opts = { executablePath, headless: true };

    // 1. Reduced-motion mobile viewport check on live native Rust/WASM /lab/
    const b = await chromium.launch({
      ...opts,
      args: WEBGL2_LAUNCH_ARGS,
    });
    let reduced;
    try {
      const p = await b.newPage({
        reducedMotion: "reduce",
        viewport: { width: 390, height: 844 },
      });
      const reducedErrors = [];
      const reducedConsoleErrors = [];
      const reducedHttpErrors = [];
      p.on("pageerror", (e) => reducedErrors.push(e.message));
      p.on("console", (m) => {
        if (m.type() === "error") reducedConsoleErrors.push(m.text());
      });
      p.on("response", (r) => {
        if (r.status() >= 400) reducedHttpErrors.push({ url: r.url(), status: r.status() });
      });

      await p.goto(`${baseUrl}/lab/?backend=webgl2`, { waitUntil: "domcontentloaded" });
      await p.waitForFunction(
        () => Boolean(window.__webizenNativeWorld && window.__webizenNativeWorld.upload?.uploaded),
        null,
        { timeout: 45000 }
      );
      reduced = await p.evaluate(() => ({
        renderer: window.__webizenNativeWorld?.renderer || null,
        assetsLoaded: window.__webizenNativeWorld?.upload?.assets_loaded || 0,
        prefersReducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
        readingLink: Boolean(document.querySelector('a[href="/publication/reading.html"]')),
        width: window.innerWidth,
        scroll: document.documentElement.scrollWidth,
      }));
      reduced.pageErrors = reducedErrors;
      reduced.consoleErrors = reducedConsoleErrors;
      reduced.httpErrors = reducedHttpErrors;
    } finally {
      await b.close();
    }

    assert.deepEqual(reduced.pageErrors, [], "Reduced-motion lab view threw pageerror");
    bump();
    assert.deepEqual(reduced.consoleErrors, [], `Console errors: ${reduced.consoleErrors.join("; ")}`);
    bump();
    assert.deepEqual(reduced.httpErrors, [], `HTTP >= 400: ${JSON.stringify(reduced.httpErrors)}`);
    bump();
    assert.equal(reduced.prefersReducedMotion, true);
    bump();
    assert.ok(reduced.assetsLoaded > 0, "Expected uploaded assets in reduced-motion /lab/ boot");
    bump();
    assert.equal(reduced.width, 390);
    bump();
    assert.ok(
      reduced.scroll <= reduced.width,
      `Reduced-motion mobile layout overflowed (${reduced.scroll} > ${reduced.width})`
    );
    bump();
    assert.equal(reduced.readingLink, true);
    bump();

    // 2. No-GPU (--disable-webgl --disable-webgl2 --disable-features=WebGPU) reading fallback check
    const noGpu = await chromium.launch({
      ...opts,
      args: NO_GPU_LAUNCH_ARGS,
    });
    let fallback;
    try {
      const q = await noGpu.newPage({ viewport: { width: 1280, height: 800 } });
      const fallbackErrors = [];
      const fallbackHttpErrors = [];
      q.on("pageerror", (e) => fallbackErrors.push(e.message));
      q.on("response", (r) => {
        if (r.status() >= 400) fallbackHttpErrors.push({ url: r.url(), status: r.status() });
      });

      await q.goto(`${baseUrl}/lab/`, { waitUntil: "domcontentloaded" });
      await q.waitForFunction(
        () =>
          Boolean(
            document.getElementById("native-fallback") ||
              (document.getElementById("native-world-status")?.textContent || "").length > 5
          ),
        null,
        { timeout: 30000 }
      );
      await q.waitForTimeout(1000);
      fallback = await q.evaluate(() => ({
        hasFallbackNode: Boolean(document.getElementById("native-fallback")),
        statusText: document.getElementById("native-world-status")?.textContent || "",
        readingLink: Boolean(
          document.querySelector('a[href="/publication/reading.html"], a[href="/reading.html"]')
        ),
      }));
      const readingResp = await q.goto(`${baseUrl}/publication/reading.html`, {
        waitUntil: "domcontentloaded",
      });
      fallback.readingStatus = readingResp ? readingResp.status() : 0;
      fallback.readingSections = await q.locator("section").count();
      fallback.pageErrors = fallbackErrors;
      fallback.httpErrors = fallbackHttpErrors;
    } finally {
      await noGpu.close();
    }

    assert.deepEqual(fallback.pageErrors, [], "No-GPU fallback view threw pageerror");
    bump();
    assert.deepEqual(fallback.httpErrors, [], `Fallback HTTP >= 400: ${JSON.stringify(fallback.httpErrors)}`);
    bump();
    assert.equal(fallback.readingLink, true, "No-GPU fallback must expose reading-view link");
    bump();
    assert.ok(
      fallback.hasFallbackNode || fallback.statusText.trim().length > 5,
      "No-GPU fallback notice missing"
    );
    bump();
    assert.equal(fallback.readingStatus, 200, "Reading route must return HTTP 200");
    bump();
    assert.ok(fallback.readingSections >= 5, "Reading route must render >= 5 readable sections");
    bump();

    const outPath = path.resolve(
      process.env.WEBIZEN_FALLBACKS_OUT ||
        path.join(REPO_ROOT, "evidence/integration/fallbacks.json")
    );
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    const result = {
      schema: "webizen.integration.fallbacks-receipt/v1",
      assertions_passed: assertionsPassed,
      reduced,
      fallback,
    };
    fs.writeFileSync(outPath, JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result));
  });
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
