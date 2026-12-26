import { call } from "@/services/api";
import { listenHere } from "@/services/listen";
import type { RewriteCard, RewriteInserted, RewriteRequest, RewriteText, Settings } from "@/types";

/** What to do with one marked mistake. */
export type IssueAnswer = { kind: "fix"; suggestion: number } | { kind: "know" } | { kind: "dismiss" };

/** What the card of a selected text may ask for. It never sends the text: Rust has it. */
export const rewrite = {
  card: () => call<RewriteCard>("rewrite_card"),
  /** Waits until the new version is written. */
  run: (id: number, request: RewriteRequest) => call<RewriteText>("rewrite_run", { id, request }),
  /** Back to the text as it was selected. */
  reset: (id: number) => call<RewriteText>("rewrite_reset", { id }),
  answer: (id: number, issue: number, answer: IssueAnswer) =>
    call<RewriteText>("rewrite_answer", { id, issue, answer }),
  insert: (id: number) => call<RewriteInserted>("rewrite_insert", { id }),
  copy: (id: number) => call<null>("rewrite_copy", { id }),
  close: () => call<null>("rewrite_close"),
  /** Another text was selected, so the card shows that one. */
  onCard: (handler: () => void) => listenHere<null>("rewrite-card", handler),
};

/** For the main window. */
export const improving = {
  /** Opens the card for whatever is selected now. */
  open: () => call<null>("open_rewrite"),
  /** Whether the connected online model may write new versions of a selected text. */
  setOnline: (on: boolean) => call<Settings>("set_online_rewrites", { on }),
};
