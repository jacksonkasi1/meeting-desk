import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const files = (folder: string): string[] =>
  readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    return entry.isDirectory() ? files(path) : path.endsWith(".tsx") ? [path] : [];
  });

/** Sizes, colours and shadows have names in tokens.css. */
const FIXED = /-\[[^\]]*(?:\d(?:px|rem|em)|#[0-9a-f]{3,8}|rgba?\()[^\]]*\]|["'`]#[0-9a-f]{3,8}["'`]/gi;

test("no component states a style value of its own", () => {
  const found = files("src").flatMap((path) =>
    [...readFileSync(path, "utf8").matchAll(FIXED)].map((match) => `${path}: ${match[0]}`),
  );
  expect(found).toEqual([]);
});
