// Use the project's pinned Playwright and Vite, with a release API on loopback.
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { writeFile } from "node:fs/promises";
import assert from "node:assert/strict";
const root = fileURLToPath(new URL("../../frontend/", import.meta.url));
const require = createRequire(root + "package.json");
const { chromium } = require("@playwright/test");
const { preview } = require("vite");
const [port, output] = process.argv.slice(2);
assert(/^\d+$/.test(port) && Number(port) > 0 && Number(port) <= 65535);
const service = await preview({
  root,
  configFile: false,
  logLevel: "error",
  preview: {
    host: "127.0.0.1",
    port: 0,
    strictPort: true,
    proxy: { "/api/": "http://127.0.0.1:" + port },
  },
});
const base = "http://127.0.0.1:" + service.httpServer.address().port;
const samples = [];
try {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
  });
  try {
    for (const [width, height] of [
      [375, 812],
      [1440, 960],
    ]) {
      for (let i = 1; i <= 3; i++) {
        const page = await browser.newPage({ viewport: { width, height } });
        const sections = ["club", "activities", "teams", "tools"].map((key) =>
          page.waitForResponse(
            (res) =>
              new URL(res.url()).pathname === "/api/v1/" + key &&
              res.status() === 200,
          ),
        );
        await page.goto(base);
        for (const response of await Promise.all(sections))
          await response.finished();
        await page.getByRole("button", { name: "加入协会" }).waitFor();
        await page
          .locator(".team-cards [data-slide]")
          .first()
          .waitFor({ state: "attached" });
        const sample = await page.evaluate(async () => {
          await new Promise((done) =>
            requestAnimationFrame(() => requestAnimationFrame(done)),
          );
          const assets = performance.getEntriesByType("resource");
          const api = assets.filter((entry) =>
            /^\/api\/v1\/(club|activities|teams|tools)$/.test(
              new URL(entry.name).pathname,
            ),
          );
          return {
            fcp_ms: performance.getEntriesByName("first-contentful-paint")[0]
              ?.startTime,
            sections_ms: Math.max(...api.map((entry) => entry.responseEnd)),
            resources_bytes: assets.reduce(
              (sum, entry) => sum + entry.transferSize,
              0,
            ),
            overflow: document.documentElement.scrollWidth > innerWidth,
          };
        });
        assert(!sample.overflow && sample.sections_ms > 0 && sample.fcp_ms > 0);
        samples.push({ width, height, round: i, ...sample });
        await page.close();
      }
    }
    await writeFile(
      output,
      JSON.stringify({ browser: browser.version(), samples }, null, 2) + "\n",
      { flag: "wx" },
    );
  } finally {
    await browser.close();
  }
} finally {
  await service.close();
}
