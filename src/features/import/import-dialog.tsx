import { FileAudio, X } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { LanguagePicker } from "@/components/language-picker";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Dialog } from "@/components/ui/dialog";
import { Disclosure } from "@/components/ui/disclosure";
import { Field } from "@/components/ui/field";
import { IconButton } from "@/components/ui/icon-button";
import { ErrorNote } from "@/components/ui/note";
import { Progress } from "@/components/ui/progress";
import { Switch } from "@/components/ui/switch";
import { fileName, plural } from "@/lib/format";
import { api, toAppError } from "@/services/api";
import { go } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import { attempt } from "@/stores/toasts";
import type { AppError, Meeting } from "@/types";

/** Picks files first, then asks for the options that apply to all of them. */
export function ImportDialog({ onClose }: { onClose: () => void }) {
  const [paths, setPaths] = useState<string[] | null>(null);
  const picking = useRef(false);

  useEffect(() => {
    if (picking.current) return;
    picking.current = true;
    void attempt(api.pickAudioFiles).then((picked) => {
      if (picked?.length) setPaths(picked);
      else onClose();
    });
  }, [onClose]);

  return paths && <ImportOptions initial={paths} onClose={onClose} />;
}

function ImportOptions({ initial, onClose }: { initial: string[]; onClose: () => void }) {
  const id = useId();
  const [paths, setPaths] = useState(initial);
  const [language, setLanguage] = useState(useSettings((s) => s.settings?.defaultLanguage ?? null));
  const [separate, setSeparate] = useState(false);
  const [importing, setImporting] = useState<string | null>(null);
  const [failures, setFailures] = useState<{ path: string; error: AppError }[]>([]);

  const run = async () => {
    setFailures([]);
    const imported: Meeting[] = [];
    const failed: typeof failures = [];
    for (const path of paths) {
      setImporting(path);
      try {
        imported.push(await api.importAudio(path, language, separate));
      } catch (cause) {
        failed.push({ path, error: toAppError(cause) });
      }
    }
    setImporting(null);
    if (failed.length > 0) {
      // Only the failed files stay, so trying again imports nothing twice.
      setPaths(failed.map((f) => f.path));
      setFailures(failed);
      return;
    }
    onClose();
    const only = imported.length === 1 ? imported[0] : undefined;
    go(only ? { name: "transcript", id: only.id } : { name: "queue" });
  };

  const busy = importing !== null;
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && onClose()}
      title="Import audio"
      description="Keep the original file until its transcript is ready."
      footer={
        <>
          <Button onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button variant="primary" onClick={() => void run()} disabled={busy}>
            {busy ? "Importing…" : failures.length ? "Try again" : `Import ${plural(paths.length, "file")}`}
          </Button>
        </>
      }
    >
      <div className="space-y-5">
        <Card className="max-h-52 overflow-y-auto py-1.5">
          <ul>
            {paths.map((path) => (
              <li key={path} className="flex min-h-10 items-center gap-3 pr-2 pl-4">
                <FileAudio aria-hidden className="size-4 shrink-0 text-muted" />
                <span className="min-w-0 flex-1 truncate">{fileName(path)}</span>
                {!busy && paths.length > 1 && (
                  <IconButton
                    label={`Remove ${fileName(path)}`}
                    onClick={() => setPaths(paths.filter((p) => p !== path))}
                    className="[&_svg]:size-4"
                  >
                    <X />
                  </IconButton>
                )}
              </li>
            ))}
          </ul>
        </Card>
        {failures.map(({ path, error }) => (
          <ErrorNote
            key={path}
            error={{ ...error, message: `${fileName(path)}: ${error.message}` }}
          />
        ))}
        <Field label="Language" htmlFor={id}>
          <LanguagePicker id={id} value={language} onChange={setLanguage} className="w-full" />
        </Field>
        <Disclosure label="Advanced">
          <div className="flex items-center justify-between gap-4">
            <div>
              <p className="font-medium">Keep channels separate</p>
              <p className="text-label text-muted">
                Turn on if each person had their own microphone.
              </p>
            </div>
            <Switch label="Keep channels separate" checked={separate} onChange={setSeparate} />
          </div>
        </Disclosure>
        {importing && (
          <div role="status">
            <p className="mb-2 truncate text-label text-muted">
              Adding {fileName(importing)}
            </p>
            <Progress label="Import progress" value={null} />
          </div>
        )}
      </div>
    </Dialog>
  );
}
