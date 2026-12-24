import { Copy, NotebookPen, Sparkles } from "lucide-react";
import type { MenuGroups } from "@/components/ui/menu-items";
import { copyText } from "@/services/clipboard";
import { askAbout, askAssistant } from "@/stores/assistant";
import type { LiveLine } from "@/types";
import { groupLiveLines, textOfBlock } from "./group-live-lines";

/** The right-click menu of the words that are still coming in. */
export function liveMenu(clicked: HTMLElement, lines: LiveLine[]): MenuGroups | null {
  const key = clicked.closest<HTMLElement>("[data-block]")?.dataset.block;
  const block = groupLiveLines(lines)
    .flatMap(({ blocks }) => blocks)
    .find((b) => b.key === key);
  if (!block) return null;
  const text = textOfBlock(block);
  const selection = { text, segmentIds: [] };
  return [
    [{ id: "copy", label: "Copy text", icon: <Copy />, run: () => void copyText(text) }],
    [
      { id: "ask", label: "Ask AI", icon: <Sparkles />, run: () => askAbout(selection) },
      {
        id: "notes",
        label: "Add to my thoughts",
        icon: <NotebookPen />,
        run: () => askAbout(selection, undefined, { text: "Add this to my thoughts", send: true }),
      },
      { id: "missed", label: "What did I miss?", icon: <Sparkles />, run: () => askAssistant("What did I miss?") },
    ],
  ];
}
