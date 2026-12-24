import { useId } from "react";
import { LanguagePicker } from "@/components/language-picker";
import { Disclosure } from "@/components/ui/disclosure";
import { Field } from "@/components/ui/field";
import { SwitchField } from "@/components/ui/switch-field";
import { type ImportOptions as Options, setImportOptions, useImports } from "@/stores/imports";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";

/** For these files only, unlike the language in Settings. */
export function ImportOptions() {
  const id = useId();
  const usual = useSettings((s) => s.settings?.defaultLanguage ?? null);
  const { language = usual, separate } = useImports((s) => s.options);
  const set = (change: Partial<Options>) => void attempt(() => setImportOptions(change));
  return (
    <Disclosure label="Language and channels" panelClassName="max-w-md space-y-4">
      <p className="text-label text-muted">For the files that haven't started yet.</p>
      <Field label="Language" htmlFor={id}>
        <LanguagePicker
          id={id}
          value={language}
          onChange={(next) => set({ language: next })}
          className="w-full"
        />
      </Field>
      <SwitchField
        label="Keep channels separate"
        hint="Turn on if each person had their own microphone."
        checked={separate}
        onChange={(next) => set({ separate: next })}
      />
    </Disclosure>
  );
}
