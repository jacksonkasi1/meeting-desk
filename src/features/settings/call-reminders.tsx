import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import type { CallReminders } from "@/types";
import type { PanelProps } from "./panel";

/** Noticing calls in other apps. */
export function CallReminderSettings({ settings, update }: PanelProps) {
  const reminders = settings.callReminders;
  const change = (patch: Partial<CallReminders>) => update({ callReminders: { ...reminders, ...patch } });
  return (
    <RowGroup
      title="Calls"
      hint="Meeting Desk notices which call app or browser uses the microphone, never what is said or shown there."
    >
      <Row title="Offer to record calls" description="Shows a small notice for a few seconds when a call begins. You decide.">
        <Switch label="Offer to record calls" checked={reminders.offer} onChange={(offer) => change({ offer })} />
      </Row>
      <Row title="Ask to stop when a call ends" description="Only for a call you are recording.">
        <Switch
          label="Ask to stop when a call ends"
          checked={reminders.askToStop}
          onChange={(askToStop) => change({ askToStop })}
        />
      </Row>
      {reminders.askToStop && (
        <Row title="Stop without an answer" description="Stops 20 seconds after asking, unless you keep recording.">
          <Switch
            label="Stop without an answer"
            checked={reminders.stopUnasked}
            onChange={(stopUnasked) => change({ stopUnasked })}
          />
        </Row>
      )}
    </RowGroup>
  );
}
