import { ChevronDown, CircleDot, Mic, NotebookPen } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { float } from "@/services/float";
import type { FloatAction, FloatStatus } from "@/types";
import { FloatButton } from "./float-button";
import { FloatTooltip, type TooltipAlign } from "./float-tooltip";
import { actionName, recordingText, shortcutOf } from "./names";
import { tell } from "./tell";

const OPTIONS = "Notetaker options";
const ROUND = "border border-float-line bg-float text-float-ink data-pointed:bg-float-raised";

interface ButtonsProps {
  status: FloatStatus;
  pointed: string | null;
}

/** Dictate, Notetaker and Quick Notes, along the edge of the screen. */
export function Buttons({ status, pointed }: ButtonsProps) {
  const { place, recording } = status;
  const upright = place !== "bottom";
  const button = (action: FloatAction, align: TooltipAlign, icon: ReactNode, className?: string) => {
    const name = actionName(action, recording);
    const time = action === "notetaker" && recording ? recordingText(recording) : null;
    return (
      <>
        <FloatButton
          point={action}
          pointed={pointed}
          label={[name, time].filter(Boolean).join(", ")}
          onPress={() => tell(float.press(action))}
          className={cn(ROUND, "size-float-button rounded-full [&_svg]:size-4.5", className)}
        >
          {icon}
        </FloatButton>
        {pointed === action && (
          // How long it has been recording matters more than the shortcut, and both are too wide.
          <FloatTooltip place={place} align={align} name={name} detail={time ?? shortcutOf(action, status)} />
        )}
      </>
    );
  };
  return (
    <div
      role="toolbar"
      aria-label="Meeting Desk"
      aria-orientation={upright ? "vertical" : "horizontal"}
      className={cn("flex gap-1.5", upright && "flex-col")}
    >
      <div className="relative">{button("dictate", "start", <Mic />)}</div>
      <div data-menu="notetaker" className={cn("relative flex", upright && "flex-col")}>
        {button(
          "notetaker",
          "middle",
          <CircleDot className={cn(recording && "text-float-danger")} />,
          upright ? "rounded-b-none border-b-0" : "rounded-r-none border-r-0",
        )}
        <FloatButton
          point={OPTIONS}
          pointed={pointed}
          label={OPTIONS}
          onPress={() => tell(float.menu("notetaker"))}
          className={cn(
            ROUND,
            "text-float-muted [&_svg]:size-3.5",
            upright ? "h-5 w-float-button rounded-b-full border-t-0 pb-1" : "h-float-button w-5 rounded-r-full border-l-0 pr-1",
          )}
        >
          <ChevronDown />
        </FloatButton>
      </div>
      <div className="relative">{button("quick_notes", "end", <NotebookPen />)}</div>
    </div>
  );
}
