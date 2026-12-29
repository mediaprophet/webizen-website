
export function install_webgpu_device_tracker_js() {
  if (typeof globalThis === "undefined" || globalThis.__webizenGpuDeviceHookInstalled) {
    return;
  }
  if (typeof GPUAdapter === "undefined" || !GPUAdapter.prototype || typeof GPUAdapter.prototype.requestDevice !== "function") {
    return;
  }
  globalThis.__webizenGpuDeviceHookInstalled = true;
  const origRequestDevice = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    const dev = await origRequestDevice.apply(this, args);
    globalThis.__webizenActiveGpuDevice = dev;
    return dev;
  };
}
export function set_webgpu_software_adapter_js(isSoftware) {
  if (typeof globalThis !== "undefined") {
    globalThis.__webizenWebGpuIsSoftware = Boolean(isSoftware);
  }
}
export function request_next_webgpu_frame_js(cb) {
  if (typeof window === "undefined" || typeof window.requestAnimationFrame !== "function") {
    return;
  }
  const dev = typeof globalThis !== "undefined" ? globalThis.__webizenActiveGpuDevice : null;
  if (!dev || !dev.queue || typeof dev.queue.onSubmittedWorkDone !== "function") {
    window.requestAnimationFrame(cb);
    return;
  }
  const isSoft = Boolean(globalThis.__webizenWebGpuIsSoftware);
  if (!isSoft) {
    window.requestAnimationFrame(cb);
    return;
  }
  let scheduled = false;
  const scheduleNext = () => {
    if (scheduled) {
      return;
    }
    scheduled = true;
    if (isSoft) {
      setTimeout(() => window.requestAnimationFrame(cb), 180);
    } else {
      window.requestAnimationFrame(cb);
    }
  };
  const watchdog = setTimeout(scheduleNext, 3500);
  const done = () => {
    clearTimeout(watchdog);
    scheduleNext();
  };
  try {
    dev.queue.onSubmittedWorkDone().then(done, done);
  } catch (_err) {
    done();
  }
}
export function request_next_webgl2_frame_js(cb) {
  if (typeof window === "undefined" || typeof window.requestAnimationFrame !== "function") {
    return;
  }
  const isSoft = Boolean(globalThis.__webizenWebGpuIsSoftware);
  if (isSoft) {
    setTimeout(() => window.requestAnimationFrame(cb), 120);
  } else {
    window.requestAnimationFrame(cb);
  }
}
