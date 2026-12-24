import type { ReactNode } from "react";
import { cn } from "@/lib/cn";
import { float } from "@/services/float";
import type { FloatAction, FloatStatus } from "@/types";
import { CallIcon } from "./call-bar";
import { FloatButton } from "./float-button";
import { FloatTooltip } from "./float-tooltip";
import { MicIcon, NoteIcon, RecordIcon } from "./icons";
import { actionName, recordingText, shortcutOf } from "./names";
import { tell } from "./tell";

interface ButtonsProps {
  status: FloatStatus;
  pointed: string | null;
}

/** Dictate, Notetaker and Quick Notes, along the edge of the screen. More is in the menu of the right button. */
export function Buttons({ status, pointed }: ButtonsProps) {
  const { place, recording } = status;
  // The offer to record a call was shown and waits here.
  const call = recording ? null : status.call;
  const upright = place !== "bottom";
  const button = (action: FloatAction, icon: ReactNode, className = "size-float-button") => {
    const name = action === "notetaker" && call ? `Record ${call.app} call` : actionName(action, recording);
    const time = action === "notetaker" && recording ? recordingText(recording) : null;
    return (
      <div className="relative" data-menu={action}>
        <FloatButton
          point={action}
          pointed={pointed}
          label={[name, time].filter(Boolean).join(", ")}
          onPress={() => tell(float.press(action))}
          className={cn(
            "rounded-full border border-float-line bg-float text-float-ink data-pointed:border-float-line-strong data-pointed:bg-float-raised [&_svg]:size-4",
            className,
          )}
        >
          {icon}
        </FloatButton>
        {pointed === action && (
          // How long it has been recording matters more than the shortcut, and both are too wide.
          <FloatTooltip place={place} name={name} detail={time ?? shortcutOf(action, status)} />
        )}
      </div>
    );
  };
  return (
    <div
      role="toolbar"
      aria-label="Meeting Desk"
      aria-orientation={upright ? "vertical" : "horizontal"}
      className={cn("flex gap-1", upright && "flex-col")}
    >
      {button("dictate", <MicIcon />, upright ? "h-float-main w-float-button" : "h-float-button w-float-main")}
      {button("notetaker", recording ? <span className="text-float-danger"><RecordIcon /></span> : call ? <CallIcon notice={call} /> : <RecordIcon />)}
      {button("quick_notes", <NoteIcon />)}
    </div>
  );
}
