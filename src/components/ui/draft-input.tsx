import { type InputHTMLAttributes, useEffect, useEffectEvent, useState } from "react";
import { Input } from "@/components/ui/input";

interface DraftInputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange"> {
  value: string;
  /** Called once with the finished text, not for every letter. */
  onCommit: (value: string) => void;
}

/** A field whose text takes effect on Return, on leaving it, or when it closes. */
export function DraftInput({ value, onCommit, ...props }: DraftInputProps) {
  const [draft, setDraft] = useState(value);
  const commit = () => {
    if (draft !== value) onCommit(draft);
  };
  const commitOnClose = useEffectEvent(commit);
  useEffect(() => () => commitOnClose(), []);
  return (
    <Input
      {...props}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => event.key === "Enter" && !event.nativeEvent.isComposing && commit()}
    />
  );
}
