import { useCallback, useMemo } from "react";
import { Highlight } from "@/components/highlight";
import type { Range } from "@/lib/find";
import type { Segment } from "@/types";
import { useHeard } from "./use-heard";
import { heardWord, wordsOf } from "./words";

interface HeardTextProps {
  segment: Segment;
  ranges: Range[];
  current?: number;
}

/**
 * The words of the passage that is being heard, with the one being said
 * marked. Only this is drawn again as the word moves on.
 */
export function HeardText({ segment, ranges, current }: HeardTextProps) {
  const { text, language, startMs, endMs } = segment;
  const words = useMemo(() => wordsOf(text, language), [text, language]);
  const read = useCallback(
    (positionMs: number) => {
      const { index, nextMs } = heardWord(text, words, startMs, endMs, positionMs);
      return { value: index, nextMs };
    },
    [text, words, startMs, endMs],
  );
  const index = useHeard(read, -1);
  return <Highlight text={text} ranges={ranges} current={current} heard={words[index]} />;
}
