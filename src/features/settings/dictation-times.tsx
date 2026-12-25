import { useCallback, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Row, RowGroup } from "@/components/ui/rows";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import type { CorrectionLook, DictationTimes as Times } from "@/types";

const SERVICE = { codex: "Codex", deepgram: "Deepgram", openai: "OpenAI" } as const;
const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`;
const clock = (ms: number) => new Date(ms).toLocaleTimeString([], { timeStyle: "medium" });

/** Why a changed word was offered, or not. */
const LOOK: Record<CorrectionLook, string> = {
  not_here: "not checked in this app",
  unreadable: "this app does not show its text",
  unchanged: "nothing changed",
  no_word: "changed, but no single word",
  offered: "word offered",
};

/** The steps in the order they happen, in plain words. */
export function steps(times: Times): string {
  return [
    times.readyMs !== null && `Ready ${seconds(times.readyMs)}`,
    times.firstWordsMs !== null && `First words ${seconds(times.firstWordsMs)}`,
    `After stop: last words ${seconds(times.lastWordsMs)}`,
    `Tidying ${seconds(times.writingMs)}`,
    `Paste ${seconds(times.insertingMs)}`,
    times.correction && `Edits: ${LOOK[times.correction]}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

const title = (times: Times) => `${clock(times.atMs)}, ${times.service ? SERVICE[times.service] : "this Mac"}`;

/** Shows which step of a dictation takes long. */
export function DictationTimes() {
  const [all, setAll] = useState<Times[]>([]);
  const load = useCallback(() => void api.dictationTimes().then(setAll, () => setAll([])), []);
  useEffect(() => {
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [load]);

  const copy = () =>
    void attempt(() => navigator.clipboard.writeText(all.map((t) => `${title(t)}: ${steps(t)}`).join("\n")));

  return (
    <RowGroup title="Speed">
      <Row
        title="Where the time goes"
        description="How long each step of your last 10 dictations took, until you quit the app. Edits shows whether a word you changed afterwards was noticed. Never your words."
      >
        <Button size="sm" onClick={load}>Refresh</Button>
        {all.length > 0 && <Button size="sm" onClick={copy}>Copy</Button>}
      </Row>
      {all.map((times) => (
        <Row key={times.atMs} title={title(times)} description={steps(times)} />
      ))}
    </RowGroup>
  );
}
