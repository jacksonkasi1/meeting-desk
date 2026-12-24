import { Row } from "@/components/ui/rows";
import { BacklogButton } from "@/features/summary/backlog-button";
import { backlogText, useBacklog } from "@/features/summary/use-backlog";
import { useRecording } from "@/stores/recording";

/** The same offer as above the meetings, where it can be hidden. */
export function OlderMeetings() {
  const backlog = useBacklog();
  const recording = useRecording((s) => s.status !== null);
  const { data } = backlog;
  if (!data || data.missing + data.waiting === 0) return null;
  return (
    <Row title="Older meetings" description={backlogText(data, recording)}>
      <BacklogButton backlog={backlog} />
    </Row>
  );
}
