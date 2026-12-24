import { Phone, PhoneOff } from "lucide-react";
import { Button } from "@/components/ui/button";
import { api, toAppError } from "@/services/api";
import { startRecording } from "@/stores/nav";
import { notifyError } from "@/stores/toasts";
import type { CallNotice as Notice } from "@/types";
import { callWords } from "./call-words";
import { useCallNotice } from "./use-call-notice";

function answer(notice: Notice, yes: boolean): void {
  // This window starts it itself, where permission and problems have a place.
  const startsHere = yes && notice.question === "record";
  if (startsHere) startRecording();
  api.answerCallNotice(notice.id, yes && !startsHere).catch((cause: unknown) => notifyError(toAppError(cause)));
}

/** Offers to record a call that another app holds, and asks to stop once it ends. */
export function CallNotice() {
  const notice = useCallNotice();
  if (!notice) return null;
  const { title, text, yes, no } = callWords(notice);
  const Icon = notice.question === "record" ? Phone : PhoneOff;
  return (
    <section
      key={notice.id}
      aria-label={title}
      className="fixed top-16 right-5 z-30 w-sm max-w-dialog-fit rounded-panel bg-raised p-3.5 shadow-pop animate-rise-in"
    >
      <div role="status" className="flex items-start gap-2.5">
        <Icon aria-hidden className="mt-0.5 size-4 shrink-0 text-accent-text" />
        <div className="min-w-0">
          <p className="text-label font-medium">{title}</p>
          <p className="mt-0.5 text-label text-muted">{text}</p>
        </div>
      </div>
      <div className="mt-3 flex justify-end gap-2">
        <Button size="sm" variant="ghost" onClick={() => answer(notice, false)}>
          {no}
        </Button>
        <Button size="sm" variant="primary" onClick={() => answer(notice, true)}>
          {yes}
        </Button>
      </div>
    </section>
  );
}
