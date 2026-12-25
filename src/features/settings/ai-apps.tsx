import { CopyButton } from "@/components/ui/copy-button";
import { ErrorNote } from "@/components/ui/note";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { OnlineModels } from "@/features/models/online-models";
import { VoiceToText } from "@/features/models/voice-to-text";
import { dateTime } from "@/lib/format";
import { useSettings } from "@/stores/settings";
import type { AiAppsAccess, ConnectedAiApp } from "@/types";
import { useAiApps } from "./use-ai-apps";

/**
 * All ways of working with other AI apps: their models answer in here, a
 * service writes down what is said, or they read the meetings themselves.
 */
export function AiAppsSettings() {
  const access = useSettings((s) => s.settings?.aiApps);
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  const { info, error, busy, setAccess } = useAiApps();
  if (!access) return null;
  return (
    <>
      <OnlineModels blocked={blocked} />
      <VoiceToText blocked={blocked} />
      <Access access={access} busy={busy} onChange={setAccess} />
      {access.read && error && <ErrorNote error={error} className="mb-7" />}
      {access.read && info && (
        <>
          <RowGroup
            title="Set up the other app"
            hint="Do this once in each app. Then restart that app. Meeting Desk has to be open while it reads."
          >
            <Copyable
              title="Claude Code"
              description="Run this in Terminal."
              label="Copy command"
              text={info.command}
            />
            <Copyable
              title="Other apps"
              description="Add this to the app's settings for MCP servers."
              label="Copy configuration"
              text={info.configuration}
            />
          </RowGroup>
          <Connected apps={info.connected} />
        </>
      )}
    </>
  );
}

interface AccessProps {
  access: AiAppsAccess;
  busy: boolean;
  onChange: (access: AiAppsAccess) => void;
}

function Access({ access: { read, change }, busy, onChange }: AccessProps) {
  return (
    <RowGroup title="Use your meetings in other apps" hint="The other way round: you ask in Claude or another AI app, and it looks into your meetings.">
      <Row
        title="Let AI apps read your meetings"
        description={
          <>
            <p>
              Apps on this Mac that you connect, such as Claude, can read titles, names,
              transcripts, summaries and notes of all your meetings, and what is being said while
              you record. They never get the sound.
            </p>
            <p>An AI app may send what it reads to its own online service.</p>
          </>
        }
      >
        <Switch
          label="Let AI apps read your meetings"
          checked={read}
          disabled={busy}
          onChange={(next) => onChange({ read: next, change: false })}
        />
      </Row>
      <Row
        title="Let AI apps make changes"
        description="They can also create folders, move and rename meetings, add to your notes, and move meetings to the Trash. They can't delete anything for good."
      >
        <Switch
          label="Let AI apps make changes"
          checked={read && change}
          disabled={busy || !read}
          onChange={(next) => onChange({ read, change: next })}
        />
      </Row>
    </RowGroup>
  );
}

interface CopyableProps {
  title: string;
  description: string;
  label: string;
  text: string;
}

function Copyable({ title, description, label, text }: CopyableProps) {
  return (
    <Row
      title={title}
      description={description}
      below={
        <pre
          data-selectable
          className="rounded-control bg-press px-3 py-2 font-mono text-caption break-all whitespace-pre-wrap"
        >
          {text}
        </pre>
      }
    >
      <CopyButton label={label} text={() => text} />
    </Row>
  );
}

function Connected({ apps }: { apps: ConnectedAiApp[] }) {
  return (
    <RowGroup
      title="Connected now"
      hint="The names are what the apps call themselves. Meeting Desk can't check them."
    >
      {apps.length === 0 && <Row title={<span className="text-muted">No app is connected.</span>} />}
      {apps.map(({ id, name, sinceMs }) => (
        <Row key={id} title={name ? `“${name}”` : "An app that gave no name"}>
          <span className="text-label text-muted">Since {dateTime(sinceMs)}</span>
        </Row>
      ))}
    </RowGroup>
  );
}
