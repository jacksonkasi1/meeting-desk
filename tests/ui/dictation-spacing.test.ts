import { expect, it } from "vitest";
import { spaced } from "@/features/dictation/spacing";

it.each([
  ["", "Hello", "", "Hello"],
  ["Ask", "Priya", "", " Priya"],
  ["Ask ", "Priya", "today", "Priya "],
  ["Ask", "Priya", ", then", " Priya"],
  ["(", "maybe", ")", "maybe"],
  ["Ask", ", and wait", "", ", and wait"],
  ["会議", "資料", "を", "資料"],
  ["see", "会議", "", " 会議"],
  ["நாளை", "பேசலாம்", "", " பேசலாம்"],
  ["Ask", "  ", "Priya", ""],
])("puts %j + %j + %j together", (before, text, after, expected) => {
  expect(spaced(before, text, after)).toBe(expected);
});
