import { cn } from "@/lib/cn";
import type { EarlierText } from "./versions-panel";

interface VersionRowProps {
  version: EarlierText;
  /** It is the one that is read. */
  shown: boolean;
  onShow: () => void;
}

export function VersionRow({ version: { opening, about, date }, shown, onShow }: VersionRowProps) {
  return (
    <li>
      <button
        type="button"
        data-nav-item
        aria-current={shown || undefined}
        onClick={onShow}
        className={cn(
          "block w-full rounded-card px-2 py-2 text-left transition-colors -outline-offset-2 hover:bg-hover",
          shown && "bg-hover",
        )}
      >
        <span className={cn("block text-label font-medium", shown ? "break-words" : "truncate")}>{opening || "Empty"}</span>
        <span className="mt-0.5 block text-caption text-muted tabular-nums">{[about, date].filter(Boolean).join(", ")}</span>
      </button>
    </li>
  );
}
