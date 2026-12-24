import { type MouseEvent, useState } from "react";
import type { MenuGroups } from "@/components/ui/menu-items";
import { useLatest } from "@/hooks/use-latest";
import { useSelection } from "@/hooks/use-selection";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Meeting, MeetingListItem } from "@/types";
import { meetingActions, severalActions } from "./meeting-actions";
import { openMeeting } from "./open-meeting";
import { useListKeys } from "./use-list-keys";

/** What a person is being asked, or is doing, about meetings of the list. */
export interface Asking {
  kind: "details" | "rename" | "folder" | "delete";
  meetings: Meeting[];
}

/** Everything that can be done in a list of meetings. `items` is in the order shown. */
export function useMeetingList(items: MeetingListItem[]) {
  const order = items.map((item) => item.meeting.id);
  const selection = useSelection(order);
  const [asking, setAsking] = useState<Asking | null>(null);
  const ask = (kind: Asking["kind"], ids: string[]) =>
    setAsking({ kind, meetings: items.map((i) => i.meeting).filter((m) => ids.includes(m.id)) });

  useListKeys({
    order,
    selection,
    onRename: (id) => ask("rename", [id]),
    onDelete: (ids) => ask("delete", ids),
  });

  /** For the "…" of a row and for a right-click on it. */
  const actionsFor = useLatest((id: string): MenuGroups => {
    const item = items.find((i) => i.meeting.id === id);
    if (!item) return [];
    if (selection.ids.length > 1 && selection.has(id)) {
      return severalActions(items.map((i) => i.meeting).filter((m) => selection.has(m.id)), {
        newFolder: () => ask("folder", selection.ids),
        remove: () => ask("delete", selection.ids),
      });
    }
    const { meeting, job } = item;
    return meetingActions(meeting, {
      open: () => openMeeting(meeting),
      details: () => ask("details", [id]),
      rename: () => ask("rename", [id]),
      select: () => selection.toggle(id),
      retry: job?.canRetry ? () => void attempt(() => api.retryJob(job.id)) : undefined,
      newFolder: () => ask("folder", [id]),
      remove: () => ask("delete", [id]),
    });
  });

  /** Before the rows see a click: it may select instead of open. */
  const onClick = (event: MouseEvent) => {
    const target = event.target as HTMLElement;
    const id = target.closest<HTMLElement>("[data-meeting]")?.dataset.meeting;
    if (!id) return;
    if (target.closest("[data-select]")) {
      if (event.shiftKey) selection.extend(id);
      else selection.toggle(id);
    } else if (!target.closest("[data-nav-item]") || !selection.click(id, event)) return;
    event.stopPropagation();
  };

  return { selection, asking, close: () => setAsking(null), ask, actionsFor, onClick };
}
