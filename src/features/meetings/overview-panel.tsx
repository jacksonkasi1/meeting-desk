import { ArrowUpRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { dateTime, duration } from "@/lib/format";
import type { Meeting } from "@/types";
import { MeetingOverview } from "./meeting-overview";
import { openMeeting } from "./open-meeting";

/** Beside the meeting list on wide windows. Scrolls independently. */
export function OverviewPanel({ meeting }: { meeting: Meeting | undefined }) {
  return (
    <aside
      aria-label="Overview"
      className="hidden h-full w-overview shrink-0 flex-col border-l border-line bg-preview @4xl:flex"
    >
      {meeting ? (
        <>
          <div className="shrink-0 px-6 pt-6 pb-4">
            <h2 className="text-heading font-semibold leading-snug break-words">{meeting.title}</h2>
            <p className="mt-1.5 text-caption text-muted tabular-nums">
              {subtitle(meeting)}
            </p>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-6">
            <MeetingOverview key={meeting.id} meeting={meeting} />
          </div>
          <div className="shrink-0 border-t border-line px-6 py-3">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => openMeeting(meeting)}
              className="w-full justify-between px-2.5 text-muted hover:text-ink"
            >
              <span>Open transcript</span>
              <ArrowUpRight className="size-3.5" />
            </Button>
          </div>
        </>
      ) : (
        <div className="p-6">
          <p className="text-label text-muted">Select or hover a meeting to preview it here.</p>
        </div>
      )}
    </aside>
  );
}

function subtitle({ createdAtMs, durationMs }: Meeting): string {
  const parts = [dateTime(createdAtMs)];
  if (durationMs > 0) parts.push(duration(durationMs));
  return parts.join(" · ");
}
