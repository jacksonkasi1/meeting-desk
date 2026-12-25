import { useState } from "react";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { ErrorNote, Note } from "@/components/ui/note";
import { SearchInput } from "@/components/ui/search-input";
import { useShortcutsInfo } from "@/features/settings/use-shortcuts-info";
import { useSettings } from "@/stores/settings";
import { DictationList } from "./dictation-list";
import { keysNow } from "./keys";
import { KEEP, NoDictations } from "./no-dictations";
import { PasteLast } from "./paste-last";
import { useDictations } from "./use-dictations";

/** Everything that was dictated into other apps and kept, to read, copy and find again. */
export function DictationsScreen() {
  const { query, setQuery, wanted, found, error, reload, some, remove, clear } = useDictations();
  const settings = useSettings((s) => s.settings);
  const update = useSettings((s) => s.update);
  const { infoOf } = useShortcutsInfo();
  const [clearing, setClearing] = useState(false);
  const floating = settings?.floating;
  const kept = settings?.dictationHistory ?? true;
  const keep = () => void update({ dictationHistory: true });
  return (
    <Page
      title="Dictations"
      actions={some && <Button onClick={() => setClearing(true)}>Delete All…</Button>}
      header={
        some && (
          <div className="flex flex-col gap-3 pb-1">
            <SearchInput label="Search your dictations" placeholder="Search" value={query} onChange={setQuery} />
            <PasteLast keys={keysNow(floating?.pasteLast ?? null, infoOf("paste_last"))} />
          </div>
        )
      }
    >
      {error && (
        <ErrorNote error={error} className="mb-4" action={<Button size="sm" onClick={reload}>Try again</Button>} />
      )}
      {some && !kept && (
        <Note className="mb-5" action={<Button size="sm" onClick={keep}>{KEEP}</Button>}>
          New dictations are not kept. These go by themselves after 30 days.
        </Note>
      )}
      {found && found.length > 0 && <DictationList entries={found} query={wanted} onRemove={(id) => void remove(id)} />}
      {found?.length === 0 && some && <p className="py-10 text-center text-muted">Nothing found.</p>}
      {found?.length === 0 && !some && (
        <NoDictations kept={kept} keys={keysNow(floating?.dictate ?? null, infoOf("dictate"))} onKeep={keep} />
      )}
      {clearing && (
        <Confirm
          title="Delete all your dictations?"
          confirmLabel="Delete All"
          onConfirm={clear}
          onClose={() => setClearing(false)}
        >
          <p>You can't undo this.</p>
        </Confirm>
      )}
    </Page>
  );
}
