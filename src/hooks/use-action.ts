import { useState } from "react";
import { attempt, notify } from "@/stores/toasts";

/** Runs a command for a button, reporting failure, and success if `done` is given. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const run = async (action: () => Promise<unknown>, done?: string) => {
    setBusy(true);
    const succeeded = await attempt(async () => {
      await action();
      return true;
    });
    setBusy(false);
    if (succeeded && done) notify(done);
  };
  return { busy, run };
}
