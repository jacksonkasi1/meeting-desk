import type { KeyboardEvent, SyntheticEvent } from "react";
import { flushSync } from "react-dom";
import { ContextMenu } from "@/components/ui/context-menu";
import { onArrowKeys } from "@/hooks/use-arrow-keys";
import { useDay } from "@/hooks/use-day";
import { useSteps } from "@/hooks/use-steps";
import { useNav } from "@/stores/nav";
import type { MeetingListItem } from "@/types";
import { byDay } from "./by-day";
import { MeetingDialogs } from "./meeting-dialogs";
import { MeetingRow } from "./meeting-row";
import { SelectionBar } from "./selection-bar";
import { useMeetingList } from "./use-meeting-list";

interface MeetingListProps {
  /** Newest first. */
  items: MeetingListItem[];
  query: string;
  /** The meeting in the preview, if that is showing. */
  previewId: string | null;
  /** The pointer or the keyboard has reached this meeting. */
  onPoint: (id: string) => void;
}

/** The row a person comes back to from its meeting is drawn at once (`useReturnToRow`). */
function leftAt(items: MeetingListItem[]): number {
  const { before } = useNav.getState();
  return before.name === "transcript" ? items.findIndex((item) => item.meeting.id === before.id) + 1 : 0;
}

const rowOf = (target: EventTarget) => (target as HTMLElement).closest<HTMLElement>("[data-meeting]");

export function MeetingList({ items, query, previewId, onPoint }: MeetingListProps) {
  const { selection, asking, close, ask, actionsFor, onClick } = useMeetingList(items);
  const { ids } = selection;
  const { count, more, end, all } = useSteps(items.length, leftAt(items));
  const drawn = more ? items.slice(0, count) : items;
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    // End goes to the last meeting there is, not to the last one drawn.
    if (event.key === "End" && more) flushSync(all);
    onArrowKeys(event);
  };
  // The headings name days as they are counted today.
  useDay();
  const renaming = asking?.kind === "rename" ? asking.meetings[0]?.id : undefined;
  const point = ({ target }: SyntheticEvent) => {
    // Events from a row's open menu bubble here too, from outside any row.
    const id = rowOf(target)?.dataset.meeting;
    if (id) onPoint(id);
  };
  const groupsFor = (target: HTMLElement) => {
    const row = rowOf(target);
    // The keyboard comes back here when the menu closes.
    row?.querySelector<HTMLElement>("[data-nav-item]")?.focus({ preventScroll: true });
    return row?.dataset.meeting ? actionsFor(row.dataset.meeting) : null;
  };
  return (
    <>
      <ContextMenu label="Meeting" groupsFor={groupsFor} className="-mx-2.5">
        <div onClickCapture={onClick} onKeyDown={onKeyDown} onPointerOver={point} onFocus={point}>
          {[...byDay(drawn)].map(([day, members]) => (
            <section key={day} aria-label={day} className="mb-7">
              <h2 className="mx-2.5 mb-1 border-b border-line/60 pb-2 text-label font-semibold">{day}</h2>
              <ul className="space-y-0.5">
                {members.map((item) => (
                  <MeetingRow
                    key={item.meeting.id}
                    item={item}
                    query={query}
                    previewed={item.meeting.id === previewId}
                    picked={selection.has(item.meeting.id)}
                    selecting={ids.length > 0}
                    renaming={item.meeting.id === renaming}
                    onRenamed={close}
                    actionsFor={actionsFor}
                  />
                ))}
              </ul>
            </section>
          ))}
          {more && <div ref={end} aria-hidden />}
        </div>
      </ContextMenu>
      {ids.length > 0 && (
        <SelectionBar
          meetings={items.map((i) => i.meeting).filter((m) => selection.has(m.id))}
          onDelete={() => ask("delete", ids)}
          onClear={selection.clear}
        />
      )}
      <MeetingDialogs asking={asking} onClose={close} />
    </>
  );
}
