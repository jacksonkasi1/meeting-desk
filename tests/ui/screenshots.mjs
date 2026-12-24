// Captures every screen, dialog and state from mock mode for visual review.
// Usage: PLAYWRIGHT_CORE=<path to playwright-core> CHROMIUM=<executable> \
//   node tests/ui/screenshots.mjs <base url> <output folder> [filter]
import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { SHOTS } from "./shots.mjs";

const { chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT_CORE);
const [base, out, filter = ""] = process.argv.slice(2);
// The first is the smallest window, the third the one a new user gets.
const SIZES = [[900, 600], [1000, 640], [1180, 780], [1280, 800], [1600, 1000]];
const THEMES = ["light", "dark"];

/**
 * The window and its two panels hold everything and never move: only the lists
 * inside them scroll. Runs in the page.
 */
function frameFaults() {
  const faults = [];
  for (const selector of ["html", "body", "#root", "#root > div", "main", "[aria-label=Assistant]", "[aria-label=Assistant] > div:last-child"]) {
    for (const element of document.querySelectorAll(selector)) {
      const { scrollWidth, clientWidth, scrollHeight, clientHeight } = element;
      if (scrollWidth > clientWidth + 1) faults.push(`${selector} is ${scrollWidth - clientWidth} px too wide`);
      if (scrollHeight > clientHeight + 1) faults.push(`${selector} is ${scrollHeight - clientHeight} px too tall`);
      element.scrollTo(9999, 9999);
      if (element.scrollTop || element.scrollLeft) faults.push(`${selector} can be scrolled`);
      element.scrollTo(0, 0);
    }
  }
  return faults;
}

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM,
  // The app's own scroll bars take space, which has to be seen.
  ignoreDefaultArgs: ["--hide-scrollbars"],
});
let failures = 0;
for (const theme of THEMES) {
  for (const [width, height] of SIZES) {
    const folder = join(out, `${width}x${height}-${theme}`);
    if (!folder.includes(process.env.ONLY ?? "")) continue;
    mkdirSync(folder, { recursive: true });
    const context = await browser.newContext({ viewport: { width, height }, colorScheme: theme, deviceScaleFactor: Number(process.env.SCALE ?? 1) });
    for (const [name, { scenario = "default", act, path = "", ready = "main, [role=alert]", frame }] of Object.entries(SHOTS)) {
      if (!name.includes(filter)) continue;
      const page = await context.newPage();
      page.on("pageerror", (error) => console.log(`${name}: page error ${error.message}`));
      page.on("console", (m) => m.type() === "error" && console.log(`${name}: ${m.text()}`));
      page.setDefaultTimeout(5000);
      // Such as a sidebar hidden by the picture before.
      await page.addInitScript(() => window.localStorage.clear());
      try {
        await page.goto(`${base}/${path}?scenario=${scenario}`);
        await page.locator(ready).first().waitFor();
        // A window of its own, such as the floating control.
        if (frame) await page.setViewportSize({ width: frame[0], height: frame[1] });
        await act?.(page);
        await page.waitForTimeout(350);
        for (const fault of await page.evaluate(frameFaults)) {
          failures += 1;
          console.log(`${name} ${width} ${theme}: ${fault}`);
        }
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
