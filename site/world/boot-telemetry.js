/*
 * Webizen World Host — Boot Phase Telemetry & Bounded WebGPU Probe Watchdog (OW-01)
 * Copyright (c) 2026 Timothy Charles Holborn
 * License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
 *
 * Contract: schemas/open-world/bridge-events.md (`window.__webizenBootPhases`)
 * Zero-dependency browser helper safe to load before WASM initialisation.
 */
(function () {
  'use strict';

  const globalObj = typeof window !== 'undefined' ? window : globalThis;
  const DEFAULT_WEBGPU_TIMEOUT_MS = 3500;
  const MIN_WEBGPU_TIMEOUT_MS = 500;
  const MAX_WEBGPU_TIMEOUT_MS = 10000;
  const MAX_PHASES = 128;

  function nowMs() {
    if (
      typeof performance !== 'undefined' &&
      performance &&
      typeof performance.now === 'function'
    ) {
      const value = performance.now();
      if (Number.isFinite(value)) return value;
    }
    return Date.now();
  }

  function roundMs(value) {
    if (!Number.isFinite(value) || value < 0) return 0;
    return Math.round(value * 100) / 100;
  }

  function clampTimeoutMs(ms) {
    const parsed = Number(ms);
    if (!Number.isFinite(parsed)) return DEFAULT_WEBGPU_TIMEOUT_MS;
    const rounded = Math.round(parsed);
    if (rounded < MIN_WEBGPU_TIMEOUT_MS) return MIN_WEBGPU_TIMEOUT_MS;
    if (rounded > MAX_WEBGPU_TIMEOUT_MS) return MAX_WEBGPU_TIMEOUT_MS;
    return rounded;
  }

  function normalizeBackend(backend, fallback) {
    if (typeof backend === 'string') {
      const lower = backend.trim().toLowerCase();
      if (lower === 'webgpu') return 'webgpu';
      if (lower === 'webgl2') return 'webgl2';
      if (lower === 'fallback') return 'fallback';
    }
    return fallback || 'fallback';
  }

  function ensureBootPhases() {
    const existing = globalObj.__webizenBootPhases;
    if (existing && typeof existing === 'object') {
      if (!Number.isFinite(existing.startedMs)) {
        existing.startedMs = roundMs(nowMs());
      }
      existing.selectedBackend = normalizeBackend(existing.selectedBackend, 'fallback');
      if (existing.webgpuProbeMs !== null && !Number.isFinite(existing.webgpuProbeMs)) {
        existing.webgpuProbeMs = null;
      }
      if (
        existing.webgpuFallbackReason !== null &&
        typeof existing.webgpuFallbackReason !== 'string'
      ) {
        existing.webgpuFallbackReason = null;
      }
      if (existing.firstFrameMs !== null && !Number.isFinite(existing.firstFrameMs)) {
        existing.firstFrameMs = null;
      }
      if (!Array.isArray(existing.phases)) {
        existing.phases = [];
      }
      return existing;
    }

    const state = {
      startedMs: roundMs(nowMs()),
      selectedBackend: 'fallback',
      webgpuProbeMs: null,
      webgpuFallbackReason: null,
      firstFrameMs: null,
      phases: [],
    };
    globalObj.__webizenBootPhases = state;
    return state;
  }

  function recordBootPhase(name, note) {
    const state = ensureBootPhases();
    const elapsed = roundMs(nowMs() - state.startedMs);
    const phaseName =
      typeof name === 'string' && name.trim().length > 0 ? name.trim() : 'unnamed';
    const entry = { name: phaseName, ms: elapsed };
    if (note !== undefined && note !== null) {
      const trimmed = String(note).trim();
      if (trimmed.length > 0) {
        entry.note = trimmed;
      }
    }
    if (state.phases.length < MAX_PHASES) {
      state.phases.push(entry);
    }
    return entry;
  }

  function setBootBackend(backend, fallbackReason, probeMs) {
    const state = ensureBootPhases();
    if (backend !== undefined && backend !== null) {
      state.selectedBackend = normalizeBackend(backend, state.selectedBackend);
    }
    if (probeMs !== undefined) {
      if (probeMs === null) {
        state.webgpuProbeMs = null;
      } else {
        const numeric = Number(probeMs);
        if (Number.isFinite(numeric)) {
          state.webgpuProbeMs = roundMs(numeric);
        }
      }
    }
    if (fallbackReason !== undefined) {
      if (fallbackReason === null) {
        state.webgpuFallbackReason = null;
      } else {
        const trimmed = String(fallbackReason).trim();
        state.webgpuFallbackReason = trimmed.length > 0 ? trimmed : null;
      }
    }
    return state;
  }

  function markFirstFrame(backend) {
    const state = ensureBootPhases();
    if (backend !== undefined && backend !== null) {
      state.selectedBackend = normalizeBackend(backend, state.selectedBackend);
    }
    if (state.firstFrameMs === null) {
      state.firstFrameMs = roundMs(nowMs() - state.startedMs);
      recordBootPhase('first-frame', state.selectedBackend);
    }
    return state;
  }

  function makeProbeError(message, code, probeMs) {
    const error = new Error(message);
    error.code = code;
    error.probeMs = probeMs;
    return error;
  }

  function probeWebGpuBounded(timeoutMs) {
    const state = ensureBootPhases();
    const boundedMs = clampTimeoutMs(
      timeoutMs === undefined ? DEFAULT_WEBGPU_TIMEOUT_MS : timeoutMs
    );
    const probeStart = nowMs();
    recordBootPhase('webgpu-probe-start', 'timeout=' + boundedMs + 'ms');

    const nav = typeof navigator !== 'undefined' ? navigator : globalObj.navigator;
    if (!nav || !nav.gpu || typeof nav.gpu.requestAdapter !== 'function') {
      const elapsed = roundMs(nowMs() - probeStart);
      state.webgpuProbeMs = elapsed;
      state.webgpuFallbackReason = 'navigator-gpu-unavailable';
      recordBootPhase('webgpu-probe-fallback', 'navigator-gpu-unavailable');
      return Promise.reject(
        makeProbeError(
          'WebGPU API unavailable (navigator.gpu.requestAdapter missing)',
          'navigator-gpu-unavailable',
          elapsed
        )
      );
    }

    return new Promise(function (resolve, reject) {
      let settled = false;
      let timerId = null;

      function clearWatchdog() {
        if (timerId !== null) {
          clearTimeout(timerId);
          timerId = null;
        }
      }

      function fail(code, message, phaseName) {
        if (settled) return;
        settled = true;
        clearWatchdog();
        const elapsed = roundMs(nowMs() - probeStart);
        state.webgpuProbeMs = elapsed;
        state.webgpuFallbackReason = code;
        recordBootPhase(phaseName, code);
        reject(makeProbeError(message, code, elapsed));
      }

      timerId = setTimeout(function () {
        fail(
          'webgpu-probe-timeout',
          'WebGPU adapter probe timed out after ' + boundedMs + 'ms',
          'webgpu-probe-timeout'
        );
      }, boundedMs);

      Promise.resolve()
        .then(function () {
          return nav.gpu.requestAdapter();
        })
        .then(
          function (adapter) {
            if (settled) return;
            if (!adapter) {
              fail(
                'webgpu-adapter-null',
                'WebGPU requestAdapter returned null',
                'webgpu-probe-fallback'
              );
              return;
            }
            settled = true;
            clearWatchdog();
            const elapsed = roundMs(nowMs() - probeStart);
            state.webgpuProbeMs = elapsed;
            state.webgpuFallbackReason = null;
            recordBootPhase('webgpu-probe-ok', 'probe_ms=' + elapsed);
            resolve({ ok: true, adapter: adapter, probeMs: elapsed });
          },
          function (error) {
            if (settled) return;
            const detail =
              error && error.message ? String(error.message) : String(error || 'unknown');
            fail(
              'webgpu-adapter-rejected',
              'WebGPU requestAdapter rejected: ' + detail,
              'webgpu-probe-fallback'
            );
          }
        );
    });
  }

  const state = ensureBootPhases();
  globalObj.__webizenRecordBootPhase = recordBootPhase;
  globalObj.__webizenMarkFirstFrame = markFirstFrame;
  globalObj.__webizenSetBootBackend = setBootBackend;
  globalObj.__webizenProbeWebGpuBounded = probeWebGpuBounded;

  const alreadyRecorded = state.phases.some(function (entry) {
    return entry && entry.name === 'telemetry-ready';
  });
  if (!alreadyRecorded) {
    recordBootPhase('telemetry-ready');
  }
})();
