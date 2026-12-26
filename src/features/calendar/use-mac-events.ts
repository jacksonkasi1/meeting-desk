import { useEffect, useState } from "react";
import { useAccess } from "@/hooks/use-access";
import { api } from "@/services/api";
import { useMacCalendar } from "@/stores/mac-calendar";
import type { CalendarEvent, MicPermission } from "@/types";

/** What was read for one day. `failed` when the Calendar gave no answer. */
interface Read {
  day: number;
  events: CalendarEvent[];
  failed: boolean;
}

export interface MacEvents {
  /** A person asked for the events of the Mac's Calendar. */
  on: boolean;
  /** What macOS allows. Null until it has said. */
  permission: MicPermission | null;
  /** Null until those of this day are known. */
  events: CalendarEvent[] | null;
  failed: boolean;
  /** After macOS was asked. */
  refresh: () => Promise<void>;
}

/** From the first moment of the day to the first of the next. */
const span = (day: number): [number, number] => [new Date(day).setHours(0, 0, 0, 0), new Date(day).setHours(24, 0, 0, 0)];

/**
 * The events the Calendar of this Mac has on a day, if a person turned that
 * on and macOS allows it. They are read again when the window comes back,
 * because they change in another app, and they are held nowhere but here.
 */
export function useMacEvents(day: number): MacEvents {
  const on = useMacCalendar();
  const { permission, refresh } = useAccess("calendar", on);
  const allowed = on && permission === "granted";
  const [read, setRead] = useState<Read | null>(null);
  useEffect(() => {
    if (!allowed) return;
    let wanted = true;
    const load = () =>
      void api.calendarEvents(...span(day)).then(
        (events) => wanted && setRead({ day, events, failed: false }),
        () => wanted && setRead({ day, events: [], failed: true }),
      );
    load();
    window.addEventListener("focus", load);
    return () => {
      wanted = false;
      window.removeEventListener("focus", load);
    };
  }, [allowed, day]);
  const known = allowed && read?.day === day ? read : null;
  return { on, permission, events: known?.events ?? null, failed: known?.failed ?? false, refresh };
}
