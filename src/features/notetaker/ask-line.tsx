import { AskField } from "@/features/assistant/ask-field";

/** A question about this meeting, always in reach. */
export function AskLine() {
  return (
    <div data-bottom-bar className="flex shrink-0 border-t border-line p-2">
      <AskField />
    </div>
  );
}
