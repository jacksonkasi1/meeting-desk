import { cn } from "@/lib/cn";

interface ProgressProps {
  label: string;
  /** 0 to 1, or null when the amount done cannot be measured. */
  value: number | null;
  className?: string;
}

export function Progress({ label, value, className }: ProgressProps) {
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value === null ? undefined : Math.round(value * 100)}
      className={cn("h-1 w-full overflow-hidden rounded-full bg-press", className)}
    >
      {value === null ? (
        <div className="indeterminate-bar h-full w-1/3 animate-indeterminate rounded-full bg-accent" />
      ) : (
        <div
          className="h-full rounded-full bg-accent transition-[width]"
          style={{ width: `${Math.min(1, Math.max(0, value)) * 100}%` }}
        />
      )}
    </div>
  );
}
