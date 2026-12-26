import { useState } from "react";
import { Button } from "@/components/ui/button";
import { DraftArea } from "@/components/ui/draft-area";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import type { MemoryNote, WritingMemory } from "@/types";
import { EditableRows } from "./editable-rows";
import { MemoryDialog } from "./memory-dialog";
import type { PanelProps } from "./panel";

/** As many as are kept; the same numbers as in Rust. */
const MOST_NOTES = 40;
const MOST_PROMPT = 2000;
/** Of a remembered text, in the list. */
const SHOWN = 90;

const short = (text: string) => (text.length > SHOWN ? `${text.slice(0, SHOWN).trimEnd()}…` : text);

/** How a person writes, kept so that they need not say it again. */
export function WritingMemorySettings({ settings: { writingMemory: memory }, update }: PanelProps) {
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const change = (patch: Partial<WritingMemory>) => update({ writingMemory: { ...memory, ...patch } });
  const { notes } = memory;
  const full = notes.length >= MOST_NOTES;
  const save = (note: MemoryNote) =>
    change({ notes: editing === "new" ? [note, ...notes] : notes.map((old, at) => (at === editing ? note : old)) });
  return (
    <RowGroup
      title="Writing memory"
      hint="Kept with your settings, encrypted on this Mac. It goes to an online model only with a text you send there yourself."
    >
      <Row
        title="Follow my writing style"
        description="New versions of a selected text follow your instructions and what is remembered below. A new version you insert is remembered as an example of how you write, up to twelve of them; older ones go."
      >
        <Switch label="Follow my writing style" checked={memory.on} onChange={(on) => change({ on })} />
      </Row>
      {memory.on && (
        <>
          <Row
            title="Also when I dictate"
            description="Dictated words are tidied this way where you chose no other writing style. Your sentences may then be written anew."
          >
            <Switch
              label="Follow my writing style when I dictate"
              checked={memory.dictation}
              onChange={(dictation) => change({ dictation })}
            />
          </Row>
          <Row
            title="My instructions"
            description="Given to the model every time, in your own words."
            below={
              <DraftArea
                aria-label="My instructions for every new version"
                placeholder="For example: British spelling. Short sentences. Friendly, never formal. No exclamation marks."
                maxLength={MOST_PROMPT}
                value={memory.prompt}
                onCommit={(prompt) => change({ prompt })}
              />
            }
          />
          <Row title="What is remembered" description={describe(notes.length, full)}>
            {notes.length > 0 && (
              <Button size="sm" variant="ghost" onClick={() => change({ notes: [] })}>
                Forget All
              </Button>
            )}
            <Button size="sm" disabled={full} onClick={() => setEditing("new")}>
              Add
            </Button>
          </Row>
          <EditableRows
            rows={notes.map(({ kind, text }, at) => ({
              key: `${at}-${text}`,
              name: kind === "rule" ? "this rule" : "this example",
              title: <span dir="auto" className="font-normal">{short(text)}</span>,
              description: kind === "rule" ? "A rule you added" : "A text you inserted or added",
            }))}
            onEdit={setEditing}
            onRemove={(at) => change({ notes: notes.filter((_, i) => i !== at) })}
          />
        </>
      )}
      {editing !== null && (
        <MemoryDialog
          note={editing === "new" ? undefined : notes[editing]}
          onSave={save}
          onClose={() => setEditing(null)}
        />
      )}
    </RowGroup>
  );
}

function describe(count: number, full: boolean): string {
  if (full) return "The memory is full. Delete something to add more.";
  if (count === 0) return "Nothing yet. Add a rule, or a text that sounds like you.";
  return count === 1 ? "1 thing. Edit or delete it at any time." : `${count} things. Edit or delete them at any time.`;
}
