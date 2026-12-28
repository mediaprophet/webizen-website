// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//
// Option B multi-chunk WASM boot & lazy loader with pinned-key QECP Ed25519
// authentication, pre-instantiation WebCrypto SHA-256 verification, zero-TOCTOU
// Blob-URL JS instantiation, and `window.__webizenWasmChunks` telemetry.

const IDENTITY_PATH = '/pkg/native-world/runtime-identity.q42.yaml';
const MAX_STATIC_BYTES = 25 * 1024 * 1024;
const ALLOWED_CHUNKS = new Set(['core', 'gis', 'worker']);
const ALLOWED_LAZY_CHUNKS = new Set(['gis', 'worker']);

export const TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX =
  '4f9f1d808526bc440f694e3272855b4511e8ebf405c717ed143c8c810bffe483';
export const TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256 =
  '16ff4bac27d77bd1d12bb4653d41473dd0b0c091cfb005506556358259cdc334';

const QECP_CTX_RUNTIME_IDENTITY = 'webizen-qecp-v1:runtime-identity';
const ED25519_PK_LEN = 32;
const ML_DSA_87_PK_LEN = 2592;
const ED25519_SIG_LEN = 64;
const ML_DSA_87_SIG_LEN = 4627;

let manifestPromise = null;
let cachedManifest = null;
const inflightChunks = new Map();
const instantiatedChunks = new Map();

const telemetryState = {
  loaded_chunks: [],
  verified_digests: {},
  verified_js_digests: {},
  boot_core_bytes: 0,
  chunk_sizes: {},
  qecp_ed25519_verified: false,
  pinned_ed25519_pubkey_hex: TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX,
  pinned_mldsa87_pubkey_sha256: TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256,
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
  if (trimmed === '[]') return [];
  if (trimmed === '{}') return {};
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
  if (/^-?\d+\.\d+$/.test(trimmed)) {
    const n = Number(trimmed);
    return Number.isFinite(n) ? n : trimmed;
  }
  return trimmed;
}

function splitYamlKeyValue(text) {
  let inDouble = false;
  let inSingle = false;
  for (let i = 0; i < text.length; i += 1) {
    const ch = text[i];
    if (ch === '\\' && inDouble) {
      i += 1;
      continue;
    }
    if (ch === '"' && !inSingle) inDouble = !inDouble;
    else if (ch === "'" && !inDouble) inSingle = !inSingle;
    else if (ch === ':' && !inDouble && !inSingle) {
      const next = text[i + 1];
      if (next === undefined || next === ' ' || next === '\t') {
        const key = String(unquoteYamlScalar(text.slice(0, i)));
        return [key, text.slice(i + 1).trim()];
      }
    }
  }
  return null;
}

/**
 * Full YAML 1.2 subset parser matching `receipt.py`'s `_to_yaml()` output so the
 * exact unsigned canonical JSON preimage can be reconstructed and verified via Ed25519.
 */
export function parseYaml12Document(yamlText) {
  if (typeof yamlText !== 'string' || yamlText.trim().length === 0) {
    throw new Error('Empty runtime-identity.q42.yaml payload (fail-closed)');
  }
  const rawLines = yamlText.replace(/\r\n/g, '\n').split('\n');
  const tokens = [];
  for (const rawLine of rawLines) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed.startsWith('#') || trimmed.startsWith('%YAML') || trimmed === '---' || trimmed === '...') {
      continue;
    }
    tokens.push({ indent: rawLine.length - rawLine.trimStart().length, text: trimmed });
  }
  if (tokens.length === 0) {
    throw new Error('Empty YAML document (fail-closed)');
  }

  let cursor = 0;
  function parseBlock(minIndent) {
    const first = tokens[cursor];
    if (!first || first.indent < minIndent) return {};
    if (first.text.startsWith('- ') || first.text === '-') {
      const listIndent = first.indent;
      const arr = [];
      while (cursor < tokens.length && tokens[cursor].indent === listIndent) {
        const tok = tokens[cursor];
        if (!tok.text.startsWith('- ') && tok.text !== '-') break;
        const afterDash = tok.text === '-' ? '' : tok.text.slice(2).trim();
        cursor += 1;
        if (!afterDash) {
          arr.push(cursor < tokens.length && tokens[cursor].indent > listIndent ? parseBlock(tokens[cursor].indent) : null);
          continue;
        }
        const kv = splitYamlKeyValue(afterDash);
        if (kv) {
          const obj = {};
          const [k, vRest] = kv;
          const itemPropIndent = listIndent + 2;
          if (vRest === '') {
            obj[k] = cursor < tokens.length && tokens[cursor].indent > itemPropIndent
              ? parseBlock(tokens[cursor].indent)
              : null;
          } else {
            obj[k] = unquoteYamlScalar(vRest);
          }
          while (cursor < tokens.length && tokens[cursor].indent === itemPropIndent) {
            const propKv = splitYamlKeyValue(tokens[cursor].text);
            if (!propKv) break;
            cursor += 1;
            const [pk, pvRest] = propKv;
            if (pvRest === '') {
              obj[pk] = cursor < tokens.length && tokens[cursor].indent > itemPropIndent
                ? parseBlock(tokens[cursor].indent)
                : null;
            } else {
              obj[pk] = unquoteYamlScalar(pvRest);
            }
          }
          arr.push(obj);
        } else {
          arr.push(unquoteYamlScalar(afterDash));
        }
      }
      return arr;
    }

    const mapIndent = first.indent;
    const obj = {};
    while (cursor < tokens.length && tokens[cursor].indent === mapIndent) {
      const kv = splitYamlKeyValue(tokens[cursor].text);
      if (!kv) break;
      cursor += 1;
      const [k, vRest] = kv;
      if (vRest === '') {
        obj[k] = cursor < tokens.length && tokens[cursor].indent > mapIndent
          ? parseBlock(tokens[cursor].indent)
          : null;
      } else {
        obj[k] = unquoteYamlScalar(vRest);
      }
    }
    return obj;
  }

  return parseBlock(tokens[0].indent);
}

