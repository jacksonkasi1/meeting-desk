import { Search, Undo2 } from "lucide-react";
import { type ReactNode, type Ref, useRef } from "react";
import { EditableTitle, type TitleHandle } from "@/components/editable-title";
import { PageTools } from "@/components/page-tools";
import { IconButton } from "@/components/ui/icon-button";
import { dateTime } from "@/lib/format";
import { AUDIO_LABEL, STATUS_LABEL } from "@/lib/labels";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Meeting } from "@/types";
import { CopyMenu } from "./copy-menu";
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
  /** The names of those who spoke. */
  people?: string[];
  /** All the words, whichever view is showing. */
  copyTranscript?: () => string;
}

export function TranscriptHeader({ meeting, tools, searchRef, aside, people, copyTranscript }: TranscriptHeaderProps) {
  const title = useRef<TitleHandle>(null);
  return (
    <header className="pt-6 pb-2">
      <PageTools>
        {tools?.search.open ? (
          <SearchField search={tools.search} ref={searchRef} />
        ) : (
          <>
            {tools && <Tools {...tools} />}
            <CopyMenu meetingId={meeting.id} transcript={tools ? copyTranscript : undefined} />
            <FinishReview meeting={meeting} />
            <TranscriptMenu meeting={meeting} tools={tools} onRename={() => title.current?.edit()} />
          </>
        )}
      </PageTools>
      <EditableTitle
        ref={title}
        value={meeting.title}
        onSave={(name) => attempt(() => api.renameMeeting(meeting.id, name))}
        className="mb-1.5"
      />
      <div className="flex min-h-8 items-center justify-between gap-3">
        <MeetingFacts meeting={meeting} facts={facts(meeting, tools !== null)} people={people} />
        {aside}
      </div>
    </header>
  );
}

function Tools({ onSearch, onUndo }: HeaderTools) {
  return (
    <>
      {onUndo && (
        <IconButton label="Undo" shortcut="⌘Z" onClick={onUndo}>
          <Undo2 />
        </IconButton>
      )}
      <IconButton label="Find in transcript" shortcut="⌘F" onClick={onSearch}>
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
  const found = [dateTime(createdAtMs), ];
  if (status === "completed") found.push(STATUS_LABEL.completed);
  if (hasTranscript && (audioState === "disposed" || audioState === "key_lost")) {
    found.push(AUDIO_LABEL[audioState]);
  }
  return found;
}
