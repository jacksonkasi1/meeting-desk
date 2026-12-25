import { PanelHead } from "@/components/panel-head";
import { Button } from "@/components/ui/button";
import { useOptionCommand } from "@/hooks/use-option-command";
import { useStaying } from "@/hooks/use-staying";
import { cn } from "@/lib/cn";
import { toggleCalendar, useCalendar, useCalendarShowing } from "@/stores/calendar";
import { CalendarPanel } from "./calendar-panel";

const today = () => useCalendar.getState().setDay(Date.now());

/**
 * The calendar at the right of the meetings, and its button at the end of the
 * top bar. It opens by growing as wide as it is, at the pace of its first line
 * above, and what is inside keeps its width meanwhile.
 */
export function CalendarSide() {
  const showing = useCalendarShowing();
  // Drawn only while it can be seen, and for as long as it takes to slide away.
  const drawn = useStaying(showing);
  useOptionCommand("B", true, toggleCalendar);
  return (
    <>
      <PanelHead name="calendar" shortcut="⌥⌘B" open={showing} onToggle={toggleCalendar} width="w-calendar">
        <p className="min-w-0 flex-1 truncate text-label font-medium text-muted">Calendar</p>
        <Button size="sm" onClick={today} className="border border-line bg-transparent hover:bg-hover">
          Today
        </Button>
      </PanelHead>
      <div
        inert={!showing}
        className={cn("h-full shrink-0 overflow-clip transition-[width] duration-panel", showing ? "w-calendar" : "w-0")}
      >
        {drawn && <CalendarPanel />}
      </div>
    </>
  );
}