function assertValidSha256Hex(value, label) {
  const hex = typeof value === 'string' ? value.trim().toLowerCase() : '';
  if (!/^[0-9a-f]{64}$/.test(hex) || /^0{64}$/.test(hex)) {
    throw new Error(`Invalid or all-zero SHA-256 digest for ${label} (fail-closed)`);
  }
  return hex;
}

function bytesToHex(buffer) {
  const view = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
  const parts = new Array(view.length);
  for (let i = 0; i < view.length; i += 1) {
    parts[i] = view[i].toString(16).padStart(2, '0');
  }
  return parts.join('');
}

function hexToBytes(hex, label) {
  const clean = typeof hex === 'string' ? hex.trim().toLowerCase() : '';
  if (!clean || clean.length % 2 !== 0 || !/^[0-9a-f]+$/.test(clean)) {
    throw new Error(`Invalid hex encoding for ${label} (fail-closed)`);
  }
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

function concatBytes(...arrays) {
  let total = 0;
  for (const a of arrays) total += a.byteLength;
  const out = new Uint8Array(total);
  let off = 0;
  for (const a of arrays) {
    out.set(a, off);
    off += a.byteLength;
  }
  return out;
}

function sortJsonValue(value) {
  if (Array.isArray(value)) {
    return value.map(sortJsonValue);
  }
  if (value && typeof value === 'object') {
    const sorted = {};
    const keys = Object.keys(value).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    for (const k of keys) {
      sorted[k] = sortJsonValue(value[k]);
    }
    return sorted;
  }
  return value;
}

function canonicalJsonBytes(value) {
  const encoder = new TextEncoder();
  return encoder.encode(JSON.stringify(sortJsonValue(value)));
}

function getSubtleCrypto() {
  const cryptoObj = typeof globalThis !== 'undefined' ? globalThis.crypto : null;
  if (!cryptoObj || !cryptoObj.subtle || typeof cryptoObj.subtle.digest !== 'function') {
    throw new Error('WebCrypto crypto.subtle is unavailable (fail-closed)');
  }
  return cryptoObj.subtle;
}

async function sha256BytesWebCrypto(bytes) {
  const subtle = getSubtleCrypto();
  return new Uint8Array(await subtle.digest('SHA-256', bytes));
}

async function sha256HexWebCrypto(bytes) {
  return bytesToHex(await sha256BytesWebCrypto(bytes));
}

/**
 * Cryptographically verify the QECP runtime-identity envelope against the pinned
 * Ed25519 public key AND pinned ML-DSA-87 public key SHA-256 BEFORE trusting ANY
 * chunk hash. Fails closed on unsigned, `"fake-none"`, wrong key, or tampered payloads.
 */
export async function verifyRuntimeIdentitySignature(doc, pins = {}) {
  const trustedEdHex = (pins.ed25519PubkeyHex || TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX).toLowerCase();
  const trustedMlSha = (pins.mldsa87PubkeySha256 || TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256).toLowerCase();

  if (!doc || typeof doc !== 'object' || doc.schema !== 'webizen.native-runtime-identity/v1') {
    throw new Error(`Unsupported runtime-identity schema: ${doc ? doc.schema : '<missing>'}`);
  }
  const sig = doc.qecp_signature;
  if (!sig || typeof sig !== 'object') {
    throw new Error('Runtime identity missing required qecp_signature envelope (fail-closed)');
  }
  if (sig.signature_alg !== 'ed25519+ml-dsa-87') {
    throw new Error(`Refused runtime-identity signature_alg '${String(sig.signature_alg)}' (expected 'ed25519+ml-dsa-87')`);
  }
  if (typeof sig.signer_identifier !== 'string' || sig.signer_identifier.trim().length < 4) {
    throw new Error('Runtime identity qecp_signature missing valid signer_identifier (fail-closed)');
  }

  const pkBytes = hexToBytes(sig.public_key_hex, 'qecp_signature.public_key_hex');
  if (pkBytes.byteLength !== ED25519_PK_LEN + ML_DSA_87_PK_LEN) {
    throw new Error(`Invalid QECP public key length ${pkBytes.byteLength} (expected ${ED25519_PK_LEN + ML_DSA_87_PK_LEN})`);
  }
  const sigBytes = hexToBytes(sig.signature_hex, 'qecp_signature.signature_hex');
  if (sigBytes.byteLength !== ED25519_SIG_LEN + ML_DSA_87_SIG_LEN) {
    throw new Error(`Invalid QECP signature length ${sigBytes.byteLength} (expected ${ED25519_SIG_LEN + ML_DSA_87_SIG_LEN})`);
  }

  const edPk = pkBytes.subarray(0, ED25519_PK_LEN);
  const mlPk = pkBytes.subarray(ED25519_PK_LEN);
  const edSig = sigBytes.subarray(0, ED25519_SIG_LEN);

  if (bytesToHex(edPk) !== trustedEdHex) {
    throw new Error('Refused untrusted runtime-identity Ed25519 public key (pin mismatch; fail-closed)');
  }
  const actualMlSha = await sha256HexWebCrypto(mlPk);
  if (actualMlSha !== trustedMlSha) {
    throw new Error('Refused untrusted runtime-identity ML-DSA-87 public key (pin mismatch; fail-closed)');
  }

  const unsigned = {};
  for (const [k, v] of Object.entries(doc)) {
    if (k === 'qecp_signature' || k === '@context' || k === '@id' || k === '@type') continue;
    unsigned[k] = v;
  }
  const payload = canonicalJsonBytes(unsigned);
  const encoder = new TextEncoder();
  const ctx = encoder.encode(QECP_CTX_RUNTIME_IDENTITY);
  const ctxDigest = await sha256BytesWebCrypto(
    concatBytes(encoder.encode('QECP-DOMAIN-V1\0'), new Uint8Array([ctx.byteLength]), ctx),
  );
  const lenLe = new Uint8Array(8);
  new DataView(lenLe.buffer).setBigUint64(0, BigInt(payload.byteLength), true);
  const payloadDigest = await sha256BytesWebCrypto(
    concatBytes(encoder.encode('QECP-PAYLOAD-SHA256-V1\0'), ctxDigest, lenLe, payload),
  );
  const edPreimage = concatBytes(
    encoder.encode('QECP-ED25519-V1\0'),
    new Uint8Array([ctx.byteLength]),
    ctx,
    ctxDigest,
    payloadDigest,
  );

  const subtle = getSubtleCrypto();
  const cryptoKey = await subtle.importKey('raw', edPk, 'Ed25519', false, ['verify']);
  const valid = await subtle.verify('Ed25519', cryptoKey, edSig, edPreimage);
  if (!valid) {
    throw new Error('Runtime identity Ed25519 QECP signature verification failed (tampered manifest; fail-closed)');
  }
  return true;
}

/**
 * Parse `runtime-identity.q42.yaml` into a normalized multi-chunk manifest structure
 * (preserving the full parsed document so `verifyRuntimeIdentitySignature` can authenticate it).
 */
export function parseRuntimeIdentityYaml(yamlText) {
  const doc = parseYaml12Document(yamlText);
  if (!doc || typeof doc !== 'object' || doc.schema !== 'webizen.native-runtime-identity/v1') {
    throw new Error(`Unsupported runtime-identity schema: ${doc ? doc.schema : '<missing>'}`);
  }
  const qecpSignature = doc.qecp_signature;
  if (!qecpSignature || !qecpSignature.signature_alg || !qecpSignature.signature_hex || !qecpSignature.public_key_hex) {
    throw new Error('Runtime identity missing required QECP signature envelope (fail-closed)');
  }
  const wasm = doc.wasm || {};
  const rawChunks = doc.wasm_chunks || {};
  const coreBytes = Number(wasm.bytes || (rawChunks.core && rawChunks.core.raw_bytes) || 0);
  const coreSha = assertValidSha256Hex(
    wasm.sha256 || (rawChunks.core && rawChunks.core.sha256),
    'wasm.core',
  );

  const normalizedChunks = {};
  for (const [name, entry] of Object.entries(rawChunks)) {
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
      js_sha256: assertValidSha256Hex(entry.js_sha256, `wasm_chunks.${name}.js_sha256`),
      load_mode: String(entry.load_mode || (name === 'core' ? 'eager-boot' : 'lazy-on-demand')),
    };
  }
  for (const required of ['core', 'gis', 'worker']) {
    if (!normalizedChunks[required]) {
      throw new Error(`Signed wasm_chunks manifest missing required chunk '${required}'`);
    }
  }

  return {
    schema: doc.schema,
    wasm: {
      url: String(wasm.url || '/pkg/native-world/webizen_world_bg.wasm'),
      bytes: coreBytes,
      sha256: coreSha,
    },
    wasm_chunks: normalizedChunks,
    qecp_signature: qecpSignature,
    raw_doc: doc,
  };
}

