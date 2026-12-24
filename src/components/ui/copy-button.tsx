import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { copied } from "@/services/clipboard";
import { BRIEF_MS } from "@/stores/brief";

interface CopyButtonProps {
  /** Asked for only when it is pressed. */
  text: () => string;
  label?: string;
  hint?: string;
  shortcut?: string;
  className?: string;
}

/** Copies, and shows a check for a moment. */
export function CopyButton({ text, label = "Copy", ...props }: CopyButtonProps) {
  /** Times it was pressed while the check shows. */
  const [copies, setCopies] = useState(0);
  useEffect(() => {
    if (copies === 0) return;
    const timer = setTimeout(() => setCopies(0), BRIEF_MS);
    return () => clearTimeout(timer);
  }, [copies]);
  const copy = async () => {
    if (await copied(text())) setCopies((n) => n + 1);
  };
  return (
    <IconButton label={label} onClick={() => void copy()} {...props}>
      {copies > 0 ? <Check className="text-accent-text animate-pop-in" /> : <Copy />}
    </IconButton>
  );
}
