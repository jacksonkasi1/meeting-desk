import { Note } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { RETENTION_LABEL } from "@/lib/labels";
import { useSettings } from "@/stores/settings";
import type { RetentionPolicy } from "@/types";
import type { PanelProps } from "./panel";
import { PrivacyAdvanced } from "./privacy-advanced";
import { StorageRows } from "./storage-rows";
import { TranscriptRetention } from "./transcript-retention";

const RETENTION: Record<RetentionPolicy, string> = {
  after_transcription: "Most private, but you can't play the audio or transcribe it again.",
  after_review: "You can play the audio and transcribe it again until you finish the review.",
  after_seven_days: "You can play the audio and transcribe it again for a week.",
  after_thirty_days: "You can play the audio and transcribe it again for a month.",
  keep: "You can always play the audio and transcribe it again, but it uses more space.",
};

const RETENTION_OPTIONS = (Object.keys(RETENTION) as RetentionPolicy[]).map((value) => ({
  value,
  label: RETENTION_LABEL[value],
}));

export function PrivacySettings({ settings, update }: PanelProps) {
  const folderMissing = useSettings((s) => s.info?.storageAvailable === false);
  return (
    <>
      {folderMissing && (
        <Note tone="warn" role="alert" className="mb-7">
          The recordings folder isn't available. Reconnect the disk or choose another folder under
          Storage. You can't record until then.
        </Note>
      )}
      <RowGroup title="Privacy">
        <Row title="Delete recordings" description={RETENTION[settings.retention]}>
          <Select
            label="Delete recordings"
            value={settings.retention}
            options={RETENTION_OPTIONS}
            onChange={(retention) => update({ retention })}
            className="w-56"
          />
        </Row>
        <TranscriptRetention
          days={settings.transcriptRetentionDays}
          onChange={(transcriptRetentionDays) => update({ transcriptRetentionDays })}
        />
        <Row
          title="Block internet access"
          description="Only downloading AI models uses the internet. Blocking stops that too."
        >
          <Switch
            label="Block internet access"
            checked={settings.blockNetwork}
            onChange={(blockNetwork) => update({ blockNetwork })}
          />
        </Row>
      </RowGroup>
      <RowGroup title="Storage">
        <StorageRows savedPath={settings.storagePath} />
      </RowGroup>
      <PrivacyAdvanced settings={settings} update={update} />
    </>
  );
}
