import { useEffect, useState } from "react";
import { startOfDay } from "@/lib/format";

/**
 * When today began. Changes at midnight, so that what says "Today" and
 * "Yesterday" is drawn again in a window that stays open overnight.
 */
export function useDay(): number {
  const [day, setDay] = useState(() => startOfDay(Date.now()));
  useEffect(() => {
    // The next day, also when the clocks change tonight.
    const next = startOfDay(day + 36 * 3_600_000);
    const timer = setTimeout(() => setDay(startOfDay(Date.now())), Math.max(next - Date.now(), 0) + 1000);
    // A Mac that slept does not count the time it was asleep.
    const woke = () => setDay(startOfDay(Date.now()));
    document.addEventListener("visibilitychange", woke);
    window.addEventListener("focus", woke);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", woke);
      window.removeEventListener("focus", woke);
    };
  }, [day]);
  return day;
}
