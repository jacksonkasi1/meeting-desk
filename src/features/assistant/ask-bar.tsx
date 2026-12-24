import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { useAssistant } from "@/stores/assistant";
import { AskField } from "./ask-field";

/** The height and edge of everything in the row at the bottom of a page. */
export const PILL = "h-12 rounded-full bg-raised shadow-card";

interface AskBarProps {
  suggestion: string;
  placeholder?: string;
  /** The column of the page above it. */
  column: string;
  /** Stands before the question field, and stays when that goes. */
  children?: ReactNode;
}

/** The row at the bottom of a page. The question goes away while the Assistant is open beside it. */
export function AskBar({ suggestion, placeholder, column, children }: AskBarProps) {
  const open = useAssistant((s) => s.open);
  if (open && !children) return null;
  return (
    <footer data-bottom-bar className="gutter shrink-0 overflow-hidden">
      <div className={cn(column, "flex items-center justify-center gap-2 pt-2 pb-4")}>
        {children}
        {!open && (
          <AskField
            suggestion={suggestion}
            placeholder={placeholder}
            className={cn(PILL, "pr-2 pl-4.5", children && "hidden @xl:flex")}
          />
        )}
      </div>
    </footer>
  );
}
