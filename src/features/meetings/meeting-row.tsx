import { Ellipsis } from "lucide-react";
import { memo } from "react";
import { Highlight } from "@/components/highlight";
import { InlineName } from "@/components/inline-name";
import { SelectTile } from "@/components/select-tile";
import { StatusLabel } from "@/components/status-label";
import { ActionMenu } from "@/components/ui/action-menu";
import type { MenuGroups } from "@/components/ui/menu-items";
import { Button } from "@/components/ui/button";
import { MoveToFolder } from "@/features/folders/move-to-folder";
import { cn } from "@/lib/cn";
import { findRanges, matcher } from "@/lib/find";
import { meetingFacts, percent, plural, time } from "@/lib/format";
import { ROW, ROW_ACTION, ROW_BUTTON } from "@/lib/row-styles";
import { api } from "@/services/api";
import { useMeetingJob } from "@/stores/jobs";
import type { Meeting, MeetingListItem } from "@/types";
import { useFilters } from "./filters";
import { openMeeting } from "./open-meeting";

interface MeetingRowProps {
  item: MeetingListItem;
  query: string;
  /** Shown in the preview beside the list. */
  previewed: boolean;
  picked: boolean;
  /** Some meeting is selected. */
  selecting: boolean;
  renaming: boolean;
  onRenamed: () => void;
  actionsFor: (id: string) => MenuGroups;
}

export const MeetingRow = memo(function MeetingRow(props: MeetingRowProps) {
  const { item, query, previewed, picked, selecting, renaming, onRenamed, actionsFor } = props;
  const openFolder = useFilters((s) => s.folderId);
  const { meeting, matchExcerpt, matchCount } = item;
  const { id, title } = meeting;
  const facts = [...meetingFacts(meeting), ...(meeting.origin === "imported" ? ["Imported"] : [])];
  const pattern = matcher(query);

  return (
    <li
      data-meeting={id}
      className={cn(ROW, previewed && "@4xl/meetings:bg-subtle", picked && "bg-accent-soft hover:bg-accent-soft")}
    >
      <SelectTile
        time={time(meeting.createdAtMs)}
        label={`Select ${title}`}
        checked={picked}
        selecting={selecting}
      />
      <div className="min-w-0 flex-1">
        {renaming ? (
          <InlineName
            label="Meeting title"
            value={title}
            onSave={(next) => api.renameMeeting(id, next)}
            onClose={onRenamed}
          />
        ) : (
          <button
            type="button"
            data-nav-item
            onClick={() => openMeeting(meeting, matchCount > 0 ? query : undefined)}
            className={ROW_BUTTON}
          >
            <Highlight text={title} ranges={findRanges(title, pattern)} />
          </button>
        )}
        {facts.length > 0 && <p className="truncate text-caption text-muted tabular-nums">{facts.join(" · ")}</p>}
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
        <ActionMenu
          groups={() => actionsFor(id)}
          trigger={
            <Button variant="ghost" aria-label={`More actions for ${title}`} className={cn(ROW_ACTION, "px-0")}>
              <Ellipsis />
            </Button>
          }
        />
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
