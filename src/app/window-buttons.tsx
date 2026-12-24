import { Maximize2, Minimize2, X } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { windows } from "@/services/windows";
import { attempt } from "@/stores/toasts";

interface WindowButtonsProps {
  expandLabel: string;
  /** Large already, so the same button makes it small again. */
  expanded?: boolean;
  onExpand: () => void;
}

const LOOK = "size-titlebar [&_svg]:size-4";

/** The small windows have no buttons of the Mac. */
export function WindowButtons({ expandLabel, expanded = false, onExpand }: WindowButtonsProps) {
  return (
    <div className="flex shrink-0 items-center gap-0.5">
      <IconButton label={expandLabel} onClick={onExpand} className={LOOK}>
        {expanded ? <Minimize2 /> : <Maximize2 />}
      </IconButton>
      <IconButton label="Close" onClick={() => void attempt(windows.close)} className={LOOK}>
        <X />
      </IconButton>
    </div>
  );
}
