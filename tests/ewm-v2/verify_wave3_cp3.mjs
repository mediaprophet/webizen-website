// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Wave 3 CP-3 / HG-2 live browser verifier across WebGPU and WebGL2:
// - Pre-consent external HTTP request gate (0 external requests on boot)
// - 4 distinct WGS84 regions (Cotter, Talbingo, Omeo 1834, Sydney) with distinct DEM & SHA-256 (ENF-09)
// - Adjacent tile seam delta < 0.05 m & ground placement gap <= 0.02 m
// - Deterministic solar ephemeris captures: Dawn (06:15), Midday (12:30), Golden Hour (17:45), Night (22:30) AEST
// - Golden Hour vs Midday R/B chromaticity shift & non-flat moonlit night sky
// - Zero route-interception monkey-patching. Receipt art_approval = PENDING_HUMAN_REVIEW.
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
const OUT_DIR = path.join(ROOT, "artifacts", "overnight-review", "wave-3");

const REGIONS = [
  { id: "cotter", label: "Cotter", lat: -35.325045, lon: 148.951647, buttonSel: '[data-region="cotter"], #native-tour-stop-community-grounds' },
  { id: "talbingo", label: "Talbingo", lat: -35.5850, lon: 148.3000, buttonSel: '[data-region="talbingo"], [data-feature-id="talbingo-jounama"]' },
  { id: "omeo-1834", label: "Omeo 1834", lat: -36.9820, lon: 147.6120, buttonSel: '[data-region="omeo-1834"], [data-feature-id="hist-lake-omeo-kariwon-1835"]' },
  { id: "sydney", label: "Sydney", lat: -33.8688, lon: 151.2093, buttonSel: '[data-region="sydney"], [data-feature-id="sydney-harbour"]' },
];

// Verified 2026-10-15 AEST (UTC+10) UTC Unix timestamps at Cotter Bend.
const TIME_CAPTURES = [
  { id: "dawn", label: "Dawn 06:15 AEST", utc: 1792008900, btnId: "#native-time-dawn" },
  { id: "midday", label: "Midday 12:30 AEST", utc: 1792031400, btnId: "#native-time-midday" },
  { id: "golden-hour", label: "Golden Hour 17:45 AEST", utc: 1792050300, btnId: "#native-time-golden-hour" },
  { id: "night", label: "Night 22:30 AEST", utc: 1792067400, btnId: "#native-time-dusk" },
];

function pngStats(buf) {
  const png = PNG.sync.read(buf);
  const total = png.width * png.height;
  let sumY = 0;
  let sumYSq = 0;
  let sumR = 0;
  let sumG = 0;
  let sumB = 0;
  let skyR = 0;
  let skyG = 0;
  let skyB = 0;
  let skyN = 0;
  const skyMaxY = Math.max(1, Math.floor(png.height * 0.35));
  const unique = new Set();

  for (let y = 0; y < png.height; y++) {
    for (let x = 0; x < png.width; x++) {
      const i = (y * png.width + x) * 4;
      const r = png.data[i];
      const g = png.data[i + 1];
      const b = png.data[i + 2];
      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      sumY += lum;
      sumYSq += lum * lum;
      sumR += r;
      sumG += g;
      sumB += b;
      if (y < skyMaxY) {
        skyR += r;
        skyG += g;
        skyB += b;
        skyN += 1;
      }
      unique.add((r << 16) | (g << 8) | b);
    }
  }
  const meanLuma = sumY / total;
  const stdLuma = Math.sqrt(Math.max(0, sumYSq / total - meanLuma * meanLuma));
  const meanSkyR = skyR / Math.max(1, skyN);
  const meanSkyG = skyG / Math.max(1, skyN);
  const meanSkyB = skyB / Math.max(1, skyN);
  return {
    width: png.width,
    height: png.height,
    meanLuma: Number(meanLuma.toFixed(2)),
    stdLuma: Number(stdLuma.toFixed(2)),
    meanRgb: [Number((sumR / total).toFixed(2)), Number((sumG / total).toFixed(2)), Number((sumB / total).toFixed(2))],
    skyRgb: [Number(meanSkyR.toFixed(2)), Number(meanSkyG.toFixed(2)), Number(meanSkyB.toFixed(2))],
    skyROverB: Number((meanSkyR / Math.max(1, meanSkyB)).toFixed(4)),
    uniqueColors: unique.size,
  };
}

