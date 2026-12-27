// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Journey page UI & accessibility verification against real served HTTP assets (ENF-04, GATE-04).
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {
  REPO_ROOT,
  resolveChromeExecutable,
  resolvePlaywright,
  withOptionalWorldServer,
} = require("../_portable_playwright.cjs");

const { chromium } = resolvePlaywright();

(async () => {
  const executablePath = resolveChromeExecutable();
  const preferredBase = process.env.WEBIZEN_URL || "http://127.0.0.1:8800";

  await withOptionalWorldServer(preferredBase, async (baseUrl) => {
    const browser = await chromium.launch({ executablePath, headless: true });
    try {
      const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
      const report = { errors: [], stage_preview: true };
      page.on("pageerror", (e) => report.errors.push(e.message));

      // Served directly by world_server without page.route asset rewriting (ENF-04)
      await page.goto(`${baseUrl}/journey/`, { waitUntil: "domcontentloaded" });
      report.chapters = await page.locator("article.chapter").count();
      report.links = await page
        .locator(".chapter-copy a")
        .evaluateAll((nodes) => nodes.map((n) => n.getAttribute("href")));
      report.language = await page.locator("html").getAttribute("lang");
      await page.screenshot({
        path: path.join(REPO_ROOT, "tests/journey/desktop.png"),
        fullPage: true,
      });
      await page.keyboard.press("Tab");
      report.first_focus = await page.evaluate(() => document.activeElement?.textContent || "");
      await page.keyboard.press("Enter");
      report.skip_target = await page.evaluate(() => location.hash);

      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto(`${baseUrl}/journey/`, { waitUntil: "domcontentloaded" });
      report.mobile = await page.evaluate(() => ({
        width: window.innerWidth,
        scroll: document.documentElement.scrollWidth,
      }));
      await page.screenshot({
        path: path.join(REPO_ROOT, "tests/journey/mobile.png"),
        fullPage: true,
      });

      assert.equal(report.chapters, 7);
      assert.equal(report.mobile.width, report.mobile.scroll);
      assert.deepEqual(report.errors, []);
      assert.equal(report.skip_target, "#chapters");

      fs.writeFileSync(
        path.join(REPO_ROOT, "tests/journey/ui-results.json"),
        JSON.stringify(report, null, 2)
      );
      console.log(JSON.stringify(report));
    } finally {
      await browser.close();
    }
  });
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
