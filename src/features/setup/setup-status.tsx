import { LoaderCircle } from "lucide-react";
import { percent } from "@/lib/format";
import { useModels } from "@/stores/models";
import type { ModelInfo } from "@/types";

function words({ descriptor, status }: ModelInfo): string | null {
  if (status.kind === "verifying") return `Checking ${descriptor.name}`;
  if (status.kind !== "downloading") return null;
  const { receivedBytes, totalBytes } = status;
  return `Downloading ${descriptor.name}${totalBytes > 0 ? ` · ${percent(receivedBytes / totalBytes)}` : ""}`;
}

/** One quiet line while something is on its way, so that a person can go on meanwhile. */
export function SetupStatus() {
  const text = useModels((s) => s.models?.map(words).find(Boolean) ?? null);
  if (!text) return null;
  return (
    <p className="flex min-w-0 animate-fade-in items-center gap-1.5 text-caption text-muted tabular-nums">
      <LoaderCircle aria-hidden className="size-3.5 shrink-0 animate-spin" />
      <span className="truncate">{text}</span>
    </p>
  );
}
