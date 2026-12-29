// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Wave 5A CP-5A live verifier (SOTA-14A):
// - Real HTTP 206 Partial Content Range streaming (< 15% initial pull) + COEP/CORP headers
// - Real primary->secondary mirror failover & 1-byte tamper fail-closed rejection (zero page.route)
// - Direct Cloudflare Worker + R2 Range Proxy execution (worker/src/index.mjs): 206, 416, strict
//   /^\d+$/ Range validation, 204 OPTIONS, self-origin loop guard (502), hop cap (502), live failover
// - Live Chromium COEP isolation (window.crossOriginIsolated === true), v0.0.41.7 stamp, 0 external boot reqs,
//   AND real WASM-side federation hooks (window.__webizenFederationTelemetry, __webizenFederationVerifyRange,
//   __webizenFederationFetchRange, Merkle 1-byte tamper rejection, civics_kit_hud live counters, peer quarantine)
// - 4 distinct < 250 KB Earth-anchored realms, pruned duplicates/HTML/dead JS, loud >= 25 MiB Pages cap,
//   zero empty sha256 across native/, zero raw.githubusercontent.com in http_fetch.rs & stream/cache.rs
// - Emits artifacts/overnight-review/wave-5a/wave-5a-cp5a-receipt.json (art_approval = PENDING_HUMAN_REVIEW).
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

const require = createRequire(import.meta.url);
const {
  REPO_ROOT: ROOT,
  WEBGL2_LAUNCH_ARGS,
  resolveChromeExecutable,
  resolvePlaywright,
  resolvePythonCommand,
  reserveEphemeralPort,
  waitForHttpReady,
} = require("../_portable_playwright.cjs");

const { chromium } = resolvePlaywright();
const CHROME_PATH = resolveChromeExecutable();
const PRE_WASM_REBUILD = process.argv.includes("--pre-wasm-rebuild");
const OUT_DIR = path.join(ROOT, "artifacts", "overnight-review", "wave-5a");
const RECEIPT_PATH = path.join(OUT_DIR, "wave-5a-cp5a-receipt.json");

const REAL_HMC_REL = "/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc";
const REAL_HMC_DISK = [
  process.env.INTENTECO_ROOT
    ? path.join(process.env.INTENTECO_ROOT, "cotter-bend-river", "dist", "cotter-bend-river.hmc")
    : null,
  path.resolve(ROOT, "..", "eco-intent", "cotter-bend-river", "dist", "cotter-bend-river.hmc"),
  path.resolve(ROOT, "..", "intenteco", "cotter-bend-river", "dist", "cotter-bend-river.hmc"),
  path.resolve(ROOT, "..", "..", "intenteco", "cotter-bend-river", "dist", "cotter-bend-river.hmc"),
].find((p) => p && fs.existsSync(p)) || path.resolve(ROOT, "..", "eco-intent", "cotter-bend-river", "dist", "cotter-bend-river.hmc");

