import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { FIELD } from "@/components/ui/input";
import { Keycaps } from "@/components/ui/keycaps";
import { Note } from "@/components/ui/note";
import { useDictationField } from "@/features/dictation/dictate-button";
import { DictationHere } from "@/features/dictation/dictation-here";
import { MicButton } from "@/features/dictation/mic-button";
import { labelKeys, shortcutKeys } from "@/features/settings/shortcut";
import { ShortcutField } from "@/features/settings/shortcut-field";
import { refuseTaken } from "@/features/settings/shortcut-uses";
import { useShortcutsInfo } from "@/features/settings/use-shortcuts-info";
import { cn } from "@/lib/cn";
import { useSettings } from "@/stores/settings";
import { useSetup } from "@/stores/setup";
import type { Shortcut, ShortcutInfo } from "@/types";
import { SetupPage } from "./setup-page";
import { useWordsReadiness } from "./use-readiness";

/** The keys that start dictation now, which may be others until typing is allowed. */
function keysNow(chosen: Shortcut | null, info: ShortcutInfo | undefined): string[] | null {
  if (!chosen || !info?.label) return null;
  return info.problem ? labelKeys(info.label) : shortcutKeys(chosen, info.label);
}

/** One dictation into a box of our own, with the shortcut that works everywhere. */
export function TryStep() {
  const show = useSetup((s) => s.show);
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("");
  const floating = useSettings((s) => s.settings?.floating);
  const chosen = floating?.dictate ?? null;
  const { infoOf, access, choose } = useShortcutsInfo();
  const keys = keysNow(chosen, infoOf("dictate"));
  const ready = useWordsReadiness().state === "ready";
  const worked = text.trim() !== "";
  const box = useDictationField(field);
  // The shortcut writes where the cursor is, so the box has it from the start.
  useEffect(() => field.current?.focus({ preventScroll: true }), []);
  return (
    <SetupPage
      step="try"
      title="Try dictation"
      text="Say a sentence and watch it being written. The same shortcut works in every app, wherever the cursor is."
      done={worked}
    >
      {!ready && (
        <Note tone="warn" className="mb-4" action={<Button size="sm" onClick={() => show("words")}>Choose</Button>}>
          Dictation needs something that writes down your words. Choose it first.
        </Note>
      )}
      {floating && (
        <Card className="mb-5 px-4">
          <ShortcutField
            title="Dictate"
            description="Tap to start and stop, or hold it while you speak. Press the box on the right to choose another."
            value={chosen}
            info={infoOf("dictate")}
            allowLone
            refuse={refuseTaken(floating, "dictate")}
            onChange={(shortcut) => void choose("dictate", shortcut)}
          />
        </Card>
      )}
      <p id="try-how" className="flex flex-wrap items-center gap-x-1.5 gap-y-1">
        {keys ? (
          <>
            Click in the box, press <Keycaps keys={keys} />
            <span className="sr-only">{keys.join(" ")}</span> and speak. Press it again when you are done.
          </>
        ) : (
          "Click in the box, press the microphone and speak. Press it again when you are done."
        )}
      </p>
      <div className="relative mt-3">
        <textarea
          ref={field}
          rows={4}
          aria-label="Try dictation here"
          aria-describedby="try-how"
          placeholder="Your words appear here."
          value={text}
          onChange={(event) => setText(event.target.value)}
          className={cn(FIELD, "block w-full resize-none px-3 py-2.5 pr-11")}
        />
        <MicButton field={box} label="Dictate into the box" className="absolute right-1.5 bottom-1.5" />
      </div>
      <div className="mt-3 space-y-2 text-label text-muted">
        {worked && (
          <p role="status" className="animate-fade-in font-medium text-accent-text">
            It works. Dictation is ready in every app.
          </p>
        )}
        {!keys && <p>No shortcut is set for dictation. Choose one above.</p>}
        {access && !access.allowed && (
          <p>
            In other apps your words are copied and you press ⌘V, until typing into other apps is allowed.{" "}
            <Button variant="link" onClick={() => show("permissions")}>
              Open Permissions
            </Button>
          </p>
        )}
      </div>
      {/* Below everything, so that it covers nothing and moves nothing. */}
      <div className="mt-4 flex justify-center">
        <DictationHere field={box} />
      </div>
    </SetupPage>
  );
}
