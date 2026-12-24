import { ArrowRight } from "lucide-react";
import { cn } from "@/lib/cn";

interface BecomesProps {
  before: string;
  after: string;
  className?: string;
}

/** A name now and afterwards. */
export function Becomes({ before, after, className }: BecomesProps) {
  return (
    <span className={cn("break-words", className)}>
      <span className="text-muted">{before}</span>{" "}
      <span className="sr-only">becomes</span>
      <ArrowRight aria-hidden className="mx-0.5 inline size-3.5 align-middle text-muted" />{" "}
      <span>{after}</span>
    </span>
  );
}
