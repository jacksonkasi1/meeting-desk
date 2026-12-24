import { useEffect, useState } from "react";
import { onFloat } from "@/services/float";
import type { DictationWords } from "@/types";

const NONE = { settled: "", partial: "" };

/** What was heard so far in this dictation. Only in memory. */
export function useWords(id: number): Pick<DictationWords, "settled" | "partial"> {
  const [words, setWords] = useState<DictationWords | null>(null);
  useEffect(() => onFloat("dictation-words", setWords), []);
  return words?.id === id ? words : NONE;
}
