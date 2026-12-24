import { FileAudio, FileText } from "lucide-react";
import { memo } from "react";
import { Highlight } from "@/components/highlight";
import { IconTile } from "@/components/icon-tile";
import { StatusLabel } from "@/components/status-label";
import { MoveToFolder } from "@/features/folders/move-to-folder";
import { cn } from "@/lib/cn";
import { findRanges, matcher } from "@/lib/find";
import { meetingFacts, percent, plural, time } from "@/lib/format";
import { ROW, ROW_BUTTON } from "@/lib/row-styles";
import { useMeetingJob } from "@/stores/jobs";
import type { Meeting, MeetingListItem } from "@/types";
import { useFilters } from "./filters";
import { MeetingMenu } from "./meeting-menu";
import { openMeeting } from "./open-meeting";

interface MeetingRowProps {
  item: MeetingListItem;
  query: string;
  selected?: boolean;
}

export const MeetingRow = memo(function MeetingRow({ item, query, selected = false }: MeetingRowProps) {
  const openFolder = useFilters((s) => s.folderId);
  const { meeting, matchExcerpt, matchCount } = item;
  const facts = [time(meeting.createdAtMs), ...meetingFacts(meeting)];
  const pattern = matcher(query);

  return (
    <li
      data-meeting={meeting.id}
      data-selected={selected || undefined}
      className={cn(ROW, selected && "bg-subtle hover:bg-hover")}
    >
      <IconTile icon={meeting.origin === "imported" ? FileAudio : FileText} />
      <div className="min-w-0 flex-1">
        <button
          type="button"
          data-nav-item
          onClick={() => openMeeting(meeting, matchCount > 0 ? query : undefined)}
          className={ROW_BUTTON}
        >
          <Highlight text={meeting.title} ranges={findRanges(meeting.title, pattern)} />
        </button>
        <p className="mt-0.5 truncate text-caption text-muted tabular-nums">{facts.join(" · ")}</p>
        {matchExcerpt && (
          <p className="mt-1 line-clamp-2 text-caption text-muted">
            <Highlight text={matchExcerpt} ranges={findRanges(matchExcerpt, pattern)} />
            {matchCount > 1 && ` (${plural(matchCount, "match", "matches")})`}
          </p>
        )}
      </div>
      <div className="flex shrink-0 items-center">
        <OpenStatus meeting={meeting} />
        <MoveToFolder meeting={meeting} openFolder={openFolder} />
        <MeetingMenu item={item} />
      </div>
    </li>
  );
});

/** Says nothing about a finished meeting: only what is under way or needs a person. */
function OpenStatus({ meeting: { id, status } }: { meeting: Meeting }) {
  const progress = useMeetingJob(id)?.progress ?? null;
  if (status === "ready" || status === "completed") return null;
  return (
    <span className="flex shrink-0 items-center gap-1.5 pr-1 text-caption text-muted tabular-nums">
      <StatusLabel status={status} />
      {status === "processing" && progress !== null && percent(progress)}
    </span>
  );
}
