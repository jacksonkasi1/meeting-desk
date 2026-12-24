import { type TextareaHTMLAttributes, useEffect, useEffectEvent, useState } from "react";
import { cn } from "@/lib/cn";
import { FIELD } from "./input";

interface DraftAreaProps extends Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "value" | "onChange"> {
  value: string;
  /** Called once with the finished text, not for every letter. */
  onCommit: (value: string) => void;
}

/** Several lines whose text takes effect on leaving them, or when they close. */
export function DraftArea({ value, onCommit, className, ...props }: DraftAreaProps) {
  const [draft, setDraft] = useState(value);
  const commit = () => {
    if (draft !== value) onCommit(draft);
  };
  const commitOnClose = useEffectEvent(commit);
  useEffect(() => () => commitOnClose(), []);
  return (
    <textarea
      rows={3}
      {...props}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      className={cn(FIELD, "block w-full resize-y px-2.5 py-1.5", className)}
    />
  );
}
