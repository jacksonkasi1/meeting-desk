import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { FIELD } from "@/components/ui/input";
import { Note } from "@/components/ui/note";
import { RowGroup } from "@/components/ui/rows";
import { useDictationField } from "@/features/dictation/dictate-button";
import { DictationHere } from "@/features/dictation/dictation-here";
import { MicButton } from "@/features/dictation/mic-button";
import { shortcutName } from "@/features/settings/shortcut";
import { ShortcutField } from "@/features/settings/shortcut-field";
import { refuseTaken } from "@/features/settings/shortcut-uses";
import { useShortcutsInfo } from "@/features/settings/use-shortcuts-info";
import { cn } from "@/lib/cn";
import { useSettings } from "@/stores/settings";
import { useSetup } from "@/stores/setup";
import type { Readiness } from "./readiness";
import { SetupPage } from "./setup-page";
import { useWordsReadiness } from "./use-readiness";

/** What stands between a person and a first dictation, said calmly, with the way there. */
function Before({ words }: { words: Readiness }) {
  const show = useSetup((s) => s.show);
  if (words.state === "ready") return null;
  const coming = words.state === "coming";
  return (
    <Note
      className="mb-6"
      role="status"
      action={
        <Button size="sm" variant={coming ? "secondary" : "primary"} onClick={() => show("words")}>
          {coming ? "Show Download" : "Choose Now"}
        </Button>
      }
    >
      {coming
        ? `${words.text}. Dictation works as soon as it is ready.`
        : "One thing first: choose who writes down your words."}
    </Note>
  );
}

/** One dictation into a box of our own, with the shortcut that works everywhere. */
export function TryStep() {
  const show = useSetup((s) => s.show);
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("");
  const floating = useSettings((s) => s.settings?.floating);
  const chosen = floating?.dictate ?? null;
  const { infoOf, access, choose } = useShortcutsInfo();
  const info = infoOf("dictate");
  const hasKeys = chosen !== null && !!info?.label;
  // A key alone is only heard once macOS allows it. Until then other keys stand in.
  const lone = chosen && info?.problem === "needs_accessibility" ? shortcutName(chosen) : null;
  const words = useWordsReadiness();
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
      <Before words={words} />
      {floating && (
        <RowGroup>
          <ShortcutField
            title="Dictate"
            description="Tap to start and stop, or hold it while you speak. Press the keys on the right to choose others."
            value={chosen}
            info={info}
            allowLone
            showWorking
            refuse={refuseTaken(floating, "dictate")}
            onChange={(shortcut) => void choose("dictate", shortcut)}
          />
        </RowGroup>
      )}
      <p id="try-how">
        {hasKeys
          ? "Click in the box, press the shortcut and speak. Press it again when you are done."
          : "Click in the box, press the microphone and speak. Press it again when you are done."}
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
        {access && !access.allowed && (
          <p>
            Once typing into other apps is allowed, {lone ? `${lone} alone works too and ` : ""}your words are typed for
            you. Until then they are copied and you press ⌘V.{" "}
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
