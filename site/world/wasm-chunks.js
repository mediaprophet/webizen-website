// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//
// Option B multi-chunk WASM lazy loader & fail-closed SHA-256 verifier.
// Fetches `/pkg/native-world/runtime-identity.q42.yaml`, parses the QECP-signed
// `wasm_chunks:` manifest, downloads requested chunks (`gis`, `worker`) strictly
// on demand, verifies WebCrypto `SHA-256` BEFORE `WebAssembly.compile` / `init`,
// caches instantiated modules, and exposes `window.__webizenWasmChunks` telemetry.

const IDENTITY_PATH = '/pkg/native-world/runtime-identity.q42.yaml';
const MAX_STATIC_BYTES = 25 * 1024 * 1024;
const ALLOWED_LAZY_CHUNKS = new Set(['gis', 'worker']);

let manifestPromise = null;
let cachedManifest = null;
const inflightChunks = new Map();
const instantiatedChunks = new Map();

const telemetryState = {
  loaded_chunks: [],
  verified_digests: {},
  boot_core_bytes: 0,
  chunk_sizes: {},
};

function resolveSameOriginUrl(path) {
  if (typeof path !== 'string' || !path.startsWith('/') || path.startsWith('//') || path.includes('..')) {
    throw new Error(`Refused non-same-origin WASM chunk path: ${String(path)}`);
  }
  const loc = typeof globalThis !== 'undefined' && globalThis.location ? globalThis.location : null;
  const pathname = loc && typeof loc.pathname === 'string' ? loc.pathname : '';
  if (pathname === '/webizen-website' || pathname.startsWith('/webizen-website/')) {
    if (!path.startsWith('/webizen-website/')) {
      return `/webizen-website${path}`;
    }
  }
  return path;
}

function unquoteYamlScalar(raw) {
  const trimmed = raw.trim();
  if (trimmed === 'null' || trimmed === '~' || trimmed === '') return null;
  if (trimmed === 'true') return true;
  if (trimmed === 'false') return false;
  if ((trimmed.startsWith('"') && trimmed.endsWith('"')) || (trimmed.startsWith("'") && trimmed.endsWith("'"))) {
    try {
      return trimmed.startsWith('"') ? JSON.parse(trimmed) : trimmed.slice(1, -1);
    } catch {
      return trimmed.slice(1, -1);
    }
  }
  if (/^-?\d+$/.test(trimmed)) {
    const n = Number(trimmed);
    return Number.isSafeInteger(n) ? n : trimmed;
  }
  return trimmed;
}

function assertValidSha256Hex(value, label) {
  const hex = typeof value === 'string' ? value.trim().toLowerCase() : '';
  if (!/^[0-9a-f]{64}$/.test(hex) || /^0{64}$/.test(hex)) {
    throw new Error(`Invalid or all-zero SHA-256 digest for ${label} (fail-closed)`);
  }
  return hex;
}

function bytesToHex(buffer) {
  const view = new Uint8Array(buffer);
  const parts = new Array(view.length);
  for (let i = 0; i < view.length; i += 1) {
    parts[i] = view[i].toString(16).padStart(2, '0');
  }
  return parts.join('');
}

async function sha256HexWebCrypto(arrayBuffer) {
  const cryptoObj = typeof globalThis !== 'undefined' ? globalThis.crypto : null;
  if (!cryptoObj || !cryptoObj.subtle || typeof cryptoObj.subtle.digest !== 'function') {
    throw new Error('WebCrypto crypto.subtle.digest("SHA-256") is unavailable (fail-closed)');
  }
  const digest = await cryptoObj.subtle.digest('SHA-256', arrayBuffer);
  return bytesToHex(digest);
}

/**
 * Strict parser for `runtime-identity.q42.yaml` extracting `schema`, `wasm`,
 * `wasm_chunks`, and `qecp_signature` envelope fields without external YAML deps.
 */
