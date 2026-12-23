import { Lock } from "lucide-react";
import { type ReactNode, useCallback } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import { useAction } from "@/hooks/use-action";
import { useResource } from "@/hooks/use-resource";
import { bytes, duration } from "@/lib/format";
import { api } from "@/services/api";
import type { Meeting, MeetingOverview as Overview } from "@/types";

/** What a person wants to know about a meeting without opening it. */
export function MeetingOverview({ meeting }: { meeting: Meeting }) {
  const { id, durationMs, status } = meeting;
  const load = useCallback(() => api.meetingOverview(id), [id]);
  const { data, error } = useResource(load, "meetings-changed");
  // While another meeting's answer is still shown, there is none for this one.
  const overview = data?.meetingId === id ? data : null;
  if (error) return <ErrorNote error={error} />;
  if (!overview) return null;
  const { opening, speakers } = overview;
  return (
    <div className="space-y-5">
      <Part title="How it begins">
        {opening ? (
          <p data-selectable className="line-clamp-6 break-words">{opening}</p>
        ) : (
          <p className="text-muted">There is no transcript yet.</p>
        )}
      </Part>
      {durationMs > 0 && <Part title="Length">{duration(durationMs)}</Part>}
      {speakers.length > 0 && <Part title="Speakers">{speakers.join(", ")}</Part>}
      {status !== "recording" && (
        <Part title="Recording">
          <Recording meeting={meeting} overview={overview} />
        </Part>
      )}
    </div>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div>
      <h3 className="mb-1 text-caption font-medium text-muted">{title}</h3>
      {children}
    </div>
  );
}

function Recording({ meeting, overview }: { meeting: Meeting; overview: Overview }) {
  const { audioBytes, audioPath } = overview;
  const { busy, run } = useAction();
  if (meeting.audioState !== "available") return <p>{gone(meeting)}</p>;
  if (audioBytes === 0) return <p>There is no audio yet.</p>;
  if (!audioPath) return <p>{bytes(audioBytes)}, on a disk that isn't connected.</p>;
  return (
    <div className="space-y-2.5">
      <p data-selectable className="text-label break-all">{audioPath}</p>
      <p className="flex gap-1.5 text-label text-muted">
        <Lock aria-hidden className="mt-0.5 size-3.5 shrink-0" />
        <span>{bytes(audioBytes)}. Encrypted. It can only be opened in Meeting Desk.</span>
      </p>
      <Button size="sm" disabled={busy} onClick={() => void run(() => api.revealMeetingAudio(meeting.id))}>
        Show in Finder
      </Button>
    </div>
  );
}

function gone({ audioState }: Meeting): string {
  if (audioState === "key_lost") return "The audio can't be unlocked any more.";
  if (audioState === "disposal_failed") return "The audio can't be opened any more. Meeting Desk is still removing its files.";
  return "The audio was deleted.";
}
