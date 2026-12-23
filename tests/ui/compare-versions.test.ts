import { expect, it } from "vitest";
import { compareVersions, type Passages } from "@/features/transcript/compare-versions";
import type { Segment, Speaker } from "@/types";

type Line = [id: string, startMs: number, endMs: number, text: string, speaker?: string];

const passages = (...lines: Line[]): Passages => ({
  segments: lines.map(
    ([id, startMs, endMs, text, speaker = "a"]) =>
      ({ id, trackIndex: 0, startMs, endMs, text, speakerId: speaker }) as Segment,
  ),
  speakers: [
    { id: "a", name: "Speaker 1" },
    { id: "b", name: "Speaker 2" },
  ] as Speaker[],
});

const written = (result: ReturnType<typeof compareVersions>) =>
  result.map((p) =>
    p.parts.map((w) => (w.kind === "same" ? w.text : `${w.kind === "added" ? "+" : "-"}[${w.text}]`)).join(""),
  );

it("marks an edited passage and leaves the others", () => {
  const before = passages(["1", 0, 1000, "good morning team"], ["2", 1000, 2000, "thank you"]);
  const after = passages(["1", 0, 1000, "good evening team"], ["2", 1000, 2000, "thank you"]);
  const result = compareVersions(after, before, "after");
  expect(written(result)).toEqual(["good -[morning]+[evening] team", "thank you"]);
  expect(result.map((p) => p.changed)).toEqual([true, false]);
});

it("does not call the same words changed because another model divided them differently", () => {
  const block = passages(["x", 0, 4000, "one two three four"]);
  const lines = passages(["1", 0, 1900, "one two"], ["2", 2100, 4000, "three four"]);
  expect(compareVersions(lines, block, "after").some((p) => p.changed)).toBe(false);
  expect(compareVersions(block, lines, "after").some((p) => p.changed)).toBe(false);
});

it("compares a new transcription by time, with words only one of them has", () => {
  const old = passages(["x", 0, 1000, "yes sir"], ["y", 5000, 6000, "only before"]);
  const fresh = passages(["1", 50, 1100, "yes sir please", "b"], ["2", 9000, 9500, "only now"]);
  const result = compareVersions(fresh, old, "after");
  expect(written(result)).toEqual(["yes sir+[ please]", "-[only before]", "+[only now]"]);
  expect(result[0]?.otherSpeaker).toEqual({ name: "Speaker 1" });
  expect(result[1]?.segment).toBeNull();
  expect(result.every((p) => p.changed)).toBe(true);
});

it("reads the other way round from the original", () => {
  const original = passages(["1", 0, 1000, "yes sir"]);
  const newest = passages(["x", 0, 1000, "yes madam"]);
  expect(written(compareVersions(original, newest, "before"))).toEqual(["yes -[sir]+[madam]"]);
});

it("keeps every word of a passage on screen", () => {
  const old = passages(["x", 0, 3000, "a b c d e f"]);
  const fresh = passages(["1", 0, 900, "a x"], ["2", 1000, 1900, ""], ["3", 2000, 3000, "d  e g"]);
  const texts = compareVersions(fresh, old, "after")
    .filter((p) => p.segment)
    .map((p) => p.parts.filter((w) => w.kind !== "removed").map((w) => w.text).join(""));
  expect(texts).toEqual(["a x", "", "d  e g"]);
});

it("reads a replaced sentence as one change", () => {
  const before = passages(["1", 0, 1000, "corrected by hand"]);
  const after = passages(["1", 0, 1000, "good morning all of you"]);
  expect(written(compareVersions(after, before, "after"))).toEqual([
    "-[corrected by hand]+[good morning all of you]",
  ]);
});
