import { History } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Popover } from "@/components/ui/popover";
import { useAction } from "@/hooks/use-action";
import { dateTime } from "@/lib/format";
import { notifyDone } from "@/stores/brief";
import { restoreSummary } from "@/stores/summary-text";
import { useSummaryInfo } from "@/stores/text-sources";
import { ROUND } from "./round";

/** Earlier summaries of a meeting, each of which can be brought back. */
export function HistoryButton({ meetingId }: { meetingId: string }) {
  const versions = useSummaryInfo((s) => s[meetingId]?.versions);
  const [open, setOpen] = useState(false);
  const { busy, run } = useAction();
  if (!versions?.length) return null;
  const restore = async (id: number) => {
    await run(async () => {
      await restoreSummary(meetingId, id);
      notifyDone("Brought back");
    });
    setOpen(false);
  };
  return (
    <Popover
      label="Earlier summaries"
      open={open}
      onOpenChange={setOpen}
      align="end"
      className="w-80 p-2"
      trigger={
        <IconButton label="Earlier summaries" className={ROUND}>
          <History />
        </IconButton>
      }
    >
      <h3 className="px-2 pt-1 pb-2 text-label font-medium">Earlier summaries</h3>
      <ul className="max-h-list space-y-1 overflow-y-auto">
        {versions.map(({ id, atMs, edited, opening }) => (
          <li key={id} className="flex items-center gap-2 rounded-control px-2 py-1.5 hover:bg-hover">
            <div className="min-w-0 flex-1">
              <p className="truncate text-label">{opening || "Empty"}</p>
              <p className="text-caption text-muted">
                {edited ? "Edited by you" : "As written"}, {dateTime(atMs)}
              </p>
            </div>
            <Button size="sm" disabled={busy} onClick={() => void restore(id)}>
              Bring back
            </Button>
          </li>
        ))}
      </ul>
    </Popover>
  );
}
