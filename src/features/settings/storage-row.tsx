import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { bytes } from "@/lib/format";

interface StorageRowProps {
  name: string;
  detail: string;
  size: number;
  /** The colour it has on the bar, for which this list is the legend. */
  color?: string;
  /** Beside the name. */
  mark?: ReactNode;
  /** The button at its end. */
  children?: ReactNode;
}

/** Something that takes space, how much, and a way to clean it. Needs a `@container` around it. */
export function StorageRow({ name, detail, size, color, mark, children }: StorageRowProps) {
  return (
    <li className="flex items-center gap-4 py-3">
      <div className="flex min-w-0 flex-1 items-start gap-3">
        {color && <span aria-hidden className={cn("mt-1 size-3 shrink-0 rounded-full", color)} />}
        <div className="min-w-0">
          <p className="flex flex-wrap items-center gap-x-2.5 font-medium break-words">
            {name}
            {mark}
          </p>
          <p className="mt-0.5 text-label text-muted">{detail}</p>
        </div>
      </div>
      <div className="flex shrink-0 flex-col items-end gap-1 @md:flex-row @md:items-center @md:gap-0">
        <span className="text-label whitespace-nowrap text-muted tabular-nums">{bytes(size)}</span>
        {/* As wide for every row, so that the sizes stand in one column. */}
        <span className="flex justify-end empty:hidden @md:w-34 @md:empty:flex">{children}</span>
      </div>
    </li>
  );
}
