import { Search, Undo2 } from "lucide-react";
import { type ReactNode, type Ref, useRef } from "react";
import { BackToMeetings } from "@/components/back-to-meetings";
import { EditableTitle, type TitleHandle } from "@/components/editable-title";
import { CopyButton } from "@/components/ui/copy-button";
import { IconButton } from "@/components/ui/icon-button";
import { AssistantButton } from "@/features/assistant/assistant-button";
import { dateTime, meetingFacts } from "@/lib/format";
import { AUDIO_LABEL, STATUS_LABEL } from "@/lib/labels";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Meeting } from "@/types";
import { FinishReview } from "./finish-review";
import type { HeaderTools } from "./header-tools";
import { MeetingFacts } from "./meeting-facts";
import { SearchField } from "./search-field";
import { TranscriptMenu } from "./transcript-menu";

interface TranscriptHeaderProps {
  meeting: Meeting;
  /** Null until there is a transcript to search and edit. */
  tools: HeaderTools | null;
  searchRef?: Ref<HTMLInputElement>;
  /** Shown at the end of the line with the date. */
  aside?: ReactNode;
}

export function TranscriptHeader({ meeting, tools, searchRef, aside }: TranscriptHeaderProps) {
  const title = useRef<TitleHandle>(null);
  return (
    <header className="pt-4 pb-1.5">
      <div className="flex h-9 items-center justify-between gap-3">
        <BackToMeetings />
        {tools?.search.open ? (
          <SearchField search={tools.search} ref={searchRef} />
        ) : (
          <div className="flex shrink-0 items-center gap-0.5">
            {tools && <Tools {...tools} />}
            <FinishReview meeting={meeting} />
            <AssistantButton />
            <TranscriptMenu meeting={meeting} tools={tools} onRename={() => title.current?.edit()} />
          </div>
        )}
      </div>
      <EditableTitle
        ref={title}
        value={meeting.title}
        onSave={(name) => attempt(() => api.renameMeeting(meeting.id, name))}
        className="mt-1 mb-0.5"
      />
      <div className="flex min-h-8 items-center justify-between gap-3">
        <MeetingFacts meeting={meeting} facts={facts(meeting, tools !== null)} />
        {aside}
      </div>
    </header>
  );
}

function Tools({ onSearch, copy, onUndo }: HeaderTools) {
  return (
    <>
      {onUndo && (
        <IconButton label="Undo" shortcut="⌘Z" onClick={onUndo}>
          <Undo2 />
        </IconButton>
      )}
      {copy && <CopyButton label="Copy transcript" text={copy} />}
      <IconButton label="Search" shortcut="⌘F" onClick={onSearch}>
        <Search />
      </IconButton>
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
