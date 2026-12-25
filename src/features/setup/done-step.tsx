import { CircleCheck, CircleDashed, LoaderCircle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { ModelProgress } from "@/features/models/model-progress";
import { cn } from "@/lib/cn";
import { useModels } from "@/stores/models";
import { useSettings } from "@/stores/settings";
import { type SetupStep, useSetup } from "@/stores/setup";
import type { MicPermission, ModelInfo, ModelPurpose } from "@/types";
import type { Readiness } from "./readiness";
import { SetupPage } from "./setup-page";
import { usePermissions } from "./use-permissions";
import { useAssistantReadiness, useWordsReadiness } from "./use-readiness";

const ICON = { ready: CircleCheck, coming: LoaderCircle, missing: CircleDashed };
const LOOK = { ready: "text-accent-text", coming: "animate-spin text-muted", missing: "text-muted" };

interface LineProps {
  title: string;
  /** Null until it is known. */
  is: Readiness | null;
  /** The download that it waits for. */
  coming?: ModelInfo;
  /** Where it is set up. */
  step: SetupStep;
}

function Line({ title, is, step, coming }: LineProps) {
  const show = useSetup((s) => s.show);
  if (!is) return null;
  const { state, text } = is;
  const Icon = ICON[state];
  return (
    <Row
      title={
        <span className="flex items-center gap-2">
          <Icon aria-hidden className={cn("size-4 shrink-0", LOOK[state])} />
          {title}
        </span>
      }
      description={text}
      below={coming && <div className="-mt-3"><ModelProgress model={coming} /></div>}
    >
      {state === "missing" && (
        <Button size="sm" aria-label={`Set up: ${title}`} onClick={() => show(step)}>
          Set Up
        </Button>
      )}
    </Row>
  );
}

/** `yes` is null until macOS has answered. */
function allowed(yes: boolean | null, without: string): Readiness | null {
  if (yes === null) return null;
  return yes ? { state: "ready", text: "Allowed" } : { state: "missing", text: without };
}
const granted = (permission: MicPermission | null) => permission && permission === "granted";

const LOGIN = "Open at login";
const CALLS = "Offer to record calls";

/** The download of one kind that is under way, with how far it is. */
const useComing = (purpose: ModelPurpose) =>
  useModels((s) => s.models?.find((m) => m.descriptor.purpose === purpose && m.status.kind === "downloading"));

/** Two things for every day, which Settings has too. Nothing is switched on unasked. */
function Everyday() {
  const settings = useSettings((s) => s.settings);
  const update = useSettings((s) => s.update);
  if (!settings) return null;
  const { startAtLogin, callReminders } = settings;
  return (
    <RowGroup title="Every day">
      <Row title={LOGIN} description="Dictation and recording are there without opening anything.">
        <Switch label={LOGIN} checked={startAtLogin} onChange={(on) => void update({ startAtLogin: on })} />
      </Row>
      <Row title={CALLS} description="Shows a small notice for a few seconds when a call begins. You decide.">
        <Switch
          label={CALLS}
          checked={callReminders.offer}
          onChange={(offer) => void update({ callReminders: { ...callReminders, offer } })}
        />
      </Row>
    </RowGroup>
  );
}

/** How things stand at the end, with a way back to whatever is still open. */
export function DoneStep() {
  const finish = useSetup((s) => s.finish);
  const { microphone, computer, typing } = usePermissions();
  const words = useWordsReadiness();
  const assistant = useAssistantReadiness();
  const speech = useComing("speech_to_text");
  const writer = useComing("summary");
  const all = [microphone.permission, computer.permission].every((p) => p === "granted") && typing?.allowed;
  // The Assistant is optional, so it holds nothing up.
  const settled = all && words.state === "ready";
  return (
    <SetupPage
      step="done"
      title={settled ? "Meeting Desk is ready" : "Almost ready"}
      text={
        settled
          ? "Start a recording from the list of meetings, or dictate in any app."
          : words.state === "coming" || assistant.state === "coming"
            ? "You can open Meeting Desk now. The download goes on, and what it brings is used as soon as it is ready."
            : "You can use Meeting Desk now and finish the rest whenever you like."
      }
      actions={
        <Button variant="primary" onClick={finish}>
          Open Meeting Desk
        </Button>
      }
    >
      <RowGroup>
        <Line title="Microphone" step="permissions" is={allowed(granted(microphone.permission), "Not allowed. Nothing can be recorded or dictated.")} />
        <Line title="Sound of other people on calls" step="permissions" is={allowed(granted(computer.permission), "Not allowed. Only your own voice is recorded.")} />
        <Line title="Type into other apps" step="permissions" is={allowed(typing?.allowed ?? null, "Not allowed. Dictated words are copied for you to paste.")} />
        <Line title="Your words" step="words" is={words} coming={speech} />
        <Line title="Assistant and summaries" step="assistant" is={assistant} coming={writer} />
      </RowGroup>
      <Everyday />
      <p className="px-1 text-label text-muted">You can open this setup again in Settings, under General.</p>
    </SetupPage>
  );
}
