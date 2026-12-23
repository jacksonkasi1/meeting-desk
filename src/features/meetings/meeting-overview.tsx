import { FolderOpen, Lock } from "lucide-react";
import { type ReactNode, useCallback } from "react";
import { Button } from "@/components/ui/button";
import { Disclosure } from "@/components/ui/disclosure";
import { ErrorNote } from "@/components/ui/note";
import { useAction } from "@/hooks/use-action";
import { useResource } from "@/hooks/use-resource";
import { bytes } from "@/lib/format";
import { api } from "@/services/api";
import type { Meeting, MeetingOverview as Overview } from "@/types";

/** Meaningful meeting preview without exposing raw file paths by default. */
export function MeetingOverview({ meeting }: { meeting: Meeting }) {
  const { id, status } = meeting;
  const load = useCallback(() => api.meetingOverview(id), [id]);
  const { data, error } = useResource(load, "meetings-changed");
  // While another meeting's answer is still shown, there is none for this one.
  const overview = data?.meetingId === id ? data : null;
  if (error) return <ErrorNote error={error} />;
  if (!overview) return null;
  const { opening, speakers } = overview;

  return (
    <div className="space-y-6">
      <Part title="Overview">
        {opening ? (
          <p data-selectable className="text-label leading-relaxed text-ink/90 break-words">
            {opening}
          </p>
        ) : (
          <p className="text-label text-muted">No transcript yet.</p>
        )}
      </Part>
      {speakers.length > 0 && (
        <Part title="Speakers">
          <ul className="flex flex-wrap gap-1.5">
            {speakers.map((name, index) => (
              <li
                key={name}
                className="inline-flex items-center gap-1.5 rounded-control bg-hover px-2 py-1 text-caption text-ink"
              >
                <span
                  aria-hidden
                  className="size-1.5 shrink-0 rounded-full"
                  style={{ backgroundColor: `var(--speaker-${index % 10})` }}
                />
                <span className="max-w-44 truncate">{name}</span>
              </li>
            ))}
          </ul>
        </Part>
      )}
      {status !== "recording" && (
        <div className="border-t border-line pt-3">
          <Disclosure label="Recording details" panelClassName="bg-canvas p-3">
            <RecordingDetails meeting={meeting} overview={overview} />
          </Disclosure>
        </div>
      )}
    </div>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h3 className="mb-2 text-micro font-medium tracking-wider text-muted uppercase">{title}</h3>
      {children}
    </section>
  );
}

function RecordingDetails({ meeting, overview }: { meeting: Meeting; overview: Overview }) {
  const { audioBytes, audioPath } = overview;
  const { busy, run } = useAction();
  if (meeting.audioState !== "available") {
    return <p className="text-caption text-muted">{gone(meeting)}</p>;
  }
  if (audioBytes === 0) {
    return <p className="text-caption text-muted">There is no audio yet.</p>;
  }
  if (!audioPath) {
    return (
      <p className="text-caption text-muted">
        {bytes(audioBytes)}, on a disk that isn't connected.
      </p>
    );
  }
  return (
    <div className="space-y-2.5">
      <p className="flex items-start gap-1.5 text-caption text-muted">
        <Lock aria-hidden className="mt-0.5 size-3.5 shrink-0" />
        <span>Encrypted · {bytes(audioBytes)}</span>
      </p>
      <p data-selectable className="text-caption break-all text-muted">
        {audioPath}
      </p>
      <Button
        size="sm"
        disabled={busy}
        onClick={() => void run(() => api.revealMeetingAudio(meeting.id))}
      >
        <FolderOpen /> Show in Finder
      </Button>
    </div>
  );
}

function gone({ audioState }: Meeting): string {
  if (audioState === "key_lost") return "The audio can't be unlocked any more.";
  if (audioState === "disposal_failed") {
    return "The audio can't be opened any more. Meeting Desk is still removing its files.";
  }
  return "The audio was deleted.";
}
