import { Mic } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { dictateInto, useDictationHere } from "./here";
import { isDictating } from "./phase";

interface MicButtonProps {
  /** The text it is for, as given to `offerField`. */
  field: string;
  /** What it writes into: "Dictate into my thoughts". */
  label: string;
  className?: string;
}

/** Writes what a person says. Not the microphone of a meeting, and it looks different. */
export function MicButton({ field, label, className }: MicButtonProps) {
  const active = useDictationHere((s) => s.field === field && isDictating(s.status));
  return (
    <IconButton
      label={active ? "Finish dictation" : label}
      aria-pressed={active}
      // The cursor stays in the text.
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => void dictateInto(field)}
      className={cn("text-accent-text", className)}
    >
      <Mic />
    </IconButton>
  );
}
