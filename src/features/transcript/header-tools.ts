import type { Transcript } from "@/types";
import type { TranscriptSearch } from "./use-search";

interface Searching {
  search: TranscriptSearch;
  onSearch: () => void;
}

/** The buttons of the header. Copying is one menu for all three texts (`CopyMenu`). */
export interface HeaderTools extends Searching {
  onUndo?: () => void;
  /** These two are in the "…" menu. */
  onHistory?: () => void;
  onEditSpeakers?: () => void;
}

type Editing = Searching & Required<Pick<HeaderTools, "onUndo" | "onHistory" | "onEditSpeakers">>;

export function transcriptTools(transcript: Transcript, tools: Editing): HeaderTools {
  return {
    ...tools,
    onUndo: transcript.canUndo ? tools.onUndo : undefined,
    // There is nobody to rename when no speakers were identified.
    onEditSpeakers: transcript.speakers.length > 0 ? tools.onEditSpeakers : undefined,
  };
}
