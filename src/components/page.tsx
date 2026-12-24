import type { ReactNode, Ref } from "react";
import { cn } from "@/lib/cn";

/**
 * The column every screen shares, so nothing jumps when the screen changes. The
 * screen is a `@container`: beside the Assistant it can be narrow.
 */
export const COLUMN = "mx-auto w-full max-w-page px-5 @xl:px-8";
/** The narrower one of a meeting, where lines of text must not get too long. */
export const READING = "mx-auto w-full max-w-reading px-5 @xl:px-8";

interface PageProps {
  title: string;
  /** A way back above the title, for a screen that is not in the menu. */
  back?: ReactNode;
  actions?: ReactNode;
  /** Fixed content below the title that does not scroll with the body. */
  header?: ReactNode;
  /** The part that scrolls. */
  bodyRef?: Ref<HTMLDivElement>;
  /** Stays below what scrolls. */
  footer?: ReactNode;
  children: ReactNode;
}

/** A scrolling screen under a fixed title row (and optional fixed header controls). */
export function Page({ title, back, actions, header, bodyRef, footer, children }: PageProps) {
  return (
    <div className="@container flex h-full flex-col">
      <header className="gutter shrink-0 overflow-hidden">
        <div className={cn(COLUMN, back && "pt-5")}>
          {back}
          <div
            className={cn(
              "flex items-center justify-between gap-x-4",
              header ? "pb-4" : "pb-5",
              back ? "pt-3" : "min-h-18 pt-5",
            )}
          >
            <h1 className="text-title font-semibold tracking-tight">{title}</h1>
            {actions && <div className="flex shrink-0 items-center gap-1.5">{actions}</div>}
          </div>
          {header}
        </div>
      </header>
      <div ref={bodyRef} className="gutter min-h-0 flex-1 overflow-y-auto">
        {/* The space above keeps a focus ring at the top from being cut off. */}
        <div className={cn(COLUMN, header ? "pt-4" : "pt-1", "pb-10")}>{children}</div>
      </div>
      {footer}
    </div>
  );
}
