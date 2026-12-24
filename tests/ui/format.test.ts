import { expect, it } from "vitest";
import { findRanges, matcher } from "@/lib/find";
import { bytes, clock, dayHeading, duration, meetingFacts } from "@/lib/format";
import { LevelHistory } from "@/lib/level-history";

it("formats times and sizes", () => {
  expect(clock(65_000)).toBe("1:05");
  expect(clock(3_845_000)).toBe("1:04:05");
  expect(duration(30_000)).toBe("30 sec");
  expect(duration(4_320_000)).toBe("1 hr 12 min");
  expect(bytes(47)).toBe("1 KB");
  expect(bytes(3_100_000_000)).toBe("3.1 GB");
  expect(bytes(999_900_000)).toBe("1.0 GB");
});

it("leaves out what is not known about a meeting", () => {
  expect(meetingFacts({ durationMs: 2_880_000, speakerCount: 1 })).toEqual(["48 min", "1 speaker"]);
  expect(meetingFacts({ durationMs: 0, speakerCount: 0 })).toEqual([]);
});

it("groups dates by calendar day, not by hours", () => {
  const now = new Date(2026, 2, 10, 0, 30).getTime();
  expect(dayHeading(new Date(2026, 2, 9, 23, 50).getTime(), now)).toBe("Yesterday");
  expect(dayHeading(new Date(2026, 2, 8, 1).getTime(), now)).toMatch(/^Sunday, .*8/);
  expect(dayHeading(new Date(2025, 11, 21).getTime(), now)).toMatch(/^Sunday, .*2025/);
});

it("finds text literally, in any script, at exact positions", () => {
  expect(findRanges("a.b A.B axb", matcher("a.b"))).toEqual([
    { start: 0, end: 3 },
    { start: 4, end: 7 },
  ]);
  expect(findRanges("டேட்டா பாதுகாப்பு", matcher("பாதுகாப்பு"))).toEqual([{ start: 7, end: 17 }]);
  expect(matcher("  ")).toBeNull();
});

it("keeps a bounded history of the loudest connected track", () => {
  const history = new LevelHistory();
  const level = { index: 0, label: "", peakDb: 0, clipping: false, silent: false };
  for (let i = 0; i < LevelHistory.LIMIT + 5; i += 1) {
    history.add([
      { ...level, rmsDb: -30, connected: true },
      { ...level, rmsDb: 0, connected: false },
    ]);
  }
  expect(history.values).toHaveLength(LevelHistory.LIMIT);
  expect(history.values.at(-1)).toBe(0.5);
});