export function parseRuntimeIdentityYaml(yamlText) {
  if (typeof yamlText !== 'string' || yamlText.trim().length === 0) {
    throw new Error('Empty runtime-identity.q42.yaml payload (fail-closed)');
  }
  const lines = yamlText.replace(/\r\n/g, '\n').split('\n');
  let schema = '';
  const wasm = {};
  const wasmChunks = {};
  const qecpSignature = {};

  let topSection = null;
  let currentChunk = null;

  for (const rawLine of lines) {
    if (!rawLine.trim() || rawLine.trim().startsWith('#') || rawLine.startsWith('%YAML') || rawLine === '---') {
      continue;
    }
    const indent = rawLine.length - rawLine.trimStart().length;
    const trimmed = rawLine.trim();
    const colonIdx = trimmed.indexOf(':');
    if (colonIdx <= 0) continue;

    const rawKey = trimmed.slice(0, colonIdx).trim().replace(/^["']|["']$/g, '');
    const rest = trimmed.slice(colonIdx + 1).trim();

    if (indent === 0) {
      currentChunk = null;
      if (rawKey === 'schema') {
        schema = String(unquoteYamlScalar(rest) || '');
        topSection = null;
      } else if (rawKey === 'wasm' || rawKey === 'wasm_chunks' || rawKey === 'qecp_signature') {
        topSection = rawKey;
      } else {
        topSection = null;
      }
      continue;
    }

    if (topSection === 'wasm' && indent === 2) {
      wasm[rawKey] = unquoteYamlScalar(rest);
    } else if (topSection === 'qecp_signature' && indent === 2) {
      qecpSignature[rawKey] = unquoteYamlScalar(rest);
    } else if (topSection === 'wasm_chunks') {
      if (indent === 2 && rest === '') {
        currentChunk = rawKey;
        wasmChunks[currentChunk] = {};
      } else if (indent === 4 && currentChunk && wasmChunks[currentChunk]) {
        wasmChunks[currentChunk][rawKey] = unquoteYamlScalar(rest);
      }
    }
  }

  if (schema !== 'webizen.native-runtime-identity/v1') {
    throw new Error(`Unsupported runtime-identity schema: ${schema || '<missing>'}`);
  }
  if (!qecpSignature.signature_alg || !qecpSignature.signature_hex || !qecpSignature.public_key_hex) {
    throw new Error('Runtime identity missing required QECP signature envelope (fail-closed)');
  }

  const coreBytes = Number(wasm.bytes || (wasmChunks.core && wasmChunks.core.raw_bytes) || 0);
  const coreSha = assertValidSha256Hex(
    wasm.sha256 || (wasmChunks.core && wasmChunks.core.sha256),
    'wasm.core',
  );

  const normalizedChunks = {};
  for (const [name, entry] of Object.entries(wasmChunks)) {
    const wasmUrl = String(entry.wasm_url || '');
    const jsUrl = String(entry.js_url || '');
    const rawBytes = Number(entry.raw_bytes || 0);
    const brotliBytes = entry.brotli_q11_bytes === null || entry.brotli_q11_bytes === undefined
      ? null
      : Number(entry.brotli_q11_bytes);
    if (!wasmUrl.startsWith('/pkg/') || !wasmUrl.endsWith('.wasm')) {
      throw new Error(`Chunk '${name}' has invalid wasm_url '${wasmUrl}'`);
    }
    if (!jsUrl.startsWith('/pkg/') || !jsUrl.endsWith('.js')) {
      throw new Error(`Chunk '${name}' has invalid js_url '${jsUrl}'`);
    }
    if (!Number.isFinite(rawBytes) || rawBytes <= 0 || rawBytes >= MAX_STATIC_BYTES) {
      throw new Error(`Chunk '${name}' byte size ${rawBytes} violates static cap`);
    }
    normalizedChunks[name] = {
      name,
      wasm_url: wasmUrl,
      js_url: jsUrl,
      raw_bytes: rawBytes,
      brotli_q11_bytes: Number.isFinite(brotliBytes) ? brotliBytes : null,
      sha256: assertValidSha256Hex(entry.sha256, `wasm_chunks.${name}.sha256`),
      js_sha256: entry.js_sha256 ? assertValidSha256Hex(entry.js_sha256, `wasm_chunks.${name}.js_sha256`) : null,
      load_mode: String(entry.load_mode || (name === 'core' ? 'eager-boot' : 'lazy-on-demand')),
    };
  }

  return {
    schema,
    wasm: {
      url: String(wasm.url || '/pkg/native-world/webizen_world_bg.wasm'),
      bytes: coreBytes,
      sha256: coreSha,
    },
    wasm_chunks: normalizedChunks,
    qecp_signature: qecpSignature,
  };
}

function recordTelemetryFromManifest(manifest) {
  telemetryState.boot_core_bytes = manifest.wasm.bytes;
  if (!telemetryState.loaded_chunks.includes('core')) {
    telemetryState.loaded_chunks.push('core');
  }
  telemetryState.verified_digests.core = manifest.wasm.sha256;
  const sizes = {};
  for (const [name, entry] of Object.entries(manifest.wasm_chunks)) {
    sizes[name] = {
      raw_bytes: entry.raw_bytes,
      brotli_q11_bytes: entry.brotli_q11_bytes,
      wasm_url: entry.wasm_url,
      js_url: entry.js_url,
      load_mode: entry.load_mode,
    };
  }
  telemetryState.chunk_sizes = sizes;
}

export async function loadRuntimeChunkManifest(identityUrl = IDENTITY_PATH) {
  if (cachedManifest) return cachedManifest;
  if (!manifestPromise) {
    manifestPromise = (async () => {
      const resolved = resolveSameOriginUrl(identityUrl);
      const resp = await fetch(resolved, { credentials: 'same-origin', cache: 'no-cache' });
      if (!resp.ok) {
        throw new Error(`HTTP ${resp.status} loading runtime identity manifest ${resolved}`);
      }
      const yamlText = await resp.text();
      const parsed = parseRuntimeIdentityYaml(yamlText);
      cachedManifest = parsed;
      recordTelemetryFromManifest(parsed);
      return parsed;
    })().catch((err) => {
      manifestPromise = null;
      throw err;
    });
  }
  return manifestPromise;
}

/**
 * Lazily fetch, SHA-256 verify via WebCrypto BEFORE `WebAssembly.compile`,
 * instantiate, and cache a named WASM chunk (`"gis"` or `"worker"`).
 */
export async function loadWasmChunk(chunkName, options = {}) {
  const name = String(chunkName || '').trim().toLowerCase();
  if (!ALLOWED_LAZY_CHUNKS.has(name)) {
    throw new Error(`Unsupported lazy WASM chunk '${chunkName}' (expected 'gis' or 'worker')`);
  }
  if (instantiatedChunks.has(name)) {
    return instantiatedChunks.get(name);
  }
  if (inflightChunks.has(name)) {
    return inflightChunks.get(name);
  }

  const task = (async () => {
    const manifest = options.manifest || (await loadRuntimeChunkManifest(options.identityUrl || IDENTITY_PATH));
    const entry = manifest.wasm_chunks[name];
    if (!entry) {
      throw new Error(`Chunk '${name}' is absent from signed runtime-identity wasm_chunks manifest`);
    }

    const wasmUrl = resolveSameOriginUrl(entry.wasm_url);
    const resp = await fetch(wasmUrl, { credentials: 'same-origin' });
    if (!resp.ok) {
      throw new Error(`HTTP ${resp.status} downloading WASM chunk '${name}' from ${wasmUrl}`);
    }
    const wasmBytes = await resp.arrayBuffer();
    if (wasmBytes.byteLength === 0 || wasmBytes.byteLength >= MAX_STATIC_BYTES) {
      throw new Error(`WASM chunk '${name}' byte size ${wasmBytes.byteLength} violates bounds (fail-closed)`);
    }

    // Mandatory WebCrypto SHA-256 verification BEFORE WebAssembly.compile / init
    const actualSha = await sha256HexWebCrypto(wasmBytes);
    if (actualSha !== entry.sha256) {
      throw new Error(
        `WASM chunk '${name}' SHA-256 digest mismatch (expected ${entry.sha256}, got ${actualSha})`,
      );
    }

    const jsUrl = resolveSameOriginUrl(entry.js_url);
    if (entry.js_sha256 && options.verifyJs !== false) {
      const jsResp = await fetch(jsUrl, { credentials: 'same-origin' });
      if (!jsResp.ok) {
        throw new Error(`HTTP ${jsResp.status} downloading JS glue for chunk '${name}'`);
      }
      const jsBuf = await jsResp.arrayBuffer();
      const actualJsSha = await sha256HexWebCrypto(jsBuf);
      if (actualJsSha !== entry.js_sha256) {
        throw new Error(
          `WASM chunk '${name}' JS loader SHA-256 mismatch (expected ${entry.js_sha256}, got ${actualJsSha})`,
        );
      }
    }

    const compiledModule = await WebAssembly.compile(wasmBytes);
    const jsModule = await import(jsUrl);
    if (typeof jsModule.default !== 'function') {
      throw new Error(`WASM chunk '${name}' JS loader ${jsUrl} missing default init export`);
    }
    await jsModule.default({ module_or_path: compiledModule });

    if (!telemetryState.loaded_chunks.includes(name)) {
      telemetryState.loaded_chunks.push(name);
    }
    telemetryState.verified_digests[name] = actualSha;
    instantiatedChunks.set(name, jsModule);
    return jsModule;
  })().finally(() => {
    inflightChunks.delete(name);
  });

  inflightChunks.set(name, task);
  return task;
}

export async function invokeGisChunk(fnName, ...args) {
  const mod = await loadWasmChunk('gis');
  if (typeof mod[fnName] !== 'function') {
    throw new Error(`GIS WASM chunk does not export function '${fnName}'`);
  }
  return mod[fnName](...args);
}

export async function invokeWorkerChunk(fnName, ...args) {
  const mod = await loadWasmChunk('worker');
  if (typeof mod[fnName] !== 'function') {
    throw new Error(`Worker WASM chunk does not export function '${fnName}'`);
  }
  return mod[fnName](...args);
}

export function getWasmChunkTelemetry() {
  return {
    loaded_chunks: [...telemetryState.loaded_chunks],
    verified_digests: { ...telemetryState.verified_digests },
    boot_core_bytes: telemetryState.boot_core_bytes,
    chunk_sizes: { ...telemetryState.chunk_sizes },
  };
}

function registerVerifiedChunk(name, sha256Hex, rawBytes, brotliBytes) {
  const key = String(name || '').trim().toLowerCase();
  const sha = assertValidSha256Hex(sha256Hex, `chunk.${key}`);
  if (!telemetryState.loaded_chunks.includes(key)) {
    telemetryState.loaded_chunks.push(key);
  }
  telemetryState.verified_digests[key] = sha;
  if (key === 'core' && Number.isFinite(rawBytes) && rawBytes > 0) {
    telemetryState.boot_core_bytes = rawBytes;
  }
  if (Number.isFinite(rawBytes) && rawBytes > 0) {
    telemetryState.chunk_sizes[key] = {
      ...(telemetryState.chunk_sizes[key] || {}),
      raw_bytes: rawBytes,
      brotli_q11_bytes: Number.isFinite(brotliBytes) ? brotliBytes : null,
    };
  }
}

const globalApi = {
  get loaded_chunks() {
    return [...telemetryState.loaded_chunks];
  },
  get verified_digests() {
    return { ...telemetryState.verified_digests };
  },
  get boot_core_bytes() {
    return telemetryState.boot_core_bytes;
  },
  get chunk_sizes() {
    return { ...telemetryState.chunk_sizes };
  },
  hasChunk: (name) => instantiatedChunks.has(String(name || '').toLowerCase()),
  loadManifest: loadRuntimeChunkManifest,
  loadChunk: loadWasmChunk,
  invokeGis: invokeGisChunk,
  invokeWorker: invokeWorkerChunk,
  getTelemetry: getWasmChunkTelemetry,
  registerVerifiedChunk,
};

if (typeof globalThis !== 'undefined') {
  globalThis.__webizenWasmChunks = globalApi;
}

export default globalApi;
