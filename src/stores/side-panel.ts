import { create } from "zustand";
import { useAssistant } from "@/stores/assistant-state";

interface SidePanelState {
  /** Which part of the page shows something beside it. The Assistant has a state of its own. */
  owner: string | null;
  /** Where it is drawn, once the window has been. */
  slot: HTMLElement | null;
}

export const useSidePanel = create<SidePanelState>(() => ({ owner: null, slot: null }));

const { getState: get, setState: set } = useSidePanel;

/** There is room for one panel, so the Assistant gives way. */
export function showPanel(owner: string): void {
  useAssistant.setState({ open: false });
  set({ owner });
}

export function hidePanel(owner = get().owner): void {
  if (get().owner === owner) set({ owner: null });
}

useAssistant.subscribe(({ open }, before) => {
  if (open && !before.open) hidePanel();
});
