import type { InputHTMLAttributes, Ref } from "react";
import { cn } from "@/lib/cn";

interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  ref?: Ref<HTMLInputElement>;
}

export const FIELD =
  "rounded-control border border-field-line bg-field transition-colors placeholder:text-muted hover:border-line-strong focus-visible:border-focus focus-visible:outline-1 focus-visible:-outline-offset-1";

export function Input({ className, ...props }: InputProps) {
  return (
    <input
      spellCheck={false}
      autoComplete="off"
      className={cn(FIELD, "h-8 w-full min-w-0 px-2.5", className)}
      {...props}
    />
  );
}
