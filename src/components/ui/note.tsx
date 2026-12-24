import { Info, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import type { AppError } from "@/types";
import { errorText } from "@/lib/error-text";

interface NoteProps {
  tone?: "info" | "warn";
  children: ReactNode;
  action?: ReactNode;
  className?: string;
  role?: "alert" | "status";
}

/** An inline message. Red is kept for recording and destructive actions. */
export function Note({ tone = "info", children, action, className, role }: NoteProps) {
  const Icon = tone === "warn" ? TriangleAlert : Info;
  return (
    <div
      role={role}
      className={cn(
        "flex flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-card px-3 py-2.5 text-label",
        tone === "warn" ? "bg-warn-soft text-warn-text" : "bg-subtle text-muted",
        className,
      )}
    >
      <div className="flex min-w-0 flex-1 basis-56 items-start gap-2.5">
        <Icon aria-hidden className="mt-px size-4 shrink-0" />
        <div className="min-w-0 break-words">{children}</div>
      </div>
      {action && <div className="flex shrink-0 items-center gap-2">{action}</div>}
    </div>
  );
}

interface ErrorNoteProps {
  error: AppError;
  action?: ReactNode;
  className?: string;
}

export function ErrorNote({ error, action, className }: ErrorNoteProps) {
  return (
    <Note tone="warn" role="alert" action={action} className={className}>
      {errorText(error)}
    </Note>
  );
}
