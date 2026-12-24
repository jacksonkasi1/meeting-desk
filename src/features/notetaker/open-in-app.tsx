import { Button } from "@/components/ui/button";
import { windows } from "@/services/windows";
import { attempt } from "@/stores/toasts";

/** For what this window only shows. */
export function OpenInApp({ meetingId, part }: { meetingId: string; part: "transcript" | "summary" }) {
  return (
    <Button size="sm" onClick={() => void attempt(() => windows.openMain(`transcript/${meetingId}/${part}`))}>
      Open in Meeting Desk
    </Button>
  );
}
