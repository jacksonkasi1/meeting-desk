import { Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Row, RowGroup } from "@/components/ui/rows";
import type { DictionaryWord } from "@/types";
import { DictionaryDialog } from "./dictionary-dialog";
import { MOST_WORDS } from "./dictionary-words";
import type { PanelProps } from "./panel";

/** More are shown when a person asks. */
const SHOWN = 8;

/** Words and names that speech recognition gets wrong. */
export function DictionarySettings({ settings, update }: PanelProps) {
  const words = settings.dictionary;
  const [all, setAll] = useState(false);
  /** The index of the word being changed, or a new one. */
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const others = words.filter((_, i) => i !== editing);
  const save = (word: DictionaryWord) =>
    update({ dictionary: editing === "new" ? [word, ...words] : words.map((old, i) => (i === editing ? word : old)) });
  const full = words.length >= MOST_WORDS;

  return (
    <RowGroup title="Dictionary">
      <Row title="Your words and names" description={describe(words.length, full)}>
        <Button size="sm" disabled={full} onClick={() => setEditing("new")}>
          Add Word
        </Button>
      </Row>
      {words.slice(0, all ? undefined : SHOWN).map((word, i) => (
        <WordRow
          key={word.heard || word.write}
          word={word}
          onEdit={() => setEditing(i)}
          onRemove={() => update({ dictionary: words.filter((_, at) => at !== i) })}
        />
      ))}
      {!all && words.length > SHOWN && (
        <div className="py-2">
          <Button size="sm" variant="ghost" onClick={() => setAll(true)}>
            Show all {words.length}
          </Button>
        </div>
      )}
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

function describe(count: number, full: boolean): string {
  if (full) return "Your dictionary is full. Remove a word to add another.";
  if (count === 0) return "Nothing here yet. Add a name or word that is often written wrong.";
  return "Used when you dictate and in new transcripts.";
}

interface WordRowProps {
  word: DictionaryWord;
  onEdit: () => void;
  onRemove: () => void;
}

function WordRow({ word: { heard, write }, onEdit, onRemove }: WordRowProps) {
  return (
    <Row title={<span dir="auto">{write}</span>} description={heard && <>Heard as “<span dir="auto">{heard}</span>”</>}>
      <IconButton label={`Edit ${write}`} hint="Edit" onClick={onEdit}>
        <Pencil />
      </IconButton>
      <IconButton label={`Remove ${write}`} hint="Remove" onClick={onRemove}>
        <Trash2 />
      </IconButton>
    </Row>
  );
}
