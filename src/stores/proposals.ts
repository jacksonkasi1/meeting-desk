import { create } from "zustand";
import type { TextKey } from "@/stores/texts";

/** Proposed changes that a page shows in its own text, with Apply and Reject below it. */
interface ShownProposal {
  messageId: string;
  changeIds: string[];
  /** Brings it into view. */
  reveal: () => void;
}

export const useProposals = create<Partial<Record<TextKey, ShownProposal>>>(() => ({}));

/** Returns a function for when the page no longer shows it. */
export function showProposal(key: TextKey, proposal: ShownProposal): () => void {
  useProposals.setState({ [key]: proposal });
  return () => {
    if (useProposals.getState()[key] === proposal) useProposals.setState({ [key]: undefined });
  };
}

/** Where a change is shown already, so that it need not be repeated. */
export const useShownProposal = (messageId: string, changeId: string): ShownProposal | undefined =>
  useProposals((shown) =>
    Object.values(shown).find((one) => one?.messageId === messageId && one.changeIds.includes(changeId)),
  );
