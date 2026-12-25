import { type ReactNode, useId } from "react";
import { Card } from "@/components/ui/card";
import { cn } from "@/lib/cn";

interface RowGroupProps {
  title?: string;
  /** The title is only read out: what stands above, such as a tab, already says it. */
  titleHidden?: boolean;
  /** One line under the title. */
  hint?: ReactNode;
  children: ReactNode;
}

/** A card of rows under an optional heading. */
export function RowGroup({ title, titleHidden = false, hint, children }: RowGroupProps) {
  const id = useId();
  return (
    <section aria-labelledby={title && id} className="mb-7">
      {title && (
        <h2 id={id} className={titleHidden ? "sr-only" : "mb-2 px-1 text-label font-medium text-muted"}>
          {title}
        </h2>
      )}
      {hint && (
        <p className={cn("mb-2.5 max-w-prose px-1 text-label text-muted", title && !titleHidden && "-mt-1")}>{hint}</p>
      )}
      <Card className="divide-y divide-line px-4">{children}</Card>
    </section>
  );
}

interface RowProps {
  title: ReactNode;
  /** One short sentence, and only if the title does not say it all. */
  description?: ReactNode;
  /** The control, on the right. */
  children?: ReactNode;
  /** Full-width content under the row. */
  below?: ReactNode;
}

export function Row({ title, description, children, below }: RowProps) {
  return (
    <div className="py-3">
      <div className="flex min-h-8 flex-wrap items-center justify-between gap-x-8 gap-y-2">
        <div className="min-w-0 flex-1 basis-48">
          <p className="font-medium">{title}</p>
          {description && (
            <div className="mt-0.5 text-label break-words text-muted">{description}</div>
          )}
        </div>
        {children && <div className="flex max-w-full items-center gap-2">{children}</div>}
      </div>
      {below && <div className="mt-3">{below}</div>}
    </div>
  );
}
