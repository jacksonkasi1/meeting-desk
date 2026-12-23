import { Note } from "@/components/ui/note";
import { Row } from "@/components/ui/rows";
import { Select } from "@/components/ui/select";
import { bytes, memory } from "@/lib/format";
import { useSettings } from "@/stores/settings";
import type { RecoveryPolicy, SystemInfo } from "@/types";
import { AdvancedRows } from "./advanced-rows";
import type { PanelProps } from "./panel";

const RECOVERY: { value: RecoveryPolicy; label: string }[] = [
  { value: "recoverable", label: "Recover recordings" },
  { value: "memory_only", label: "Memory only" },
];

/** The default also states the risk of the other choice, before it is made. */
const RECOVERY_MEANING: Record<RecoveryPolicy, string> = {
  recoverable:
    "Recordings are encrypted, and the key is kept in your Mac's Keychain. Someone who can unlock your Mac account could open them. Memory only is more private, but a recording is lost if the app stops before it is transcribed.",
  memory_only: "Recordings are encrypted, and the key is never saved.",
};

export function PrivacyAdvanced({ settings, update }: PanelProps) {
  const info = useSettings((s) => s.info);
  return (
    <AdvancedRows>
      <Row
        title="After a crash"
        description={RECOVERY_MEANING[settings.recovery]}
        below={
          settings.recovery === "memory_only" && (
            <Note tone="warn">
              If Meeting Desk quits or crashes, or your Mac restarts, before a meeting is
              transcribed, that recording is lost and can't be recovered.
            </Note>
          )
        }
      >
        <Select
          label="After a crash"
          value={settings.recovery}
          options={RECOVERY}
          onChange={(recovery) => update({ recovery })}
          className="w-56"
        />
      </Row>
      {info && <Row title="Details" below={<Details info={info} />} />}
    </AdvancedRows>
  );
}

function Details({ info }: { info: SystemInfo }) {
  const facts = [
    ["Recordings", bytes(info.audioBytes)],
    ["Transcripts", bytes(info.databaseBytes)],
    ["AI models", bytes(info.modelBytes)],
    ["Chip", info.chip],
    ["Memory", memory(info.memoryBytes)],
  ];
  return (
    <dl className="space-y-1.5 text-label">
      {facts.map(([name, value]) => (
        <div key={name} className="flex justify-between gap-8">
          <dt className="text-muted">{name}</dt>
          <dd className="tabular-nums">{value}</dd>
        </div>
      ))}
    </dl>
  );
}
