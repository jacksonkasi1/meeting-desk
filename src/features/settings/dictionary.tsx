import { Fragment, useState } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import type { DictionaryWord } from "@/types";
import { DictionaryDialog } from "./dictionary-dialog";
import { examplesOf, MOST_WORDS } from "./dictionary-words";
import { EditableRows } from "./editable-rows";
import type { PanelProps } from "./panel";

/** Words and names that speech recognition gets wrong. */
export function DictionarySettings({ settings, update }: PanelProps) {
  const words = settings.dictionary;
  /** The index of the word being changed, or a new one. */
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const others = words.filter((_, i) => i !== editing);
  const save = (word: DictionaryWord) =>
    update({ dictionary: editing === "new" ? [word, ...words] : words.map((old, i) => (i === editing ? word : old)) });
  const full = words.length >= MOST_WORDS;

  return (
    <RowGroup>
      <Row
        title="Learn words I correct"
        description="Remembers a name you correct right after dictating. It is saved to this list after three seconds, unless you choose Don't save. To notice it, Meeting Desk looks at the text it typed: for up to 30 seconds in other apps, and for two minutes in its own. In a transcript, it asks first."
      >
        <Switch
          label="Learn words I correct"
          checked={settings.learnWords}
          onChange={(learnWords) => update({ learnWords })}
        />
      </Row>
      <Row
        title="Match similar words"
        description="Also corrects what only sounds close to a word or one of its examples when you dictate. Ordinary words stay. It can sometimes be wrong."
      >
        <Switch
          label="Match similar words"
          checked={settings.matchSimilarWords}
          onChange={(matchSimilarWords) => update({ matchSimilarWords })}
        />
      </Row>
      <Row title="Your words and names" description={describe(words.length, full)}>
        <Button size="sm" disabled={full} onClick={() => setEditing("new")}>
          Add Word
        </Button>
      </Row>
      <EditableRows
        rows={words.map(({ heard, write }) => ({
          key: heard || write,
          name: write,
          title: <span dir="auto">{write}</span>,
          description: heard && <>Heard as <Examples of={heard} /></>,
        }))}
        onEdit={setEditing}
        onRemove={(i) => update({ dictionary: words.filter((_, at) => at !== i) })}
      />
      {editing !== null && (
        <DictionaryDialog
          word={editing === "new" ? undefined : words[editing]}
          others={others}
          onSave={save}
          onClose={() => setEditing(null)}
        />
      )}
    </RowGroup>
  );
}

function Examples({ of }: { of: string }) {
  return examplesOf(of).map((example, i) => (
    <Fragment key={example}>
      {i > 0 && ", "}“<span dir="auto">{example}</span>”
    </Fragment>
  ));
}

function describe(count: number, full: boolean): string {
  if (full) return "Your dictionary is full. Remove a word to add another.";
  if (count === 0) return "Nothing here yet. Add a name or word that is often written wrong.";
  return "Used when you dictate and in new transcripts.";
}
