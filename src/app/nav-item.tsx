import type { ReactNode } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { useRail } from "@/features/assistant/use-panel-space";
import { cn } from "@/lib/cn";

interface NavItemProps {
  icon: ReactNode;
  label: string;
  current?: boolean;
  /** Folders stand closer together than the places above them. */
  dense?: boolean;
  /** Quiet, at the end of the line. */
  aside?: ReactNode;
  onClick: () => void;
}

/** One place in the sidebar, or only its icon while the sidebar is small. */
export function NavItem({ icon, label, current = false, dense, aside, onClick }: NavItemProps) {
  const collapsed = useRail();
  const shared = { "data-nav-item": true, "aria-current": current ? ("page" as const) : undefined, onClick };
  if (collapsed) {
    return (
      <IconButton
        label={label}
        side="right"
        {...shared}
        className={cn("mx-auto flex size-8 text-muted hover:text-ink [&_svg]:size-4", current && "bg-press text-ink hover:bg-press")}
      >
        {icon}
      </IconButton>
    );
  }
  return (
    <button
      type="button"
      {...shared}
      className={cn(
        "flex w-full shrink-0 items-center gap-2.5 rounded-card px-2.5 text-left text-label font-medium transition-colors [&_svg]:size-4 [&_svg]:shrink-0",
        dense ? "h-7.5" : "h-8.5",
        current ? "bg-press text-ink" : "text-ink/85 hover:bg-press/50 hover:text-ink",
      )}
    >
      {icon}
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {aside}
    </button>
  );
}
