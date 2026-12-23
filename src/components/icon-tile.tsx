import type { LucideIcon } from "lucide-react";

/** The small picture at the start of a list row. */
export function IconTile({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <span className="flex size-9 shrink-0 items-center justify-center rounded-control bg-button transition-colors group-hover:bg-press">
      <Icon aria-hidden strokeWidth={1.75} className="size-4.5 text-muted" />
    </span>
  );
}
