/*
 * Webizen Browser `:4242` Native-First Discovery & WASM/WebGL2 Fallback Adapter
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Probes local `http://127.0.0.1:4242` (`/health`, `/qdnf/status`) and pairs via
 * `POST /qdnf/pair-session`. When paired, marks `native-connected`
 * (`wasmFallbackActive = false`), surfaces the Anvil GPU backend + QDNF + 5 meters,
 * and routes `.q42` queries / Vibe evaluations / scene handoffs to `:4242`.
 * Falls back to `standalone-wasm-fallback` (WebGPU / WebGL2) only when `:4242`
 * is unreachable or unpaired.
 */

export const DEFAULT_BASE_URL = 'http://127.0.0.1:4242';
export const DEFAULT_TIMEOUT_MS = 1200;
export const DEFAULT_RETRIES = 2;

export const EXECUTION_MODES = Object.freeze({
  NATIVE_CONNECTED: 'native-connected',
  STANDALONE_WASM_FALLBACK: 'standalone-wasm-fallback',
});

const NATIVE_BACKENDS = new Set(['vulkan', 'cuda', 'metal', 'dx12', 'npu']);
const ONLINE_STATUSES = new Set(['active', 'ok', 'healthy']);

function clampInt(value, fallback, min, max) {
  const n = Number(value);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(min, Math.min(max, Math.round(n)));
}

export function validateLoopbackBaseUrl(rawUrl = DEFAULT_BASE_URL) {
  const trimmed = String(rawUrl || '').trim().replace(/\/+$/, '');
  if (!trimmed.startsWith('http://')) {
    throw new Error('Loopback bridge requires http://127.0.0.1:<port> or http://localhost:<port>');
  }
  const rest = trimmed.slice('http://'.length);
  if (/[/?#@]/.test(rest)) {
    throw new Error('Loopback base URL must not include path, query, fragment, or credentials');
  }
  const colonIdx = rest.lastIndexOf(':');
  if (colonIdx <= 0) {
    throw new Error('Loopback base URL must include an explicit TCP port');
  }
  const host = rest.slice(0, colonIdx).toLowerCase();
  const port = Number(rest.slice(colonIdx + 1));
  if (host !== '127.0.0.1' && host !== 'localhost') {
    throw new Error('Refusing non-loopback native bridge host');
  }
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error('Invalid loopback bridge TCP port');
  }
  return `http://${host}:${port}`;
}

export function normalizeAnvilBackend(token) {
  if (typeof token !== 'string') return null;
  const normalized = token.trim().toLowerCase();
  if (normalized === 'vk') return 'vulkan';
  if (normalized === 'mtl') return 'metal';
  if (normalized === 'd3d12' || normalized === 'directx12') return 'dx12';
  if (normalized === 'cuda-tc' || normalized === 'cuda_lane' || normalized === 'cuda-accelerated') {
    return 'cuda';
  }
  return NATIVE_BACKENDS.has(normalized) ? normalized : null;
}

function normalizeMeterSlot(slot) {
  if (!slot || typeof slot !== 'object') {
    return { milli_units: null, quality: 'unknown' };
  }
  const rawQuality = typeof slot.quality === 'string' ? slot.quality.trim().toLowerCase() : 'unknown';
  const quality =
    rawQuality === 'measured' || rawQuality === 'estimated' ? rawQuality : 'unknown';
  if (quality === 'unknown') {
    return { milli_units: null, quality: 'unknown' };
  }
  const val = Number(slot.milli_units);
  return {
    milli_units: Number.isFinite(val) && val >= 0 ? Math.trunc(val) : null,
    quality,
  };
}

export function normalizeFiveMeters(raw) {
  const src = raw && typeof raw === 'object' ? raw : {};
  return {
    energy_joules: normalizeMeterSlot(src.energy_joules ?? src.energyJoules),
    time_seconds: normalizeMeterSlot(src.time_seconds ?? src.timeSeconds),
    typed_compute: normalizeMeterSlot(src.typed_compute ?? src.typedCompute),
    byte_time: normalizeMeterSlot(src.byte_time ?? src.byteTime),
    net_bytes: normalizeMeterSlot(src.net_bytes ?? src.netBytes),
  };
}

async function fetchJsonWithTimeout(fetchImpl, url, options, timeoutMs) {
  const controller = typeof AbortController !== 'undefined' ? new AbortController() : null;
  let timer = null;
  try {
    const reqInit = {
      method: options.method || 'GET',
      headers: options.headers || {},
      credentials: 'omit',
    };
    if (options.body !== undefined) {
      reqInit.body = options.body;
    }
    if (controller) {
      reqInit.signal = controller.signal;
      timer = setTimeout(() => controller.abort(new Error('Request timed out')), timeoutMs);
    }
    const response = await fetchImpl(url, reqInit);
    const text = await response.text();
    let json = null;
    if (text && text.trim().length > 0) {
      try {
        json = JSON.parse(text);
      } catch (err) {
        throw new Error(`Invalid JSON from ${url}: ${err.message}`);
      }
    }
    return { ok: response.ok, status: response.status, json };
  } finally {
    if (timer !== null) clearTimeout(timer);
  }
}

