import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

/** The column every screen shares, so nothing jumps when the screen changes. */
export const COLUMN = "mx-auto w-full max-w-page px-8";

interface PageProps {
  title: string;
  /** A way back above the title, for a screen that is not in the menu. */
  back?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}

/** A scrolling screen under a fixed title row. */
export function Page({ title, back, actions, children }: PageProps) {
  return (
    <div className="flex h-full flex-col">
      <header className="gutter shrink-0 overflow-hidden">
        <div className={cn(COLUMN, back && "pt-5")}>
          {back}
          <div
            className={cn(
              "flex items-center justify-between gap-4 pb-5",
              back ? "pt-3" : "min-h-20 pt-6",
            )}
          >
            <h1 className="text-title font-semibold">{title}</h1>
            {actions && <div className="flex items-center gap-2">{actions}</div>}
          </div>
        </div>
      </header>
      <div className="gutter min-h-0 flex-1 overflow-y-auto">
        {/* The space above keeps a focus ring at the top from being cut off. */}
        <div className={cn(COLUMN, "pt-1 pb-10")}>{children}</div>
      </div>
    </div>
  );
}
