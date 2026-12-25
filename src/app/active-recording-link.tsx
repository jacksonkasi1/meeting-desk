import { useRail } from "@/features/assistant/use-panel-space";
import { cn } from "@/lib/cn";
import { clock } from "@/lib/format";
import { PHASE_LABEL } from "@/lib/labels";
import { useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";

/** The thin sidebar has no room for hours, minutes and seconds: 1:12:35 is 1h12. */
const short = (time: string) => time.replace(/^(\d+):(\d+):\d+$/, "$1h$2");

/** Keeps a running recording one click away from every screen. */
export function ActiveRecordingLink() {
  const title = useRecording((s) => s.status?.title);
  const phase = useRecording((s) => s.status?.phase);
  // Rounded to seconds, so ten updates a second cause one render.
  const elapsed = useRecording((s) => s.status && clock(s.status.elapsedMs));
  const current = useNav((s) => s.route.name === "recording");
  const go = useNav((s) => s.go);
  const collapsed = useRail();
  if (!phase) return null;
  return (
    <button
      type="button"
      data-nav-item
      aria-current={current ? "page" : undefined}
      onClick={() => go({ name: "recording" })}
      className={cn(
        "w-full rounded-card text-left transition-colors",
        collapsed ? "py-2" : "p-3 text-label",
        current ? "bg-press" : "bg-hover hover:bg-press",
      )}
    >
      <span className={cn("flex items-center gap-2", collapsed && "flex-col gap-1")}>
        <span
          aria-hidden
          className={cn(
            "size-2 shrink-0 rounded-full",
            phase === "recording" ? "bg-danger" : "bg-line-strong",
          )}
        />
        <span className={collapsed ? "sr-only" : "flex-1 truncate font-medium"}>
          {PHASE_LABEL[phase]}
        </span>
        <span className={cn("text-muted tabular-nums", collapsed ? "text-micro" : "text-caption")}>
          {collapsed ? short(elapsed ?? "") : elapsed}
        </span>
      </span>
      <span className={collapsed ? "sr-only" : "mt-0.5 block truncate text-caption text-muted"}>
        {title}
      </span>
    </button>
  );
}