async function fetchJsonWithRetry(fetchImpl, url, options, timeoutMs, retries) {
  let lastError = null;
  for (let attempt = 0; attempt <= retries; attempt += 1) {
    try {
      const res = await fetchJsonWithTimeout(fetchImpl, url, options, timeoutMs);
      if (res.status >= 500 && attempt < retries) {
        lastError = new Error(`HTTP ${res.status} from ${url}`);
        continue;
      }
      return res;
    } catch (err) {
      lastError = err;
    }
  }
  throw lastError || new Error(`Request failed: ${url}`);
}

function makeNonce() {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `webizen-${Date.now()}-${Math.floor(Math.random() * 1e9)}`;
}

async function defaultFallbackGraphicsProbe(timeoutMs) {
  const g = typeof globalThis !== 'undefined' ? globalThis : {};
  if (typeof g.__webizenProbeWebGpuBounded === 'function') {
    try {
      const res = await g.__webizenProbeWebGpuBounded(timeoutMs);
      return { backend: 'webgpu', probeMs: res?.probeMs ?? null, reason: null };
    } catch (err) {
      const hasWebGl2 = probeCanvasWebGl2();
      return {
        backend: hasWebGl2 ? 'webgl2' : 'fallback',
        probeMs: err?.probeMs ?? null,
        reason: err?.code || err?.message || 'webgpu-probe-failed',
      };
    }
  }
  const nav = g.navigator;
  if (nav && nav.gpu && typeof nav.gpu.requestAdapter === 'function') {
    try {
      const adapter = await Promise.race([
        nav.gpu.requestAdapter(),
        new Promise((_, reject) => setTimeout(() => reject(new Error('webgpu-probe-timeout')), timeoutMs)),
      ]);
      if (adapter) {
        return { backend: 'webgpu', probeMs: null, reason: null };
      }
    } catch (err) {
      return {
        backend: probeCanvasWebGl2() ? 'webgl2' : 'fallback',
        probeMs: null,
        reason: err?.message || 'webgpu-probe-failed',
      };
    }
  }
  return {
    backend: probeCanvasWebGl2() ? 'webgl2' : 'fallback',
    probeMs: null,
    reason: 'navigator-gpu-unavailable',
  };
}

function probeCanvasWebGl2() {
  if (typeof document === 'undefined' || typeof document.createElement !== 'function') {
    return false;
  }
  try {
    const canvas = document.createElement('canvas');
    return Boolean(canvas && canvas.getContext && canvas.getContext('webgl2'));
  } catch {
    return false;
  }
}

function publishStateToGlobals(state) {
  if (typeof globalThis === 'undefined') return;
  globalThis.__webizenNative4242 = state;
  if (typeof globalThis.__webizenRecordBootPhase === 'function') {
    globalThis.__webizenRecordBootPhase(
      state.executionMode,
      state.wasmFallbackActive
        ? `${state.fallbackBackend || 'fallback'}:${state.fallbackReason || 'unpaired'}`
        : `${state.activeBackend || 'vulkan'}`
    );
  }
  if (state.wasmFallbackActive && typeof globalThis.__webizenSetBootBackend === 'function') {
    globalThis.__webizenSetBootBackend(
      state.fallbackBackend || 'fallback',
      state.fallbackReason || 'local-4242-unreachable',
      state.fallbackProbeMs ?? null
    );
  }
  if (typeof globalThis.dispatchEvent === 'function' && typeof CustomEvent === 'function') {
    globalThis.dispatchEvent(new CustomEvent('webizen:native-4242-state', { detail: state }));
  }
}

