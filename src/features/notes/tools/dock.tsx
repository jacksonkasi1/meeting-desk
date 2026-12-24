import { type ReactNode } from "react";
import { Kept } from "@/components/ui/kept";
import { useStaying } from "@/hooks/use-staying";
import { cn } from "@/lib/cn";

/** A bar on the lower edge of the page, as wide as the text. It slides up, and back when it is closed. */
export function Dock({ open, children }: { open: boolean; children: ReactNode }) {
  if (!useStaying(open)) return null;
  return (
    <div
      data-dock
      inert={!open}
      aria-hidden={!open || undefined}
      className={cn(
        "pointer-events-auto relative rounded-t-panel border border-b-0 border-line bg-raised p-2.5 shadow-dock",
        open ? "animate-dock-in" : "animate-dock-out",
      )}
    >
      <Kept open={open}>{children}</Kept>
    </div>
  );
}
