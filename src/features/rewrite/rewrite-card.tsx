import { X } from "lucide-react";
import { useEffect } from "react";
import { IconButton } from "@/components/ui/icon-button";
import { ErrorNote, Note } from "@/components/ui/note";
import { TooltipProvider } from "@/components/ui/tooltip";
import { useEscape } from "@/hooks/use-escape";
import { useTheme } from "@/hooks/use-theme";
import { errorText } from "@/lib/error-text";
import { Actions } from "./actions";
import { Footer } from "./footer";
import { countText } from "./marked";
import { MarkedText } from "./marked-text";
import { Trouble } from "./trouble";
import { type Card, useCard } from "./use-card";

/** A selected text of another app: what is wrong in it, and a new version to put in its place. */
export function RewriteCard() {
  const card = useCard();
  const { state, close } = card;
  useTheme(state.card?.appearance ?? "system");
  useEscape(close);
  // ⌘Return puts the new version in place, wherever the keyboard is.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Enter" || !event.metaKey || !state.text?.changed || state.writing) return;
      event.preventDefault();
      void card.insert();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [card, state.text, state.writing]);

  return (
    <TooltipProvider delayDuration={500}>
      <div className="flex h-full flex-col overflow-clip bg-canvas text-body text-ink">
        <header data-tauri-drag-region className="flex h-10 shrink-0 items-center gap-2 pr-1.5 pl-3.5">
          <h1 data-tauri-drag-region className="min-w-0 flex-1 truncate text-label font-medium">
            Improve Text
          </h1>
          <Model card={card} />
          <IconButton label="Close" shortcut="Esc" onClick={close}>
            <X />
          </IconButton>
        </header>
        <Body card={card} />
      </div>
    </TooltipProvider>
  );
}

/** Who writes a new version, said before anything is asked. */
function Model({ card }: { card: Card }) {
  const model = card.state.card?.model;
  if (!model) return null;
  return (
    <span data-tauri-drag-region className="max-w-40 shrink-0 truncate text-caption text-muted" title={model.name}>
      {model.kind === "online" ? `Online · ${model.name}` : "On this Mac"}
    </span>
  );
}

function Body({ card }: { card: Card }) {
  const { state } = card;
  const opened = state.card;
  if (!opened) {
    return state.error ? <ErrorNote error={state.error} className="mx-3" /> : null;
  }
  const { text } = state;
  if (!text) return <Trouble card={opened} />;
  const count = countText(text.issues);
  return (
    <>
      <main className="gutter min-h-0 flex-1 overflow-y-auto px-3.5 pb-2" aria-busy={state.writing}>
        <div className={state.writing ? "opacity-45 transition-opacity" : "transition-opacity"}>
          <MarkedText text={text.text} issues={text.issues} onAnswer={card.answer} />
        </div>
        <p role="status" className="mt-2 text-caption text-muted">
          {state.writing ? "Writing a new version…" : status(card, count)}
        </p>
      </main>
      <div className="shrink-0 space-y-2 border-t border-line px-3 pt-2.5 pb-3">
        {state.error && <ErrorNote error={state.error} />}
        {state.kept && (
          <Note role="status">
            {state.kept === "copied"
              ? "It could not be put in place, so it is copied. Press ⌘V where it belongs."
              : "It could not be put in place. Use Copy and paste it where it belongs."}
          </Note>
        )}
        {opened.model ? (
          <Actions card={card} />
        ) : (
          opened.noModel && <p className="text-caption text-muted">{errorText(opened.noModel)}</p>
        )}
        <Footer card={card} />
      </div>
    </>
  );
}

function status({ state }: Card, count: string | null): string {
  if (state.copied) return "Copied.";
  if (state.same) return "Nothing to change: the new version says the same.";
  if (count) return count;
  if (state.text?.changed && state.card?.remembers) return "When you insert it, it is added to your writing memory.";
  return state.text?.changed ? "Check that it still says what you mean." : "No spelling or grammar mistakes found.";
}
