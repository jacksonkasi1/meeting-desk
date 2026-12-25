import { Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Confirm } from "@/components/ui/confirm";
import { CopyButton } from "@/components/ui/copy-button";
import { Dialog } from "@/components/ui/dialog";
import { IconButton } from "@/components/ui/icon-button";
import { SearchInput } from "@/components/ui/search-input";
import { useSteps } from "@/hooks/use-steps";
import { dateTime } from "@/lib/format";
import { latestOnly } from "@/lib/latest";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { Dictation } from "@/types";

/** The dictations that were kept, the newest first. Mount to open. */
export function DictationList({ onClose }: { onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Dictation[] | null>(null);
  const [clearing, setClearing] = useState(false);
  const request = useMemo(() => latestOnly(), []);
  const load = useCallback(
    (text: string) => {
      const newest = request();
      return attempt(() => api.listDictations(text.trim() || undefined)).then((next) => {
        if (next && newest()) setFound(next);
      });
    },
    [request],
  );
  useEffect(() => void load(query), [load, query]);
  const remove = async (id: number) => {
    if ((await attempt(() => api.deleteDictation(id))) !== undefined) await load(query);
  };
  const empty = found?.length === 0;
  const { count, more, end } = useSteps(found?.length ?? 0);

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title="Your dictations"
      footer={
        <>
          <Button className="mr-auto" disabled={!found || (empty && !query)} onClick={() => setClearing(true)}>
            Delete All…
          </Button>
          <Button variant="primary" onClick={onClose}>Done</Button>
        </>
      }
    >
      <SearchInput label="Search your dictations" placeholder="Search" value={query} onChange={setQuery} />
      {empty && <p className="py-6 text-center text-muted">{query ? "Nothing found." : "Nothing here yet."}</p>}
      <ul aria-label="Dictations" className="mt-2 divide-y divide-line">
        {found?.slice(0, count).map((entry) => (
          <Entry key={entry.id} entry={entry} onRemove={() => void remove(entry.id)} />
        ))}
      </ul>
      {more && <div ref={end} aria-hidden />}
      {clearing && (
        <Confirm
          title="Delete all your dictations?"
          confirmLabel="Delete All"
          onConfirm={async () => {
            await api.clearDictations();
            await load(query);
          }}
          onClose={() => setClearing(false)}
        >
          <p>You can't undo this.</p>
        </Confirm>
      )}
    </Dialog>
  );
}

function Entry({ entry: { createdAtMs, app, text, spoken }, onRemove }: { entry: Dictation; onRemove: () => void }) {
  const when = dateTime(createdAtMs);
  return (
    <li className="flex items-start gap-3 py-3">
      <div data-selectable className="min-w-0 flex-1">
        <p dir="auto" className="break-words whitespace-pre-line">{text}</p>
        {spoken && (
          <p className="mt-1 text-label break-words text-muted">
            You said: <span dir="auto">{spoken}</span>
          </p>
        )}
        <p className="mt-1 text-caption text-muted">{[when, app].filter(Boolean).join(" · ")}</p>
      </div>
      <div className="flex">
        <CopyButton label={`Copy the dictation of ${when}`} hint="Copy" text={() => text} />
        <IconButton label={`Delete the dictation of ${when}`} hint="Delete" onClick={onRemove}>
          <Trash2 />
        </IconButton>
      </div>
    </li>
  );
}
