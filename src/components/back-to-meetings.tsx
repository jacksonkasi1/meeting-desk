import { ChevronLeft } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { go } from "@/stores/nav";

/** The way back from a screen that Meetings leads to. */
export function BackToMeetings() {
  return (
    <IconButton
      label="Back to meetings"
      variant="secondary"
      side="bottom"
      onClick={() => go({ name: "meetings" })}
    >
      <ChevronLeft />
    </IconButton>
  );
}
