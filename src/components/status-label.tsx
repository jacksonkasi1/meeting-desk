import {
  Ban,
  CheckCheck,
  CircleCheck,
  CircleDashed,
  Clock,
  Flag,
  LoaderCircle,
  type LucideIcon,
  TriangleAlert,
} from "lucide-react";
import { cn } from "@/lib/cn";
import { STATUS_LABEL } from "@/lib/labels";
import type { MeetingStatus } from "@/types";

const ICONS: Record<Exclude<MeetingStatus, "recording">, LucideIcon> = {
  queued: Clock,
  processing: LoaderCircle,
  ready: CircleCheck,
  needs_review: Flag,
  completed: CheckCheck,
  failed: TriangleAlert,
  cancelled: Ban,
  interrupted: CircleDashed,
};

const WARN: MeetingStatus[] = ["failed", "interrupted", "needs_review"];

export function StatusLabel({ status, className }: { status: MeetingStatus; className?: string }) {
  const Icon = status === "recording" ? null : ICONS[status];
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 whitespace-nowrap",
        status === "recording"
          ? "text-danger-text"
          : WARN.includes(status)
            ? "text-warn-text"
            : "text-muted",
        className,
      )}
    >
      {Icon ? (
        <Icon
          aria-hidden
          className={cn("size-3.5", status === "processing" && "animate-spin [animation-duration:2s]")}
        />
      ) : (
        <span aria-hidden className="mx-0.75 size-2 rounded-full bg-danger" />
      )}
      {STATUS_LABEL[status]}
    </span>
  );
}
