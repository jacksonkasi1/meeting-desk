import type { AssistantMessage } from "@/types";

/** What a person asked, with what they had selected. */
export function Question({ message: { text, selection } }: { message: AssistantMessage }) {
  return (
    <div className="flex flex-col items-end gap-1.5 pl-10">
      <span className="sr-only">You asked</span>
      {selection && (
        <blockquote className="line-clamp-3 max-w-full border-r-2 border-line pr-2.5 text-right text-label break-words text-muted">
          {selection.text}
        </blockquote>
      )}
      {text && (
        <p
          data-selectable
          className="max-w-full rounded-card bg-subtle px-3 py-2 break-words whitespace-pre-wrap"
        >
          {text}
        </p>
      )}
    </div>
  );
}
