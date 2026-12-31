// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//
// Option B multi-chunk WASM boot & lazy loader with build-synced pinned-key QECP
// Ed25519 authentication, pre-instantiation WebCrypto SHA-256 verification for
// `.wasm`, `.js`, AND all `./snippets/**/*.js` imports, zero-TOCTOU Blob-URL
// instantiation, and `window.__webizenWasmChunks` telemetry.

import * as buildSyncedPins from '../pkg/native-world/wasm-chunk-pins.js';

const IDENTITY_PATH = '/pkg/native-world/runtime-identity.q42.yaml';
const MAX_STATIC_BYTES = 25 * 1024 * 1024;
const ALLOWED_CHUNKS = new Set(['core', 'gis', 'worker']);
const ALLOWED_LAZY_CHUNKS = new Set(['gis', 'worker']);

export const TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX = String(
  buildSyncedPins.TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX || '',
).trim().toLowerCase();
export const TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256 = String(
  buildSyncedPins.TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256 || '',
).trim().toLowerCase();
export const ACTIVE_KEY_CUSTODY_MODE = String(
  buildSyncedPins.KEY_CUSTODY_MODE || 'root-delegated-qecp-cert',
);

const QECP_CTX_RUNTIME_IDENTITY = 'webizen-qecp-v1:runtime-identity';
const QECP_CTX_DELEGATION_CERT = 'webizen-qecp-v1:delegation-cert';
const QECP_DELEGATION_CERT_SCHEMA = 'webizen.qecp-delegation-cert/v1';
const ED25519_PK_LEN = 32;
const ML_DSA_87_PK_LEN = 2592;
const ED25519_SIG_LEN = 64;
const ML_DSA_87_SIG_LEN = 4627;

let manifestPromise = null;
let cachedManifest = null;
let minObservedRevocationEpoch = 1;
const inflightChunks = new Map();
const instantiatedChunks = new Map();

const telemetryState = {
  loaded_chunks: [],
  verified_digests: {},
  verified_js_digests: {},
  verified_snippet_digests: {},
  boot_core_bytes: 0,
  chunk_sizes: {},
  qecp_ed25519_verified: false,
  key_custody_mode: ACTIVE_KEY_CUSTODY_MODE,
  pinned_ed25519_pubkey_hex: TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX,
  pinned_mldsa87_pubkey_sha256: TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256,
  gis_active: false,
  gis_invocations: 0,
  gis_capabilities: null,
  worker_invocations: 0,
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
  return new TextEncoder().encode(JSON.stringify(sortJsonValue(value)));
}

function getSubtleCrypto() {
  const cryptoObj = typeof globalThis !== 'undefined' ? globalThis.crypto : null;
  if (!cryptoObj || !cryptoObj.subtle || typeof cryptoObj.subtle.digest !== 'function') {
    throw new Error('WebCrypto crypto.subtle is unavailable (fail-closed)');
  }
  return cryptoObj.subtle;
}

async function sha256BytesWebCrypto(bytes) {
  return new Uint8Array(await getSubtleCrypto().digest('SHA-256', bytes));
}

async function sha256HexWebCrypto(bytes) {
  return bytesToHex(await sha256BytesWebCrypto(bytes));
}

async function verifyQecpEd25519Preimage(edPk, edSig, ctxLabel, payload, errLabel) {
  const encoder = new TextEncoder();
  const ctx = encoder.encode(ctxLabel);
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
    throw new Error(`${errLabel} (tampered payload; fail-closed)`);
  }
}

/**
 * Cryptographically verify the 2-tier QECP runtime-identity envelope (`qecp_delegation_cert`
 * root-delegated leaf key + manifest `qecp_signature`) against the build-synced root trust
 * anchor in `wasm-chunk-pins.js` BEFORE trusting ANY chunk or snippet hash. Fails closed on
 * unprovisioned/all-zero anchors, unsigned manifests, wrong keys, expired certs, or tamper.
 */
