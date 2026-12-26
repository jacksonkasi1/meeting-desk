import { X } from "lucide-react";
import { Note } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import type { TypingCheck } from "@/types";
import type { PanelProps } from "./panel";

interface TypingCheckProps extends PanelProps {
  /** Whether macOS allows reading other apps. Null until it has answered. */
  allowed: boolean | null;
}

/** Spelling and grammar of what is typed in other apps. Off until turned on. */
export function TypingCheckSettings({ settings: { typingCheck: check }, update, allowed }: TypingCheckProps) {
  const change = (patch: Partial<TypingCheck>) => update({ typingCheck: { ...check, ...patch } });
  return (
    <RowGroup title="Check while I type">
      <Row
        title="Mark mistakes while I type"
        description="To do this, Meeting Desk reads the text field you are typing in, in any app, each time you pause. macOS checks it on this Mac. Nothing that is read is saved, logged or sent anywhere. Password fields, terminals, code editors and password managers are never read."
        below={
          check.on &&
          allowed === false && (
            <Note className="px-0">
              Nothing is marked until macOS allows it under Accessibility. You can allow it under Settings, Dictation.
            </Note>
          )
        }
      >
        <Switch label="Mark mistakes while I type" checked={check.on} onChange={(on) => change({ on })} />
      </Row>
      {check.on && (
        <>
          <Row
            title="How it looks"
            description="A line under each mistake: red for spelling, blue for grammar. Click it to fix the word, add it to your words or dismiss it. Where an app does not say where its text stands, a small red dot at the corner of the field has the same menu. The marks go as soon as you type on."
          />
          <Row title="Grammar too" description="Off: only spelling.">
            <Switch label="Check grammar too" checked={check.grammar} onChange={(grammar) => change({ grammar })} />
          </Row>
        </>
      )}
      {check.words.length > 0 && (
        <Row
          title="Words that are right"
          description="Added from a menu of a mistake. They are never marked, here or on the card of a selected text."
          below={
            <ul className="flex flex-wrap gap-1.5">
              {check.words.map((word) => (
                <li key={word} className="flex items-center gap-1 rounded-control bg-subtle py-0.5 pr-1 pl-2 text-label">
                  <span dir="auto">{word}</span>
                  <button
                    type="button"
                    aria-label={`Remove ${word}`}
                    onClick={() => change({ words: check.words.filter((other) => other !== word) })}
                    className="rounded-control p-0.5 text-muted hover:bg-hover hover:text-ink"
                  >
                    <X aria-hidden className="size-3.5" />
                  </button>
                </li>
              ))}
            </ul>
          }
        />
      )}
    </RowGroup>
  );
}
