// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Cross-platform Playwright, pngjs, Chromium flags, pixel-diff, and world_server resolver (GATE-01..06).
"use strict";

const { spawn } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");

const REPO_ROOT = path.resolve(__dirname, "..");

const HAS_LINUX_HW_GPU =
  process.platform !== "linux" || fs.existsSync("/dev/dri/renderD128");

const FORCE_SWIFTSHADER = process.env.WEBIZEN_FORCE_SWIFTSHADER === "1";

const WEBGPU_LAUNCH_ARGS =
  process.platform === "win32" && !FORCE_SWIFTSHADER
    ? [
        "--headless=new",
        "--no-sandbox",
        "--enable-unsafe-webgpu",
        "--ignore-gpu-blocklist",
      ]
    : process.platform === "linux" && !HAS_LINUX_HW_GPU
      ? [
          "--headless=new",
          "--no-sandbox",
          "--disable-setuid-sandbox",
          "--disable-dev-shm-usage",
          "--enable-unsafe-webgpu",
          "--enable-features=Vulkan",
          "--use-vulkan=swiftshader",
          "--use-gl=angle",
          "--use-angle=swiftshader",
          "--enable-unsafe-swiftshader",
          "--ignore-gpu-blocklist",
        ]
      : [
          "--headless=new",
          "--no-sandbox",
          "--disable-setuid-sandbox",
          "--disable-dev-shm-usage",
          "--enable-unsafe-webgpu",
          "--enable-features=Vulkan",
          "--use-vulkan=native",
          "--ignore-gpu-blocklist",
        ];

const WEBGL2_LAUNCH_ARGS =
  process.platform === "win32" && !FORCE_SWIFTSHADER
    ? [
        "--headless=new",
        "--no-sandbox",
        "--use-gl=angle",
        "--use-angle=d3d11",
        "--ignore-gpu-blocklist",
        "--disable-features=WebGPU",
      ]
    : [
        "--headless=new",
        "--no-sandbox",
        "--disable-setuid-sandbox",
        "--disable-dev-shm-usage",
        "--use-gl=angle",
        "--use-angle=swiftshader",
        "--enable-unsafe-swiftshader",
        "--ignore-gpu-blocklist",
        "--disable-features=WebGPU",
      ];

const NO_GPU_LAUNCH_ARGS = [
  "--headless=new",
  "--no-sandbox",
  "--disable-setuid-sandbox",
  "--disable-dev-shm-usage",
  "--disable-webgl",
  "--disable-webgl2",
  "--disable-features=WebGPU",
];

function webgpuLaunchEnv() {
  if (process.env.VK_ICD_FILENAMES) {
    return { ...process.env };
  }
  const candidates = HAS_LINUX_HW_GPU
    ? [
        "/usr/share/vulkan/icd.d/lvp_icd.json",
        "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json",
        "/opt/google/chrome/vk_swiftshader_icd.json",
        "/usr/share/vulkan/icd.d/vk_swiftshader_icd.json",
      ]
    : [
        "/opt/google/chrome/vk_swiftshader_icd.json",
        "/usr/share/vulkan/icd.d/vk_swiftshader_icd.json",
        "/usr/share/vulkan/icd.d/lvp_icd.json",
        "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json",
      ];
  for (const icd of candidates) {
    if (fs.existsSync(icd)) {
      return { ...process.env, VK_ICD_FILENAMES: icd };
    }
  }
  return { ...process.env };
}

function candidateNodeModuleDirs() {
  const dirs = [];
  if (process.env.WEBIZEN_NODE_MODULES) {
    dirs.push(path.resolve(process.env.WEBIZEN_NODE_MODULES));
  }
  dirs.push(path.join(REPO_ROOT, "node_modules"));
  dirs.push(path.join(os.homedir(), ".cache", "webizen-tools", "node_modules"));
  return dirs;
}

function requireToolModule(pkgName) {
  try {
    return require(pkgName);
  } catch (_) {
    for (const dir of candidateNodeModuleDirs()) {
      const candidate = path.join(dir, pkgName);
      if (fs.existsSync(candidate)) {
        return require(candidate);
      }
    }
  }
  throw new Error(
    `Required Node package '${pkgName}' not found. Install '${pkgName}' or set WEBIZEN_NODE_MODULES / NODE_PATH.`
  );
}

function resolvePlaywright() {
  return requireToolModule("playwright-core");
}

function resolvePngJs() {
  return requireToolModule("pngjs");
}

