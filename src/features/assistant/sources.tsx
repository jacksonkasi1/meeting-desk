import { ChevronRight } from "lucide-react";
import { useId, useState } from "react";
import { cn } from "@/lib/cn";
import { plural } from "@/lib/format";
import type { AssistantSource } from "@/types";
import { openSource } from "./open-place";
import { sourcePlace } from "./source-place";

/** Everything an answer is based on, closed until it is asked for. */
export function Sources({ sources }: { sources: AssistantSource[] }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div className="mt-2">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
        className="-ml-1 flex h-6 items-center gap-0.5 rounded-control pr-1.5 text-caption text-muted transition-colors hover:text-ink"
      >
        <ChevronRight aria-hidden className={cn("size-3.5 transition-transform", open && "rotate-90")} />
        {plural(sources.length, "source")}
      </button>
      {open && (
        <ul id={id} aria-label="Sources" className="-mx-2 mt-1 animate-fade-in">
          {sources.map((source) => (
            <li key={source.number}>
              <button
                type="button"
                onClick={() => openSource(source)}
                className="flex w-full gap-2 rounded-control px-2 py-1.5 text-left text-label transition-colors hover:bg-hover"
              >
                <span className="w-4 shrink-0 text-right text-muted tabular-nums">{source.number}</span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate">{source.meetingTitle}</span>
                  <span className="block truncate text-caption text-muted">
                    {sourcePlace(source)}
                    {source.excerpt && ` · ${source.excerpt}`}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
