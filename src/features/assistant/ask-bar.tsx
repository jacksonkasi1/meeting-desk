import { Lock, MessageCircle } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";
import { toggleAssistant, useAssistant } from "@/stores/assistant";

interface AskBarProps {
  /** The column of the page above it. */
  column: string;
  /** Follows where the meetings are kept, such as the length of this one. */
  facts?: string[];
  /** Instead of the note: the buttons of a recording. */
  children?: ReactNode;
}

/** The strip at the bottom of a page: where everything stays, and the way to ask about it. */
export function AskBar({ column, facts = [], children }: AskBarProps) {
  const open = useAssistant((s) => s.open);
  return (
    <footer data-bottom-bar className="gutter shrink-0 overflow-hidden border-t border-line">
      <div className={cn(column, "flex h-footer items-center justify-between gap-3")}>
        {children ?? (
          <p className="flex min-w-0 items-center gap-1.5 text-caption text-muted">
            <Lock aria-hidden strokeWidth={1.75} className="size-3 shrink-0" />
            <span className="truncate">{["Saved on this Mac", ...facts, "AI can make mistakes"].join(" · ")}</span>
          </p>
        )}
        <Tooltip content={open ? "Close the Assistant" : "Ask your meetings, or anything else"} shortcut="⌘J">
          <Button
            aria-label="Ask the Assistant"
            aria-expanded={open}
            onClick={toggleAssistant}
            className="border border-line bg-raised hover:bg-hover aria-expanded:bg-accent-soft aria-expanded:text-accent-text"
          >
            <MessageCircle aria-hidden strokeWidth={1.75} /> Ask
            <kbd aria-hidden className="pl-1 font-sans text-micro font-normal text-muted">⌘J</kbd>
          </Button>
        </Tooltip>
      </div>
    </footer>
  );
}
