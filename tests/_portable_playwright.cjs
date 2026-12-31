// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Cross-platform Playwright, pngjs, Chromium flags, pixel-diff, and world_server resolver (GATE-01..06).
"use strict";

const { spawn } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const zlib = require("node:zlib");

const REPO_ROOT = path.resolve(__dirname, "..");

const HAS_LINUX_HW_GPU =
  process.platform !== "linux" || fs.existsSync("/dev/dri/renderD128");

const FORCE_SWIFTSHADER = process.env.WEBIZEN_FORCE_SWIFTSHADER === "1";

const WEBGPU_LAUNCH_ARGS =
  process.platform === "win32" && !FORCE_SWIFTSHADER
    ? [
        "--headless=new",
        "--no-sandbox",
        "--disable-background-timer-throttling",
        "--disable-backgrounding-occluded-windows",
        "--disable-renderer-backgrounding",
        "--enable-unsafe-webgpu",
        "--ignore-gpu-blocklist",
      ]
    : process.platform === "linux" && !HAS_LINUX_HW_GPU
      ? [
          "--headless=new",
          "--no-sandbox",
          "--disable-setuid-sandbox",
          "--disable-dev-shm-usage",
          "--disable-background-timer-throttling",
          "--disable-backgrounding-occluded-windows",
          "--disable-renderer-backgrounding",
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
          "--disable-background-timer-throttling",
          "--disable-backgrounding-occluded-windows",
          "--disable-renderer-backgrounding",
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
        "--disable-background-timer-throttling",
        "--disable-backgrounding-occluded-windows",
        "--disable-renderer-backgrounding",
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
        "--disable-background-timer-throttling",
        "--disable-backgrounding-occluded-windows",
        "--disable-renderer-backgrounding",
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
  if (process.platform === "win32" && process.env.LOCALAPPDATA) {
    const npxDir = path.join(process.env.LOCALAPPDATA, "npm-cache", "_npx");
    if (fs.existsSync(npxDir)) {
      for (const entry of fs.readdirSync(npxDir, { withFileTypes: true })) {
        if (entry.isDirectory()) {
          const nm = path.join(npxDir, entry.name, "node_modules");
          if (fs.existsSync(nm)) {
            dirs.push(nm);
          }
        }
      }
    }
  }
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
  const { wrapPlaywrightWithGpuShaderCache } = require("./_gpu_shader_cache.cjs");
  return wrapPlaywrightWithGpuShaderCache(requireToolModule("playwright-core"));
}

function paethPredictor(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

function decodePngPureNode(buf) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  if (!Buffer.isBuffer(buf) || buf.length < 33 || !buf.subarray(0, 8).equals(sig)) {
    throw new Error("Invalid PNG signature");
  }
  let pos = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  const idatChunks = [];
  while (pos + 8 <= buf.length) {
    const len = buf.readUInt32BE(pos);
    const type = buf.toString("ascii", pos + 4, pos + 8);
    const dataStart = pos + 8;
    const dataEnd = dataStart + len;
    if (dataEnd + 4 > buf.length) break;
    if (type === "IHDR") {
      width = buf.readUInt32BE(dataStart);
      height = buf.readUInt32BE(dataStart + 4);
      bitDepth = buf[dataStart + 8];
      colorType = buf[dataStart + 9];
    } else if (type === "IDAT") {
      idatChunks.push(buf.subarray(dataStart, dataEnd));
    } else if (type === "IEND") {
      break;
    }
    pos = dataEnd + 4;
  }
  if (bitDepth !== 8 || (colorType !== 2 && colorType !== 6)) {
    throw new Error(`Unsupported PNG format (bitDepth=${bitDepth}, colorType=${colorType})`);
  }
  const bpp = colorType === 6 ? 4 : 3;
  const stride = width * bpp;
  const raw = zlib.inflateSync(Buffer.concat(idatChunks));
  const decoded = Buffer.alloc(height * stride);
  for (let y = 0; y < height; y++) {
    const rowStart = y * (stride + 1);
    const filter = raw[rowStart];
    const dstStart = y * stride;
    for (let x = 0; x < stride; x++) {
      const cur = raw[rowStart + 1 + x];
      const left = x >= bpp ? decoded[dstStart + x - bpp] : 0;
      const up = y > 0 ? decoded[dstStart - stride + x] : 0;
      const upLeft = y > 0 && x >= bpp ? decoded[dstStart - stride + x - bpp] : 0;
      let val = cur;
      if (filter === 1) val = (cur + left) & 0xff;
      else if (filter === 2) val = (cur + up) & 0xff;
      else if (filter === 3) val = (cur + ((left + up) >> 1)) & 0xff;
      else if (filter === 4) val = (cur + paethPredictor(left, up, upLeft)) & 0xff;
      decoded[dstStart + x] = val;
    }
  }
  const rgba = colorType === 6 ? decoded : Buffer.alloc(width * height * 4);
  if (colorType === 2) {
    for (let i = 0, j = 0; i < decoded.length; i += 3, j += 4) {
      rgba[j] = decoded[i];
      rgba[j + 1] = decoded[i + 1];
      rgba[j + 2] = decoded[i + 2];
      rgba[j + 3] = 255;
    }
  }
  return { width, height, data: rgba };
}

function resolvePngJs() {
  try {
    return requireToolModule("pngjs");
  } catch (_) {
    return { PNG: { sync: { read: decodePngPureNode } } };
  }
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
    env: { ...process.env, PYTHONDONTWRITEBYTECODE: "1" },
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
