import { type ReactNode, useId } from "react";
import { Card } from "@/components/ui/card";

interface RowGroupProps {
  title?: string;
  children: ReactNode;
}

/** A card of rows under an optional heading. */
export function RowGroup({ title, children }: RowGroupProps) {
  const id = useId();
  return (
    <section aria-labelledby={title && id} className="mb-7">
      {title && (
        <h2 id={id} className="mb-2 px-1 text-label font-medium text-muted">
          {title}
        </h2>
      )}
      <Card className="divide-y divide-line px-5">{children}</Card>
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
    <div className="py-3.5">
      <div className="flex min-h-9 items-center justify-between gap-8">
        <div className="min-w-0">
          <p className="font-medium">{title}</p>
          {description && (
            <div className="mt-0.5 text-label break-words text-muted">{description}</div>
          )}
        </div>
        {children && <div className="flex shrink-0 items-center gap-2">{children}</div>}
      </div>
      {below && <div className="mt-3">{below}</div>}
    </div>
  );
}
