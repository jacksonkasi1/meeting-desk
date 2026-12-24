import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { copied } from "@/services/clipboard";
import { BRIEF_MS } from "@/stores/brief";

/** Copies the whole text. Dark, because it is what a finished text is for. */
export function CopyPill({ text }: { text: () => string }) {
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
    <Button
      onClick={() => void copy()}
      className="rounded-full bg-ink text-canvas shadow-card hover:bg-ink hover:opacity-85"
    >
      {copies > 0 ? <Check className="animate-pop-in" /> : <Copy />} Copy
    </Button>
  );
}
