// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//
// Real Web Worker streaming & verification pipeline (`RUNTIME-04`, `ENF-08`).
// Executes inside a dedicated `WorkerGlobalScope`, performs HTTP Range fetches
// with bounded fallback, verifies SHA-256 via WebCrypto `crypto.subtle.digest`,
// inspects container magic bytes off the main thread, and returns verified bytes
// via `SharedArrayBuffer` ring (when `crossOriginIsolated`) or `Transferable`
// `ArrayBuffer` fallback. Never fakes `WorkerGlobalScope` identity.

'use strict';

const IN_WORKER_SCOPE =
  typeof WorkerGlobalScope !== 'undefined' && self instanceof WorkerGlobalScope;

const SAB_RING_MAGIC = 0x53414252; // "SABR"
const SAB_RING_VERSION = 1;
const SAB_HEADER_BYTES = 24;
const HEADER_STATE_READY = 0;

function detectMagicTag(bytes) {
  if (!bytes || bytes.byteLength < 4) return 'unknown';
  if (bytes[0] === 0x31 && bytes[1] === 0x30 && bytes[2] === 0x64) return '10d';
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
  for (let i = 0; i < arr.length; i++) {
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
  const buf = await resp.arrayBuffer();
  if (buf.byteLength > maxBytes) {
    throw new Error(`Asset ${url} exceeds byte budget (${buf.byteLength} > ${maxBytes})`);
  }
  return {
    buf,
    status: resp.status,
    ranged: resp.status === 206,
    acceptRanges,
  };
}

async function handleFetchVerify(msg) {
  const { id, url, expectedSha256, maxBytes, rangeStart, rangeEnd, sabControl } = msg;
  const cap = Number.isFinite(maxBytes) && maxBytes > 0 ? maxBytes : 64 * 1024 * 1024;
  try {
    if (typeof url !== 'string' || url.length === 0) {
      throw new Error('Missing worker fetch URL');
    }
    const fetched = await fetchBoundedBytes(url, cap, rangeStart, rangeEnd);
    const actualSha = await sha256Hex(fetched.buf);
    const expected = typeof expectedSha256 === 'string' ? expectedSha256.trim().toLowerCase() : '';
    if (expected.length === 64 && actualSha !== expected) {
      throw new Error(`SHA-256 digest mismatch for ${url} (expected ${expected}, got ${actualSha})`);
    }
    const view = new Uint8Array(fetched.buf);
    const magic = detectMagicTag(view);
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
      transport: usedSab ? 'sab-ring' : 'transferable',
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

if (IN_WORKER_SCOPE) {
  self.addEventListener('message', (event) => {
    const data = event && event.data;
    if (!data || typeof data !== 'object') return;
    if (data.kind === 'ping') {
      self.postMessage({
        kind: 'worker-ready',
        scope: 'WorkerGlobalScope',
        inWorkerGlobalScope: true,
        crossOriginIsolated: Boolean(self.crossOriginIsolated),
        transport: self.crossOriginIsolated ? 'sab-ring' : 'transferable',
      });
    } else if (data.kind === 'fetch-verify') {
      void handleFetchVerify(data);
    }
  });

  self.postMessage({
    kind: 'worker-ready',
    scope: 'WorkerGlobalScope',
    inWorkerGlobalScope: true,
    crossOriginIsolated: Boolean(self.crossOriginIsolated),
    transport: self.crossOriginIsolated ? 'sab-ring' : 'transferable',
  });
}
