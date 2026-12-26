import { useCallback, useEffect, useRef, useState } from "react";
import { on, toAppError } from "@/services/api";
import { type IssueAnswer, rewrite } from "@/services/rewrite";
import type { AppError, RewriteCard, RewriteInserted, RewriteRequest, RewriteText } from "@/types";

export interface CardState {
  card: RewriteCard | null;
  /** What is shown now: the selection, or a new version of it. */
  text: RewriteText | null;
  /** A new version is being written. */
  writing: boolean;
  /** The last thing asked for, for Regenerate. */
  asked: RewriteRequest | null;
  error: AppError | null;
  /** What became of Insert, when the text was not put in place. */
  kept: Exclude<RewriteInserted, "replaced"> | null;
  /** The model wrote the same text again: there was nothing to change. */
  same: boolean;
  copied: boolean;
}

const EMPTY: CardState = {
  card: null,
  text: null,
  writing: false,
  asked: null,
  error: null,
  kept: null,
  same: false,
  copied: false,
};

/** Everything the card knows and can do. */
export function useCard() {
  const [state, setState] = useState<CardState>(EMPTY);
  /** Another number for every selection, so a late answer for the last one is dropped. */
  const shown = useRef(0);
  const patch = useCallback((id: number, next: Partial<CardState>) => {
    if (id === shown.current) setState((now) => ({ ...now, ...next }));
  }, []);

  const load = useCallback(() => {
    rewrite.card().then(
      (card) => {
        shown.current = card.id;
        setState({ ...EMPTY, card, text: card.text });
      },
      (cause: unknown) => setState({ ...EMPTY, error: toAppError(cause) }),
    );
  }, []);

  useEffect(() => {
    load();
    const subscriptions = [rewrite.onCard(load), on("window-opened", load)];
    return () => subscriptions.forEach((unsubscribe) => unsubscribe());
  }, [load]);

  const id = state.card?.id ?? 0;

  /** Shows what Rust answers, or why it could not. */
  const show = useCallback(
    async (work: Promise<RewriteText>, before: RewriteText | null) => {
      try {
        const text = await work;
        patch(id, { text, writing: false, same: before !== null && before.text === text.text && !text.changed });
      } catch (cause) {
        const error = toAppError(cause);
        // Closed or asked again meanwhile: nothing to say.
        patch(id, { writing: false, error: error.code === "cancelled" ? null : error });
      }
    },
    [id, patch],
  );

  const run = useCallback(
    (request: RewriteRequest) => {
      patch(id, { writing: true, asked: request, error: null, kept: null, same: false, copied: false });
      void show(rewrite.run(id, request), state.card?.text ?? null);
    },
    [id, patch, show, state.card],
  );

  const answer = useCallback(
    (issue: number, how: IssueAnswer) => {
      patch(id, { error: null, kept: null, copied: false });
      void show(rewrite.answer(id, issue, how), null);
    },
    [id, patch, show],
  );

  const reset = useCallback(() => {
    patch(id, { writing: false, asked: null, error: null, kept: null, same: false, copied: false });
    void show(rewrite.reset(id), null);
  }, [id, patch, show]);

  const insert = useCallback(async () => {
    try {
      const inserted = await rewrite.insert(id);
      if (inserted !== "replaced") patch(id, { kept: inserted });
    } catch (cause) {
      patch(id, { error: toAppError(cause) });
    }
  }, [id, patch]);

  const copy = useCallback(async () => {
    try {
      await rewrite.copy(id);
      patch(id, { copied: true, kept: null });
    } catch (cause) {
      patch(id, { error: toAppError(cause) });
    }
  }, [id, patch]);

  const close = useCallback(() => void rewrite.close().catch(() => undefined), []);

  return { state, run, answer, reset, insert, copy, close };
}

export type Card = ReturnType<typeof useCard>;
