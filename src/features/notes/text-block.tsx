import type { ClipboardEventHandler, KeyboardEventHandler } from "react";
import { cn } from "@/lib/cn";
import { splitLinks } from "@/lib/links";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";

/** Both layers have to break lines in the same places. */
const LAYER = "col-start-1 row-start-1 min-w-0 whitespace-pre-wrap break-words";

interface TextBlockProps {
  id: string;
  label: string;
  text: string;
  placeholder?: string;
  onChange: (text: string) => void;
  onKeyDown: KeyboardEventHandler<HTMLTextAreaElement>;
  onPaste: ClipboardEventHandler<HTMLTextAreaElement>;
  onBeforeInput: (field: HTMLTextAreaElement) => void;
}

/**
 * A text field as tall as its text. The same text lies over it unseen: it
 * gives the height, and its links can be clicked and reached with Tab.
 */
export function TextBlock({ id, label, text, placeholder, onChange, onBeforeInput, ...events }: TextBlockProps) {
  return (
    <div className="grid text-reading">
      <textarea
        data-key={id}
        aria-label={label}
        rows={1}
        value={text}
        placeholder={placeholder}
        onChange={(event) => onChange(event.target.value)}
        onBeforeInput={(event) => onBeforeInput(event.currentTarget)}
        {...events}
        className={cn(LAYER, "cursor-text resize-none overflow-hidden bg-transparent outline-none placeholder:text-muted")}
      />
      <div className={cn(LAYER, "pointer-events-none text-transparent")}>
        {splitLinks(text).map((part, index) =>
          part.url ? (
            <Link key={index} text={part.text} url={part.url} />
          ) : (
            <span key={index} aria-hidden>
              {part.text}
            </span>
          ),
        )}
        {/* An empty last line has no height of its own. */}
        <span aria-hidden>{"\u200b"}</span>
      </div>
    </div>
  );
}

/** Without an address in the page, nothing but `openLink` can follow it. */
function Link({ text, url }: { text: string; url: string }) {
  const open = () => void attempt(() => api.openLink(url));
  return (
    <a
      role="link"
      tabIndex={0}
      onClick={open}
      onKeyDown={(event) => event.key === "Enter" && open()}
      className="pointer-events-auto cursor-pointer rounded-control underline decoration-accent underline-offset-3 hover:bg-accent/10"
    >
      {text}
    </a>
  );
}
