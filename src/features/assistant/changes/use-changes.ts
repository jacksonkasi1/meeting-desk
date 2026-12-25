import { useRef, useState } from "react";
import { api, toAppError } from "@/services/api";
import { replaceChange } from "@/stores/assistant-talk";
import type { AppError, AssistantChange } from "@/types";
import { applyChange, undoChange } from "./perform";

interface Work {
  busy?: boolean;
  error?: AppError | null;
  /** Positions in a plan that a person does not want. */
  skip?: ReadonlySet<number>;
}

const NOTHING: ReadonlySet<number> = new Set();

/** Some are done with a click of their own and never together with others. */
const alone = ({ what }: AssistantChange) => what.kind === "open" || what.kind === "deleteMeeting";

/** Nothing of it is left to apply. */
export const isEmpty = ({ what }: AssistantChange, skip: ReadonlySet<number>): boolean =>
  what.kind === "library" && what.plan.changes.every((_, index) => skip.has(index));

/** Applying, rejecting and undoing the changes proposed in one answer. */
export function useChanges(messageId: string, changes: AssistantChange[]) {
  const [work, setWork] = useState<Record<string, Work>>({});
  const [all, setAll] = useState(false);
  const patch = (id: string, change: Work) =>
    setWork((before) => ({ ...before, [id]: { ...before[id], ...change } }));

  const run = async (id: string, action: () => Promise<AssistantChange>) => {
    patch(id, { busy: true, error: null });
    try {
      replaceChange(messageId, await action());
      patch(id, { busy: false });
    } catch (cause) {
      patch(id, { busy: false, error: toAppError(cause) });
    }
  };

  const skipOf = (id: string) => work[id]?.skip ?? NOTHING;
  /** Being applied or applied here. "Apply all" works through an older list, and a click can come in between. */
  const begun = useRef(new Set<string>());
  const apply = async (change: AssistantChange) => {
    if (begun.current.has(change.id)) return;
    begun.current.add(change.id);
    await run(change.id, async () => {
      try {
        return await applyChange(messageId, change, [...skipOf(change.id)].sort((a, b) => a - b));
      } catch (cause) {
        begun.current.delete(change.id);
        throw cause;
      }
    });
  };
  const waiting = changes.filter(
    (change) => change.state === "proposed" && !alone(change) && !isEmpty(change, skipOf(change.id)),
  );

  return {
    waiting,
    applyingAll: all,
    applyAll: async () => {
      setAll(true);
      // One after the other, as they were proposed: a later one may build on an earlier one.
      for (const change of waiting) await apply(change);
      setAll(false);
    },
    of: (change: AssistantChange) => ({
      /** By a click just now, not when the conversation was opened. */
      decidedHere: work[change.id]?.busy !== undefined,
      busy: work[change.id]?.busy ?? false,
      error: work[change.id]?.error ?? null,
      skip: skipOf(change.id),
      onSkip: (skip: ReadonlySet<number>) => patch(change.id, { skip }),
      apply: () => apply(change),
      reject: () => run(change.id, () => api.rejectAssistantChange(messageId, change.id)),
      undo: () => run(change.id, () => undoChange(messageId, change)),
    }),
  };
}

export type ChangeWork = ReturnType<ReturnType<typeof useChanges>["of"]>;
