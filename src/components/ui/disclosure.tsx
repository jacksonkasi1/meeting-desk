import { ChevronRight } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { cn } from "@/lib/cn";

/** In a short window the content would otherwise open out of sight. */
const reveal = (element: HTMLElement | null) => element?.scrollIntoView({ block: "nearest" });

interface DisclosureProps {
  label: string;
  panelClassName?: string;
  children: ReactNode;
}

export function Disclosure({ label, panelClassName, children }: DisclosureProps) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
        className="-ml-1 flex h-7 items-center gap-1 rounded-control pr-2 text-label font-medium text-muted transition-colors hover:text-ink"
      >
        <ChevronRight
          aria-hidden
          className={cn("size-4 text-muted transition-transform", open && "rotate-90")}
        />
        {label}
      </button>
      {open && (
        <div id={id} ref={reveal} className={cn("mt-2 rounded-control bg-subtle p-4", panelClassName)}>
          {children}
        </div>
      )}
    </div>
  );
}
