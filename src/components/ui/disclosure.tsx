import { ChevronRight } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { cn } from "@/lib/cn";

/** In a short window the content would otherwise open out of sight. */
const reveal = (element: HTMLElement | null) => element?.scrollIntoView({ block: "nearest" });

export function Disclosure({ label, children }: { label: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        onClick={() => setOpen(!open)}
        className="-ml-1 flex h-7 items-center gap-1 rounded-control pr-2 text-label font-medium"
      >
        <ChevronRight
          aria-hidden
          className={cn("size-4 text-muted transition-transform", open && "rotate-90")}
        />
        {label}
      </button>
      {open && (
        <div id={id} ref={reveal} className="mt-2 rounded-control bg-subtle p-4">
          {children}
        </div>
      )}
    </div>
  );
}
