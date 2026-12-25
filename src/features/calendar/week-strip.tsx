import { type KeyboardEvent, useEffect, useRef } from "react";
import { cn } from "@/lib/cn";
import { plural } from "@/lib/format";
import { dayForKey, weekOf } from "./days";

interface WeekStripProps {
  /** The chosen day. Its week is the one shown. */
  day: number;
  today: number;
  /** How many meetings a day has. */
  countOn: (day: number) => number;
  onChoose: (day: number) => void;
}

const letter = new Intl.DateTimeFormat(undefined, { weekday: "narrow" });
const spoken = new Intl.DateTimeFormat(undefined, { weekday: "long", day: "numeric", month: "long" });

/**
 * One week of days. The arrow keys go from day to day and from week to week,
 * Home and End to the ends of the week, Page Up and Page Down to the month
 * before and after. One day of it takes the keyboard, as in any group of choices.
 */
export function WeekStrip({ day, today, countOn, onChoose }: WeekStripProps) {
  const group = useRef<HTMLDivElement>(null);
  /** A key chose the day, so the keyboard follows it to its button. */
  const byKey = useRef(false);
  useEffect(() => {
    if (!byKey.current) return;
    byKey.current = false;
    group.current?.querySelector<HTMLElement>("[aria-pressed=true]")?.focus();
  }, [day]);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const next = dayForKey(event.key, day);
    if (next === null) return;
    event.preventDefault();
    byKey.current = true;
    onChoose(next);
  };
  return (
    <div ref={group} role="group" aria-label="Days of this week" onKeyDown={onKeyDown} className="grid grid-cols-7">
      {weekOf(day).map((at) => {
        const count = countOn(at);
        const chosen = at === day;
        return (
          <button
            key={at}
            type="button"
            tabIndex={chosen ? 0 : -1}
            aria-pressed={chosen}
            aria-current={at === today ? "date" : undefined}
            aria-label={`${spoken.format(at)}, ${count === 0 ? "no meetings" : plural(count, "meeting")}`}
            onClick={() => onChoose(at)}
            className="group/day flex min-w-0 flex-col items-center gap-2 rounded-control pb-1.5 focus-visible:outline-none"
          >
            <span aria-hidden className="text-micro text-muted">{letter.format(at)}</span>
            <span
              aria-hidden
              className={cn(
                "flex size-day items-center justify-center rounded-control text-caption font-medium tabular-nums transition-colors group-focus-visible/day:outline-2 group-focus-visible/day:outline-offset-2 group-focus-visible/day:outline-focus",
                at === today
                  ? "bg-accent-solid text-white"
                  : chosen
                    ? "bg-press"
                    : "group-hover/day:bg-hover group-active/day:bg-press",
                at === today && chosen && "ring-2 ring-accent-soft",
              )}
            >
              {new Date(at).getDate()}
            </span>
            {/* A day with meetings has a small mark. It keeps its room on the others, so no day moves. */}
            <span aria-hidden className={cn("size-1 rounded-full", count > 0 ? "bg-accent" : "bg-transparent")} />
          </button>
        );
      })}
    </div>
  );
}
