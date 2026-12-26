import { readFileSync } from "node:fs";
import { backend } from "./mock/backend";

const rules = readFileSync("src-tauri/src/commands/access.rs", "utf8");

const list = (name: string): string[] => {
  const body = new RegExp(`const ${name}: &\\[&str\\] = &\\[([^;]*)\\];`).exec(rules)?.[1] ?? "";
  return body.match(/\w+/g) ?? [];
};

const ALLOWED = {
  notetaker: [...list("SMALL"), ...list("MEETING")],
  "quick-notes": [...list("SMALL"), ...list("NOTES")],
  rewrite: list("CARD"),
};

/** What the page asked for that Rust refuses to this window, so it failed in the real app. */
export const refused = (window: keyof typeof ALLOWED): string[] => [
  ...new Set(backend.calls.map((call) => call.command).filter((command) => !ALLOWED[window].includes(command))),
];
