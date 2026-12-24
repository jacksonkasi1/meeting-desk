import { create } from "zustand";
import type { NoteNode } from "@/lib/note-blocks";
import { useSidePanel } from "@/stores/side-panel";
import type { TextKey } from "@/stores/texts";

/** An earlier state of a text, to be read before it is brought back. Nothing here is ever saved. */
export interface ShownVersion {
  key: TextKey;
  id: number;
  /** "Summary from 24 Dec, 1:30" */
  title: string;
  doc: NoteNode;
  onRestore: () => Promise<unknown>;
  /** Closes the list it was chosen from too. */
  onClose: () => void;
}

interface ShownState {
  shown: ShownVersion | null;
  /** The list lies over the page, so it is read inside of the list. */
  over: boolean;
}

export const useShownVersion = create<ShownState>(() => ({ shown: null, over: false }));

/** Counts the choices: an answer that comes after the next one is no longer wanted. */
let choices = 0;

export async function showVersion(version: Omit<ShownVersion, "doc">, read: () => Promise<unknown>): Promise<void> {
  const choice = ++choices;
  const doc = (await read()) as NoteNode;
  if (choice === choices) useShownVersion.setState({ shown: { ...version, doc } });
}

/** Back to the present text. */
export function leaveVersion(): void {
  choices++;
  useShownVersion.setState({ shown: null });
}

// It goes with the list, however that was closed.
useSidePanel.subscribe(({ owner }, before) => {
  if (owner !== before.owner) leaveVersion();
});
