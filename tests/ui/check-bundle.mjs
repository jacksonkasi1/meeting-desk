// Fails the build if mock code, a remote address or an inline script, which
// the app's content security policy would block, reaches the production bundle.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const dist = new URL("../../dist/", import.meta.url).pathname;
const files = readdirSync(dist, { recursive: true }).filter((name) => /\.(js|css|html)$/.test(name));

/** Text that libraries carry but never request. */
const HARMLESS = [/^https?:\/\/(www\.)?w3\.org\//, /^https:\/\/(react\.dev|radix-ui\.com)\//, /^http:\/\/tauri\.localhost/, /^https:\/\/tailwindcss\.com$/,
  // An error message of ProseMirror and the licence of marked, both in the notes editor.
  /^https:\/\/prosemirror\.net\/docs\/guide\/#generatable$/, /^https:\/\/github\.com\/markedjs\/marked\.$/,
  // An address without any host of its own: it completes what a person typed (src/lib/links.ts).
  /^https:\/\/\$\{\w+\}$/];
const MOCK = ["meeting-desk-mock-backend", "m-keylost", "Vendor onboarding review"];

const problems = [];
for (const file of files) {
  const text = readFileSync(join(dist, file), "utf8");
  for (const marker of MOCK) if (text.includes(marker)) problems.push(`${file}: mock data (${marker})`);
  for (const [url] of text.matchAll(/https?:\/\/[^\s"'`)<>\\]+/g)) {
    if (!HARMLESS.some((pattern) => pattern.test(url))) problems.push(`${file}: remote address ${url}`);
  }
  if (file.endsWith(".html") && /<script(?![^>]*\bsrc=)/.test(text)) problems.push(`${file}: inline script`);
}
if (files.length === 0) problems.push("dist is empty");
if (problems.length > 0) {
  console.error(`Bundle check failed:\n${problems.join("\n")}`);
  process.exit(1);
}
console.log(`Bundle check passed: ${files.length} files, no mock code, remote addresses or inline scripts.`);