export async function verifyRuntimeIdentitySignature(doc, pins = {}) {
  const trustedEdHex = (pins.ed25519PubkeyHex || TRUSTED_RUNTIME_IDENTITY_ED25519_PUBKEY_HEX).toLowerCase();
  const trustedMlSha = (pins.mldsa87PubkeySha256 || TRUSTED_RUNTIME_IDENTITY_MLDSA87_PUBKEY_SHA256).toLowerCase();

  assertValidSha256Hex(trustedEdHex, 'pinned root Ed25519 trust anchor');
  assertValidSha256Hex(trustedMlSha, 'pinned root ML-DSA-87 trust anchor SHA-256');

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

  const leafEdPk = pkBytes.subarray(0, ED25519_PK_LEN);
  const leafMlPk = pkBytes.subarray(ED25519_PK_LEN);
  const leafEdSig = sigBytes.subarray(0, ED25519_SIG_LEN);
  const leafPkHex = bytesToHex(pkBytes);
  let candidateRevocationEpoch = null;

  const cert = doc.qecp_delegation_cert;
  if (cert && typeof cert === 'object') {
    if (cert.schema !== QECP_DELEGATION_CERT_SCHEMA) {
      throw new Error(`Unsupported qecp_delegation_cert schema '${String(cert.schema)}' (fail-closed)`);
    }
    if (cert.delegated_alg !== 'ed25519+ml-dsa-87') {
      throw new Error(`Refused delegated_alg '${String(cert.delegated_alg)}' (fail-closed)`);
    }
    if (String(cert.delegated_public_key_hex || '').trim().toLowerCase() !== leafPkHex) {
      throw new Error('Delegation cert delegated_public_key_hex does not match manifest signer key (fail-closed)');
    }
    if (typeof cert.cert_id !== 'string' || cert.cert_id.trim().length === 0) {
      throw new Error('Delegation cert missing required non-empty cert_id (fail-closed)');
    }
    const scopes = Array.isArray(cert.allowed_scopes) ? cert.allowed_scopes : [];
    if (!scopes.includes('runtime-identity')) {
      throw new Error('Delegation cert does not grant required exact runtime-identity scope (fail-closed)');
    }
    if (!Number.isFinite(cert.not_before_unix) || !Number.isFinite(cert.expires_at_unix)
      || cert.expires_at_unix <= cert.not_before_unix) {
      throw new Error('Delegation cert has missing or invalid validity window (fail-closed)');
    }
    const nowUnix = Math.floor(Date.now() / 1000);
    if (nowUnix < cert.not_before_unix) {
      throw new Error('Delegation cert is not yet valid (fail-closed)');
    }
    if (nowUnix > cert.expires_at_unix) {
      throw new Error('Delegation cert has expired (fail-closed)');
    }
    if (!Number.isInteger(cert.revocation_epoch) || cert.revocation_epoch < minObservedRevocationEpoch) {
      throw new Error('Delegation cert revocation_epoch is missing or below monotonic floor (fail-closed)');
    }
    const rootSig = cert.root_signature;
    if (!rootSig || typeof rootSig !== 'object' || rootSig.signature_alg !== 'ed25519+ml-dsa-87') {
      throw new Error('Delegation cert missing valid root_signature envelope (fail-closed)');
    }
    if (String(cert.issuer_did || '').trim() !== String(rootSig.signer_identifier || '').trim()) {
      throw new Error('Delegation cert issuer_did does not match root_signature signer_identifier (fail-closed)');
    }
    if (String(cert.subject_did || '').trim() !== String(sig.signer_identifier || '').trim()) {
      throw new Error('Delegation cert subject_did does not match manifest signer_identifier (fail-closed)');
    }
    const rootPkBytes = hexToBytes(rootSig.public_key_hex, 'qecp_delegation_cert.root_signature.public_key_hex');
    const rootSigBytes = hexToBytes(rootSig.signature_hex, 'qecp_delegation_cert.root_signature.signature_hex');
    if (rootPkBytes.byteLength !== ED25519_PK_LEN + ML_DSA_87_PK_LEN
      || rootSigBytes.byteLength !== ED25519_SIG_LEN + ML_DSA_87_SIG_LEN) {
      throw new Error('Invalid delegation cert root key or signature length (fail-closed)');
    }
    const rootEdPk = rootPkBytes.subarray(0, ED25519_PK_LEN);
    const rootMlPk = rootPkBytes.subarray(ED25519_PK_LEN);
    if (bytesToHex(rootEdPk) !== trustedEdHex) {
      throw new Error('Refused untrusted delegation cert root Ed25519 public key (fail-closed)');
    }
    const actualRootMlSha = await sha256HexWebCrypto(rootMlPk);
    if (actualRootMlSha !== trustedMlSha) {
      throw new Error('Refused untrusted delegation cert root ML-DSA-87 public key (fail-closed)');
    }
    const unsignedCert = {};
    for (const [k, v] of Object.entries(cert)) {
      if (k !== 'root_signature') unsignedCert[k] = v;
    }
    await verifyQecpEd25519Preimage(
      rootEdPk,
      rootSigBytes.subarray(0, ED25519_SIG_LEN),
      QECP_CTX_DELEGATION_CERT,
      canonicalJsonBytes(unsignedCert),
      'Delegation cert root Ed25519 signature verification failed',
    );
    candidateRevocationEpoch = cert.revocation_epoch;
  } else {
    if (bytesToHex(leafEdPk) !== trustedEdHex) {
      throw new Error('Refused untrusted runtime-identity Ed25519 public key (missing qecp_delegation_cert; fail-closed)');
    }
    const actualMlSha = await sha256HexWebCrypto(leafMlPk);
    if (actualMlSha !== trustedMlSha) {
      throw new Error('Refused untrusted runtime-identity ML-DSA-87 public key (missing qecp_delegation_cert; fail-closed)');
    }
  }

  const unsigned = {};
  for (const [k, v] of Object.entries(doc)) {
    if (k === 'qecp_signature' || k === 'qecp_delegation_cert' || k === '@context' || k === '@id' || k === '@type') continue;
    unsigned[k] = v;
  }
  await verifyQecpEd25519Preimage(
    leafEdPk,
    leafEdSig,
    QECP_CTX_RUNTIME_IDENTITY,
    canonicalJsonBytes(unsigned),
    'Runtime identity Ed25519 QECP signature verification failed',
  );
  if (candidateRevocationEpoch !== null) {
    minObservedRevocationEpoch = Math.max(minObservedRevocationEpoch, candidateRevocationEpoch);
  }
  return true;
}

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
    const snippets = {};
    if (entry.snippets && typeof entry.snippets === 'object') {
      for (const [relPath, meta] of Object.entries(entry.snippets)) {
        if (!relPath.startsWith('./snippets/') || relPath.includes('..') || !relPath.endsWith('.js')) {
          throw new Error(`Chunk '${name}' has invalid snippet path '${relPath}'`);
        }
        const sBytes = Number(meta && meta.raw_bytes);
        if (!Number.isFinite(sBytes) || sBytes <= 0 || sBytes >= MAX_STATIC_BYTES) {
          throw new Error(`Chunk '${name}' snippet '${relPath}' byte size ${sBytes} violates cap`);
        }
        snippets[relPath] = {
          raw_bytes: sBytes,
          sha256: assertValidSha256Hex(meta && meta.sha256, `wasm_chunks.${name}.snippets.${relPath}`),
        };
      }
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
      snippets,
    };
  }
  for (const required of ['core', 'gis', 'worker']) {
    if (!normalizedChunks[required]) {
      throw new Error(`Signed wasm_chunks manifest missing required chunk '${required}'`);
    }
  }

  return {
    schema: doc.schema,
    key_custody_mode: String(doc.key_custody_mode || ACTIVE_KEY_CUSTODY_MODE),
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
  telemetryState.key_custody_mode = manifest.key_custody_mode || ACTIVE_KEY_CUSTODY_MODE;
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

const RELATIVE_IMPORT_RE = /(\b(?:from|import)\s*)(["'])(\.\.?\/[^"']+)\2/g;

/**
 * Fetch, verify `raw_bytes` + WebCrypto `SHA-256` against the QECP-signed
 * `entry.snippets` table, create ephemeral verified `Blob` URLs for every
 * `./snippets/...` import inside `jsBuf`, and rewrite specifiers so ZERO
 * unhashed snippet JS is ever fetched or executed.
 */
export async function rewriteVerifiedRelativeImports(jsBuf, entry) {
  const text = new TextDecoder('utf-8', { fatal: true }).decode(jsBuf);
  const uniqueSpecs = new Set();
  for (const match of text.matchAll(RELATIVE_IMPORT_RE)) {
    uniqueSpecs.add(match[3]);
  }
  if (uniqueSpecs.size === 0) {
    return { payload: jsBuf, blobUrls: [] };
  }

  const pkgDir = entry.js_url.slice(0, entry.js_url.lastIndexOf('/') + 1);
  const specToBlobUrl = new Map();
  const blobUrls = [];

  try {
    for (const relSpec of uniqueSpecs) {
      if (!relSpec.startsWith('./snippets/') || relSpec.includes('..') || !relSpec.endsWith('.js')) {
        throw new Error(`Refused unexpected relative JS import '${relSpec}' in chunk '${entry.name}' (fail-closed)`);
      }
      const snipMeta = entry.snippets && entry.snippets[relSpec];
      if (!snipMeta) {
        throw new Error(
          `Relative snippet '${relSpec}' in chunk '${entry.name}' missing from signed wasm_chunks.${entry.name}.snippets (fail-closed)`,
        );
      }
      const snipPath = `${pkgDir}${relSpec.slice(2)}`;
      const snipUrl = `${resolveSameOriginUrl(snipPath)}?v=${snipMeta.sha256.slice(0, 12)}`;
      const snipResp = await fetch(snipUrl, { credentials: 'same-origin' });
      if (!snipResp.ok) {
        throw new Error(`HTTP ${snipResp.status} downloading snippet '${relSpec}' from ${snipUrl}`);
      }
      const snipBytes = await snipResp.arrayBuffer();
      if (snipBytes.byteLength !== snipMeta.raw_bytes || snipBytes.byteLength >= MAX_STATIC_BYTES) {
        throw new Error(
          `Snippet '${relSpec}' byte length mismatch (expected ${snipMeta.raw_bytes}, got ${snipBytes.byteLength}; fail-closed)`,
        );
      }
      const actualSnipSha = await sha256HexWebCrypto(snipBytes);
      if (actualSnipSha !== snipMeta.sha256) {
        throw new Error(
          `Snippet '${relSpec}' SHA-256 mismatch (expected ${snipMeta.sha256}, got ${actualSnipSha}; fail-closed)`,
        );
      }
      const snipBlobUrl = URL.createObjectURL(new Blob([snipBytes], { type: 'text/javascript' }));
      blobUrls.push(snipBlobUrl);
      specToBlobUrl.set(relSpec, snipBlobUrl);
      telemetryState.verified_snippet_digests[relSpec] = actualSnipSha;
    }
  } catch (err) {
    for (const u of blobUrls) URL.revokeObjectURL(u);
    throw err;
  }

  const rewritten = text.replace(RELATIVE_IMPORT_RE, (full, prefix, quote, relSpec) => {
    const mapped = specToBlobUrl.get(relSpec);
    return mapped ? `${prefix}${quote}${mapped}${quote}` : full;
  });
  return { payload: rewritten, blobUrls };
}

/**
 * Single-fetch, zero-TOCTOU verification & instantiation for any chunk (`core`, `gis`, `worker`):
 * (a) fetch `.wasm` once, assert exact `raw_bytes` + WebCrypto SHA-256 === `entry.sha256`;
 * (b) fetch `.js` glue once, assert WebCrypto SHA-256 === `entry.js_sha256` (no bypass);
 * (c) verify all `./snippets/...` imports against `entry.snippets`, bind via ephemeral `Blob` URLs;
 * (d) import verified `.js` buffer via ephemeral `Blob` URL (revoking all Blob URLs in `finally`);
 * (e) pass already-verified `wasmBytes` (`ArrayBuffer`) into `init({ module_or_path: wasmBytes })`.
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

    const { payload: blobPayload, blobUrls: snippetBlobUrls } =
      await rewriteVerifiedRelativeImports(jsBytes, entry);
    const mainBlobUrl = URL.createObjectURL(new Blob([blobPayload], { type: 'text/javascript' }));
    let jsModule;
    try {
      jsModule = await import(mainBlobUrl);
    } finally {
      URL.revokeObjectURL(mainBlobUrl);
      for (const u of snippetBlobUrls) URL.revokeObjectURL(u);
    }
    if (typeof jsModule.default !== 'function') {
      throw new Error(`WASM chunk '${name}' verified JS loader missing default init export`);
    }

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

export async function bootVerifiedCore(options = {}) {
  return fetchVerifyAndInstantiateChunk('core', options);
}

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
  const result = mod[fnName](...args);
  telemetryState.gis_active = true;
  telemetryState.gis_invocations += 1;
  if (fnName === 'chunk_capabilities' && result && typeof result === 'object') {
    telemetryState.gis_capabilities = result;
  }
  return result;
}

export async function probeGisChunkCapabilities(options = {}) {
  const mod = await loadWasmChunk('gis', options);
  if (typeof mod.chunk_capabilities !== 'function') {
    throw new Error("GIS WASM chunk does not export function 'chunk_capabilities'");
  }
  const capabilities = mod.chunk_capabilities();
  telemetryState.gis_active = true;
  telemetryState.gis_invocations += 1;
  telemetryState.gis_capabilities = capabilities;
  return { active: true, capabilities };
}

export async function invokeWorkerChunk(fnName, ...args) {
  const mod = await loadWasmChunk('worker');
  if (typeof mod[fnName] !== 'function') {
    throw new Error(`Worker WASM chunk does not export function '${fnName}'`);
  }
  telemetryState.worker_invocations += 1;
  return mod[fnName](...args);
}

export function getWasmChunkTelemetry() {
  return {
    loaded_chunks: [...telemetryState.loaded_chunks],
    verified_digests: { ...telemetryState.verified_digests },
    verified_js_digests: { ...telemetryState.verified_js_digests },
    verified_snippet_digests: { ...telemetryState.verified_snippet_digests },
    boot_core_bytes: telemetryState.boot_core_bytes,
    chunk_sizes: { ...telemetryState.chunk_sizes },
    qecp_ed25519_verified: telemetryState.qecp_ed25519_verified,
    key_custody_mode: telemetryState.key_custody_mode,
    gis_active: telemetryState.gis_active,
    gis_invocations: telemetryState.gis_invocations,
    gis_capabilities: telemetryState.gis_capabilities,
    worker_invocations: telemetryState.worker_invocations,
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
  get verified_snippet_digests() {
    return { ...telemetryState.verified_snippet_digests };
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
  get key_custody_mode() {
    return telemetryState.key_custody_mode;
  },
  get gis_active() {
    return telemetryState.gis_active;
  },
  get gis_invocations() {
    return telemetryState.gis_invocations;
  },
  get gis_capabilities() {
    return telemetryState.gis_capabilities;
  },
  get worker_invocations() {
    return telemetryState.worker_invocations;
  },
  hasChunk: (name) => instantiatedChunks.has(String(name || '').toLowerCase()),
  bootVerifiedCore,
  loadManifest: loadRuntimeChunkManifest,
  loadChunk: loadWasmChunk,
  invokeGis: invokeGisChunk,
  probeGisChunk: probeGisChunkCapabilities,
  invokeWorker: invokeWorkerChunk,
  getTelemetry: getWasmChunkTelemetry,
  registerVerifiedChunk,
};

if (typeof globalThis !== 'undefined') {
  globalThis.__webizenWasmChunks = globalApi;
}

export default globalApi;
