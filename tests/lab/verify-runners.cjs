// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Native Rust/WASM Infosphere Laboratory checks, benchmark, and cancellation verification (MOCK-12, ENF-03).
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {
  REPO_ROOT,
  WEBGL2_LAUNCH_ARGS,
  resolveChromeExecutable,
  resolvePlaywright,
  withOptionalWorldServer,
} = require("../_portable_playwright.cjs");

const { chromium } = resolvePlaywright();

(async () => {
  const executablePath = resolveChromeExecutable();
  const preferredBase = process.env.WEBIZEN_URL || "http://127.0.0.1:8800";
  let assertionsPassed = 0;
  const bump = () => {
    assertionsPassed += 1;
  };

  await withOptionalWorldServer(preferredBase, async (baseUrl) => {
    const browser = await chromium.launch({
      executablePath,
      headless: true,
      args: WEBGL2_LAUNCH_ARGS,
    });
    const pageErrors = [];
    const consoleErrors = [];
    const httpErrors = [];
    try {
      const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
      page.on("pageerror", (e) => pageErrors.push(e.message));
      page.on("console", (m) => {
        if (m.type() === "error") consoleErrors.push(m.text());
      });
      page.on("response", (r) => {
        if (r.status() >= 400) httpErrors.push({ url: r.url(), status: r.status() });
      });

      await page.goto(`${baseUrl}/lab/?backend=webgl2`, { waitUntil: "domcontentloaded" });
      await page.waitForFunction(
        () => Boolean(window.__webizenNativeWorld && document.getElementById("native-proof-lab")),
        null,
        { timeout: 45000 }
      );

      // Open native Proof Laboratory drawer & run WASM checks tab
      const detailsOpen = await page.$eval("#native-proof-lab", (el) => el.hasAttribute("open"));
      if (!detailsOpen) {
        await page.locator("#native-proof-lab > summary").click();
      }
      await page.locator("#native-lab-tab-checks").click();
      await page.locator("#native-checks-run").click();
      await page.waitForFunction(
        () => Array.isArray(window.__webizenNativeInstrument?.cases),
        null,
        { timeout: 30000 }
      );
      const checks = await page.evaluate(() => window.__webizenNativeInstrument);

      // Run native Q42 query benchmark
      await page.locator("#native-benchmark-run").click();
      await page.waitForFunction(
        () => window.__webizenNativeInstrument?.schema === "webizen.native-query-benchmark/v1",
        null,
        { timeout: 60000 }
      );
      const benchmark = await page.evaluate(() => window.__webizenNativeInstrument);

      // Verify genuine cancellation of an in-flight repeat=200 benchmark
      await page.locator("#native-benchmark-repeats").fill("200");
      await page.evaluate(() => {
        document.getElementById("native-benchmark-run").click();
        setTimeout(() => document.getElementById("native-benchmark-cancel").click(), 10);
      });
      await page.waitForFunction(
        () => window.__webizenNativeInstrument?.state === "cancelled",
        null,
        { timeout: 60000 }
      );
      const cancelled = await page.evaluate(() => window.__webizenNativeInstrument);

      const passedCases = (checks.cases || []).filter((c) => c.passed).length;
      const failedCases = (checks.cases || []).filter((c) => !c.passed).length;

      // Strict assertions on console/HTTP/page errors, test pass/fail counts, benchmark, and cancellation (MOCK-12)
      assert.deepEqual(pageErrors, [], `Uncaught page errors: ${pageErrors.join("; ")}`);
      bump();
      assert.deepEqual(consoleErrors, [], `Console errors: ${consoleErrors.join("; ")}`);
      bump();
      assert.deepEqual(httpErrors, [], `HTTP >= 400 responses: ${JSON.stringify(httpErrors)}`);
      bump();
      assert.ok((checks.cases || []).length > 0, "Native WASM checks runner executed 0 cases");
      bump();
      assert.equal(failedCases, 0, `Native WASM checks runner had ${failedCases} failed cases`);
      bump();
      assert.ok(passedCases > 0, "Native WASM checks runner passed 0 cases");
      bump();
      assert.equal(benchmark.schema, "webizen.native-query-benchmark/v1");
      bump();
      assert.ok(benchmark.completed_repeats > 0, "Native Q42 benchmark completed 0 repeats");
      bump();
      assert.equal(cancelled.state, "cancelled", "Benchmark cancellation did not enter cancelled state");
      bump();
      assert.ok(
        cancelled.completed_repeats < 200,
        `Cancellation did not interrupt pending 200-repeat run (${cancelled.completed_repeats})`
      );
      bump();

      const result = {
        schema: "webizen.lab.runner-receipt/v1",
        assertions_passed: assertionsPassed,
        checks: {
          total: (checks.cases || []).length,
          passed: passedCases,
          failed: failedCases,
          cases: checks.cases,
        },
        benchmark,
        cancelled,
        pageErrors,
        consoleErrors,
        httpErrors,
      };

      const outPath = path.resolve(
        process.env.WEBIZEN_RUNNER_RESULTS_OUT ||
          path.join(REPO_ROOT, "tests/lab/runner-results.json")
      );
      fs.mkdirSync(path.dirname(outPath), { recursive: true });
      fs.writeFileSync(outPath, JSON.stringify(result, null, 2));

      console.log(
        JSON.stringify({
          assertions_passed: assertionsPassed,
          checks: {
            total: result.checks.total,
            passed: result.checks.passed,
            failed: result.checks.failed,
          },
          benchmark: {
            completed_repeats: benchmark.completed_repeats,
            median_ms: benchmark.median_ms,
          },
          cancelled: {
            state: cancelled.state,
            completed_repeats: cancelled.completed_repeats,
          },
        })
      );
    } finally {
      await browser.close();
    }
  });
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
