import { useSidePanel } from "@/stores/side-panel";

const setSlot = (slot: HTMLElement | null) => useSidePanel.setState({ slot });

/** The place beside the page for what a part of it shows there. There is one in each window. */
export function SidePanelSlot() {
  return <div ref={setSlot} className="contents" />;
}
