import type { HTMLAttributes } from "react";
import { cn } from "@/lib/cn";

/** A soft filled area. The app separates things with fill and space, not lines. */
export function Card({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("rounded-card bg-subtle", className)} {...props} />;
}
