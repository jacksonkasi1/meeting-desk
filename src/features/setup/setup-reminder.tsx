import { X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { useSetup } from "@/stores/setup";
import { useMissing } from "./use-missing";

/**
 * One slim line under the app while something the setup left open keeps it
 * from recording or dictating. Never for people who used the app before the
 * setup existed, and never again once it is put away.
 */
export function SetupReminder() {
  const reminds = useSetup((s) => s.reminds);
  return reminds ? <StillOpen /> : null;
}

function StillOpen() {
  const show = useSetup((s) => s.show);
  const hide = useSetup((s) => s.hideReminder);
  const missing = useMissing();
  const [first] = missing;
  if (!first) return null;
  return (
    <aside
      aria-label="Setup"
      className="flex shrink-0 animate-rise-in items-center gap-2 border-t border-line bg-sidebar py-1.5 pr-2 pl-4 text-label"
    >
      <p className="min-w-0 flex-1 truncate text-muted">Still to set up: {missing.map(({ what }) => what).join(", ")}.</p>
      <Button size="sm" onClick={() => show(first.step)}>
        Finish Setup
      </Button>
      <IconButton label="Don't remind me again" onClick={hide}>
        <X />
      </IconButton>
    </aside>
  );
}
