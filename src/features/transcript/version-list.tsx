import { Clock } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/cn";
import { dateTime } from "@/lib/format";
import type { TranscriptVersionInfo } from "@/types";
import { modelName } from "./version-summary";

interface VersionListProps {
  versions: TranscriptVersionInfo[] | null;
  activeId: string | null;
  onSelect: (id: string) => void;
}

export function VersionList({ versions, activeId, onSelect }: VersionListProps) {
  if (!versions?.length) {
    return (
      <p className={cn("px-2 py-4 text-label text-muted", !versions && "animate-late-in")}>
        {versions ? "No saved versions yet." : "Loading versions…"}
      </p>
    );
  }
  return (
    <ul className="space-y-1">
      {versions.map((version, index) => {
        const active = version.id === activeId;
        return (
          <li key={version.id}>
            <button
              type="button"
              onClick={() => onSelect(version.id)}
              aria-current={active ? "true" : undefined}
              className={cn(
                "w-full rounded-control px-3 py-2.5 text-left transition-colors",
                active ? "bg-press text-ink" : "hover:bg-hover text-ink/90",
              )}
            >
              <div className="flex items-center gap-1.5">
                <span className="min-w-0 truncate text-label font-medium">{version.label}</span>
                {index === 0 && <Badge tone="accent">Current</Badge>}
                {version.isOriginal && index !== 0 && <Badge tone="neutral">Original</Badge>}
              </div>
              {version.models.speech && (
                <p className="mt-1 truncate text-caption text-muted">
                  {modelName(version.models.speech)}
                </p>
              )}
              <p className="mt-1 flex items-center gap-1.5 text-caption text-muted tabular-nums">
                <Clock aria-hidden className="size-3 shrink-0" />
                {dateTime(version.atMs)}
              </p>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
