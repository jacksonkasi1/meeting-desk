import type { Transcript } from "@/types";
import { formatTranscript } from "./format-transcript";
import type { TranscriptSearch } from "./use-search";

interface Searching {
  search: TranscriptSearch;
  onSearch: () => void;
}

/** The buttons of the header. My thoughts and Summary have their own Copy below the text. */
export interface HeaderTools extends Searching {
  copy?: () => string;
  onUndo?: () => void;
  /** These two are in the "…" menu. */
  onHistory?: () => void;
  onEditSpeakers?: () => void;
}

type Editing = Searching & Required<Pick<HeaderTools, "onUndo" | "onHistory" | "onEditSpeakers">>;

export function transcriptTools(transcript: Transcript, tools: Editing): HeaderTools {
  return {
    ...tools,
    copy: () => formatTranscript(transcript),
    onUndo: transcript.canUndo ? tools.onUndo : undefined,
    // There is nobody to rename when no speakers were identified.
    onEditSpeakers: transcript.speakers.length > 0 ? tools.onEditSpeakers : undefined,
  };
}
