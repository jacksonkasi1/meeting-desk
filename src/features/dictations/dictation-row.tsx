import { Trash2 } from "lucide-react";
import { memo } from "react";
import { Highlight } from "@/components/highlight";
import { CopyButton } from "@/components/ui/copy-button";
import { IconButton } from "@/components/ui/icon-button";
import { findRanges } from "@/lib/find";
import { time } from "@/lib/format";
import type { Dictation } from "@/types";

interface DictationRowProps {
  entry: Dictation;
  /** What was searched for, to mark it. */
  pattern: RegExp | null;
  onRemove: (id: number) => void;
}

/** Shown when the row is pointed at or has the keyboard, as in the list of meetings. */
const ACTIONS =
  "flex shrink-0 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100 [&_button]:size-7 [&_svg]:size-4";

/** One dictation: when, the text as it was typed, and where it went. */
export const DictationRow = memo(function DictationRow({ entry, pattern, onRemove }: DictationRowProps) {
  const { id, createdAtMs, app, text, spoken } = entry;
  const when = time(createdAtMs);
  return (
    <li className="group flex items-start gap-3 rounded-card px-2.5 py-2.5 transition-colors hover:bg-hover">
      <span className="flex h-6 w-time shrink-0 items-center text-caption whitespace-nowrap text-muted tabular-nums">
        {when}
      </span>
      <div data-selectable className="min-w-0 flex-1">
        <p dir="auto" className="break-words whitespace-pre-line">
          <Highlight text={text} ranges={findRanges(text, pattern)} />
        </p>
        {spoken && (
          <p className="mt-1 text-label break-words text-muted">
            You said:{" "}
            <span dir="auto">
              <Highlight text={spoken} ranges={findRanges(spoken, pattern)} />
            </span>
          </p>
        )}
        {app && <p className="mt-1 text-caption text-muted">{app}</p>}
      </div>
      <div className={ACTIONS}>
        <CopyButton label={`Copy the dictation of ${when}`} hint="Copy" text={() => text} />
        <IconButton label={`Delete the dictation of ${when}`} hint="Delete" onClick={() => onRemove(id)}>
          <Trash2 />
        </IconButton>
      </div>
    </li>
  );
});