function computePngBufferDiffRatio(beforeBuf, afterBuf, channelDeltaThreshold = 6) {
  const { PNG } = resolvePngJs();
  const a = PNG.sync.read(beforeBuf);
  const b = PNG.sync.read(afterBuf);
  if (a.width !== b.width || a.height !== b.height || a.width === 0 || a.height === 0) {
    throw new Error(
      `PNG dimension mismatch for pixel-diff (${a.width}x${a.height} vs ${b.width}x${b.height})`
    );
  }
  const totalPixels = a.width * a.height;
  let changed = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    const dr = Math.abs(a.data[i] - b.data[i]);
    const dg = Math.abs(a.data[i + 1] - b.data[i + 1]);
    const db = Math.abs(a.data[i + 2] - b.data[i + 2]);
    if (dr + dg + db >= channelDeltaThreshold) {
      changed += 1;
    }
  }
  return changed / totalPixels;
}

function resolveChromeExecutable() {
  const envPath =
    process.env.CHROME_EXECUTABLE_PATH ||
    process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH ||
    process.env.CHROME_BIN;
  if (envPath) {
    if (!fs.existsSync(envPath)) {
      throw new Error(`Configured CHROME_EXECUTABLE_PATH does not exist: ${envPath}`);
    }
    return envPath;
  }

  const candidates = [];
  if (process.platform === "linux") {
    candidates.push(
      "/usr/bin/google-chrome",
      "/usr/bin/google-chrome-stable",
      "/usr/bin/chromium",
      "/usr/bin/chromium-browser",
      "/snap/bin/chromium"
    );
  } else if (process.platform === "darwin") {
    candidates.push(
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
      "/Applications/Chromium.app/Contents/MacOS/Chromium"
    );
  } else if (process.platform === "win32") {
    for (const base of [
      process.env.PROGRAMFILES,
      process.env["PROGRAMFILES(X86)"],
      process.env.LOCALAPPDATA,
    ]) {
      if (base) {
        candidates.push(path.join(base, "Google", "Chrome", "Application", "chrome.exe"));
        candidates.push(path.join(base, "Microsoft", "Edge", "Application", "msedge.exe"));
      }
    }
  }

  for (const cand of candidates) {
    if (fs.existsSync(cand)) {
      return cand;
    }
  }
  throw new Error(
    "No Chromium/Chrome binary found. Set CHROME_EXECUTABLE_PATH to a local Chrome or Chromium binary."
  );
}

function resolvePythonCommand() {
  if (process.env.PYTHON_BIN) {
    return process.env.PYTHON_BIN;
  }
  return process.platform === "win32" ? "python" : "python3";
}

function reserveEphemeralPort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      const port = typeof addr === "object" && addr ? addr.port : 0;
      srv.close((err) => (err ? reject(err) : resolve(port)));
    });
    srv.on("error", reject);
  });
}

function probeHttpOk(url, timeoutMs = 1000) {
  return new Promise((resolve) => {
    const req = http.get(url, { timeout: timeoutMs }, (res) => {
      res.resume();
      resolve((res.statusCode || 500) < 500);
    });
    req.on("error", () => resolve(false));
    req.on("timeout", () => {
      req.destroy();
      resolve(false);
    });
  });
}

async function waitForHttpReady(baseUrl, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await probeHttpOk(`${baseUrl}/favicon.ico`)) {
      return;
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Timed out waiting for world_server at ${baseUrl}`);
}

async function withOptionalWorldServer(preferredBaseUrl, fn, options = {}) {
  const staticOnly = options.staticOnly !== false;
  if (preferredBaseUrl && (await probeHttpOk(`${preferredBaseUrl}/favicon.ico`))) {
    const port = Number(new URL(preferredBaseUrl).port || 80);
    return await fn(preferredBaseUrl, port);
  }
  const port = options.port || (await reserveEphemeralPort());
  const baseUrl = `http://127.0.0.1:${port}`;
  const args = [path.join(REPO_ROOT, "tooling", "world_server.py"), "--port", String(port)];
  if (staticOnly) {
    args.push("--static-only");
  }
  const proc = spawn(resolvePythonCommand(), args, {
    cwd: REPO_ROOT,
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stderr = "";
  proc.stderr.on("data", (d) => {
    stderr += d.toString();
  });
  try {
    await waitForHttpReady(baseUrl);
    return await fn(baseUrl, port);
  } catch (err) {
    if (stderr) {
      err.message = `${err.message}\n[world_server stderr]:\n${stderr.slice(-2000)}`;
    }
    throw err;
  } finally {
    proc.kill("SIGTERM");
  }
}

module.exports = {
  REPO_ROOT,
  WEBGPU_LAUNCH_ARGS,
  WEBGL2_LAUNCH_ARGS,
  NO_GPU_LAUNCH_ARGS,
  webgpuLaunchEnv,
  computePngBufferDiffRatio,
  resolvePlaywright,
  resolvePngJs,
  resolveChromeExecutable,
  resolvePythonCommand,
  reserveEphemeralPort,
  waitForHttpReady,
  withOptionalWorldServer,
};
