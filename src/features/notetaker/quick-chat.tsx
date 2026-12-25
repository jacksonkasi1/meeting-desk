import { useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { ResizeHandle } from "@/components/ui/resize-handle";
import { Announcer } from "@/features/assistant/announcer";
import { AskField } from "@/features/assistant/ask-field";
import { MessageList } from "@/features/assistant/message-list";
import { NoModel } from "@/features/assistant/no-model";
import { OnlineCaption } from "@/features/assistant/online-caption";
import { suggestionsFor } from "@/features/assistant/suggestions";
import { cn } from "@/lib/cn";
import { askInPlace, useAssistant } from "@/stores/assistant";
import { isAnswering, scopeFor, useInView } from "@/stores/assistant-state";
import { useAssistantModelMissing } from "@/stores/models";
import { finishedAnswer, hideQuickChat, markSeen, showQuickChat, useQuickChat, useUnseenAnswer } from "@/stores/quick-chat";
import { useRecording } from "@/stores/recording";
import { QuickChatHead } from "./quick-chat-head";
import { StopRound } from "./stop-round";
import { useSheetHeight } from "./use-sheet-height";

const OVER = "[role=dialog], [role=alertdialog], [role=menu], [role=listbox]";

/**
 * One sheet at the foot of the meeting: the field to ask from, and above it the
 * conversation of the Assistant once a person turns to the field. The meeting
 * stays in view above it.
 */
export function QuickChat() {
  const open = useQuickChat((s) => s.open);
  const wantsKeyboard = useQuickChat((s) => s.wantsKeyboard);
  const conversation = useAssistant((s) => s.conversation);
  const error = useAssistant((s) => s.error);
  const finished = finishedAnswer(conversation);
  const answering = isAnswering(conversation);
  const unseen = useUnseenAnswer();
  /** While the chat is hidden: an answer is there, or on its way. */
  const waiting = !open && (unseen || answering);
  const recording = useRecording((s) => s.steady);
  const missing = useAssistantModelMissing();
  const seen = useInView();
  const sheet = useRef<HTMLElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const { height, handle } = useSheetHeight(sheet);
  const { title, suggestions } = suggestionsFor(scopeFor(null, seen), null, recording?.meetingId ?? null);

  useEffect(() => {
    if (wantsKeyboard) field.current?.focus();
  }, [wantsKeyboard]);
  useEffect(() => {
    if (open && finished) markSeen(finished);
  }, [open, finished]);

  // Wherever the keyboard is, Escape hides the chat before it does anything else.
  // Only what lies over the window, a menu or a question, is closed first.
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || document.querySelector(OVER)) return;
      event.preventDefault();
      event.stopPropagation();
      hideQuickChat();
      // Or coming back to the window would open the chat again.
      field.current?.blur();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [open]);

  const hide = () => {
    hideQuickChat();
    field.current?.blur();
  };
  /** The next question can be typed at once. */
  const ask = (text: string) => {
    showQuickChat();
    askInPlace(text);
    field.current?.focus();
  };

  return (
    <section
      ref={sheet}
      aria-label="Quick chat"
      data-bottom-bar
      style={open ? { height } : undefined}
      className="relative z-10 mx-1.5 mb-1.5 flex shrink-0 flex-col rounded-panel border border-line bg-raised shadow-dock"
    >
      {open && (
        <>
          <ResizeHandle label="Height of the chat" {...handle} />
          <QuickChatHead onHide={hide} />
          <div className="flex min-h-0 flex-1 animate-fade-in flex-col px-2">
            {missing ? (
              <div className="min-h-0 flex-1 overflow-y-auto pt-1">
                <NoModel />
              </div>
            ) : conversation ? (
              <MessageList key={conversation.info.id} messages={conversation.messages} />
            ) : (
              <p className="m-auto px-2 text-center text-label text-muted">{title}</p>
            )}
          </div>
          {error && <ErrorNote error={error} className="mx-2 shrink-0" />}
        </>
      )}
      <div className="flex shrink-0 items-center gap-2 p-2">
        {recording && <StopRound status={recording} />}
        <AskField
          ref={field}
          ask={ask}
          onTurn={showQuickChat}
          silent={missing}
          suggestion={conversation ? null : suggestions[0]?.text}
          end={waiting && <Waiting answering={answering} />}
        />
      </div>
      {open && (
        <div className="px-2 pb-2 empty:hidden">
          <OnlineCaption />
        </div>
      )}
      <Announcer />
    </section>
  );
}

/** Says calmly that there is an answer, or that one is on its way, and leads to it. */
function Waiting({ answering }: { answering: boolean }) {
  return (
    <Button size="sm" variant="ghost" onClick={showQuickChat} className="shrink-0 animate-fade-in rounded-full px-2.5 text-caption">
      <span aria-hidden className={cn("size-1.5 rounded-full bg-accent-solid", answering && "animate-soft-pulse")} />
      {answering ? "Writing…" : "New answer"}
    </Button>
  );
}
