import type { LucideIcon } from "lucide-react";

/** The small picture at the start of a list row. */
export function IconTile({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <span className="flex size-8 shrink-0 items-center justify-center rounded-control bg-subtle text-muted transition-colors group-hover:bg-press group-hover:text-ink">
      <Icon aria-hidden strokeWidth={1.75} className="size-4" />
    </span>
  );
}
