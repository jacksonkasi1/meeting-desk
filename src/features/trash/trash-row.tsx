import { useState } from "react";
import { Button } from "@/components/ui/button";
import { date, meetingFacts, plural } from "@/lib/format";
import { ROW } from "@/lib/row-styles";
import { restore } from "@/stores/trash";
import type { TrashedMeeting } from "@/types";

/** A deleted meeting: the day it was deleted, how long it stays, and both ways out. */
export function TrashRow({ item, onDelete }: { item: TrashedMeeting; onDelete: () => void }) {
  const { meeting, trashedAtMs, daysLeft } = item;
  const { title } = meeting;
  const [busy, setBusy] = useState(false);
  const left = daysLeft > 0 ? `${plural(daysLeft, "day")} left` : "Will be deleted soon";
  const day = date(trashedAtMs);
  const putBack = async () => {
    setBusy(true);
    await restore([meeting]);
    setBusy(false);
  };
  return (
    <li aria-label={title} className={ROW}>
      <time title={`Deleted ${day}`} className="w-time shrink-0 self-start pt-0.5 text-caption whitespace-nowrap text-muted tabular-nums">
        {day}
      </time>
      <div className="min-w-0 flex-1">
        <p className="truncate text-body font-medium">{title}</p>
        <p className="truncate text-caption text-muted tabular-nums">
          {[left, ...meetingFacts(meeting)].join(" · ")}
        </p>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <Button size="sm" disabled={busy} aria-label={`Restore ${title}`} onClick={() => void putBack()}>
          Restore
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          aria-label={`Delete ${title} forever`}
          onClick={onDelete}
        >
          Delete Forever…
        </Button>
      </div>
    </li>
  );
}
