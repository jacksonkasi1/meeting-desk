import { Row, RowGroup } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { RETENTION_LABEL } from "@/lib/labels";
import type { RetentionPolicy } from "@/types";
import type { PanelProps } from "./panel";
import { PrivacyAdvanced } from "./privacy-advanced";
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
  return (
    <>
      <RowGroup>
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
          description="Only downloading AI models, and online models you connect, use the internet. Blocking stops both."
        >
          <Switch
            label="Block internet access"
            checked={settings.blockNetwork}
            onChange={(blockNetwork) => update({ blockNetwork })}
          />
        </Row>
      </RowGroup>
      <PrivacyAdvanced settings={settings} update={update} />
    </>
  );
}
