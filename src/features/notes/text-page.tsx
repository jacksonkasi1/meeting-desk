import { lazy, memo, type ReactNode, Suspense } from "react";
import { Button } from "@/components/ui/button";
import { ErrorNote } from "@/components/ui/note";
import type { TextKey } from "@/stores/texts";
import { useNotes } from "./use-notes";

// Most of the app is used without it.
const NotesEditor = lazy(() => import("./editor/notes-editor"));

interface TextPageProps {
  textKey: TextKey;
  className?: string;
  /** Below what is written. */
  children?: ReactNode;
  /** More tools for a text of this kind. */
  tools?: ReactNode;
  /** Gives the text the keyboard when it opens, and again whenever this changes. */
  asked?: number;
}

/** Any text of `stores/texts.ts` on a page of its own, with its tools. */
export const TextPage = memo(function TextPage({ textKey, children, ...page }: TextPageProps) {
  const { ready, error, reload } = useNotes(textKey);
  if (ready) {
    return (
      <Suspense>
        <NotesEditor textKey={textKey} {...page}>
          {children}
        </NotesEditor>
      </Suspense>
    );
  }
  if (!error) return null;
  // Writing now could replace what only failed to load.
  return <ErrorNote error={error} action={<Button size="sm" onClick={reload}>Try again</Button>} />;
});
