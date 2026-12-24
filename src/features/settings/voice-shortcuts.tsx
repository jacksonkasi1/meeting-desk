import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import type { VoiceShortcut } from "@/types";
import { EditableRows } from "./editable-rows";
import type { PanelProps } from "./panel";
import { VoiceShortcutDialog } from "./voice-shortcut-dialog";
import { MOST_SHORTCUTS } from "./voice-shortcut-words";

/** Longer texts that a few spoken words stand for. */
export function VoiceShortcutSettings({ settings, update }: PanelProps) {
  const shortcuts = settings.voiceShortcuts;
  /** The index of the one being changed, or a new one. */
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const save = (next: VoiceShortcut) =>
    update({ voiceShortcuts: editing === "new" ? [next, ...shortcuts] : shortcuts.map((old, i) => (i === editing ? next : old)) });
  const full = shortcuts.length >= MOST_SHORTCUTS;

  return (
    <RowGroup title="Voice shortcuts">
      <Row title="Your shortcuts" description={describe(shortcuts.length, full)}>
        <Button size="sm" disabled={full} onClick={() => setEditing("new")}>
          Add Shortcut
        </Button>
      </Row>
      <EditableRows
        rows={shortcuts.map(({ say, write }) => ({
          key: say,
          name: say,
          title: <>“<span dir="auto">{say}</span>”</>,
          description: <p dir="auto" className="line-clamp-2 whitespace-pre-line">{write}</p>,
        }))}
        onEdit={setEditing}
        onRemove={(i) => update({ voiceShortcuts: shortcuts.filter((_, at) => at !== i) })}
      />
      {editing !== null && (
        <VoiceShortcutDialog
          shortcut={editing === "new" ? undefined : shortcuts[editing]}
          others={shortcuts.filter((_, i) => i !== editing)}
          dictionary={settings.dictionary}
          onSave={save}
          onClose={() => setEditing(null)}
        />
      )}
    </RowGroup>
  );
}

function describe(count: number, full: boolean): string {
  if (full) return "There is no room for more. Remove one to add another.";
  if (count === 0) return "Say a few words while you dictate, and a longer text is written, such as an address or a signature.";
  return "Say them while you dictate, as many as you like.";
}