async function waitForWorldReady(page, timeoutMs = 60000) {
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

function isExternalUrl(rawUrl, baseUrl) {
  try {
    const u = new URL(rawUrl);
    if (u.protocol === "data:" || u.protocol === "blob:" || u.protocol === "about:") return false;
    const base = new URL(baseUrl);
    return u.origin !== base.origin;
  } catch {
    return false;
  }
}

function pixelDiffRatio(bufA, bufB) {
  const a = PNG.sync.read(bufA);
  const b = PNG.sync.read(bufB);
  const len = Math.min(a.width, b.width) * Math.min(a.height, b.height);
  let diff = 0;
  for (let y = 0; y < Math.min(a.height, b.height); y++) {
    for (let x = 0; x < Math.min(a.width, b.width); x++) {
      const ia = (y * a.width + x) * 4;
      const ib = (y * b.width + x) * 4;
      const dr = Math.abs(a.data[ia] - b.data[ib]);
      const dg = Math.abs(a.data[ia + 1] - b.data[ib + 1]);
      const db = Math.abs(a.data[ia + 2] - b.data[ib + 2]);
      if (dr + dg + db > 12) diff += 1;
    }
  }
  return len > 0 ? diff / len : 0;
}

async function waitForFrames(page, minFramesDelta = 3, timeoutMs = 15000) {
  const start = await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const cur = await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
    if (cur >= start + minFramesDelta) return cur;
    await page.waitForTimeout(150);
  }
  return await page.evaluate(() => Number(window.__webizenNativeWorld?.frames || 0));
}

