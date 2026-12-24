import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import type { FloatingSettings as Floating, FloatPlace } from "@/types";
import type { PanelProps } from "./panel";
import { ShortcutField } from "./shortcut-field";
import { TypingRow } from "./typing-row";
import { useShortcutsInfo } from "./use-shortcuts-info";

const PLACES: { value: FloatPlace; label: string }[] = [
  { value: "bottom", label: "Bottom" },
  { value: "left", label: "Left edge" },
  { value: "right", label: "Right edge" },
];

/** The small control over all apps, and dictating with it. */
export function FloatingSettings({ settings: { floating }, update }: PanelProps) {
  const { infoOf, access, choose, allowTyping } = useShortcutsInfo();
  const change = (patch: Partial<Floating>) => update({ floating: { ...floating, ...patch } });
  return (
    <RowGroup title="Floating control">
      <Row title="Show over other apps" description="Dictate, take notes and record from anywhere.">
        <Switch label="Show over other apps" checked={floating.show} onChange={(show) => change({ show })} />
      </Row>
      {floating.show && (
        <Row title="Position" description="You can also drag it there.">
          <Select
            label="Position"
            value={floating.place}
            options={PLACES}
            onChange={(place) => change({ place })}
            className="w-32"
          />
        </Row>
      )}
      <Row title="Show words while you speak">
        <Switch
          label="Show words while you speak"
          checked={floating.liveWords}
          onChange={(liveWords) => change({ liveWords })}
        />
      </Row>
      <ShortcutField
        title="Dictate"
        description="Tap to start and stop, or hold it while you speak."
        value={floating.dictate}
        info={infoOf("dictate")}
        allowLone
        onChange={(shortcut) => void choose("dictate", shortcut)}
      />
      <ShortcutField
        title="Notetaker"
        value={floating.notetaker}
        info={infoOf("notetaker")}
        onChange={(shortcut) => void choose("notetaker", shortcut)}
      />
      <ShortcutField
        title="Quick Notes"
        value={floating.quickNotes}
        info={infoOf("quick_notes")}
        onChange={(shortcut) => void choose("quick_notes", shortcut)}
      />
      <TypingRow access={access} onAllow={() => void allowTyping()} />
    </RowGroup>
  );
}
