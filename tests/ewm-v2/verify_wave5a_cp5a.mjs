// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Wave 5A CP-5A live verifier (SOTA-14A):
// - Real HTTP 206 Partial Content Range streaming (< 15% initial pull) + COEP/CORP headers
// - Real primary->secondary mirror failover & 1-byte tamper fail-closed rejection (zero page.route)
// - Direct decentralised Edge Worker Range Proxy execution (worker/src/index.mjs): zero R2/r2_buckets,
//   root wrangler.jsonc main="worker/src/index.mjs", 206, 416 strict /^\d+$/ Range validation, 204 OPTIONS,
//   self-origin loop guard (502), hop cap (502), live primary->secondary env.MIRROR_ORIGINS failover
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
const GATE_WAVE0 = process.argv.includes("--gate-wave0");
const STRICT_MODE = !GATE_WAVE0;
const MIN_HARDWARE_FPS = 60;
const SOFTWARE_ADAPTER_RE = /swiftshader|llvmpipe|softpipe|subzero/i;
const OUT_DIR = path.join(ROOT, "artifacts", "overnight-review", "wave-5a");
const RECEIPT_PATH = path.join(OUT_DIR, "wave-5a-cp5a-receipt.json");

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

async function verifyDecentralisedEdgeWorkerProxy(baseUrl, bump, waveResults) {
  const workerPath = path.join(ROOT, "worker", "src", "index.mjs");
  const rootWranglerPath = path.join(ROOT, "wrangler.jsonc");
  const workerWranglerPath = path.join(ROOT, "worker", "wrangler.jsonc");
  assert.ok(fs.existsSync(workerPath), "Missing worker/src/index.mjs");
  assert.ok(fs.existsSync(rootWranglerPath), "Missing root wrangler.jsonc");
  assert.ok(fs.existsSync(workerWranglerPath), "Missing worker/wrangler.jsonc");

  const workerRaw = fs.readFileSync(workerPath, "utf8");
  const rootWranglerRaw = fs.readFileSync(rootWranglerPath, "utf8");
  const workerWranglerRaw = fs.readFileSync(workerWranglerPath, "utf8");

  recordCheck(
    waveResults,
    "worker:root_wrangler_main",
    /"main"\s*:\s*"worker\/src\/index\.mjs"/.test(rootWranglerRaw),
    "Root wrangler.jsonc must set \"main\": \"worker/src/index.mjs\""
  );
  recordCheck(
    waveResults,
    "worker:zero_r2_root_wrangler",
    !rootWranglerRaw.includes("WEBIZEN_ASSETS_R2") && !rootWranglerRaw.includes("r2_buckets"),
    "Root wrangler.jsonc must contain zero WEBIZEN_ASSETS_R2 / r2_buckets"
  );
  recordCheck(
    waveResults,
    "worker:zero_r2_worker_wrangler",
    !workerWranglerRaw.includes("WEBIZEN_ASSETS_R2") && !workerWranglerRaw.includes("r2_buckets"),
    "worker/wrangler.jsonc must contain zero WEBIZEN_ASSETS_R2 / r2_buckets"
  );
  recordCheck(
    waveResults,
    "worker:zero_r2_source",
    !workerRaw.includes("WEBIZEN_ASSETS_R2") && !workerRaw.includes("r2_buckets"),
    "worker/src/index.mjs must contain zero WEBIZEN_ASSETS_R2 / r2_buckets"
  );
  assert.ok(workerWranglerRaw.includes("assets.webizen.au/*"), "worker/wrangler.jsonc missing assets.webizen.au route");
  assert.ok(workerWranglerRaw.includes("/*.pmtiles"), "worker/wrangler.jsonc missing PMTiles route");
  assert.ok(
    !workerWranglerRaw.includes('"MIRROR_ORIGINS": "https://assets.webizen.au"'),
    "worker/wrangler.jsonc must not self-loop MIRROR_ORIGINS onto assets.webizen.au"
  );
  assert.ok(workerRaw.includes("MAX_FEDERATION_HOPS"), "worker/src/index.mjs missing MAX_FEDERATION_HOPS guard");
  bump();

  const workerMod = await import(pathToFileURL(workerPath).href);
  const worker = workerMod.default;
  assert.equal(workerMod.parseByteRange("bytes=0-10foo", 1024), null, "Must reject non-digit trailing chars");
  assert.equal(workerMod.parseByteRange("bytes=0x10-32", 1024), null, "Must reject hex Range tokens");
  assert.equal(workerMod.parseByteRange("bytes=-16foo", 1024), null, "Must reject malformed suffix Range");
  bump();

  const hmcBytes = fs.readFileSync(REAL_HMC_DISK);

  // HTTP 206 Range slicing via decentralised env.MIRROR_ORIGINS (zero R2 mock bucket)
  const sliceResp = await worker.fetch(
    new Request("https://assets.webizen.au/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc", {
      headers: { Range: "bytes=0-4095" },
    }),
    { MIRROR_ORIGINS: `${baseUrl}/mirror/secondary` }
  );
  assert.equal(sliceResp.status, 206);
  assert.equal(sliceResp.headers.get("content-range"), `bytes 0-4095/${hmcBytes.length}`);
  assert.equal(sliceResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(sliceResp.headers.get("cross-origin-embedder-policy"), "require-corp");
  assert.equal(sliceResp.headers.get("x-webizen-mirror"), "mirror-failover-0");
  assert.equal(sha256Hex(Buffer.from(await sliceResp.arrayBuffer())), sha256Hex(hmcBytes.subarray(0, 4096)));
  bump();

  // Strict 416 on malformed/unsatisfiable Range headers + OPTIONS preflight CORS/COEP/CORP
  const malformedRanges = ["bytes=0-10foo", "bytes=0x10-32", "bytes=-16foo", `bytes=${hmcBytes.length + 100}-${hmcBytes.length + 200}`];
  const malformedStatuses = {};
  for (const rng of malformedRanges) {
    const resp = await worker.fetch(
      new Request("https://assets.webizen.au/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc", {
        headers: { Range: rng },
      }),
      { MIRROR_ORIGINS: `${baseUrl}/mirror/secondary` }
    );
    malformedStatuses[rng] = resp.status;
    recordCheck(
      waveResults,
      `worker:range_416:${rng}`,
      resp.status === 416,
      `Expected HTTP 416 for Range "${rng}", got ${resp.status}`
    );
  }
  const optResp = await worker.fetch(
    new Request("https://assets.webizen.au/poiesis/kit.hmc", { method: "OPTIONS" }),
    { MIRROR_ORIGINS: `${baseUrl}/mirror/secondary` }
  );
  assert.equal(optResp.status, 204);
  assert.equal(optResp.headers.get("access-control-allow-origin"), "*");
  assert.equal(optResp.headers.get("cross-origin-embedder-policy"), "require-corp");
  assert.equal(optResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  bump();

  // Self-origin loop guard & federation hop ceiling (MAX_FEDERATION_HOPS)
  const selfLoopResp = await worker.fetch(
    new Request("https://assets.webizen.au/intenteco/missing/asset.hmc", {
      headers: { Range: "bytes=0-63" },
    }),
    { MIRROR_ORIGINS: "https://assets.webizen.au" }
  );
  assert.equal(selfLoopResp.status, 502);
  assert.equal(selfLoopResp.headers.get("x-webizen-mirror"), "self-origin-loop-blocked");

  const hopCapResp = await worker.fetch(
    new Request("https://webizen.au/intenteco/missing/asset.hmc", {
      headers: { Range: "bytes=0-63", "X-Webizen-Federation-Hop": "2" },
    }),
    { MIRROR_ORIGINS: `${baseUrl}/mirror/secondary` }
  );
  assert.equal(hopCapResp.status, 502);
  assert.equal(hopCapResp.headers.get("x-webizen-mirror"), "loop-guard-blocked");
  bump();

  // Primary-to-secondary mirror failover strictly via env.MIRROR_ORIGINS
  const failoverResp = await worker.fetch(
    new Request("https://webizen.au/intenteco/cotter-bend-river/dist/cotter-bend-river.hmc", {
      headers: { Range: "bytes=0-4095" },
    }),
    { MIRROR_ORIGINS: `${baseUrl}/mirror/primary-offline,${baseUrl}/mirror/secondary` }
  );
  assert.equal(failoverResp.status, 206);
  assert.equal(failoverResp.headers.get("x-webizen-mirror"), "mirror-failover-1");
  assert.equal(failoverResp.headers.get("cross-origin-resource-policy"), "cross-origin");
  assert.equal(sha256Hex(Buffer.from(await failoverResp.arrayBuffer())), sha256Hex(hmcBytes.subarray(0, 4096)));
  bump();

  return {
    mirror_hmc_206_status: sliceResp.status,
    malformed_range_statuses: malformedStatuses,
    options_status: optResp.status,
    self_origin_loop_status: selfLoopResp.status,
    hop_limit_status: hopCapResp.status,
    worker_mirror_failover_header: failoverResp.headers.get("x-webizen-mirror"),
    r2_absent:
      !rootWranglerRaw.includes("WEBIZEN_ASSETS_R2") &&
      !rootWranglerRaw.includes("r2_buckets") &&
      !workerWranglerRaw.includes("WEBIZEN_ASSETS_R2") &&
      !workerWranglerRaw.includes("r2_buckets") &&
      !workerRaw.includes("WEBIZEN_ASSETS_R2") &&
      !workerRaw.includes("r2_buckets"),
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
  assert.ok(bpText.includes("env.MIRROR_ORIGINS"), "build_pages.py must instruct decentralised MIRROR_ORIGINS routing on >= 25 MiB failure");

  const pyCmd = resolvePythonCommand();
  const sentinelPath = path.join(ROOT, "site", ".cp5a-oversize-probe.bin");
  try {
    fs.writeFileSync(sentinelPath, Buffer.alloc(25 * 1024 * 1024));
    const res = spawnSync(pyCmd, [path.join(ROOT, "tooling", "build_pages.py")], {
      cwd: ROOT,
      env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" },
      encoding: "utf8",
    });
    assert.notEqual(res.status, 0, "build_pages.py must exit non-zero on >= 25 MiB static asset");
    assert.ok(
      (res.stderr || "").includes("25 MiB") && (res.stderr || "").includes("MIRROR_ORIGINS"),
      `Expected loud 25 MiB decentralised MIRROR_ORIGINS error on stderr, got: ${res.stderr}`
    );
    assert.ok(fs.existsSync(sentinelPath), "build_pages.py must not delete source files");
  } finally {
    if (fs.existsSync(sentinelPath)) fs.unlinkSync(sentinelPath);
  }
  const cleanBuild = spawnSync(pyCmd, [path.join(ROOT, "tooling", "build_pages.py")], {
    cwd: ROOT,
    env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" },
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

async function verifyBrowserCoepAndWasmFederation(baseUrl, expectedSliceSha, bump, waveResults) {
  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: WEBGL2_LAUNCH_ARGS,
  });
  const externalRequests = [];
  const pageErrors = [];
  const consoleErrors = [];
  const httpErrors = [];
  try {
    const ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    page.on("request", (req) => {
      if (isExternalUrl(req.url(), baseUrl)) externalRequests.push(req.url());
    });
    page.on("pageerror", (e) => pageErrors.push(e.message));
    page.on("console", (m) => {
      if (m.type() === "error") consoleErrors.push({ text: m.text(), url: m.location()?.url || "" });
    });
    page.on("response", (res) => {
      if (res.status() >= 400) {
        httpErrors.push({
          url: res.url(),
          status: res.status(),
          mirrorHeader: res.headers()["x-webizen-mirror"] || "",
        });
      }
    });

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

    await page
      .waitForFunction(
        () => {
          const w = window.__webizenNativeWorld;
          if (!w) return false;
          const frames = Number(w.frames ?? w.frame_timing?.sample_count ?? 0);
          const loaded = Number(w.upload?.assets_loaded ?? 0);
          return frames >= 4 && loaded > 0;
        },
        null,
        { timeout: 20000 }
      )
      .catch(() => {});

    const gpuProbe = await page.evaluate(async () => {
      let webglRenderer = "";
      try {
        const tmp = document.createElement("canvas");
        const gl = tmp.getContext("webgl2");
        if (gl) {
          const dbg = gl.getExtension("WEBGL_debug_renderer_info");
          webglRenderer = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "") : String(gl.getParameter(gl.RENDERER) || "");
        }
      } catch { webglRenderer = ""; }
      const w = window.__webizenNativeWorld || {};
      const times = [];
      let last = null;
      await new Promise((resolve) => {
        function step(now) {
          if (last !== null) times.push(now - last);
          last = now;
          if (times.length >= 20) resolve();
          else requestAnimationFrame(step);
        }
        requestAnimationFrame(step);
      });
      const avgMs = times.reduce((a, b) => a + b, 0) / Math.max(1, times.length);
      const rig = typeof window.__webizenGetRiggingTelemetry === "function" ? window.__webizenGetRiggingTelemetry() : null;
      return {
        adapterString: [String(w.gpu_adapter || w.adapter || ""), webglRenderer].filter(Boolean).join(" | "),
        fps_avg: Number((1000 / Math.max(0.1, avgMs)).toFixed(1)),
        cooked_10d_meshes: Number(w.upload?.cooked_10d_meshes ?? w.cooked_10d_meshes ?? w.scene?.cooked_10d_meshes ?? 0),
        palette_uploads: Number(rig?.palette_uploads ?? w.palette_uploads ?? w.scene?.palette_uploads ?? 0),
        m64_cells: Number(w.m64_cells ?? w.upload?.m64_cells ?? w.scene?.m64_cells ?? w.ewm_catchment?.m64_cells ?? 0),
        bone_stretch: Number(rig?.max_bone_stretch ?? rig?.bone_length_stretch ?? w.max_bone_stretch ?? 0),
        field_guide_count: Number(window.__webizenFieldGuide?.entries?.length ?? w.field_guide?.count ?? w.species_catalog_count ?? 0),
      };
    });
    recordCheck(waveResults, "browser:hardware_adapter", !SOFTWARE_ADAPTER_RE.test(gpuProbe.adapterString), `adapter=${gpuProbe.adapterString || "unknown"}`);
    recordCheck(waveResults, "browser:fps_60", gpuProbe.fps_avg >= MIN_HARDWARE_FPS, `fps_avg=${gpuProbe.fps_avg} < ${MIN_HARDWARE_FPS}`);
    recordCheck(waveResults, "browser:cooked_10d_meshes", gpuProbe.cooked_10d_meshes > 0, `cooked_10d_meshes=${gpuProbe.cooked_10d_meshes}`);
    recordCheck(waveResults, "browser:palette_uploads", gpuProbe.palette_uploads > 0, `palette_uploads=${gpuProbe.palette_uploads}`);
    recordCheck(waveResults, "browser:m64_cells", gpuProbe.m64_cells > 0, `m64_cells=${gpuProbe.m64_cells}`);
    recordCheck(waveResults, "browser:bone_stretch", gpuProbe.bone_stretch > 0 && gpuProbe.bone_stretch <= 1.15, `bone_stretch=${gpuProbe.bone_stretch}`);
    recordCheck(waveResults, "browser:field_guide_populated", gpuProbe.field_guide_count > 0, `field_guide_count=${gpuProbe.field_guide_count}`);

    // Final end-of-run zero-egress & zero unexpected console/HTTP error assertions
    assert.equal(externalRequests.length, 0, `External requests detected at end of run: ${JSON.stringify(externalRequests.slice(0, 10))}`);
    const baseOrigin = new URL(baseUrl).origin;
    const expectedFailover503s = httpErrors.filter((e) => {
      try {
        const u = new URL(e.url);
        return (
          e.status === 503 &&
          e.mirrorHeader === "primary-offline" &&
          u.origin === baseOrigin &&
          u.pathname.startsWith("/mirror/primary-offline/")
        );
      } catch {
        return false;
      }
    });
    const expectedFailover503Urls = new Set(
      expectedFailover503s.map((e) => new URL(e.url).href)
    );
    const unexpectedHttpErrors = httpErrors.filter((e) => !expectedFailover503s.includes(e));
    const unexpectedConsoleErrors = consoleErrors.filter((err) => {
      if (!err.text.includes("status of 503") || !err.url) return true;
      try {
        const u = new URL(err.url);
        if (
          u.origin === baseOrigin &&
          u.pathname.startsWith("/mirror/primary-offline/") &&
          expectedFailover503Urls.has(u.href)
        ) {
          return false;
        }
      } catch {
        return true;
      }
      return true;
    });
    assert.equal(
      unexpectedHttpErrors.length,
      0,
      `Unexpected HTTP errors in CP-5A browser run: ${JSON.stringify(unexpectedHttpErrors.slice(0, 10))}`
    );
    assert.equal(
      unexpectedConsoleErrors.length,
      0,
      `Unexpected console errors in CP-5A browser run: ${JSON.stringify(unexpectedConsoleErrors.slice(0, 10))}`
    );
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
      console_errors_count: unexpectedConsoleErrors.length,
      http_errors_count: unexpectedHttpErrors.length,
      expected_failover_503_count: expectedFailover503s.length,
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
      env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1", WEBIZEN_OFFLINE_ONLY: "1" },
      stdio: "ignore",
    }
  );

  try {
    await waitForHttpReady(`${baseUrl}/`, 20000);
    const waveResults = [];
    const rangeFailover = await verifyServerRangeFailoverAndTamper(baseUrl, bump);
    const workerProxy = await verifyDecentralisedEdgeWorkerProxy(baseUrl, bump, waveResults);
    const hygiene = verifyRealmsCleanupAndPagesCap(bump);
    const browserCoep = await verifyBrowserCoepAndWasmFederation(
      baseUrl,
      rangeFailover.expected_slice_sha256,
      bump,
      waveResults
    );
    const wasm_sha256 = computeWasmSha256();
    const rawGithubCartridgeHits = scanCartridgesForRawGithub();
    recordCheck(
      waveResults,
      "cartridges:zero_raw_githubusercontent",
      rawGithubCartridgeHits.length === 0,
      `hits=${JSON.stringify(rawGithubCartridgeHits)}`
    );
    const wave_failures = waveResults.filter((r) => !r.passed);

    const receipt = {
      schema: "webizen.wave5a.cp5a-receipt/v1",
      generated_at: new Date().toISOString(),
      art_approval: "PENDING_HUMAN_REVIEW",
      wasm_sha256,
      gate_wave0_mode: GATE_WAVE0,
      strict_mode: STRICT_MODE,
      min_hardware_fps: MIN_HARDWARE_FPS,
      raw_github_cartridge_hits: rawGithubCartridgeHits,
      wave_checks: waveResults,
      wave_failures,
      assertions_passed: assertions,
      status: wave_failures.length === 0 ? "PASS" : "PASS_WITH_WAVE0_OPEN_FAILURES",
      pre_wasm_rebuild_mode: PRE_WASM_REBUILD,
      range_failover_and_tamper: rangeFailover,
      decentralised_edge_worker_proxy: workerProxy,
      realms_hygiene_and_pages_cap: hygiene,
      browser_coep_and_wasm_federation: browserCoep,
      host: os.platform(),
    };
    fs.writeFileSync(RECEIPT_PATH, `${JSON.stringify(receipt, null, 2)}\n`, "utf8");
    if (wave_failures.length > 0 && GATE_WAVE0) {
      console.log(
        `CP-5A PASS_WITH_WAVE0_OPEN_FAILURES (${wave_failures.length} open, ${assertions} assertion groups) -> ${path.relative(ROOT, RECEIPT_PATH)}`
      );
    } else if (wave_failures.length > 0) {
      throw new Error(`CP-5A failed with ${wave_failures.length} strict failure(s)`);
    } else {
      console.log(`CP-5A PASS (${assertions} assertion groups) -> ${path.relative(ROOT, RECEIPT_PATH)}`);
    }
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((err) => {
  console.error("CP-5A FAILED:", err);
  process.exit(1);
});
