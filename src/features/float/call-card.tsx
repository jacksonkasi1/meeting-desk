import { Phone, PhoneOff } from "lucide-react";
import type { RefObject } from "react";
import { callWords } from "@/features/calls/call-words";
import { float } from "@/services/float";
import type { CallNotice, FloatPlace } from "@/types";
import { Card } from "./card";
import { FloatButton, WORDS } from "./float-button";
import { tell } from "./tell";
import { useHeight } from "./use-height";

interface CallCardProps {
  place: FloatPlace;
  notice: CallNotice;
  pointed: string | null;
  stage: RefObject<HTMLElement | null>;
}

/** A question about a call, while Meeting Desk is not in front. */
export function CallCard({ place, notice, pointed, stage }: CallCardProps) {
  const { title, text, yes, no } = callWords(notice);
  const answer = (agrees: boolean) => tell(float.answerCall(notice.id, agrees));
  return (
    <Card
      place={place}
      icon={notice.question === "record" ? <Phone className="text-float-accent" /> : <PhoneOff className="text-float-muted" />}
      title={title}
      pointed={pointed}
      onHeight={useHeight(stage)}
      onClose={() => answer(false)}
      actions={
        <>
          <FloatButton point="no" pointed={pointed} onPress={() => answer(false)} className={`${WORDS} h-7`}>
            {no}
          </FloatButton>
          <FloatButton
            point="yes"
            pointed={pointed}
            onPress={() => answer(true)}
            className={`${WORDS} h-7 bg-accent-solid text-white data-pointed:bg-accent-solid-hover`}
          >
            {yes}
          </FloatButton>
        </>
      }
    >
      <p className="mt-1 text-float-muted">{text}</p>
    </Card>
  );
}
