import { useEffect, useRef, useState } from "react";
import { latestOnly } from "@/lib/latest";
import { plural } from "@/lib/format";
import { api, toAppError } from "@/services/api";
import { attempt, notify } from "@/stores/toasts";
import type { AppError, LibraryChange } from "@/types";
import { realChanges } from "./changes";

export type OrganiseStep =
  | { kind: "ask"; nothingFound?: boolean }
  | { kind: "thinking" }
  | { kind: "review"; changes: LibraryChange[] };

/** From a request in words to changes a person agreed to. */
export function useOrganise(onClose: () => void) {
  const [step, setStep] = useState<OrganiseStep>({ kind: "ask" });
  const [error, setError] = useState<AppError | null>(null);
  const [applying, setApplying] = useState(false);
  const [request] = useState(latestOnly);
  const thinking = useRef(false);

  const cancel = () => {
    if (!thinking.current) return;
    thinking.current = false;
    request(); // The answer, if it still comes, is not wanted.
    setStep({ kind: "ask" });
    void attempt(api.cancelLibraryPlan);
  };

  // However the dialog goes away, the work does not go on behind it.
  useEffect(
    () => () => {
      if (thinking.current) void api.cancelLibraryPlan().catch(() => undefined);
    },
    [],
  );

  const plan = async (text: string) => {
    const newest = request();
    thinking.current = true;
    setError(null);
    setStep({ kind: "thinking" });
    try {
      const changes = realChanges((await api.planLibrary(text)).changes);
      if (!newest()) return;
      setStep(changes.length > 0 ? { kind: "review", changes } : { kind: "ask", nothingFound: true });
    } catch (cause) {
      if (!newest()) return;
      const failure = toAppError(cause);
      setStep({ kind: "ask" });
      if (failure.code !== "cancelled") setError(failure);
    }
    thinking.current = false;
  };

  const apply = async (changes: LibraryChange[]) => {
    setApplying(true);
    setError(null);
    try {
      await api.applyLibraryPlan({ changes });
      notify(`${plural(changes.length, "meeting")} changed`);
      onClose();
    } catch (cause) {
      setError(toAppError(cause));
      setApplying(false);
    }
  };

  return { step, error, applying, plan, cancel, apply };
}
