import { ChevronLeft } from "lucide-react";
import { Button } from "@/components/ui/button";
import { go } from "@/stores/nav";

/** The way back from a screen that Meetings leads to. */
export function BackToMeetings() {
  return (
    <Button
      variant="ghost"
      aria-label="Back to meetings"
      onClick={() => go({ name: "meetings" })}
      className="-ml-2.5 gap-1 pr-3 pl-2"
    >
      <ChevronLeft /> Meetings
    </Button>
  );
}
