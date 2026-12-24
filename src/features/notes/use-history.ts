import { useState } from "react";
import type { EditedBlock } from "@/lib/note-blocks";

export interface Caret {
  key: string;
  start: number;
  end: number;
}

interface Moment {
  blocks: EditedBlock[];
  caret: Caret | null;
}

const MAX = 200;
/** A pause this long starts a new step. */
const PAUSE_MS = 1000;

function makeHistory() {
  let past: Moment[] = [];
  let future: Moment[] = [];
  let typedAt = 0;
  return {
    /** Remembers how it was before a change. Typing without a pause is one step. */
    record(before: Moment, typing: boolean) {
      const now = Date.now();
      if (!typing || future.length > 0 || past.length === 0 || now - typedAt > PAUSE_MS) {
        past = [...past, before].slice(-MAX);
      }
      future = [];
      typedAt = typing ? now : 0;
    },
    undo(now: Moment): Moment | undefined {
      const before = past.pop();
      if (before) future.push(now);
      typedAt = 0;
      return before;
    },
    redo(now: Moment): Moment | undefined {
      const after = future.pop();
      if (after) past.push(now);
      typedAt = 0;
      return after;
    },
  };
}

/**
 * Undo for the notes as a whole. A text field's own undo knows neither
 * pictures nor the text on their other side.
 */
export const useHistory = () => useState(makeHistory)[0];
