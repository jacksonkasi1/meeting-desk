import { Phone, X } from "lucide-react";
import { BarButton } from "@/features/dictation/bar-button";
import { cn } from "@/lib/cn";
import { float } from "@/services/float";
import type { CallNotice, FloatPlace } from "@/types";
import { FloatButton, WORDS } from "./float-button";
import { ORIGIN } from "./places";
import { tell } from "./tell";

interface CallBarProps {
  place: FloatPlace;
  notice: CallNotice;
  pointed: string | null;
}

const CLOSE = "Not now";

/** A call has begun: a slim offer to record it, for a few seconds. */
export function CallBar({ place, notice, pointed }: CallBarProps) {
  const title = `Call in ${notice.app}`;
  const answer = (agrees: boolean) => tell(float.answerCall(notice.id, agrees));
  return (
    <section
      aria-label={title}
      className={cn(
        "flex h-dictation-row max-w-full items-center gap-2 rounded-full border border-float-line bg-float pr-2 pl-3 text-label text-float-ink animate-float-in",
        ORIGIN[place],
      )}
    >
      <CallIcon notice={notice} />
      <span role="status" className="min-w-0 truncate font-medium">{title}</span>
      <FloatButton
        point="yes"
        pointed={pointed}
        onPress={() => answer(true)}
        className={cn(WORDS, "ml-1 h-7 bg-accent-solid text-white data-pointed:bg-accent-solid-hover")}
      >
        Start Notetaker
      </FloatButton>
      <BarButton label={CLOSE} pointed={pointed === CLOSE} onPress={() => answer(false)}>
        <X strokeWidth={2.5} />
      </BarButton>
    </section>
  );
}

/** The icon of the app itself, so it is known at a glance. */
export function CallIcon({ notice }: { notice: CallNotice }) {
  return notice.icon ? (
    <img src={notice.icon} alt="" className="size-5 shrink-0" />
  ) : (
    <Phone aria-hidden className="size-4 shrink-0 text-float-accent" />
  );
}
