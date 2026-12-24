import { TriangleAlert } from "lucide-react";
import { HELP_LABEL } from "@/features/dictation/help";
import { dictation, float } from "@/services/float";
import type { DictationStatus, FloatPlace } from "@/types";
import { Card } from "./card";
import { FloatButton, WORDS } from "./float-button";
import { tell } from "./tell";

interface FailedCardProps {
  place: FloatPlace;
  status: Extract<DictationStatus, { phase: "failed" }>;
  pointed: string | null;
  onHeight: (height: number) => void;
}

/** One sentence and the one button that leads on. */
export function FailedCard({ place, status, pointed, onHeight }: FailedCardProps) {
  const { error, help } = status;
  return (
    <Card
      place={place}
      icon={<TriangleAlert className="text-float-muted" />}
      title={error.message}
      pointed={pointed}
      onHeight={onHeight}
      actions={
        <FloatButton
          point="help"
          pointed={pointed}
          onPress={() => tell(help ? dictation.help(help) : float.press("dictate"))}
          className={`${WORDS} h-7`}
        >
          {help ? HELP_LABEL[help] : "Try Again"}
        </FloatButton>
      }
    />
  );
}
