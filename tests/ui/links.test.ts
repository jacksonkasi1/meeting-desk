import { expect, it } from "vitest";
import { onlyAddress, safeAddress, splitLinks, toAddress } from "@/lib/links";

const links = (text: string) => splitLinks(text).flatMap((p) => (p.url ? [p.url] : []));

it.each([
  ["See https://a.example/x.", ["https://a.example/x"]],
  ["(http://a.example/b_(c)) and more", ["http://a.example/b_(c)"]],
  ["(see https://a.example/b), ok", ["https://a.example/b"]],
  ["இங்கே https://உதாரணம்.example/பக்கம் பார்க்க", ["https://உதாரணம்.example/பக்கம்"]],
  ["https://a.example https://b.example", ["https://a.example", "https://b.example"]],
])("finds the web addresses in %s", (text, expected) => {
  expect(links(text)).toEqual(expected);
});

it.each([
  "javascript:alert(1)",
  "javascript:https://a.example",
  "file:///etc/passwd",
  "data:text/html,<script>",
  "https://",
  "http://[bad",
  "www.a.example",
])("leaves %s as text", (text) => {
  expect(links(text)).toEqual([]);
});

it("keeps every character of the text", () => {
  const text = "a https://a.example, b\n\nhttp://b.example (c) ";
  expect(splitLinks(text).map((p) => p.text).join("")).toBe(text);
});

it.each([
  ["a.example/policy", "https://a.example/policy"],
  [" https://a.example ", "https://a.example"],
  ["priya@a.example", "mailto:priya@a.example"],
  ["two words", null],
  ["javascript:alert(1)", null],
  ["", null],
])("completes %s as a person types it", (typed, address) => {
  expect(toAddress(typed)).toBe(address);
});

it.each(["javascript:alert(1)", "file:///etc/passwd", "data:text/html,x", "mailto:", "/policy", null])(
  "lets no link lead to %s",
  (href) => {
    expect(safeAddress(href)).toBeNull();
  },
);

it("tells an address alone from one in a sentence", () => {
  expect(onlyAddress(" https://a.example/x\n")).toBe("https://a.example/x");
  expect(onlyAddress("see https://a.example/x")).toBeNull();
});
