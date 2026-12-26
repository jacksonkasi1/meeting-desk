import { Button } from "@/components/ui/button";
import { HELP_LABEL } from "@/features/dictation/help";
import { errorText } from "@/lib/error-text";
import { dictation } from "@/services/float";
import type { RewriteCard } from "@/types";

/** Nothing could be read: why, and the one button that leads on. */
export function Trouble({ card }: { card: RewriteCard }) {
  const { trouble, help } = card;
  return (
    <main className="flex min-h-0 flex-1 flex-col items-start gap-3 px-3.5 pb-3">
      <p role="alert" className="text-label text-muted">
        {trouble ? errorText(trouble) : "Select some text in any app, then press the shortcut again."}
      </p>
      {help && (
        <Button size="sm" onClick={() => void dictation.help(help).catch(() => undefined)}>
          {HELP_LABEL[help]}
        </Button>
      )}
    </main>
  );
}