function recordTelemetryFromManifest(manifest) {
  telemetryState.boot_core_bytes = manifest.wasm.bytes;
  telemetryState.qecp_ed25519_verified = true;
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

export async function loadRuntimeChunkManifest(identityUrl = IDENTITY_PATH, pins = {}) {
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
      await verifyRuntimeIdentitySignature(parsed.raw_doc, pins);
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

function rewriteVerifiedRelativeImports(jsBuf, jsUrl) {
  const baseHref = typeof globalThis !== 'undefined' && globalThis.location && globalThis.location.href
    ? new URL(jsUrl, globalThis.location.href).href
    : null;
  if (!baseHref) {
    return jsBuf;
  }
  const text = new TextDecoder('utf-8', { fatal: true }).decode(jsBuf);
  if (!text.includes('./') && !text.includes('../')) {
    return jsBuf;
  }
  return text.replace(
    /(\b(?:from|import)\s*)(["'])(\.\.?\/[^"']+)\2/g,
    (_m, prefix, quote, relSpec) => `${prefix}${quote}${new URL(relSpec, baseHref).href}${quote}`,
  );
}

/**
 * Single-fetch, zero-TOCTOU verification & instantiation for any chunk (`core`, `gis`, `worker`):
 * (a) fetch `.wasm` once, assert exact `raw_bytes` + WebCrypto SHA-256 === `entry.sha256`;
 * (b) fetch `.js` glue once, assert WebCrypto SHA-256 === `entry.js_sha256` (no bypass);
 * (c) import verified `.js` buffer via ephemeral `Blob` URL (revoked immediately in `finally`);
 * (d) pass already-verified `wasmBytes` (`ArrayBuffer`) into `init({ module_or_path: wasmBytes })`.
 */
async function fetchVerifyAndInstantiateChunk(name, options = {}) {
  if (!ALLOWED_CHUNKS.has(name)) {
    throw new Error(`Unsupported WASM chunk '${name}'`);
  }
  if (instantiatedChunks.has(name)) {
    return instantiatedChunks.get(name);
  }
  if (inflightChunks.has(name)) {
    return inflightChunks.get(name);
  }

  const task = (async () => {
    const manifest = options.manifest || (await loadRuntimeChunkManifest(options.identityUrl || IDENTITY_PATH, options.pins));
    if (options.manifest && options.manifest.raw_doc) {
      await verifyRuntimeIdentitySignature(options.manifest.raw_doc, options.pins);
    }
    const entry = manifest.wasm_chunks[name];
    if (!entry) {
      throw new Error(`Chunk '${name}' is absent from signed runtime-identity wasm_chunks manifest`);
    }

    const wasmVer = entry.sha256.slice(0, 12);
    const jsVer = entry.js_sha256.slice(0, 12);
    const wasmUrl = `${resolveSameOriginUrl(entry.wasm_url)}?v=${wasmVer}`;
    const jsUrl = `${resolveSameOriginUrl(entry.js_url)}?v=${jsVer}`;

    const [wasmResp, jsResp] = await Promise.all([
      fetch(wasmUrl, { credentials: 'same-origin' }),
      fetch(jsUrl, { credentials: 'same-origin' }),
    ]);
    if (!wasmResp.ok) {
      throw new Error(`HTTP ${wasmResp.status} downloading WASM chunk '${name}' from ${wasmUrl}`);
    }
    if (!jsResp.ok) {
      throw new Error(`HTTP ${jsResp.status} downloading JS loader for chunk '${name}' from ${jsUrl}`);
    }

    const [wasmBytes, jsBytes] = await Promise.all([wasmResp.arrayBuffer(), jsResp.arrayBuffer()]);
    if (wasmBytes.byteLength !== entry.raw_bytes || wasmBytes.byteLength >= MAX_STATIC_BYTES) {
      throw new Error(
        `WASM chunk '${name}' byte length mismatch (expected ${entry.raw_bytes}, got ${wasmBytes.byteLength}; fail-closed)`,
      );
    }
    const [actualWasmSha, actualJsSha] = await Promise.all([
      sha256HexWebCrypto(wasmBytes),
      sha256HexWebCrypto(jsBytes),
    ]);
    if (actualWasmSha !== entry.sha256) {
      throw new Error(
        `WASM chunk '${name}' SHA-256 digest mismatch (expected ${entry.sha256}, got ${actualWasmSha})`,
      );
    }
    if (actualJsSha !== entry.js_sha256) {
      throw new Error(
        `WASM chunk '${name}' JS loader SHA-256 mismatch (expected ${entry.js_sha256}, got ${actualJsSha})`,
      );
    }

    const blobPayload = rewriteVerifiedRelativeImports(jsBytes, resolveSameOriginUrl(entry.js_url));
    const blobUrl = URL.createObjectURL(new Blob([blobPayload], { type: 'text/javascript' }));
    let jsModule;
    try {
      jsModule = await import(blobUrl);
    } finally {
      URL.revokeObjectURL(blobUrl);
    }
    if (typeof jsModule.default !== 'function') {
      throw new Error(`WASM chunk '${name}' verified JS loader missing default init export`);
    }

    // Record verified digest BEFORE init runs so Rust boot sees zero-TOCTOU pre-verified state
    if (!telemetryState.loaded_chunks.includes(name)) {
      telemetryState.loaded_chunks.push(name);
    }
    telemetryState.verified_digests[name] = actualWasmSha;
    telemetryState.verified_js_digests[name] = actualJsSha;
    if (name === 'core') {
      telemetryState.boot_core_bytes = wasmBytes.byteLength;
    }

    await jsModule.default({ module_or_path: wasmBytes });
    instantiatedChunks.set(name, jsModule);
    return jsModule;
  })().finally(() => {
    inflightChunks.delete(name);
  });

  inflightChunks.set(name, task);
  return task;
}

/**
 * Primary HTML entrypoint boot function: verifies pinned QECP runtime-identity,
 * pre-verifies `webizen_world_bg.wasm` + `webizen_world.js` BEFORE instantiation,
 * and publishes `window.__webizenWasmChunks` telemetry immediately at boot.
 */
export async function bootVerifiedCore(options = {}) {
  return fetchVerifyAndInstantiateChunk('core', options);
}

/**
 * Lazily fetch, verify SHA-256 (WASM + JS, zero TOCTOU) BEFORE instantiation,
 * and cache a lazy chunk (`"gis"` or `"worker"`).
 */
export async function loadWasmChunk(chunkName, options = {}) {
  const name = String(chunkName || '').trim().toLowerCase();
  if (!ALLOWED_LAZY_CHUNKS.has(name)) {
    throw new Error(`Unsupported lazy WASM chunk '${chunkName}' (expected 'gis' or 'worker')`);
  }
  return fetchVerifyAndInstantiateChunk(name, options);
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
    verified_js_digests: { ...telemetryState.verified_js_digests },
    boot_core_bytes: telemetryState.boot_core_bytes,
    chunk_sizes: { ...telemetryState.chunk_sizes },
    qecp_ed25519_verified: telemetryState.qecp_ed25519_verified,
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
  get verified_js_digests() {
    return { ...telemetryState.verified_js_digests };
  },
  get boot_core_bytes() {
    return telemetryState.boot_core_bytes;
  },
  get chunk_sizes() {
    return { ...telemetryState.chunk_sizes };
  },
  get qecp_ed25519_verified() {
    return telemetryState.qecp_ed25519_verified;
  },
  hasChunk: (name) => instantiatedChunks.has(String(name || '').toLowerCase()),
  bootVerifiedCore,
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
