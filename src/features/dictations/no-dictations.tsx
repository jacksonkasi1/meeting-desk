import { Mic } from "lucide-react";
import { EmptyState } from "@/components/empty-state";
import { Button } from "@/components/ui/button";
import { Keys } from "./keys";

interface NoDictationsProps {
  /** Whether they are kept. */
  kept: boolean;
  /** The keys that start a dictation now, if any do. */
  keys: string[] | null;
  onKeep: () => void;
}

/** Nothing is here yet: how to dictate, or that nothing is kept. */
export function NoDictations({ kept, keys, onKeep }: NoDictationsProps) {
  if (!kept) {
    return (
      <EmptyState
        icon={Mic}
        title="Your dictations are not kept"
        actions={<Button variant="primary" onClick={onKeep}>{KEEP}</Button>}
      >
        Keep them to read, copy and paste again what you said. The last 500 of up to 30 days, encrypted on this Mac.
      </EmptyState>
    );
  }
  return (
    <EmptyState icon={Mic} title="No dictations yet">
      {keys ? (
        <>
          Press <Keys keys={keys} /> in any app and speak. Press it again, and your words are typed where the cursor
          is.
        </>
      ) : (
        "Press the microphone of the floating button in any app and speak. Press it again, and your words are typed where the cursor is."
      )}{" "}
      They are kept here for 30 days.
    </EmptyState>
  );
}

export const KEEP = "Keep My Dictations";
