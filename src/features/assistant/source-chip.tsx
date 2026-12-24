import { Tooltip } from "@/components/ui/tooltip";
import { sourcePlace } from "./source-place";
import { openSource } from "./open-place";
import type { AssistantSource } from "@/types";

/** The number of a source in a sentence. It leads to where that was said. */
export function SourceChip({ source }: { source: AssistantSource }) {
  const place = sourcePlace(source);
  return (
    <Tooltip
      content={
        <>
          <span className="block font-medium">{source.meetingTitle}</span>
          <span className="block opacity-75">{place}</span>
          {source.excerpt && <span className="mt-1 line-clamp-4 block">{source.excerpt}</span>}
        </>
      }
    >
      <button
        type="button"
        aria-label={`Source ${source.number}: ${source.meetingTitle}, ${place}`}
        onClick={() => openSource(source)}
        className="ml-0.5 inline-flex h-4 min-w-4 -translate-y-px items-center justify-center rounded-full bg-press px-1 align-middle text-micro font-medium text-muted tabular-nums transition-colors hover:bg-accent-soft hover:text-accent-text"
      >
        {source.number}
      </button>
    </Tooltip>
  );
}
