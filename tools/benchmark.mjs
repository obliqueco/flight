import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { chromium } from "playwright-core";
import { preview } from "vite";
import { presets } from "../src/settings.ts";

const routes = {
  coast: { scene: "coast" },
  runway: { scene: "runway", weather: "Rain" },
  storm: { scene: "carrier", weather: "Storm" },
  launch: { scene: "carrier", launch: "1" },
  dogfight: { scene: "dogfight", weather: "Overcast" },
  low: { scene: "low", weather: "Rain" },
  cruise: { scene: "cruise" },
  sunset: { scene: "coast", time: "Sunset" },
  kalalau: { reference: "kalalau", scene: "coast" },
  lake: { water: "lake" },
  river: { water: "river" },
  ocean: { water: "ocean" },
  shower: { water: "shower" },
  skim: { water: "skim" },
};

const { values } = parseArgs({
  options: {
    scenes: { type: "string", default: "coast,runway,storm,launch,dogfight" },
    frames: { type: "string", default: "480" },
    size: { type: "string", default: "1920x1080" },
    quality: { type: "string", default: "High" },
    fixed: { type: "boolean" },
    "no-rays": { type: "boolean" },
    out: { type: "string", default: "target/benchmark" },
  },
});
const frames = Number(values.frames);
if (!Number.isInteger(frames) || frames <= 60 || frames > 7200)
  throw new Error("Use 61–7200 frames, including 60 warm-up frames");
const [width, height, ...extra] = values.size.split("x").map(Number);
if (
  extra.length ||
  ![width, height].every((n) => Number.isInteger(n) && n > 0 && n <= 8192)
)
  throw new Error("Use a size such as 1920x1080");
if (!Object.hasOwn(presets, values.quality))
  throw new Error(`Choose a quality: ${Object.keys(presets).join(", ")}`);
const names = values.scenes.split(",");
if (!names.every((name) => Object.hasOwn(routes, name)))
  throw new Error(`Choose scenes from ${Object.keys(routes).join(", ")}`);

async function run(browser, origin, name) {
  const page = await browser.newPage({ viewport: { width, height } });
  try {
    const warnings = [];
    const errors = [];
    page.on("console", (message) => {
      if (message.type() === "warning") warnings.push(message.text());
      if (message.type() === "error") errors.push(message.text());
    });
    const params = new URLSearchParams({
      reference: "procedural",
      ...routes[name],
      frame: String(frames),
      adaptive: values.fixed ? "0" : "1",
      rays: values["no-rays"] ? "0" : "1",
      quality: values.quality,
    });
    const result = page.waitForEvent("console", {
      predicate: (message) => message.text().startsWith("Reference flight"),
      timeout: 120_000 + 100 * frames,
    });
    const failure = new Promise((_, reject) => {
      page.on("pageerror", reject);
      page.on("crash", () => reject(new Error("Browser renderer crashed")));
    });
    const [message] = await Promise.all([
      Promise.race([result, failure]),
      page.goto(`${origin}?${params}`, { waitUntil: "domcontentloaded" }),
    ]);
    const stats = await message.args()[1].jsonValue();
    const canvas = await page
      .locator("canvas")
      .first()
      .evaluate((node) => ({
        width: node.width,
        height: node.height,
      }));
    await page.screenshot({ path: join(values.out, `${name}.png`) });
    const report = {
      name,
      params: params.toString(),
      canvas,
      stats,
      warnings,
      errors,
    };
    if (
      errors.length ||
      stats.water !== routes[name].water ||
      stats.frameMs.count !== frames - 60 ||
      stats.submitted !== stats.frameMs.count ||
      (!stats.rayTracing && (stats.tracingEnabled || stats.tracedPlanes))
    ) {
      console.error(name, { errors, stats });
      process.exitCode = 1;
    }
    console.log(
      `${name}: ${stats.fps.toFixed(2)} FPS, ${stats.missed60}/${stats.frameMs.count} over 25 ms, ` +
        `p95 frame ${stats.frameMs.p95.toFixed(2)} ms, GPU ${stats.gpuMs.p95?.toFixed(2) ?? "unavailable"} ms, ` +
        `${canvas.width}×${canvas.height} at ${(100 * stats.scale.mean).toFixed(1)}% mean scale, ` +
        `tracing enabled on ${stats.tracingEnabled}/${stats.submitted} submissions, ${stats.tracedPlanes} wet passes`,
    );
    return report;
  } finally {
    await page.close();
  }
}

await mkdir(values.out, { recursive: true });
const site = await preview({ preview: { host: "127.0.0.1", port: 0 } });
try {
  const browser = await chromium.launch({
    ...(process.env.CHROME_BIN
      ? { executablePath: process.env.CHROME_BIN }
      : { channel: "chrome" }),
    headless: true,
  });
  try {
    const session = await browser.newBrowserCDPSession();
    const { gpu } = await session.send("SystemInfo.getInfo");
    const report = {
      date: new Date().toISOString(),
      browser: browser.version(),
      devices: gpu.devices.map((d) => d.deviceString),
      viewport: { width, height },
      scenes: [],
    };
    for (const name of names) {
      report.scenes.push(await run(browser, site.resolvedUrls.local[0], name));
      await writeFile(
        join(values.out, "results.json"),
        JSON.stringify(report, null, 2) + "\n",
      );
    }
  } finally {
    await browser.close();
  }
} finally {
  await site.close();
}
