import { autoUpdate, computePosition, flip, hide as hidden, offset, shift } from "@floating-ui/dom";
import { Sparkles } from "lucide-react";
import { useLayoutEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { askAbout } from "@/stores/assistant";
import { useAssistantFocus } from "@/stores/assistant-focus";
import type { Selected } from "./ask-selection";
import { useAskSelection } from "./use-ask-selection";

/** A small offer to ask about what was just selected. */
export function SelectionPop() {
  const { selected, hide } = useAskSelection();
  const inMeeting = useAssistantFocus((s) => s.focus !== null);
  return selected && inMeeting && <Pop selected={selected} onDone={hide} />;
}

function Pop({ selected, onDone }: { selected: Selected; onDone: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const { range, part, selection } = selected;

  useLayoutEffect(() => {
    const element = box.current;
    const contextElement = range.startContainer.parentElement;
    if (!element || !contextElement) return;
    const anchor = { getBoundingClientRect: () => range.getBoundingClientRect(), contextElement };
    const place = async () => {
      const { x, y, middlewareData } = await computePosition(anchor, element, {
        strategy: "fixed",
        placement: "top",
        middleware: [offset(8), flip({ padding: 48 }), shift({ padding: 8 }), hidden()],
      });
      element.style.left = `${x}px`;
      element.style.top = `${y}px`;
      element.style.visibility = middlewareData.hide?.referenceHidden ? "hidden" : "visible";
    };
    return autoUpdate(anchor, element, () => void place(), { layoutShift: false });
  }, [range]);

  const ask = (question?: { text: string; send?: boolean }) => {
    askAbout(selection, undefined, question);
    onDone();
  };
  return (
    <div
      ref={box}
      data-ask-pop
      role="toolbar"
      aria-label="Ask about the selection"
      // Pressing a button would otherwise take the selection away.
      onMouseDown={(event) => event.preventDefault()}
      className="fixed top-0 left-0 z-40 flex items-center rounded-control bg-raised p-0.5 shadow-pop animate-pop-in"
    >
      <Button size="sm" variant="ghost" className={`${ITEM} text-accent-text`} onClick={() => ask()}>
        <Sparkles aria-hidden /> Ask AI
      </Button>
      {part === "summary" && (
        <Button
          size="sm"
          variant="ghost"
          className={ITEM}
          onClick={() => ask({ text: "Improve the wording", send: true })}
        >
          Improve
        </Button>
      )}
      <Button
        size="sm"
        variant="ghost"
        className={ITEM}
        // Which language is for the person to say.
        onClick={() => ask({ text: "Translate this into " })}
      >
        Translate
      </Button>
      <Button
        size="sm"
        variant="ghost"
        className={ITEM}
        onClick={() => ask({ text: "Explain this", send: true })}
      >
        Explain
      </Button>
    </div>
  );
}

const ITEM = "h-titlebar gap-1.5 px-2 [&_svg]:size-3.5";
