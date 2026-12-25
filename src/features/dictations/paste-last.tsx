import { Button } from "@/components/ui/button";
import { go } from "@/stores/nav";
import { Keys } from "./keys";

/** How the last dictation is typed again, and where that is changed. */
export function PasteLast({ keys }: { keys: string[] | null }) {
  return (
    <p className="flex flex-wrap items-center gap-x-1.5 gap-y-1 text-label text-muted">
      {keys ? (
        <>
          Press <Keys keys={keys} /> in any app to paste the last one again.
        </>
      ) : (
        "Pasting the last one again has no shortcut."
      )}
      <Button variant="ghost" size="sm" onClick={() => go({ name: "settings", tab: "dictation" })}>
        {keys ? "Change" : "Choose One"}
      </Button>
    </p>
  );
}
