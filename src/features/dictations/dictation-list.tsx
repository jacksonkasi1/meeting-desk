import { useMemo } from "react";
import { useDay } from "@/hooks/use-day";
import { useSteps } from "@/hooks/use-steps";
import { groupByDay } from "@/lib/by-day";
import { matcher } from "@/lib/find";
import { date, dayName } from "@/lib/format";
import type { Dictation } from "@/types";
import { DictationRow } from "./dictation-row";

interface DictationListProps {
  /** Newest first. */
  entries: Dictation[];
  query: string;
  onRemove: (id: number) => void;
}

/** Dictations under the day they were said. A long list is drawn in steps. */
export function DictationList({ entries, query, onRemove }: DictationListProps) {
  const { count, more, end } = useSteps(entries.length);
  // The headings name days as they are counted today.
  useDay();
  const pattern = useMemo(() => matcher(query), [query]);
  const days = [...groupByDay(entries.slice(0, count), (entry) => entry.createdAtMs)];
  return (
    <div className="-mx-2.5">
      {days.map(([day, members]) => (
        <section key={day} aria-label={day} className="mb-7">
          <h2 className="mx-2.5 mb-1 flex items-baseline gap-2.5 border-b border-line/60 pb-2 text-label font-semibold">
            {dayName(members[0]?.createdAtMs ?? 0)}
            <span className="text-caption font-normal text-muted">{date(members[0]?.createdAtMs ?? 0)}</span>
          </h2>
          <ul aria-label={`Dictations, ${day}`} className="space-y-0.5">
            {members.map((entry) => (
              <DictationRow key={entry.id} entry={entry} pattern={pattern} onRemove={onRemove} />
            ))}
          </ul>
        </section>
      ))}
      {more && <div ref={end} aria-hidden />}
    </div>
  );
}