export function createNative4242Bridge(config = {}) {
  const baseUrl = validateLoopbackBaseUrl(config.baseUrl || DEFAULT_BASE_URL);
  const timeoutMs = clampInt(config.timeoutMs, DEFAULT_TIMEOUT_MS, 200, 5000);
  const retries = clampInt(config.retries, DEFAULT_RETRIES, 0, 4);
  const fetchImpl = config.fetch || (typeof fetch === 'function' ? fetch.bind(globalThis) : null);
  const origin = config.origin || (typeof globalThis.location?.origin === 'string' ? globalThis.location.origin : 'https://webizen.au');
  const clientId = config.clientId || 'webizen-world-browser';

  let state = {
    baseUrl,
    executionMode: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
    wasmFallbackActive: true,
    paired: false,
    sessionToken: null,
    activeBackend: null,
    computeLane: null,
    fallbackBackend: null,
    fallbackProbeMs: null,
    fallbackReason: 'not-yet-probed',
    qdnf: {
      active: false,
      metersActive: false,
      permissiveCommonsSentinelActive: false,
      permissiveLane: null,
      peerCount: 0,
    },
    meters: normalizeFiveMeters(null),
    health: null,
    qdnfStatus: null,
    disclosure: {
      mode: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
      wasmFallbackActive: true,
      message: 'Local :4242 bridge has not been probed yet.',
    },
  };

  async function enterFallback(reason, options = {}) {
    const probeFn = options.probeFallbackGraphics || config.probeFallbackGraphics || defaultFallbackGraphicsProbe;
    const gfx = await probeFn(clampInt(options.webgpuTimeoutMs, 3500, 500, 10000));
    state = {
      ...state,
      executionMode: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
      wasmFallbackActive: true,
      paired: false,
      sessionToken: null,
      activeBackend: null,
      computeLane: null,
      fallbackBackend: gfx.backend,
      fallbackProbeMs: gfx.probeMs ?? null,
      fallbackReason: reason,
      disclosure: {
        mode: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
        wasmFallbackActive: true,
        backend: gfx.backend,
        reason,
        message: `Running standalone WASM (${gfx.backend}) fallback because local :4242 is ${reason}.`,
      },
    };
    publishStateToGlobals(state);
    const bootFn = options.wasmFallbackBoot || config.wasmFallbackBoot;
    if (typeof bootFn === 'function') {
      await bootFn(state);
    }
    return state;
  }

  async function connect(options = {}) {
    if (!fetchImpl) {
      return enterFallback('fetch-unavailable', options);
    }

    let healthRes;
    try {
      healthRes = await fetchJsonWithRetry(
        fetchImpl,
        `${baseUrl}/health`,
        { method: 'GET', headers: { Accept: 'application/json' } },
        timeoutMs,
        retries
      );
    } catch (err) {
      return enterFallback(`4242-unreachable:${err.message}`, options);
    }

    const healthJson = healthRes.json || {};
    const statusText = String(healthJson.status || '').trim().toLowerCase();
    if (!healthRes.ok || !ONLINE_STATUSES.has(statusText)) {
      return enterFallback(`4242-unhealthy:http-${healthRes.status}`, options);
    }

    let qdnfJson = null;
    try {
      const qdnfRes = await fetchJsonWithRetry(
        fetchImpl,
        `${baseUrl}/qdnf/status`,
        { method: 'GET', headers: { Accept: 'application/json' } },
        timeoutMs,
        retries
      );
      if (qdnfRes.ok && qdnfRes.json) {
        qdnfJson = qdnfRes.json;
      }
    } catch {
      qdnfJson = null;
    }

    const pairBody = JSON.stringify({
      origin,
      client_id: clientId,
      requested_capabilities: ['qdnf', 'q42-query', 'vibe-eval', 'scene-handoff', 'meters'],
      nonce: makeNonce(),
    });

    let pairRes;
    try {
      pairRes = await fetchJsonWithRetry(
        fetchImpl,
        `${baseUrl}/qdnf/pair-session`,
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
          body: pairBody,
        },
        timeoutMs,
        retries
      );
    } catch (err) {
      state.health = healthJson;
      state.qdnfStatus = qdnfJson;
      return enterFallback(`4242-pair-error:${err.message}`, options);
    }

    const pairJson = pairRes.json || {};
    if (!pairRes.ok || pairJson.paired !== true) {
      state.health = healthJson;
      state.qdnfStatus = qdnfJson;
      const reason = pairJson.reason || `4242-unpaired:http-${pairRes.status}`;
      return enterFallback(reason, options);
    }

    const activeBackend =
      normalizeAnvilBackend(pairJson.active_backend || qdnfJson?.active_backend || healthJson.anvil_backend) ||
      'vulkan';
    const computeLane = normalizeAnvilBackend(
      pairJson.compute_lane || qdnfJson?.compute_lane || healthJson.compute_lane
    );
    const meters = normalizeFiveMeters(pairJson.meters || qdnfJson?.meters);
    const qdnfActive = Boolean(pairJson.qdnf_active ?? qdnfJson?.qdnf_active ?? healthJson.qdnf_active);
    const metersActive = Boolean(pairJson.meters_active ?? qdnfJson?.meters_active ?? healthJson.meters_active);

    state = {
      baseUrl,
      executionMode: EXECUTION_MODES.NATIVE_CONNECTED,
      wasmFallbackActive: false,
      paired: true,
      sessionToken: pairJson.session_token || pairJson.token || null,
      activeBackend,
      computeLane,
      fallbackBackend: null,
      fallbackProbeMs: null,
      fallbackReason: null,
      qdnf: {
        active: qdnfActive,
        metersActive,
        permissiveCommonsSentinelActive: Boolean(
          qdnfJson?.permissive_commons_sentinel_active ?? healthJson.permissive_commons_sentinel_active
        ),
        permissiveLane: pairJson.permissive_lane || qdnfJson?.permissive_lane || null,
        peerCount: Number(qdnfJson?.peer_count ?? 0) || 0,
      },
      meters,
      health: healthJson,
      qdnfStatus: qdnfJson,
      disclosure: {
        mode: EXECUTION_MODES.NATIVE_CONNECTED,
        wasmFallbackActive: false,
        backend: activeBackend,
        computeLane,
        message: `Connected to native :4242 daemon (${activeBackend}${computeLane ? `+${computeLane}` : ''}); WASM fallback disabled.`,
      },
    };
    publishStateToGlobals(state);
    return state;
  }

  function authHeaders() {
    const headers = { 'Content-Type': 'application/json', Accept: 'application/json' };
    if (state.sessionToken) {
      headers['X-Qualia-Token'] = state.sessionToken;
    }
    return headers;
  }

  async function postNative(path, payload) {
    if (!fetchImpl) throw new Error('Fetch API unavailable');
    const res = await fetchJsonWithTimeout(
      fetchImpl,
      `${baseUrl}${path}`,
      { method: 'POST', headers: authHeaders(), body: JSON.stringify(payload) },
      timeoutMs * 4
    );
    if (!res.ok) {
      throw new Error(`:4242 ${path} failed with HTTP ${res.status}`);
    }
    return res.json;
  }

  return {
    getState: () => state,
    connect,
    async queryQ42(query, opts = {}) {
      if (state.executionMode === EXECUTION_MODES.NATIVE_CONNECTED && state.paired) {
        return {
          routedTo: 'port-4242',
          executionMode: state.executionMode,
          result: await postNative('/query', { query, format: opts.format }),
        };
      }
      if (typeof opts.wasmQuery === 'function') {
        return {
          routedTo: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
          executionMode: state.executionMode,
          result: await opts.wasmQuery(query),
        };
      }
      throw new Error('Cannot query .q42: local :4242 is unpaired and no WASM query fallback was provided');
    },
    async evalVibe(source, fnName = null, args = [], opts = {}) {
      if (state.executionMode === EXECUTION_MODES.NATIVE_CONNECTED && state.paired) {
        return {
          routedTo: 'port-4242',
          executionMode: state.executionMode,
          result: await postNative('/eval', { source, function: fnName, args }),
        };
      }
      if (typeof opts.wasmEval === 'function') {
        return {
          routedTo: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
          executionMode: state.executionMode,
          result: await opts.wasmEval(source, fnName, args),
        };
      }
      throw new Error('Cannot evaluate Vibe: local :4242 is unpaired and no WASM eval fallback was provided');
    },
    async handoffScene(scenePayload, opts = {}) {
      if (state.executionMode === EXECUTION_MODES.NATIVE_CONNECTED && state.paired) {
        const path = opts.handoffPath || '/api/v1/webizen/rpc';
        const body =
          path === '/api/v1/webizen/rpc'
            ? {
                method: 'sceneHandoff',
                scopes: ['qp:Scene'],
                payload: typeof scenePayload === 'string' ? scenePayload : JSON.stringify(scenePayload),
              }
            : scenePayload;
        return {
          routedTo: 'port-4242',
          executionMode: state.executionMode,
          result: await postNative(path, body),
        };
      }
      if (typeof opts.wasmScene === 'function') {
        return {
          routedTo: EXECUTION_MODES.STANDALONE_WASM_FALLBACK,
          executionMode: state.executionMode,
          result: await opts.wasmScene(scenePayload),
        };
      }
      throw new Error('Cannot handoff scene: local :4242 is unpaired and no WASM scene fallback was provided');
    },
  };
}

export async function discoverAndConnect(config = {}, options = {}) {
  const bridge = createNative4242Bridge(config);
  const state = await bridge.connect(options);
  return { bridge, state };
}

if (typeof globalThis !== 'undefined') {
  globalThis.__webizenNative4242Bridge = {
    DEFAULT_BASE_URL,
    EXECUTION_MODES,
    createNative4242Bridge,
    discoverAndConnect,
    normalizeAnvilBackend,
    normalizeFiveMeters,
    validateLoopbackBaseUrl,
  };
}
