// Captures every screen, dialog and state from mock mode for visual review.
// Usage: PLAYWRIGHT_CORE=<path to playwright-core> CHROMIUM=<executable> \
//   node tests/ui/screenshots.mjs <base url> <output folder> [filter]
import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { SHOTS } from "./shots.mjs";

const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const [base, out, filter = ""] = process.argv.slice(2);
const SIZES = [[1180, 780], [1280, 800], [1440, 900], [1728, 1117], [900, 600]];
const THEMES = ["light", "dark"];

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM });
let failures = 0;
for (const theme of THEMES) {
  for (const [width, height] of SIZES) {
    const folder = join(out, `${width}x${height}-${theme}`);
    if (!folder.includes(process.env.ONLY ?? "")) continue;
    mkdirSync(folder, { recursive: true });
    const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme });
    for (const [name, { scenario = "default", act }] of Object.entries(SHOTS)) {
      if (!name.includes(filter)) continue;
      const page = await context.newPage();
      page.on("pageerror", (error) => console.log(`${name}: page error ${error.message}`));
      page.on("console", (m) => m.type() === "error" && console.log(`${name}: ${m.text()}`));
      page.setDefaultTimeout(5000);
      // Such as a sidebar hidden by the picture before.
      await page.addInitScript(() => window.localStorage.clear());
      try {
        await page.goto(`${base}/?scenario=${scenario}`);
        await page.locator("main, [role=alert]").first().waitFor();
        await act?.(page);
        await page.waitForTimeout(350);
        const overflow = await page.evaluate(
          () => document.documentElement.scrollWidth > window.innerWidth,
        );
        if (overflow) console.log(`${name} ${width} ${theme}: horizontal overflow`);
      } catch (error) {
        failures += 1;
        console.log(`${name} ${width} ${theme}: ${error.message.split("\n")[0]}`);
      }
      await page.screenshot({ path: join(folder, `${name}.png`) });
      await page.close();
    }
    await context.close();
  }
}
await browser.close();
process.exit(failures ? 1 : 0);
