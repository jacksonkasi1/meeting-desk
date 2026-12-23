import { Row } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { PermissionNote } from "@/features/recording/permission-note";
import { useComputerPermission } from "@/features/recording/use-computer-permission";
import { askFor } from "@/services/access";
import { attempt } from "@/stores/toasts";
import type { PanelProps } from "./panel";

const TITLE = "Record the other people on calls";

export function CallSoundRow({ settings, update }: PanelProps) {
  const on = settings.computerSound;
  const { permission, refresh } = useComputerPermission(on);
  const request = async () => {
    await attempt(() => askFor("computer"));
    await refresh();
  };
  return (
    <Row
      title={TITLE}
      description="Records what your Mac plays, such as Google Meet, Zoom or Discord."
      below={
        on &&
        permission &&
        permission !== "granted" && (
          <PermissionNote access="computer" permission={permission} onRequest={() => void request()} />
        )
      }
    >
      <Switch label={TITLE} checked={on} onChange={(computerSound) => update({ computerSound })} />
    </Row>
  );
}
