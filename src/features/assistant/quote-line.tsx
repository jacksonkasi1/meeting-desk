import { TextQuote, X } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { useAssistant } from "@/stores/assistant";

/** The selected text a question is about. */
export function QuoteLine() {
  const quote = useAssistant((s) => s.quote);
  if (!quote) return null;
  return (
    <div className="flex items-start gap-2 pt-2 pr-1.5 pl-3 text-label text-muted animate-fade-in">
      <TextQuote aria-hidden className="mt-0.5 size-3.5 shrink-0" />
      <p className="line-clamp-2 min-w-0 flex-1 break-words">
        <span className="sr-only">About the selected text: </span>
        {quote.selection.text}
      </p>
      <IconButton
        label="Leave out the selected text"
        onClick={() => useAssistant.setState({ quote: null })}
        className="size-5 [&_svg]:size-3.5"
      >
        <X />
      </IconButton>
    </div>
  );
}
