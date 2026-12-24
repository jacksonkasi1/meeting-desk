import { X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { useAction } from "@/hooks/use-action";
import { useEscape } from "@/hooks/use-escape";
import { cn } from "@/lib/cn";
import { notifyDone } from "@/stores/brief";
import { leaveVersion, type ShownVersion } from "@/stores/shown-version";
import ReadOnlyText from "../read-only-text";
import { useComparison } from "./use-comparison";

interface VersionPageProps {
  version: ShownVersion;
  className?: string;
}

/** An earlier state of a text to read, in place of the present one. */
export function VersionPage({ version, className }: VersionPageProps) {
  const { key, title, doc, onRestore, onClose } = version;
  const { busy, run } = useAction();
  const now = useComparison(version);
  useEscape(onClose);
  const restore = () =>
    run(async () => {
      await onRestore();
      leaveVersion();
      notifyDone("Brought back");
    });
  return (
    <section aria-label={title} className={cn("animate-fade-in", className)}>
      <div className="sticky top-0 z-10 mb-4 border-b border-line bg-canvas py-2">
        <div className="flex items-center gap-1">
          <p role="status" className="min-w-0 flex-1 text-label font-medium">
            {title}
          </p>
          <Button size="sm" variant="primary" disabled={busy} onClick={() => void restore()}>
            Bring back
          </Button>
          <IconButton label="Back to the present text" onClick={leaveVersion} className="size-7">
            <X />
          </IconButton>
        </div>
        {now && <p className="pt-1 text-caption text-muted">Marked lines come back, crossed-out ones go.</p>}
      </div>
      <ReadOnlyText label={title} textKey={key} doc={now ?? doc} becomes={now ? doc : undefined} />
    </section>
  );
}
