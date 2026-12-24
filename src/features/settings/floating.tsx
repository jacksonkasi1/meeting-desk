import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import type { FloatAction, FloatingSettings as Floating, FloatPlace, Shortcut } from "@/types";
import type { PanelProps } from "./panel";
import { sameShortcut } from "./shortcut";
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
  const used: [FloatAction, string, Shortcut | null][] = [
    ["dictate", "Dictate", floating.dictate],
    ["notetaker", "Notetaker", floating.notetaker],
    ["quick_notes", "Quick Notes", floating.quickNotes],
    ["paste_last", "Paste Last Dictation", floating.pasteLast],
    ["rewrite", "Change Selected Text", floating.rewrite],
  ];
  const refuse = (action: FloatAction) => (shortcut: Shortcut) => {
    const other = used.find(([name, , its]) => name !== action && sameShortcut(shortcut, its));
    return other ? `You use this for ${other[1]}.` : null;
  };
  return (
    <RowGroup title="Floating button">
      <Row title="Show the floating button" description="Dictate, take notes and record from any app.">
        <Switch label="Show the floating button" checked={floating.show} onChange={(show) => change({ show })} />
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
      <Row title="Sounds" description="A short one when it starts and stops listening. Silent while you record a meeting.">
        <Switch label="Sounds" checked={floating.sounds} onChange={(sounds) => change({ sounds })} />
      </Row>
      <Row
        title="Silence other sounds"
        description="Music and videos go silent while you dictate, then come back. Not while you record a meeting."
      >
        <Switch label="Silence other sounds" checked={floating.hush} onChange={(hush) => change({ hush })} />
      </Row>
      <ShortcutField
        title="Dictate"
        description="Tap to start and stop, or hold it while you speak."
        value={floating.dictate}
        info={infoOf("dictate")}
        allowLone
        refuse={refuse("dictate")}
        onChange={(shortcut) => void choose("dictate", shortcut)}
      />
      <ShortcutField
        title="Notetaker"
        value={floating.notetaker}
        info={infoOf("notetaker")}
        refuse={refuse("notetaker")}
        onChange={(shortcut) => void choose("notetaker", shortcut)}
      />
      <ShortcutField
        title="Quick Notes"
        value={floating.quickNotes}
        info={infoOf("quick_notes")}
        refuse={refuse("quick_notes")}
        onChange={(shortcut) => void choose("quick_notes", shortcut)}
      />
      <ShortcutField
        title="Paste Last Dictation"
        description="Types it again where the cursor is, for 10 minutes."
        value={floating.pasteLast}
        info={infoOf("paste_last")}
        refuse={refuse("paste_last")}
        onChange={(shortcut) => void choose("paste_last", shortcut)}
      />
      <ShortcutField
        title="Change Selected Text"
        description="Select text in any app, press this and say what to do, such as “make this shorter”. Needs a model for summaries."
        value={floating.rewrite}
        info={infoOf("rewrite")}
        refuse={refuse("rewrite")}
        onChange={(shortcut) => void choose("rewrite", shortcut)}
      />
      <TypingRow access={access} onAllow={() => void allowTyping()} />
    </RowGroup>
  );
}
