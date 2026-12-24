import { ArrowUpRight } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { ResizeHandle } from "@/components/ui/resize-handle";
import { useResizable } from "@/hooks/use-resizable";
import { dateTime, duration } from "@/lib/format";
import type { Meeting } from "@/types";
import { MeetingOverview } from "./meeting-overview";
import { openMeeting } from "./open-meeting";

const WIDTH = { key: "preview-width", initial: 300, min: 240, max: 440, side: "left" } as const;

/** Beside the meeting list on wide windows. Scrolls independently. Stays, but is empty, where no meeting is listed. */
export function OverviewPanel({ meeting }: { meeting: Meeting | undefined }) {
  const { width, handle } = useResizable(WIDTH);
  return (
    <aside
      aria-label="Overview"
      className="relative hidden h-full shrink-0 flex-col border-l border-line bg-preview @4xl/meetings:flex"
      style={{ width }}
    >
      <ResizeHandle label="Width of the preview" {...handle} />
      {meeting && (
        <>
          <header className="flex shrink-0 items-start gap-2 pt-5 pr-3 pb-4 pl-6">
            <div className="min-w-0 flex-1 pt-1">
              <h2 className="line-clamp-3 text-heading leading-snug font-semibold break-words">{meeting.title}</h2>
              <p className="mt-1 text-caption text-muted tabular-nums">{subtitle(meeting)}</p>
            </div>
            <IconButton label="Open meeting" shortcut="Return" onClick={() => openMeeting(meeting)}>
              <ArrowUpRight />
            </IconButton>
          </header>
          <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-6">
            <MeetingOverview key={meeting.id} meeting={meeting} />
          </div>
        </>
      )}
    </aside>
  );
}

function subtitle({ createdAtMs, durationMs }: Meeting): string {
  const parts = [dateTime(createdAtMs)];
  if (durationMs > 0) parts.push(duration(durationMs));
  return parts.join(" · ");
}
