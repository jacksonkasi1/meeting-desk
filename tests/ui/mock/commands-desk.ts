import type { CalendarEvent } from "@/types";
import type { Commands } from "./backend";
import { fail } from "./fail";

const HOUR = 3_600_000;

/** What the Calendar of the Mac has on every day: one without a time, and two with one. */
function eventsOn(fromMs: number): CalendarEvent[] {
  const at = (hour: number) => fromMs + hour * HOUR;
  return [
    { title: "Offsite week", startsAtMs: fromMs, endsAtMs: at(24), allDay: true },
    { title: "Weekly sync with the vendor", startsAtMs: at(10), endsAtMs: at(10.5), allDay: false },
    { title: "Budget review with finance and the regional leads", startsAtMs: at(14), endsAtMs: at(15), allDay: false },
    { title: "", startsAtMs: at(15.5), endsAtMs: at(16), allDay: false },
  ];
}

/** The window itself, and the Calendar of the Mac. */
export const deskCommands: Commands = {
  window_full_screen: (state) => state.fullScreen,
  calendar_permission: (state) => state.calendarPermission,
  request_calendar_permission: (state) => (state.calendarPermission = "granted"),
  open_calendar_settings: () => null,
  calendar_events: (state, { fromMs }) => {
    if (!state.settings.macCalendar) fail("invalid_state", "The Calendar of this Mac is not shown.");
    if (state.calendarPermission !== "granted") fail("permission_denied", "Meeting Desk may not read the Calendar of this Mac.");
    return eventsOn(fromMs);
  },
};
