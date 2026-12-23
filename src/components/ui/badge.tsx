import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

const TONES = {
  neutral: "bg-press text-ink",
  outline: "text-ink ring-1 ring-field-line ring-inset",
  accent: "bg-accent-soft text-accent-text",
  warn: "bg-warn-soft text-warn-text",
};

export function Badge({ tone = "neutral", children }: { tone?: keyof typeof TONES; children: ReactNode }) {
  return (
    <span className={cn("rounded-control px-1.5 whitespace-nowrap py-0.5 text-caption font-medium", TONES[tone])}>
      {children}
    </span>
  );
}
