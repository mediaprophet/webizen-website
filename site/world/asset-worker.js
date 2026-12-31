// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//
// Real ES Module Web Worker streaming & WASM binary verification pipeline (`RUNTIME-04`, `ENF-08`).
// Executes inside a dedicated `WorkerGlobalScope`, performs HTTP Range fetches with bounded
// fallback, verifies SHA-256 via WebCrypto `crypto.subtle.digest`, lazily loads the QECP-verified
// `webizen_worker_bg.wasm` chunk for full structural `.10d` / `.hmc` (`QBDL`) / KTX2 validation,
// and returns verified bytes via `SharedArrayBuffer` ring or `Transferable` `ArrayBuffer`.

import { loadWasmChunk, getWasmChunkTelemetry } from './wasm-chunks.js';

const IN_WORKER_SCOPE =
  typeof WorkerGlobalScope !== 'undefined' && self instanceof WorkerGlobalScope;

const SAB_RING_MAGIC = 0x53414252; // "SABR"
const SAB_RING_VERSION = 1;
const SAB_HEADER_BYTES = 24;
const HEADER_STATE_READY = 0;

let workerWasmPromise = null;

async function ensureWorkerWasm() {
  if (!workerWasmPromise) {
    workerWasmPromise = loadWasmChunk('worker').catch((err) => {
      workerWasmPromise = null;
      throw err;
    });
  }
  return workerWasmPromise;
}

function detectMagicTag(bytes) {
  if (!bytes || bytes.byteLength < 4) return 'unknown';
  if (bytes[0] === 0x31 && bytes[1] === 0x30 && bytes[2] === 0x64 && bytes[3] === 0x00) return '10d';
  if (bytes[0] === 0x51 && bytes[1] === 0x42 && bytes[2] === 0x44 && bytes[3] === 0x4c) return 'hmc';
  if (bytes[0] === 0x51 && bytes[1] === 0x34 && bytes[2] === 0x32) {
    if (bytes.byteLength >= 8 && bytes[3] === 0x45 && bytes[4] === 0x4d && bytes[5] === 0x46) {
      return 'emf';
    }
    return 'q42';
  }
  if (bytes.byteLength >= 8 && bytes[0] === 0x89 && bytes[1] === 0x50 && bytes[2] === 0x4e && bytes[3] === 0x47) {
    return 'png';
  }
  if (bytes.byteLength >= 3 && bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) {
    return 'jpeg';
  }
  if (bytes.byteLength >= 12 && bytes[0] === 0xab && bytes[1] === 0x4b && bytes[2] === 0x54 && bytes[3] === 0x58) {
    return 'ktx2';
  }
  return 'binary';
}

function bytesToHex(buf) {
  const arr = new Uint8Array(buf);
  const parts = new Array(arr.length);
  for (let i = 0; i < arr.length; i += 1) {
    parts[i] = arr[i].toString(16).padStart(2, '0');
  }
  return parts.join('');
}

async function sha256Hex(arrayBuffer) {
  if (self.crypto && self.crypto.subtle && typeof self.crypto.subtle.digest === 'function') {
    const digest = await self.crypto.subtle.digest('SHA-256', arrayBuffer);
    return bytesToHex(digest);
  }
  throw new Error('WebCrypto SHA-256 unavailable inside worker');
}

function writeSabPacket(sabControl, payloadBytes) {
  if (!(sabControl instanceof SharedArrayBuffer)) return false;
  if (sabControl.byteLength < SAB_HEADER_BYTES + payloadBytes.byteLength) return false;
  const header = new Int32Array(sabControl, 0, 6);
  const magic = Atomics.load(header, 0);
  const version = Atomics.load(header, 1);
  if (magic !== SAB_RING_MAGIC || version !== SAB_RING_VERSION) return false;
  const capacity = Atomics.load(header, 2);
  if (capacity < payloadBytes.byteLength) return false;
  const out = new Uint8Array(sabControl, SAB_HEADER_BYTES, capacity);
  out.set(payloadBytes, 0);
  Atomics.store(header, 3, payloadBytes.byteLength);
  Atomics.store(header, 4, HEADER_STATE_READY + 1);
  Atomics.notify(header, 4, 1);
  return true;
}

