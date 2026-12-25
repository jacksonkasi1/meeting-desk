import { CalendarDays } from "lucide-react";
import { openMeeting } from "@/features/meetings/open-meeting";
import { meetingFacts, time } from "@/lib/format";
import type { MeetingListItem } from "@/types";

/** The meetings of one day, the earliest first. Choosing one opens it. */
export function DayMeetings({ items }: { items: MeetingListItem[] }) {
  if (items.length === 0) {
    return (
      <div className="pt-6 text-label text-muted">
        <CalendarDays aria-hidden strokeWidth={1.75} className="mb-3 size-4.5" />
        <p>No meetings on this day</p>
      </div>
    );
  }
  return (
    <ul className="-mx-2 flex flex-col gap-0.5 pt-3">
      {items.map(({ meeting }) => (
        <li
          key={meeting.id}
          className="relative flex items-start gap-2.5 rounded-card px-2 py-2 transition-colors hover:bg-hover has-[button:active]:bg-press"
        >
          <span className="w-14 shrink-0 pt-px text-right text-micro whitespace-nowrap text-muted tabular-nums">
            {time(meeting.createdAtMs)}
          </span>
          <div className="min-w-0 flex-1 border-l-2 border-line pl-2">
            <button
              type="button"
              onClick={() => openMeeting(meeting)}
              className="block max-w-full truncate text-left text-caption font-medium after:absolute after:inset-0 after:rounded-card focus-visible:outline-none focus-visible:after:outline-2 focus-visible:after:-outline-offset-2 focus-visible:after:outline-focus"
            >
              {meeting.title}
            </button>
            <p className="truncate text-micro text-muted tabular-nums">{meetingFacts(meeting).join(" · ")}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}
