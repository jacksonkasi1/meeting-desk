import { expect, it } from "vitest";
import { splitLinks } from "@/lib/links";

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