async function fetchBoundedBytes(url, maxBytes, rangeStart, rangeEnd) {
  const headers = new Headers();
  const hasRange = Number.isInteger(rangeStart) && Number.isInteger(rangeEnd) && rangeEnd >= rangeStart && rangeStart >= 0;
  if (hasRange) {
    headers.set('Range', `bytes=${rangeStart}-${rangeEnd}`);
  }
  const resp = await fetch(url, {
    method: 'GET',
    headers,
    mode: url.startsWith('https://') || url.startsWith('http://') ? 'cors' : 'same-origin',
  });
  if (!resp.ok && resp.status !== 206) {
    throw new Error(`HTTP ${resp.status} fetching ${url}`);
  }
  const contentLen = Number(resp.headers.get('content-length') || 0);
  if (Number.isFinite(contentLen) && contentLen > maxBytes) {
    throw new Error(`Asset ${url} exceeds byte budget (${contentLen} > ${maxBytes})`);
  }
  const acceptRanges = (resp.headers.get('accept-ranges') || '').toLowerCase();
  const contentRangeHeader = (resp.headers.get('content-range') || '').trim();
  let contentRangeStart = null;
  let contentRangeEnd = null;
  let contentRangeTotal = 0;
  if (contentRangeHeader) {
    const match = /^bytes\s+(\d+)-(\d+)\/(\d+|\*)$/i.exec(contentRangeHeader);
    if (match) {
      contentRangeStart = Number(match[1]);
      contentRangeEnd = Number(match[2]);
      contentRangeTotal = match[3] === '*' ? 0 : Number(match[3]);
    } else if (resp.status === 206) {
      throw new Error(`Malformed Content-Range header '${contentRangeHeader}' for ${url}`);
    }
  }
  const buf = await resp.arrayBuffer();
  if (buf.byteLength > maxBytes) {
    throw new Error(`Asset ${url} exceeds byte budget (${buf.byteLength} > ${maxBytes})`);
  }
  if (resp.status === 206 && contentRangeStart !== null && contentRangeEnd !== null) {
    const expectedSpan = contentRangeEnd - contentRangeStart + 1;
    if (expectedSpan !== buf.byteLength) {
      throw new Error(
        `HTTP 206 Content-Range span mismatch for ${url} (header ${expectedSpan}, body ${buf.byteLength})`,
      );
    }
  }
  return {
    buf,
    status: resp.status,
    ranged: resp.status === 206,
    acceptRanges,
    contentRangeStart,
    contentRangeEnd,
    contentRangeTotal,
  };
}

/**
 * Perform real structural `.10d` / `.hmc` (`QBDL`) / KTX2 validation inside
 * `webizen_worker_bg.wasm` (fail-closed on any CRC, HOLO 0x0306, or SHA-256 tamper).
 */
async function inspectBinaryWithWorkerWasm(magic, view, sha256) {
  if (magic !== '10d' && magic !== 'hmc' && magic !== 'ktx2') {
    return { wasmWorkerActive: false, workerWasmSha256: null, inspection: null };
  }
  const workerMod = await ensureWorkerWasm();
  let inspection = null;
  if (magic === '10d') {
    inspection = workerMod.verify_and_inspect_10d(view, sha256);
  } else if (magic === 'hmc') {
    inspection = workerMod.verify_and_inspect_hmc(view, sha256);
  } else if (magic === 'ktx2') {
    inspection = workerMod.inspect_ktx2(view);
  }
  const telemetry = getWasmChunkTelemetry();
  return {
    wasmWorkerActive: true,
    workerWasmSha256: telemetry.verified_digests.worker || null,
    workerWasmBytes: telemetry.chunk_sizes.worker ? telemetry.chunk_sizes.worker.raw_bytes : null,
    inspection,
  };
}

/**
 * Validate HTTP `206 Partial Content` ranged slice bounds, digest, and head header
 * inside `webizen_worker_bg.wasm` (`verify_and_inspect_ranged_slice`).
 */
async function inspectRangedSliceWithWorkerWasm(view, sha256, fetched, reqRangeStart) {
  const rStart = Number.isInteger(fetched.contentRangeStart)
    ? fetched.contentRangeStart
    : (Number.isInteger(reqRangeStart) ? reqRangeStart : 0);
  const rEnd = Number.isInteger(fetched.contentRangeEnd)
    ? fetched.contentRangeEnd
    : (rStart + view.byteLength - 1);
  const rTotal = Number.isInteger(fetched.contentRangeTotal) && fetched.contentRangeTotal > 0
    ? fetched.contentRangeTotal
    : 0;
  const workerMod = await ensureWorkerWasm();
  if (typeof workerMod.verify_and_inspect_ranged_slice !== 'function') {
    throw new Error('webizen_worker_bg.wasm missing verify_and_inspect_ranged_slice export');
  }
  const inspection = workerMod.verify_and_inspect_ranged_slice(
    view,
    sha256,
    BigInt(rStart),
    BigInt(rEnd),
    BigInt(rTotal),
  );
  const telemetry = getWasmChunkTelemetry();
  return {
    wasmWorkerActive: true,
    workerWasmSha256: telemetry.verified_digests.worker || null,
    workerWasmBytes: telemetry.chunk_sizes.worker ? telemetry.chunk_sizes.worker.raw_bytes : null,
    inspection,
  };
}

function normalizeOptionalExpectedSha256(rawExpected, contextLabel) {
  if (rawExpected === undefined || rawExpected === null) {
    return '';
  }
  if (typeof rawExpected !== 'string') {
    throw new Error(`Malformed expectedSha256 for ${contextLabel}: expected string (fail-closed)`);
  }
  const trimmed = rawExpected.trim().toLowerCase();
  if (trimmed.length === 0) {
    return '';
  }
  if (!/^[0-9a-f]{64}$/.test(trimmed) || /^0{64}$/.test(trimmed)) {
    throw new Error(
      `Malformed or all-zero expectedSha256 '${rawExpected}' for ${contextLabel} (fail-closed)`,
    );
  }
  return trimmed;
}

