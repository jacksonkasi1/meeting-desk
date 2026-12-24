import { Button } from "@/components/ui/button";
import { clearFiles, continueFiles, retryFiles, stopFiles } from "@/stores/imports";
import { attempt } from "@/stores/toasts";
import type { ImportGroupState } from "./use-import-group";

export function GroupActions({ group: { failed, held, paused } }: { group: ImportGroupState }) {
  return (
    <div className="ml-auto flex shrink-0 items-center gap-1">
      {paused + failed > 0 && (
        <Button size="sm" variant="ghost" onClick={clearFiles}>
          Clear
        </Button>
      )}
      {failed > 0 && (
        <Button size="sm" onClick={retryFiles}>
          Try again
        </Button>
      )}
      {paused > 0 && (
        <Button size="sm" onClick={continueFiles}>
          Continue
        </Button>
      )}
      {paused === 0 && held > 0 && (
        <Button size="sm" variant="ghost" onClick={() => void attempt(stopFiles)}>
          Stop
        </Button>
      )}
    </div>
  );
}
