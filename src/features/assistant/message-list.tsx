import { ArrowDown } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import type { AssistantMessage } from "@/types";
import { Answer } from "./answer";
import { Question } from "./question";
import { useFollowEnd } from "./use-follow-end";

export function MessageList({ messages }: { messages: AssistantMessage[] }) {
  const newest = messages.findLast((m) => m.role === "person")?.id;
  const { box, atEnd, onScroll, toEnd } = useFollowEnd(newest);
  return (
    <div className="relative min-h-0 flex-1">
      <div
        ref={box}
        role="group"
        aria-label="Conversation"
        // Can be scrolled with the keys.
        tabIndex={0}
        onScroll={onScroll}
        className="gutter h-full overflow-y-auto focus-visible:-outline-offset-2"
      >
        <ol className="mx-auto w-full max-w-talk space-y-6 px-1.5 pt-2 pb-6">
          {messages.map((message, index) => (
            <li key={message.id} data-message className="animate-fade-in">
              {message.role === "person" ? (
                <Question message={message} />
              ) : (
                <Answer message={message} last={index === messages.length - 1} />
              )}
            </li>
          ))}
        </ol>
      </div>
      {!atEnd && (
        <IconButton
          label="Go to the latest"
          variant="secondary"
          onClick={toEnd}
          className="absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full bg-raised shadow-pop animate-fade-in [&_svg]:size-4"
        >
          <ArrowDown />
        </IconButton>
      )}
    </div>
  );
}
