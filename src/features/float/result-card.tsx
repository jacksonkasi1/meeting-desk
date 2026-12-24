import { Check, Info } from "lucide-react";
import { HELP_LABEL } from "@/features/dictation/help";
import { WHY } from "@/features/dictation/not-typed";
import { dictation } from "@/services/float";
import type { DictationStatus, FloatPlace, NotTyped } from "@/types";
import { Card } from "./card";
import { FloatButton, WORDS } from "./float-button";
import { tell } from "./tell";

interface ResultCardProps {
  place: FloatPlace;
  status: Extract<DictationStatus, { phase: "card" }>;
  pointed: string | null;
  onHeight: (height: number) => void;
}

/** Pasting for a person needs the same permission as typing. */
const MAY_NOT_TYPE: (NotTyped | null)[] = ["no_permission", "update_took_permission"];

function titleOf(copied: boolean, why: NotTyped | null): string {
  if (copied) return "Copied";
  return why === null || why === "also_in_meeting" ? "Your words" : "Not typed";
}

/** The words, whenever they did not go where they should. */
export function ResultCard({ place, status, pointed, onHeight }: ResultCardProps) {
  const { text, copied, why } = status;
  const button = (point: string, name: string, press: () => Promise<unknown>, main = false) => (
    <FloatButton
      point={point}
      pointed={pointed}
      onPress={() => tell(press())}
      className={`${WORDS} h-7 ${main ? "bg-accent-solid text-white data-pointed:bg-accent-solid-hover" : ""}`}
    >
      {name}
    </FloatButton>
  );
  return (
    <Card
      place={place}
      icon={copied ? <Check className="text-float-accent" /> : <Info className="text-float-muted" />}
      title={titleOf(copied, why)}
      pointed={pointed}
      onHeight={onHeight}
      actions={
        <>
          {button("copy", "Copy", dictation.copy)}
          {MAY_NOT_TYPE.includes(why) && button("help", HELP_LABEL.allow_typing, () => dictation.help("allow_typing"), true)}
          {/* These were typed already. */}
          {!MAY_NOT_TYPE.includes(why) && why !== "also_in_meeting" && button("paste", "Paste", dictation.paste, true)}
        </>
      }
    >
      <p dir="auto" className="mt-2 max-h-float-words overflow-y-auto overscroll-contain break-words">{text}</p>
      {why && <p className="mt-2 text-caption text-float-muted">{WHY[why]}</p>}
    </Card>
  );
}
