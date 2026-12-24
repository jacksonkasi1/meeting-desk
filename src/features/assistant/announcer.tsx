import { useState } from "react";
import { useAssistant } from "@/stores/assistant";
import { isAnswering } from "@/stores/assistant-state";
import { plainText } from "./markdown";

/** Reads out an answer once, when it is complete, and not while it is written. */
export function Announcer() {
  const conversation = useAssistant((s) => s.conversation);
  const [last, setLast] = useState({ id: "", answering: false, says: "" });
  const message = conversation?.messages.at(-1);
  const id = message?.id ?? "";
  const answering = isAnswering(conversation);
  if (id !== last.id || answering !== last.answering) {
    const finished = last.answering && !answering && message?.state.kind === "done";
    const changes = message?.changes.length ? " Changes are ready to look at." : "";
    setLast({ id, answering, says: finished ? plainText(message.text) + changes : "" });
  }
  return (
    <p aria-live="polite" className="sr-only">
      {last.says}
    </p>
  );
}