async function handleFetchVerify(msg) {
  const { id, url, expectedSha256, maxBytes, rangeStart, rangeEnd, sabControl } = msg;
  const cap = Number.isFinite(maxBytes) && maxBytes > 0 ? maxBytes : 64 * 1024 * 1024;
  try {
    if (typeof url !== 'string' || url.length === 0) {
      throw new Error('Missing worker fetch URL');
    }
    const expected = normalizeOptionalExpectedSha256(expectedSha256, url);
    const fetched = await fetchBoundedBytes(url, cap, rangeStart, rangeEnd);
    const actualSha = await sha256Hex(fetched.buf);
    if (expected.length === 64 && actualSha !== expected) {
      throw new Error(`SHA-256 digest mismatch for ${url} (expected ${expected}, got ${actualSha})`);
    }
    const view = new Uint8Array(fetched.buf);
    const magic = detectMagicTag(view);
    const wasmResult = fetched.ranged
      ? await inspectRangedSliceWithWorkerWasm(view, expected || actualSha, fetched, rangeStart)
      : await inspectBinaryWithWorkerWasm(magic, view, expected || actualSha);

    const usedSab = Boolean(self.crossOriginIsolated && sabControl && writeSabPacket(sabControl, view));
    const reply = {
      kind: 'fetch-ok',
      id,
      url,
      sha256: actualSha,
      magic,
      byteLength: fetched.buf.byteLength,
      httpStatus: fetched.status,
      ranged: fetched.ranged,
      acceptRanges: fetched.acceptRanges,
      scope: IN_WORKER_SCOPE ? 'WorkerGlobalScope' : 'main-thread',
      inWorkerGlobalScope: IN_WORKER_SCOPE,
      transport: usedSab ? 'SharedArrayBufferRing' : 'transferable',
      wasmWorkerActive: wasmResult.wasmWorkerActive,
      workerWasmSha256: wasmResult.workerWasmSha256,
      workerWasmBytes: wasmResult.workerWasmBytes,
      inspection: wasmResult.inspection,
    };
    if (usedSab) {
      self.postMessage(reply);
    } else {
      reply.buffer = fetched.buf;
      self.postMessage(reply, [fetched.buf]);
    }
  } catch (err) {
    self.postMessage({
      kind: 'fetch-err',
      id,
      url,
      error: err instanceof Error ? err.message : String(err),
      scope: IN_WORKER_SCOPE ? 'WorkerGlobalScope' : 'main-thread',
      inWorkerGlobalScope: IN_WORKER_SCOPE,
    });
  }
}

async function handleInspectBinary(msg) {
  const { id, buffer, expectedSha256 } = msg;
  try {
    const expected = normalizeOptionalExpectedSha256(expectedSha256, 'inspect-binary');
    const view = new Uint8Array(buffer);
    const actualSha = await sha256Hex(buffer);
    if (expected.length === 64 && actualSha !== expected) {
      throw new Error(`SHA-256 digest mismatch for inspect-binary (expected ${expected}, got ${actualSha})`);
    }
    const magic = detectMagicTag(view);
    const wasmResult = await inspectBinaryWithWorkerWasm(magic, view, expected || actualSha);
    self.postMessage({
      kind: 'inspect-ok',
      id,
      magic,
      sha256: actualSha,
      scope: IN_WORKER_SCOPE ? 'WorkerGlobalScope' : 'main-thread',
      inWorkerGlobalScope: IN_WORKER_SCOPE,
      ...wasmResult,
    });
  } catch (err) {
    self.postMessage({
      kind: 'inspect-err',
      id,
      error: err instanceof Error ? err.message : String(err),
      scope: IN_WORKER_SCOPE ? 'WorkerGlobalScope' : 'main-thread',
      inWorkerGlobalScope: IN_WORKER_SCOPE,
    });
  }
}

if (IN_WORKER_SCOPE) {
  self.addEventListener('message', (event) => {
    const data = event && event.data;
    if (!data || typeof data !== 'object') return;
    if (data.kind === 'ping') {
      self.postMessage({
        kind: 'worker-ready',
        scope: 'WorkerGlobalScope',
        inWorkerGlobalScope: true,
        workerModuleType: 'module',
        crossOriginIsolated: Boolean(self.crossOriginIsolated),
        transport: self.crossOriginIsolated ? 'SharedArrayBufferRing' : 'transferable',
      });
    } else if (data.kind === 'fetch-verify') {
      void handleFetchVerify(data);
    } else if (data.kind === 'inspect-binary') {
      void handleInspectBinary(data);
    }
  });

  self.postMessage({
    kind: 'worker-ready',
    scope: 'WorkerGlobalScope',
    inWorkerGlobalScope: true,
    workerModuleType: 'module',
    crossOriginIsolated: Boolean(self.crossOriginIsolated),
    transport: self.crossOriginIsolated ? 'SharedArrayBufferRing' : 'transferable',
  });
}
