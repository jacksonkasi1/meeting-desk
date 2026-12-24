import type { MeetingPart } from "@/types";

export interface Transform {
  label: string;
  /** What the Assistant is asked about the selected words, or about "the summary". */
  ask?: (what: string) => string;
}

/** The first ones are offered at once, the others after a click. */
export const TRANSFORMS: Transform[][] = [
  [
    { label: "Polish", ask: (what) => `Polish ${what}` },
    { label: "More professional", ask: (what) => `Rewrite ${what} in a more professional tone` },
    { label: "More casual", ask: (what) => `Rewrite ${what} in a more casual tone` },
  ],
  [
    { label: "Shorter", ask: (what) => `Shorten ${what}` },
    { label: "Fix grammar", ask: (what) => `Fix the grammar in ${what}` },
    { label: "Translate into Tamil", ask: (what) => `Translate ${what} into Tamil` },
    // Only another form for the same words, so nobody has to be asked.
    { label: "As a checklist" },
  ],
];

/** Says what is meant, for the words are also read in the conversation. */
export const WHOLE: Record<Exclude<MeetingPart, "transcript">, string> = { notes: "all my notes", summary: "the summary" };
