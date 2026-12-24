import type { ButtonHTMLAttributes, ReactNode } from "react";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/cn";

interface RowButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: ReactNode;
  label: string;
  shortcut?: string;
}

export function RowButton({ icon, label, shortcut, className, ...props }: RowButtonProps) {
  return (
    <Tooltip content={label} shortcut={shortcut}>
      <button
        type="button"
        aria-label={label}
        className={cn(
          "flex size-7 shrink-0 items-center justify-center rounded-control text-muted transition-colors hover:bg-press hover:text-ink aria-expanded:bg-press aria-expanded:text-ink [&_svg]:size-4",
          className,
        )}
        {...props}
      >
        {icon}
      </button>
    </Tooltip>
  );
}
