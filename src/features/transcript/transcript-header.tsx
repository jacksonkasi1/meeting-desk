import { Copy, History, Search, Undo2 } from "lucide-react";
import type { ReactNode, Ref } from "react";
import { BackToMeetings } from "@/components/back-to-meetings";
import { EditableTitle } from "@/components/editable-title";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { MoveToFolder } from "@/features/folders/move-to-folder";
import { dateTime, meetingFacts } from "@/lib/format";
import { AUDIO_LABEL, STATUS_LABEL } from "@/lib/labels";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Meeting } from "@/types";
import { FinishReview } from "./finish-review";
import { SearchField } from "./search-field";
import { TranscriptMenu } from "./transcript-menu";
import type { TranscriptSearch } from "./use-search";

interface TranscriptHeaderProps {
  meeting: Meeting;
  /** Null until there is a transcript to search and edit. */
  tools: {
    search: TranscriptSearch;
    canUndo: boolean;
    onUndo: () => void;
    onCopy: () => void;
    onHistory: () => void;
    onEditSpeakers: (() => void) | null;
  } | null;
  searchRef?: Ref<HTMLInputElement>;
  /** Shown at the end of the line with the date. */
  aside?: ReactNode;
}

export function TranscriptHeader({ meeting, tools, searchRef, aside }: TranscriptHeaderProps) {
  return (
    <header className="pt-8 pb-3">
      <div className="flex h-9 items-center justify-between gap-3">
        <BackToMeetings />
        {tools?.search.open ? (
          <SearchField search={tools.search} ref={searchRef} />
        ) : (
          <div className="flex shrink-0 items-center gap-1.5">
            {tools && <Tools {...tools} />}
            <FinishReview meeting={meeting} />
            <TranscriptMenu meeting={meeting} />
          </div>
        )}
      </div>
      <EditableTitle
        value={meeting.title}
        onSave={(title) => attempt(() => api.renameMeeting(meeting.id, title))}
        className="mt-3 mb-1.5"
      />
      <div className="flex min-h-8 flex-wrap items-center justify-between gap-x-4 gap-y-1.5">
        <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
          <p className="min-w-0 text-label text-muted">{facts(meeting, tools !== null).join(" · ")}</p>
          <span aria-hidden className="text-muted/50">·</span>
          <MoveToFolder meeting={meeting} openFolder={null} alwaysShow />
        </div>
        {aside}
      </div>
    </header>
  );
}

function Tools(props: NonNullable<TranscriptHeaderProps["tools"]>) {
  const { search, canUndo, onUndo, onCopy, onHistory, onEditSpeakers } = props;
  return (
    <>
      {canUndo && (
        <IconButton label="Undo" hint="Undo, ⌘Z" onClick={onUndo}>
          <Undo2 />
        </IconButton>
      )}
      <IconButton label="Copy transcript" hint="Copy full transcript" onClick={onCopy}>
        <Copy />
      </IconButton>
      <IconButton label="Version history" hint="Version history" onClick={onHistory}>
        <History />
      </IconButton>
      <IconButton label="Search" hint="Search, ⌘F" onClick={search.show}>
        <Search />
      </IconButton>
      {onEditSpeakers && <Button onClick={onEditSpeakers}>Edit Speakers</Button>}
    </>
  );
}

/**
 * The audio is mentioned only once it is gone. A banner reports trouble, and a
 * meeting without a transcript explains itself below.
 */
function facts(meeting: Meeting, hasTranscript: boolean): string[] {
  const { createdAtMs, status, audioState } = meeting;
  const found = [dateTime(createdAtMs), ...meetingFacts(meeting)];
  if (status === "completed") found.push(STATUS_LABEL.completed);
  if (hasTranscript && (audioState === "disposed" || audioState === "key_lost")) {
    found.push(AUDIO_LABEL[audioState]);
  }
  return found;
}