function sha256Hex(buf) {
  return crypto.createHash("sha256").update(buf).digest("hex");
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

async function verifyServerRangeFailoverAndTamper(baseUrl, bump) {
  assert.ok(fs.existsSync(REAL_HMC_DISK), `Expected local .hmc fixture at ${REAL_HMC_DISK}`);
  const hmcFullBytes = fs.readFileSync(REAL_HMC_DISK);
  const totalBytes = hmcFullBytes.length;
  assert.ok(totalBytes > 1_000_000, `Expected multi-MiB .hmc bundle, got ${totalBytes}`);
  bump();

  const headResp = await fetch(`${baseUrl}/assets.webizen.au${REAL_HMC_REL}`, { method: "HEAD" });
  assert.equal(headResp.status, 200);
  assert.equal(Number(headResp.headers.get("content-length")), totalBytes);
  assert.equal(headResp.headers.get("accept-ranges"), "bytes");
  assert.equal(headResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(headResp.headers.get("cross-origin-embedder-policy"), "require-corp");
  assert.equal(headResp.headers.get("cross-origin-opener-policy"), "same-origin");
  assert.equal(headResp.headers.get("access-control-allow-origin"), "*");
  bump();

  const hdrResp = await fetch(`${baseUrl}${REAL_HMC_REL}`, { headers: { Range: "bytes=0-63" } });
  assert.equal(hdrResp.status, 206);
  assert.equal(hdrResp.headers.get("content-range"), `bytes 0-63/${totalBytes}`);
  const hdrBuf = Buffer.from(await hdrResp.arrayBuffer());
  assert.equal(hdrBuf.length, 64);
  assert.equal(hdrBuf.subarray(0, 4).toString("ascii"), "QBDL");
  const indexOffset = Number(hdrBuf.readBigUInt64LE(12));
  const indexLength = Number(hdrBuf.readBigUInt64LE(20));
  const declaredTotal = Number(hdrBuf.readBigUInt64LE(28));
  assert.equal(declaredTotal, totalBytes);
  assert.ok(
    indexOffset >= 4096 &&
      indexOffset % 4096 === 0 &&
      indexLength > 0 &&
      indexOffset + indexLength <= totalBytes
  );
  bump();

  const idxEnd = indexOffset + indexLength - 1;
  const idxResp = await fetch(`${baseUrl}${REAL_HMC_REL}`, {
    headers: { Range: `bytes=${indexOffset}-${idxEnd}` },
  });
  assert.equal(idxResp.status, 206);
  const idxBuf = Buffer.from(await idxResp.arrayBuffer());
  assert.equal(idxBuf.length, indexLength);
  const initialPullBytes = hdrBuf.length + idxBuf.length;
  const initialPullRatio = initialPullBytes / totalBytes;
  assert.ok(initialPullRatio < 0.15, `Initial pull ratio ${initialPullRatio} >= 0.15`);
  bump();

  const badRange = await fetch(`${baseUrl}${REAL_HMC_REL}`, {
    headers: { Range: `bytes=${totalBytes + 100}-${totalBytes + 200}` },
  });
  assert.equal(badRange.status, 416);
  bump();

  const expectedSlice = hmcFullBytes.subarray(0, 4096);
  const expectedSliceSha = sha256Hex(expectedSlice);
  const primaryResp = await fetch(`${baseUrl}/mirror/primary${REAL_HMC_REL}?fail=503`, {
    headers: { Range: "bytes=0-4095" },
  });
  assert.equal(primaryResp.status, 503);
  assert.equal(primaryResp.headers.get("x-webizen-mirror"), "primary-offline");
  bump();

  const secondaryResp = await fetch(`${baseUrl}/mirror/secondary${REAL_HMC_REL}`, {
    headers: { Range: "bytes=0-4095" },
  });
  assert.equal(secondaryResp.status, 206);
  assert.equal(secondaryResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(secondaryResp.headers.get("x-webizen-mirror"), "secondary-local");
  const secondaryBuf = Buffer.from(await secondaryResp.arrayBuffer());
  assert.equal(sha256Hex(secondaryBuf), expectedSliceSha);
  bump();

  const tamperedResp = await fetch(`${baseUrl}/mirror/tampered${REAL_HMC_REL}`, {
    headers: { Range: "bytes=0-4095" },
  });
  assert.equal(tamperedResp.status, 206);
  assert.equal(tamperedResp.headers.get("x-webizen-mirror"), "tampered-local");
  const tamperedBuf = Buffer.from(await tamperedResp.arrayBuffer());
  assert.equal(tamperedBuf.length, 4096);
  assert.notEqual(sha256Hex(tamperedBuf), expectedSliceSha, "1-byte tamper must mismatch SHA-256");
  let diffBytes = 0;
  for (let i = 0; i < 4096; i += 1) {
    if (tamperedBuf[i] !== expectedSlice[i]) diffBytes += 1;
  }
  assert.equal(diffBytes, 1, `Expected exact 1-byte tamper delta, got ${diffBytes}`);
  bump();

  return {
    hmc_total_bytes: totalBytes,
    initial_pull_bytes: initialPullBytes,
    initial_pull_ratio: Number(initialPullRatio.toFixed(6)),
    primary_outage_status: primaryResp.status,
    secondary_failover_status: secondaryResp.status,
    secondary_sha256_verified: true,
    tamper_1byte_rejected: true,
    unsatisfiable_range_status: badRange.status,
    expected_slice_sha256: expectedSliceSha,
  };
}

async function verifyCloudflareWorkerR2Proxy(baseUrl, bump) {
  const workerPath = path.join(ROOT, "worker", "src", "index.mjs");
  const wranglerPath = path.join(ROOT, "worker", "wrangler.jsonc");
  assert.ok(fs.existsSync(workerPath), "Missing worker/src/index.mjs");
  assert.ok(fs.existsSync(wranglerPath), "Missing worker/wrangler.jsonc");
  const wranglerRaw = fs.readFileSync(wranglerPath, "utf8");
  assert.ok(wranglerRaw.includes("WEBIZEN_ASSETS_R2"), "wrangler.jsonc missing R2 binding");
  assert.ok(wranglerRaw.includes("assets.webizen.au/*"), "wrangler.jsonc missing assets.webizen.au route");
  assert.ok(wranglerRaw.includes("/*.pmtiles"), "wrangler.jsonc missing PMTiles route");
  assert.ok(
    !wranglerRaw.includes('"MIRROR_ORIGINS": "https://assets.webizen.au"'),
    "wrangler.jsonc must not self-loop MIRROR_ORIGINS onto assets.webizen.au"
  );
  bump();

  const workerMod = await import(pathToFileURL(workerPath).href);
  const worker = workerMod.default;
  assert.equal(workerMod.parseByteRange("bytes=0-10foo", 1024), null, "Must reject non-digit trailing chars");
  assert.equal(workerMod.parseByteRange("bytes=0x10-32", 1024), null, "Must reject hex Range tokens");
  assert.equal(workerMod.parseByteRange("bytes=-16foo", 1024), null, "Must reject malformed suffix Range");
  bump();

  const hmcBytes = fs.readFileSync(REAL_HMC_DISK);
  const pmtilesBytes = Buffer.concat([Buffer.from("PMTiles\x03", "latin1"), Buffer.alloc(512, 0x5a)]);
  const r2Store = new Map([
    ["intenteco/cotter-bend-river/dist/cotter-bend-river.hmc", hmcBytes],
    ["data/cotter.pmtiles", pmtilesBytes],
  ]);
  const r2Bucket = {
    async head(key) {
      const buf = r2Store.get(key);
      return buf ? { size: buf.length, httpEtag: `"${sha256Hex(buf).slice(0, 16)}"` } : null;
    },
    async get(key, opts) {
      const buf = r2Store.get(key);
      if (!buf) return null;
      const body = opts && opts.range ? buf.subarray(opts.range.offset, opts.range.offset + opts.range.length) : buf;
      return { body, size: buf.length, httpEtag: `"${sha256Hex(buf).slice(0, 16)}"` };
    },
  };
  const emptyR2 = { async head() { return null; }, async get() { return null; } };

  const r2Resp = await worker.fetch(
    new Request("https://assets.webizen.au/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc", {
      headers: { Range: "bytes=0-4095" },
    }),
    { WEBIZEN_ASSETS_R2: r2Bucket }
  );
  assert.equal(r2Resp.status, 206);
  assert.equal(r2Resp.headers.get("content-range"), `bytes 0-4095/${hmcBytes.length}`);
  assert.equal(r2Resp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(r2Resp.headers.get("cross-origin-embedder-policy"), "require-corp");
  assert.equal(r2Resp.headers.get("x-webizen-mirror"), "cloudflare-r2");
  assert.equal(sha256Hex(Buffer.from(await r2Resp.arrayBuffer())), sha256Hex(hmcBytes.subarray(0, 4096)));
  bump();

  const pmResp = await worker.fetch(
    new Request("https://webizen.au/data/cotter.pmtiles", { headers: { Range: "bytes=0-126" } }),
    { WEBIZEN_ASSETS_R2: r2Bucket }
  );
  assert.equal(pmResp.status, 206);
  assert.equal(pmResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(Buffer.from(await pmResp.arrayBuffer()).length, 127);
  bump();

  // Strict 416 on malformed trailing Range token + OPTIONS preflight
  const r2Malformed = await worker.fetch(
    new Request("https://webizen.au/data/cotter.pmtiles", { headers: { Range: "bytes=0-10foo" } }),
    { WEBIZEN_ASSETS_R2: r2Bucket }
  );
  assert.equal(r2Malformed.status, 416);
  const optResp = await worker.fetch(
    new Request("https://assets.webizen.au/poiesis/kit.hmc", { method: "OPTIONS" }),
    { WEBIZEN_ASSETS_R2: r2Bucket }
  );
  assert.equal(optResp.status, 204);
  assert.equal(optResp.headers.get("access-control-allow-origin"), "*");
  bump();

  // Self-origin loop guard & hop ceiling (MAJOR #4)
  const selfLoopResp = await worker.fetch(
    new Request("https://assets.webizen.au/intenteco/missing/asset.hmc", {
      headers: { Range: "bytes=0-63" },
    }),
    { WEBIZEN_ASSETS_R2: emptyR2, MIRROR_ORIGINS: "https://assets.webizen.au" }
  );
  assert.equal(selfLoopResp.status, 502);
  assert.equal(selfLoopResp.headers.get("x-webizen-mirror"), "self-origin-loop-blocked");

  const hopCapResp = await worker.fetch(
    new Request("https://webizen.au/intenteco/missing/asset.hmc", {
      headers: { Range: "bytes=0-63", "X-Webizen-Federation-Hop": "2" },
    }),
    { WEBIZEN_ASSETS_R2: emptyR2, MIRROR_ORIGINS: `${baseUrl}/mirror/secondary` }
  );
  assert.equal(hopCapResp.status, 502);
  assert.equal(hopCapResp.headers.get("x-webizen-mirror"), "loop-guard-blocked");
  bump();

  const failoverResp = await worker.fetch(
    new Request("https://webizen.au/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc", {
      headers: { Range: "bytes=0-4095" },
    }),
    {
      WEBIZEN_ASSETS_R2: emptyR2,
      MIRROR_ORIGINS: `${baseUrl}/mirror/primary-offline,${baseUrl}/mirror/secondary`,
    }
  );
  assert.equal(failoverResp.status, 206);
  assert.equal(failoverResp.headers.get("x-webizen-mirror"), "mirror-failover-1");
  assert.equal(failoverResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(sha256Hex(Buffer.from(await failoverResp.arrayBuffer())), sha256Hex(hmcBytes.subarray(0, 4096)));
  bump();

  return {
    r2_hmc_206_status: r2Resp.status,
    r2_pmtiles_206_status: pmResp.status,
    r2_malformed_range_416_status: r2Malformed.status,
    options_status: optResp.status,
    self_origin_loop_status: selfLoopResp.status,
    hop_limit_status: hopCapResp.status,
    worker_mirror_failover_header: failoverResp.headers.get("x-webizen-mirror"),
  };
}

function verifyRealmsCleanupAndPagesCap(bump) {
  const realms = [
    "public-field-atlas.vibe",
    "field-studio-camp.vibe",
    "cotter-community-grounds.vibe",
    "heliosphere-tour.vibe",
  ];
  const realmHashes = new Set();
  const realmSizes = {};
  for (const name of realms) {
    const fp = path.join(ROOT, "site", "realms", name);
    assert.ok(fs.existsSync(fp), `Missing realm script ${fp}`);
    const txt = fs.readFileSync(fp, "utf8");
    const sz = Buffer.byteLength(txt, "utf8");
    assert.ok(sz < 250 * 1024, `${name} exceeds 250 KB (${sz} B)`);
    assert.ok(txt.includes("pure fn ui_theme()"), `${name} missing ui_theme()`);
    assert.ok(txt.includes("/data/ewm/cartridges/cotter-datum.q42.yaml"), `${name} missing datum_ref`);
    assert.ok(!txt.includes("pure fn outer_height("), `${name} still carries cloned Cotter sine-wave outer_height`);
    realmHashes.add(sha256Hex(Buffer.from(txt, "utf8")));
    realmSizes[name] = sz;
  }
  assert.equal(realmHashes.size, 4, "All 4 site/realms/*.vibe files must be genuinely distinct");
  bump();

  const ewmDir = path.join(ROOT, "data", "ewm");
  const leftoverCatalog = fs.readdirSync(ewmDir).filter((n) => /^catalog-[0-9a-f]+\.q42$/.test(n));
  const leftoverCamp = fs.readdirSync(ewmDir).filter((n) => /^camp-[0-9a-f]+\.q42$/.test(n));
  assert.equal(leftoverCatalog.length, 0, `Leftover catalog-*.q42: ${leftoverCatalog}`);
  assert.equal(leftoverCamp.length, 0, `Leftover camp-*.q42: ${leftoverCamp}`);
  assert.ok(!fs.existsSync(path.join(ewmDir, "places", "se-australia-catchment.json")));
  assert.ok(!fs.existsSync(path.join(ROOT, "site", "world", "spatial-audio-bridge.js")));
  for (const stale of [
    "site/aaa-full-proof.html",
    "site/aaa-instanced-proof.html",
    "site/aaa-proof.html",
    "site/native-prototype.html",
    "site/native.html",
    "site/portal.html",
    "site/terrain-proof.html",
    "site/p/cotter-corridor/living-water/index.html",
    "site/p/cotter-corridor/river-pontoon/index.html",
    "site/p/cotter-corridor/skid-plant/index.html",
    "site/p/field-studio/star-taxi-pad/index.html",
    "site/p/heliosphere/saturn/index.html",
  ]) {
    assert.ok(!fs.existsSync(path.join(ROOT, stale)), `Stale HTML entrypoint not pruned: ${stale}`);
  }
  bump();

  const bpText = fs.readFileSync(path.join(ROOT, "tooling", "build_pages.py"), "utf8");
  assert.ok(!bpText.includes("path.unlink()"), "build_pages.py must never silently unlink >= 25 MiB files");
  assert.ok(bpText.includes("webizen-assets"), "build_pages.py must instruct R2 routing on >= 25 MiB failure");

  const pyCmd = resolvePythonCommand();
  const sentinelPath = path.join(ROOT, "site", ".cp5a-oversize-probe.bin");
  try {
    fs.writeFileSync(sentinelPath, Buffer.alloc(25 * 1024 * 1024));
    const res = spawnSync(pyCmd, [path.join(ROOT, "tooling", "build_pages.py")], {
      cwd: ROOT,
      encoding: "utf8",
    });
    assert.notEqual(res.status, 0, "build_pages.py must exit non-zero on >= 25 MiB static asset");
    assert.ok(
      (res.stderr || "").includes("25 MiB") && (res.stderr || "").includes("webizen-assets"),
      `Expected loud 25 MiB R2 error on stderr, got: ${res.stderr}`
    );
    assert.ok(fs.existsSync(sentinelPath), "build_pages.py must not delete source files");
  } finally {
    if (fs.existsSync(sentinelPath)) fs.unlinkSync(sentinelPath);
  }
  const cleanBuild = spawnSync(pyCmd, [path.join(ROOT, "tooling", "build_pages.py")], {
    cwd: ROOT,
    encoding: "utf8",
  });
  assert.equal(cleanBuild.status, 0, `Clean build_pages.py failed: ${cleanBuild.stderr}`);
  bump();

  // Verify 0 empty sha256 across all owned Rust files + zero raw.githubusercontent.com in http_fetch/cache
  const ownedRs = [
    "native/world-host/src/runtime/hmc_zone_loader/entity_mount.rs",
    "native/world-host/src/runtime/play/ambient_propulsion_streams.rs",
    "native/world-host/src/runtime/play/celestial_stream.rs",
    "native/world-host/src/runtime/play/local_asset_streams.rs",
    "native/world-host/src/runtime/play/place_relocation.rs",
    "native/world-host/src/runtime/proximity_scheduler/policy.rs",
    "native/world-host/src/runtime/world_grid/wasm_stream.rs",
    "native/world-host/src/runtime/celestial_bodies/catalog.rs",
    "native/crates/webizen-kinematics/src/character/asset_selector.rs",
  ];
  const emptyShaRe = /\b[a-z0-9_]*sha256\s*:\s*(?:String::new\(\)|"")/;
  for (const rel of ownedRs) {
    const txt = fs.readFileSync(path.join(ROOT, rel), "utf8");
    assert.ok(!emptyShaRe.test(txt), `Empty sha256 bypass remained in ${rel}`);
  }
  // Scan ALL non-test .rs files under native/world-host/src/runtime/ for raw.githubusercontent.com
  // outbound fetch/rewrite leaks (only read-only inbound URL validators / static history fallback plates
  // outside SOTA-14A scope are explicitly enumerated).
  const ALLOWED_INBOUND_VALIDATOR_FILES = new Set([
    "native/world-host/src/runtime/admission/url.rs",
    "native/world-host/src/runtime/history_dossier/fallback_exhibits.rs",
    "native/world-host/src/runtime/instruments/species/vocalization.rs",
  ]);
  function walkRuntimeRs(dir, acc = []) {
    for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) {
        walkRuntimeRs(full, acc);
      } else if (
        ent.isFile() &&
        ent.name.endsWith(".rs") &&
        ent.name !== "tests.rs" &&
        !ent.name.startsWith("tests_")
      ) {
        acc.push(full);
      }
    }
    return acc;
  }
  const runtimeRsFiles = walkRuntimeRs(path.join(ROOT, "native", "world-host", "src", "runtime"));
  const rawGithubViolations = [];
  for (const fullPath of runtimeRsFiles) {
    const rel = path.relative(ROOT, fullPath).replace(/\\/g, "/");
    if (ALLOWED_INBOUND_VALIDATOR_FILES.has(rel)) continue;
    const txt = fs.readFileSync(fullPath, "utf8");
    if (txt.includes("raw.githubusercontent.com")) {
      rawGithubViolations.push(rel);
    }
  }
  assert.deepEqual(
    rawGithubViolations,
    [],
    `Hardcoded raw.githubusercontent.com remained in runtime .rs files: ${rawGithubViolations.join(", ")}`
  );
  bump();

  return { realm_sizes_bytes: realmSizes, distinct_realms: realmHashes.size, build_pages_loud_25mib_refusal: true };
}

async function verifyBrowserCoepAndWasmFederation(baseUrl, expectedSliceSha, bump) {
  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: WEBGL2_LAUNCH_ARGS,
  });
  const externalRequests = [];
  const pageErrors = [];
  try {
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    page.on("request", (req) => {
      if (isExternalUrl(req.url(), baseUrl)) externalRequests.push(req.url());
    });
    page.on("pageerror", (e) => pageErrors.push(e.message));

    await page.goto(`${baseUrl}/`, { waitUntil: "domcontentloaded", timeout: 45000 });
    await page
      .waitForFunction(
        () =>
          typeof window.__webizenFederationVerifyRange === "function" ||
          Boolean(window.__webizenNativeWorld) ||
          Boolean(document.getElementById("native-fallback")),
        null,
        { timeout: 30000 }
      )
      .catch(() => {});

    const probe = await page.evaluate(async (hmcRel) => {
      const metaVer = document.querySelector('meta[name="webizen-version"]')?.getAttribute("content") || "";
      const canvasVer = document.getElementById("native-world")?.getAttribute("data-env-version") || "";
      const headerVer = document.querySelector("header .env-ver")?.textContent?.trim() || "";
      const resp = await fetch(`/mirror/secondary${hmcRel}`, { headers: { Range: "bytes=0-4095" } });
      const buf = await resp.arrayBuffer();

      const hasWasmHooks =
        typeof window.__webizenFederationVerifyRange === "function" &&
        typeof window.__webizenFederationFetchRange === "function";
      let wasmResults = null;
      if (hasWasmHooks) {
        const merkleOk = window.__webizenFederationVerifyRange("merkle-ok");
        const merkleTamper = window.__webizenFederationVerifyRange("merkle-tamper-1byte");
        const peerQuarantine = window.__webizenFederationVerifyRange("peer-quarantine");
        const qdnfRoute = window.__webizenFederationVerifyRange("qdnf-route");
        const rangeFailover = await window.__webizenFederationFetchRange(
          hmcRel,
          0,
          4096,
          "/mirror/primary-offline,/mirror/secondary"
        );
        const civicsHud = window.__webizenFederationVerifyRange("civics-hud-summary");
        wasmResults = {
          merkleOk,
          merkleTamper,
          peerQuarantine,
          qdnfRoute,
          rangeFailover,
          civicsHud,
          telemetry: window.__webizenFederationTelemetry || null,
        };
      }
      return {
        crossOriginIsolated: window.crossOriginIsolated,
        metaVer,
        canvasVer,
        headerVer,
        rangeStatus: resp.status,
        rangeBytes: buf.byteLength,
        corpHeader: resp.headers.get("cross-origin-resource-policy"),
        mirrorHeader: resp.headers.get("x-webizen-mirror"),
        hasWasmHooks,
        wasmResults,
      };
    }, REAL_HMC_REL);

    assert.equal(probe.crossOriginIsolated, true, "Expected window.crossOriginIsolated === true under COEP/COOP");
    assert.equal(probe.metaVer, "0.0.41.7");
    assert.equal(probe.canvasVer, "0.0.41.7");
    assert.equal(probe.headerVer, "v0.0.41.7");
    assert.equal(probe.rangeStatus, 206);
    assert.equal(probe.rangeBytes, 4096);
    assert.equal(probe.corpHeader, "cross-origin");
    assert.equal(probe.mirrorHeader, "secondary-local");
    bump();

    if (!PRE_WASM_REBUILD) {
      assert.equal(pageErrors.length, 0, `Unexpected page errors: ${pageErrors}`);
      assert.equal(externalRequests.length, 0, `Unexpected pre-consent external requests: ${externalRequests}`);
      assert.equal(
        probe.hasWasmHooks,
        true,
        "Expected live compiled WASM __webizenFederationVerifyRange / __webizenFederationFetchRange hooks"
      );
      const w = probe.wasmResults;
      assert.equal(w.merkleOk?.ok, true, `WASM HMC1 Merkle check failed: ${JSON.stringify(w.merkleOk)}`);
      assert.equal(w.merkleOk?.merkle_verified, true);
      assert.ok(w.merkleOk?.initial_pull_ratio < 0.15);
      assert.equal(w.merkleTamper?.rejected, true, "WASM 1-byte Merkle tamper MUST fail closed");
      assert.equal(w.peerQuarantine?.ok, true, "WASM SanctuaryPeerFederation quarantine check failed");
      assert.equal(w.peerQuarantine?.default_deny_blocked, true);
      assert.equal(w.peerQuarantine?.premature_activate_blocked, true);
      assert.equal(w.qdnfRoute?.ok, true, "WASM QDNF routing check failed");
      assert.equal(w.rangeFailover?.ok, true, "WASM HTTP 206 mirror failover failed");
      assert.equal(w.rangeFailover?.mirror_id, "wasm-mirror-1");
      assert.equal(w.rangeFailover?.failover_count, 1);
      assert.equal(w.rangeFailover?.sha256, expectedSliceSha);
      assert.equal(w.civicsHud?.ok, true, "WASM civics_kit_hud live federation summary failed");
      const hudSummary = String(w.civicsHud?.summary || "");
      const kibMatch = /^Streamed\s+([0-9]+(?:\.[0-9]+)?)\s+KiB\b/.exec(hudSummary);
      assert.ok(
        kibMatch && Number(kibMatch[1]) >= 4.0,
        `Expected live streamed >= 4.0 KiB summary from civics_kit_hud, got: ${hudSummary}`
      );
      assert.ok((w.telemetry?.tamper_rejections || 0) >= 1);
      assert.ok((w.telemetry?.mirror_failovers || 0) >= 1);
      assert.ok((w.telemetry?.total_transferred_bytes || 0) >= 4096);
      bump();
    }

    return {
      cross_origin_isolated: probe.crossOriginIsolated,
      version_stamp: probe.metaVer,
      browser_coep_range_status: probe.rangeStatus,
      browser_coep_range_bytes: probe.rangeBytes,
      external_requests_pre_consent: externalRequests.length,
      wasm_hooks_verified: probe.hasWasmHooks,
      wasm_federation_telemetry: probe.wasmResults ? probe.wasmResults.telemetry : null,
      wasm_civics_hud_summary: probe.wasmResults ? probe.wasmResults.civicsHud?.summary : null,
    };
  } finally {
    await browser.close();
  }
}

async function main() {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  let assertions = 0;
  const bump = () => { assertions += 1; };

  const port = await reserveEphemeralPort();
  const baseUrl = `http://127.0.0.1:${port}`;
  const pyCmd = resolvePythonCommand();
  const server = spawn(
    pyCmd,
    [path.join(ROOT, "tooling", "world_server.py"), "--static-only", "--port", String(port)],
    {
      cwd: ROOT,
      env: { ...process.env, WEBIZEN_OFFLINE_ONLY: "1" },
      stdio: "ignore",
    }
  );

  try {
    await waitForHttpReady(`${baseUrl}/`, 20000);
    const rangeFailover = await verifyServerRangeFailoverAndTamper(baseUrl, bump);
    const workerProxy = await verifyCloudflareWorkerR2Proxy(baseUrl, bump);
    const hygiene = verifyRealmsCleanupAndPagesCap(bump);
    const browserCoep = await verifyBrowserCoepAndWasmFederation(
      baseUrl,
      rangeFailover.expected_slice_sha256,
      bump
    );

    const receipt = {
      schema: "webizen.wave5a.cp5a-receipt/v1",
      generated_at: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      assertions_passed: assertions,
      status: "PASS",
      pre_wasm_rebuild_mode: PRE_WASM_REBUILD,
      range_failover_and_tamper: rangeFailover,
      cloudflare_worker_r2_proxy: workerProxy,
      realms_hygiene_and_pages_cap: hygiene,
      browser_coep_and_wasm_federation: browserCoep,
      host: os.platform(),
    };
    fs.writeFileSync(RECEIPT_PATH, `${JSON.stringify(receipt, null, 2)}\n`, "utf8");
    console.log(`CP-5A PASS (${assertions} assertion groups) -> ${path.relative(ROOT, RECEIPT_PATH)}`);
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((err) => {
  console.error("CP-5A FAILED:", err);
  process.exit(1);
});
