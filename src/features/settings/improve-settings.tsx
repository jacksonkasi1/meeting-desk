import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { improving } from "@/services/rewrite";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";
import type { PanelProps } from "./panel";
import { ShortcutField } from "./shortcut-field";
import { refuseTaken } from "./shortcut-uses";
import { TypingCheckSettings } from "./typing-check";
import { useShortcutsInfo } from "./use-shortcuts-info";
import { WritingMemorySettings } from "./writing-memory";

/** Text written in other apps: a better version of what is selected, the way a person writes, and their mistakes. */
export function ImproveSettings(props: PanelProps) {
  const { floating, online } = props.settings;
  const { infoOf, access, choose } = useShortcutsInfo();
  const setOnline = (on: boolean) =>
    attempt(async () => useSettings.setState({ settings: await improving.setOnline(on) }));
  return (
    <>
      <RowGroup
        title="Selected text"
        hint="Select text in any app and press the shortcut. A small card shows its mistakes and writes a new version, which you check before it replaces the text."
      >
        <ShortcutField
          title="Improve Selected Text"
          description="Also in the menu of the floating button. New versions need a model for summaries; spelling and grammar are checked by macOS."
          value={floating.improve}
          info={infoOf("improve")}
          refuse={refuseTaken(floating, "improve")}
          onChange={(shortcut) => void choose("improve", shortcut)}
        />
        {online.assistant && (
          <Row
            title={`Write new versions online with ${online.assistant.name}`}
            description="The text you select is then sent to this online model each time you ask for a new version. Off: the model on this Mac writes them, and nothing is sent."
          >
            <Switch
              label={`Write new versions online with ${online.assistant.name}`}
              checked={online.rewrites}
              onChange={(on) => void setOnline(on)}
            />
          </Row>
        )}
      </RowGroup>
      <WritingMemorySettings {...props} />
      <TypingCheckSettings {...props} allowed={access?.allowed ?? null} />
    </>
  );
}
