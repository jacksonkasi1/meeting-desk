import { useAssistant } from "@/stores/assistant";
import { scopeFor, useInView } from "@/stores/assistant-state";
import { send } from "@/stores/assistant-talk";
import { useLibrary } from "@/stores/library";
import { useRecording } from "@/stores/recording";
import { suggestionsFor } from "./suggestions";

/** Before the first question: what can be asked here. */
export function Welcome({ ready }: { ready: boolean }) {
  const seen = useInView();
  const chosen = useAssistant((s) => s.scope);
  const quote = useAssistant((s) => s.quote);
  const recorded = useRecording((s) => s.status?.meetingId ?? null);
  const empty = useLibrary((s) => s.meetings?.length === 0);
  const { title, suggestions } = suggestionsFor(scopeFor(chosen, seen), quote, recorded);
  return (
    <div className="mx-auto flex min-h-0 w-full max-w-talk flex-1 flex-col justify-end overflow-y-auto px-4 pt-4 pb-3">
      <h3 className="px-2 text-heading font-semibold">{title}</h3>
      {empty && !recorded && (
        <p className="mt-1 px-2 text-muted">Record or import a meeting first.</p>
      )}
      {ready && (recorded || !empty) && (
        <ul aria-label="Suggestions" className="mt-2">
          {suggestions.map(({ icon: Icon, text }) => (
            <li key={text}>
              <button
                type="button"
                onClick={() => void send(text)}
                className="flex min-h-9 w-full items-center gap-2.5 rounded-control px-2 py-1.5 text-left text-muted transition-colors hover:bg-hover hover:text-ink"
              >
                <Icon aria-hidden strokeWidth={1.75} className="size-4 shrink-0" />
                {text}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
