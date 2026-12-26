import { Mic } from "lucide-react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { PermissionNote } from "@/features/recording/permission-note";
import { time } from "@/lib/format";
import { askFor } from "@/services/access";
import { showMacCalendar } from "@/stores/mac-calendar";
import { recordNamed } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { attempt } from "@/stores/toasts";
import type { CalendarEvent } from "@/types";
import { useMacEvents } from "./use-mac-events";

/**
 * What the Calendar of this Mac has on the chosen day, under the meetings of
 * the app. Until a person asks for it, one quiet line offers it. The events
 * are only read: a recording can take the name of one, and nothing else is
 * done with them.
 */
export function MacEvents({ day }: { day: number }) {
  const { on, permission, events, failed, refresh } = useMacEvents(day);
  if (!on) return <Offer />;
  if (permission && permission !== "granted") {
    const request = async () => {
      await attempt(() => askFor("calendar"));
      await refresh();
    };
    return <PermissionNote access="calendar" permission={permission} onRequest={() => void request()} />;
  }
  if (!events) return null;
  return (
    <section aria-label="From your Calendar">
      <h4 className="text-micro font-medium text-muted">From your Calendar</h4>
      {failed && <p className="pt-2 text-label text-muted">Your Calendar could not be read.</p>}
      {!failed && events.length === 0 && <p className="pt-2 text-label text-muted">No events on this day</p>}
      <ul className="-mx-2 flex flex-col gap-0.5 pt-1.5">
        {events.map((event, index) => (
          <EventRow key={`${event.startsAtMs}-${index}`} event={event} day={day} />
        ))}
      </ul>
    </section>
  );
}

function Offer() {
  return (
    <div className="text-label text-muted">
      <p>The events of your Mac's Calendar can be listed here. They are only read, and stay on this Mac.</p>
      <Button size="sm" onClick={() => void showMacCalendar()} className="mt-2.5 border border-line bg-transparent hover:bg-hover">
        Show Calendar Events
      </Button>
    </div>
  );
}

/** One event: when, what it is called, and a button that records under its name. */
function EventRow({ event, day }: { event: CalendarEvent; day: number }) {
  const recording = useRecording((s) => s.steady !== null);
  const title = event.title || "Untitled event";
  // One that began on a day before has no time of its own on this one.
  const timed = !event.allDay && event.startsAtMs >= new Date(day).setHours(0, 0, 0, 0);
  return (
    <li className="group/event flex min-h-9 items-center gap-2.5 rounded-card px-2 py-1 transition-colors hover:bg-hover">
      <span className="w-14 shrink-0 text-right text-micro whitespace-nowrap text-muted tabular-nums">
        {timed ? time(event.startsAtMs) : "All day"}
      </span>
      <p className="line-clamp-2 min-w-0 flex-1 border-l-2 border-accent-soft pl-2 text-caption font-medium break-words">{title}</p>
      {!recording && (
        <IconButton
          label={`Record ${title}`}
          hint="Record with this name"
          onClick={() => recordNamed(event.title)}
          // It takes its room only when it can be used, so a long name has the whole line.
          className="h-7 w-0 shrink-0 overflow-hidden text-muted opacity-0 group-hover/event:w-7 group-hover/event:opacity-100 focus-visible:w-7 focus-visible:opacity-100 [&_svg]:size-4"
        >
          <Mic />
        </IconButton>
      )}
    </li>
  );
}
