import type { LucideIcon } from "lucide-react";

/** The small picture at the start of a list row. */
export function IconTile({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <span className="flex size-9 shrink-0 items-center justify-center rounded-control bg-subtle text-muted transition-colors group-hover:bg-press group-hover:text-ink group-data-[selected=true]:bg-button group-data-[selected=true]:text-ink/80">
      <Icon aria-hidden strokeWidth={1.75} className="size-4" />
    </span>
  );
}
