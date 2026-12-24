import { Sparkles } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { toggleAssistant, useAssistant } from "@/stores/assistant";

/** Opens or closes the Assistant beside a meeting. */
export function AssistantButton({ className }: { className?: string }) {
  const open = useAssistant((s) => s.open);
  return (
    <IconButton
      label="Assistant"
      hint={open ? "Close the Assistant" : "Ask the Assistant"}
      shortcut="⌘J"
      aria-expanded={open}
      onClick={toggleAssistant}
      className={cn("aria-expanded:bg-accent-soft aria-expanded:text-accent-text", className)}
    >
      <Sparkles />
    </IconButton>
  );
}
