import { formatSummary } from "@/features/summary/format-summary";
import { copyText } from "@/services/clipboard";
import type { Summary, Transcript } from "@/types";
import { formatTranscript } from "./format-transcript";
import type { TranscriptSearch } from "./use-search";

/** The buttons of the header. What is null does not apply to what is showing. */
export interface HeaderTools {
  search: TranscriptSearch;
  onSearch: () => void;
  copy: { what: "summary" | "transcript" | "notes"; run: () => void } | null;
  onUndo: (() => void) | null;
  onHistory: (() => void) | null;
  onEditSpeakers: (() => void) | null;
}

type Searching = Pick<HeaderTools, "search" | "onSearch">;

export function summaryTools(title: string, summary: Summary | null, searching: Searching): HeaderTools {
  const copy = summary && {
    what: "summary" as const,
    run: () => void copyText(formatSummary(title, summary), "Summary copied"),
  };
  return { ...searching, copy, onUndo: null, onHistory: null, onEditSpeakers: null };
}

export function notesTools(notes: string, searching: Searching): HeaderTools {
  const copy = notes
    ? { what: "notes" as const, run: () => void copyText(notes, "Notes copied") }
    : null;
  return { ...searching, copy, onUndo: null, onHistory: null, onEditSpeakers: null };
}

type Editing = Searching & { onUndo: () => void; onHistory: () => void; onEditSpeakers: () => void };

export function transcriptTools(transcript: Transcript, tools: Editing): HeaderTools {
  return {
    ...tools,
    copy: {
      what: "transcript",
      run: () => void copyText(formatTranscript(transcript), "Transcript copied"),
    },
    onUndo: transcript.canUndo ? tools.onUndo : null,
    // There is nobody to rename when no speakers were identified.
    onEditSpeakers: transcript.speakers.length > 0 ? tools.onEditSpeakers : null,
  };
}
