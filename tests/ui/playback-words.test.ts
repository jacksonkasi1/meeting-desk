import { describe, expect, it } from "vitest";
import { awayFrom, isComfortable, isInView } from "@/features/playback/follow";
import { heardPassage } from "@/features/playback/heard-passage";
import { nextSpeed, SPEEDS } from "@/features/playback/speeds";
import { heardWord, wordsOf } from "@/features/playback/words";
import type { Segment } from "@/types";

const said = (text: string, language?: string) => wordsOf(text, language).map((w) => text.slice(w.start, w.end));

const TAMIL = "மூன்றாவது விற்பனையாளரின் ஆவணங்கள் இன்னும் முழுமையாக இல்லை.";

describe("the words of a passage", () => {
  it("are whole words without the marks around them", () => {
    expect(said("Sure. Three vendors, two days!")).toEqual(["Sure", "Three", "vendors", "two", "days"]);
    expect(said("It's ninety-day")).toEqual(["It's", "ninety", "day"]);
  });

  it("are never cut inside a Tamil or Hindi word", () => {
    expect(said(TAMIL, "ta")).toEqual(TAMIL.replace(".", "").split(" "));
    const hindi = "अनुबंध की समीक्षा शुरू कर सकते हैं";
    expect(said(hindi, "hi")).toEqual(hindi.split(" "));
    // Whatever the language is said to be, or none.
    expect(said(TAMIL, "en")).toEqual(said(TAMIL, "ta"));
    expect(said(TAMIL, "not a language")).toEqual(said(TAMIL));
  });

  it("are none in an empty passage", () => {
    expect(wordsOf("")).toEqual([]);
    expect(wordsOf(" … ")).toEqual([]);
    expect(heardWord("", [], 0, 1000, 500)).toEqual({ index: -1, nextMs: null });
  });
});

describe("the word that is being said", () => {
  const text = "I am listening carefully";
  const words = wordsOf(text);
  const at = (ms: number) => heardWord(text, words, 1000, 3100, ms);

  it("moves through the passage by the length of the words", () => {
    // 1 + 2 + 9 + 9 letters share 2100 ms: 100 ms a letter.
    expect(at(999)).toEqual({ index: -1, nextMs: 1000 });
    expect(at(1000)).toEqual({ index: 0, nextMs: 1100 });
    expect(at(1100)).toEqual({ index: 1, nextMs: 1300 });
    expect(at(1300)).toEqual({ index: 2, nextMs: 2200 });
    expect(at(2199).index).toBe(2);
    expect(at(2200)).toEqual({ index: 3, nextMs: null });
  });

  it("stays on the last word after the end", () => {
    expect(at(9000)).toEqual({ index: 3, nextMs: null });
  });

  it("never goes back as time goes on, in any script", () => {
    for (const passage of [text, TAMIL, "A"]) {
      const cut = wordsOf(passage);
      let before = -1;
      for (let ms = 0; ms <= 5000; ms += 50) {
        const { index } = heardWord(passage, cut, 500, 4500, ms);
        expect(index).toBeGreaterThanOrEqual(before);
        before = index;
      }
      expect(before).toBe(cut.length - 1);
    }
  });

  it("follows the text as it is after an edit", () => {
    const edited = "I am not listening";
    const cut = wordsOf(edited);
    const { index } = heardWord(edited, cut, 1000, 3100, 3000);
    expect(edited.slice(cut[index]?.start, cut[index]?.end)).toBe("listening");
  });

  it("has no word for a passage without a length", () => {
    expect(heardWord(text, words, 1000, 1000, 1000).index).toBe(-1);
  });
});

describe("the passage that is being said", () => {
  const passage = (startMs: number, endMs: number) => ({ startMs, endMs }) as Segment;
  const list = [passage(1000, 3000), passage(5000, 9000), passage(6000, 7000), passage(12000, 13000)];
  const at = (ms: number) => heardPassage(list, ms);

  it("is none before the first", () => {
    expect(at(0)).toEqual({ index: -1, nextMs: 1000 });
    expect(heardPassage([], 500)).toEqual({ index: -1, nextMs: null });
  });

  it("is the one that began last and still lasts", () => {
    expect(at(1000)).toEqual({ index: 0, nextMs: 3000 });
    expect(at(5500)).toEqual({ index: 1, nextMs: 6000 });
    expect(at(6500)).toEqual({ index: 2, nextMs: 7000 });
    // The longer one of two who spoke at once goes on.
    expect(at(8000)).toEqual({ index: 1, nextMs: 9000 });
  });

  it("stays the last one through a silence", () => {
    expect(at(4000)).toEqual({ index: 0, nextMs: 5000 });
    expect(at(10000)).toEqual({ index: 2, nextMs: 12000 });
    expect(at(99000)).toEqual({ index: 3, nextMs: null });
  });
});

describe("following what is heard", () => {
  const view = { top: 100, bottom: 500 };

  it("leaves a passage where it can be read", () => {
    expect(isComfortable({ top: 150, bottom: 250 }, view)).toBe(true);
    // Under the player, above the list, or not drawn at all.
    expect(isComfortable({ top: 380, bottom: 460 }, view)).toBe(false);
    expect(isComfortable({ top: 60, bottom: 140 }, view)).toBe(false);
    expect(isComfortable(null, view)).toBe(false);
    // One that is taller than the room counts by its start.
    expect(isComfortable({ top: 120, bottom: 900 }, view)).toBe(true);
  });

  it("knows which way a passage out of sight lies", () => {
    expect(isInView({ top: 480, bottom: 560 }, view)).toBe(true);
    expect(awayFrom({ top: 480, bottom: 560 }, view, 5, 0)).toBeNull();
    expect(awayFrom({ top: 20, bottom: 90 }, view, 5, 3)).toBe("up");
    expect(awayFrom({ top: 600, bottom: 700 }, view, 5, 3)).toBe("down");
    expect(awayFrom(null, view, 5, 40)).toBe("up");
    expect(awayFrom(null, view, 90, 40)).toBe("down");
  });
});

it("goes through the speeds and round again", () => {
  let speed = 1;
  const seen = SPEEDS.map(() => (speed = nextSpeed(speed)));
  expect(seen).toEqual([1.25, 1.5, 2, 0.75, 1]);
  expect(nextSpeed(3)).toBe(1);
});