async function runTimeOfDayOnCurrentCotter(page, baseUrl, backend, bump) {
  const captures = {};
  for (const slot of TIME_CAPTURES) {
    const usedHook = await page.evaluate((utc) => {
      if (typeof window.__webizenSetTimeUtc === "function") {
        window.__webizenSetTimeUtc(utc, 0.15);
        return true;
      }
      return false;
    }, slot.utc);

    if (!usedHook) {
      await page.goto(`${baseUrl}/?backend=${backend}&region=cotter&utc=${slot.utc}`, {
        waitUntil: "domcontentloaded",
        timeout: 45000,
      });
      await waitForWorldReady(page, 60000);
    } else {
      const deadline = Date.now() + 8000;
      let matched = false;
      while (Date.now() < deadline) {
        matched = await page.evaluate((u) => Math.abs(Number(window.__webizenSkyState?.utc_unix_s || 0) - u) < 1.0, slot.utc);
        if (matched) break;
        await page.waitForTimeout(100);
      }
      assert.ok(matched, `[${backend}] __webizenSkyState did not update to utc=${slot.utc}`);
      bump();
    }
    await waitForFrames(page, 3, 15000);

    const pngPath = path.join(OUT_DIR, `${backend}-cotter-${slot.id}.png`);
    const buf = await page.screenshot({ path: pngPath, fullPage: false });
    const stats = pngStats(buf);
    const skyState = await page.evaluate(() => window.__webizenSkyState || window.__webizenNativeWorld?.sky_ephemeris || null);
    captures[slot.id] = { label: slot.label, utc: slot.utc, path: path.relative(ROOT, pngPath), stats, skyState };
    console.log(`[${backend}] time=${slot.id} skyR/B=${stats.skyROverB} stdLuma=${stats.stdLuma}`);
  }

  const midday = captures.midday.stats;
  const golden = captures["golden-hour"].stats;
  const night = captures.night.stats;
  assert.ok(
    golden.skyROverB > midday.skyROverB * 1.08,
    `[${backend}] expected warmer golden-hour sky vs midday (R/B shift): golden=${golden.skyROverB} midday=${midday.skyROverB}`
  );
  bump();
  assert.ok(
    night.stdLuma > 3.0 && night.uniqueColors >= 64,
    `[${backend}] expected non-flat moonlit night sky: ${JSON.stringify(night)}`
  );
  bump();
  return captures;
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

  try {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    page.on("request", (req) => {
      if (isExternalUrl(req.url(), baseUrl)) {
        externalRequests.push({ method: req.method(), url: req.url() });
      }
    });
    page.on("pageerror", (e) => pageErrors.push(e.message));
    page.on("console", (m) => {
      if (m.type() === "error") consoleErrors.push(m.text());
    });
    page.on("response", (r) => {
      if (r.status() >= 400) httpErrors.push({ url: r.url(), status: r.status() });
    });

    const results = [];
    const bufs = {};
    let selectedBackend = null;
    let timeCaptures = null;

    for (const reg of REGIONS) {
      const extraUtc = reg.id === "cotter" ? `&utc=${TIME_CAPTURES[1].utc}` : "";
      await page.goto(`${baseUrl}/?backend=${backend}&region=${encodeURIComponent(reg.id)}&lat=${reg.lat}&lon=${reg.lon}${extraUtc}`, {
        waitUntil: "domcontentloaded",
        timeout: 45000,
      });
      const ready = await waitForWorldReady(page, 60000);
      if (reg.id === "cotter") {
        await page.waitForTimeout(800);
        assert.equal(externalRequests.length, 0, `[${backend}] pre-consent external HTTP requests detected: ${JSON.stringify(externalRequests)}`);
        bump();
        assert.equal(ready.backend, backend, `[${backend}] backend mismatch: ${ready.backend}`);
        bump();
        selectedBackend = ready.backend;
      }

      const deadline = Date.now() + 60000;
      let readyRegion = false;
      while (Date.now() < deadline) {
        readyRegion = await page.evaluate((id) => {
          const rs = window.__webizenRegionState;
          return Boolean(rs && rs.id === id && rs.resident === true);
        }, reg.id);
        if (readyRegion) break;
        await page.waitForTimeout(250);
      }
      assert.ok(readyRegion, `[${backend}] timed out waiting for region ${reg.id} residency`);
      bump();
      if (reg.id === "cotter") {
        const pmDeadline = Date.now() + 8000;
        while (Date.now() < pmDeadline) {
          const pv = await page.evaluate(() => Number(window.__webizenRegionState?.pmtiles_vector_vertices || 0));
          if (pv > 0) break;
          await page.waitForTimeout(200);
        }
      }
      await waitForFrames(page, 3, 15000);

      const sample = await page.evaluate(() => {
        const w = window.__webizenNativeWorld || {};
        const rs = window.__webizenRegionState || w.region || {};
        const td = window.__webizenTileDiagnostics || w.tile_diagnostics || {};
        const seamMax = Number(td.max_seam_delta_m ?? w.tile_seam_max_m ?? NaN);
        const groundGapMax = Number(td.max_ground_gap_m ?? w.ground_gap_max_m ?? NaN);
        const elevProfile = rs.elevation_profile ?? td.elevation_profile ?? w.elevation_profile ?? null;
        const sha256 = rs.pack_sha256 ?? rs.tile_sha256 ?? td.sha256 ?? w.pack_sha256 ?? null;
        return {
          regionId: rs.id || rs.region_id || null,
          lat: rs.lat_deg ?? null,
          lon: rs.lon_deg ?? null,
          elevProfile,
          sha256,
          seamMax: Number.isFinite(seamMax) ? seamMax : null,
          groundGapMax: Number.isFinite(groundGapMax) ? groundGapMax : null,
          splatLayers: rs.splat_layers ?? null,
          scatterInstances: rs.scatter_instances ?? null,
          waterWetFraction: rs.water_wet_fraction ?? null,
          pmtilesVerts: rs.pmtiles_vector_vertices ?? null,
        };
      });

      const pngPath = path.join(OUT_DIR, `${backend}-biome-${reg.id}.png`);
      const buf = await page.screenshot({ path: pngPath, fullPage: false });
      bufs[reg.id] = buf;
      results.push({ expected: reg.id, path: path.relative(ROOT, pngPath), ...sample });
      console.log(`[${backend}] region=${reg.id} seam=${sample.seamMax} gap=${sample.groundGapMax} sha=${String(sample.sha256 || "").slice(0, 12)}`);

      if (reg.id === "cotter") {
        timeCaptures = await runTimeOfDayOnCurrentCotter(page, baseUrl, backend, bump);
      }
    }

    const distinctShas = new Set(results.map((r) => r.sha256).filter(Boolean));
    const distinctProfiles = new Set(results.map((r) => (r.elevProfile ? JSON.stringify(r.elevProfile) : null)).filter(Boolean));
    assert.equal(distinctShas.size, REGIONS.length, `[${backend}] expected 4 distinct region SHA-256 digests (ENF-09), got ${JSON.stringify(results)}`);
    bump();
    assert.equal(distinctProfiles.size, REGIONS.length, `[${backend}] expected 4 distinct DEM elevation profiles, got ${JSON.stringify(results)}`);
    bump();

    for (let i = 0; i < REGIONS.length; i++) {
      for (let j = i + 1; j < REGIONS.length; j++) {
        const a = REGIONS[i].id;
        const b = REGIONS[j].id;
        const diff = pixelDiffRatio(bufs[a], bufs[b]);
        assert.ok(diff > 0.05, `[${backend}] expected distinct pixels between ${a} and ${b}, diff=${diff.toFixed(4)}`);
        bump();
      }
    }

    for (const r of results) {
      assert.ok(r.seamMax !== null && r.seamMax < 0.05, `[${backend}] region ${r.expected} tile seam delta >= 0.05 m: ${r.seamMax}`);
      bump();
      assert.ok(r.groundGapMax !== null && r.groundGapMax <= 0.02, `[${backend}] region ${r.expected} ground gap > 0.02 m: ${r.groundGapMax}`);
      bump();
    }

    assert.equal(httpErrors.length, 0, `[${backend}] HTTP errors: ${JSON.stringify(httpErrors)}`);
    bump();
    assert.equal(pageErrors.length, 0, `[${backend}] pageErrors: ${JSON.stringify(pageErrors)}`);
    bump();
    assert.equal(consoleErrors.length, 0, `[${backend}] consoleErrors: ${JSON.stringify(consoleErrors.slice(0, 5))}`);
    bump();

    return {
      backend,
      selected_backend: selectedBackend,
      externalRequests,
      regions: results,
      timeCaptures,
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
    const outJson = path.join(OUT_DIR, "wave-3-cp3-receipt.json");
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
      schema: "webizen.wave3-cp3.hg2-receipt/v1",
      timestamp: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      assertions_passed: totalAssertions,
      profiles,
    };
    fs.writeFileSync(outJson, JSON.stringify(receipt, null, 2));
    console.log("Wrote CP-3 receipt to", outJson, "backends=", Object.keys(profiles).join(","), "assertions_passed=", receipt.assertions_passed);
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((err) => {
  console.error("Wave 3 CP-3 verification failed:", err);
  process.exitCode = 1;
});
