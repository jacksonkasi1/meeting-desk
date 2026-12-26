import { ChevronLeft, ChevronRight } from "lucide-react";
import { useState } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { date, dayName } from "@/lib/format";
import { useCalendar } from "@/stores/calendar";
import { DayMeetings } from "./day-meetings";
import { dayOf, shiftDay } from "./days";
import { MacEvents } from "./mac-events";
import { useDays } from "./use-days";
import { WeekStrip } from "./week-strip";

const month = new Intl.DateTimeFormat(undefined, { month: "long", year: "numeric" });
const STEP = "size-titlebar text-muted hover:text-ink [&_svg]:size-4";

/**
 * The meetings that are in the app, by their day: a month and year, one week
 * of days, and the chosen day with what was recorded on it. Below them stand
 * the events of the Calendar of this Mac, once a person has asked for them.
 */
export function CalendarPanel() {
  const day = useCalendar((s) => s.day);
  const setDay = useCalendar((s) => s.setDay);
  const days = useDays();
  // The day the panel opened on.
  const [today] = useState(() => dayOf(Date.now()));
  return (
    <aside aria-label="Calendar" className="flex h-full w-calendar flex-col border-l border-line px-5 pb-4">
      <div className="flex shrink-0 items-center gap-0.5 pt-3">
        <h2 aria-live="polite" className="min-w-0 flex-1 truncate text-body font-semibold tracking-tight">
          {month.format(day)}
        </h2>
        <IconButton label="Previous week" onClick={() => setDay(shiftDay(day, -7))} className={STEP}>
          <ChevronLeft />
        </IconButton>
        <IconButton label="Next week" onClick={() => setDay(shiftDay(day, 7))} className={STEP}>
          <ChevronRight />
        </IconButton>
      </div>
      <div className="shrink-0 border-b border-line pt-4 pb-3">
        <WeekStrip day={day} today={today} countOn={(at) => days?.get(at)?.length ?? 0} onChoose={setDay} />
      </div>
      <h3 className="flex shrink-0 items-baseline gap-2 pt-5">
        <span className="text-body font-semibold">{dayName(day)}</span>
        <span className="text-micro font-normal text-muted">{date(day)}</span>
      </h3>
      <div className="-mx-5 min-h-0 flex-1 overflow-y-auto px-5">
        {days && <DayMeetings items={days.get(day) ?? []} />}
        <div className="mt-5 border-t border-line pt-4">
          <MacEvents day={day} />
        </div>
      </div>
    </aside>
  );
}
