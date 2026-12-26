import { Row } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { PermissionNote } from "@/features/recording/permission-note";
import { useAccess } from "@/hooks/use-access";
import { askFor } from "@/services/access";
import { showMacCalendar } from "@/stores/mac-calendar";
import { attempt } from "@/stores/toasts";
import type { PanelProps } from "./panel";

const TITLE = "Show events from your Mac's Calendar";

/** Off until it is asked for. Turning it on lets macOS ask whether the Calendar may be read. */
export function CalendarRow({ settings, update }: PanelProps) {
  const on = settings.macCalendar;
  const { permission, refresh } = useAccess("calendar", on);
  const request = async () => {
    await attempt(() => askFor("calendar"));
    await refresh();
  };
  const change = async (macCalendar: boolean) => {
    if (!macCalendar) return update({ macCalendar });
    await showMacCalendar();
    await refresh();
  };
  return (
    <Row
      title={TITLE}
      description="Lists the day's events in the calendar beside your meetings, so a recording can take the name of one. They are only read, and nothing of them is kept or sent."
      below={
        on &&
        permission &&
        permission !== "granted" && (
          <PermissionNote access="calendar" permission={permission} onRequest={() => void request()} />
        )
      }
    >
      <Switch label={TITLE} checked={on} onChange={(next) => void change(next)} />
    </Row>
  );
}
