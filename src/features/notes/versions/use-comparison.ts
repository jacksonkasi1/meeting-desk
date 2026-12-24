import { getSchema } from "@tiptap/react";
import { useMemo } from "react";
import type { NoteNode } from "@/lib/note-blocks";
import { useNotesStore } from "@/stores/notes";
import type { ShownVersion } from "@/stores/shown-version";
import { extensionsFor } from "../editor/extensions";
import { asDoc } from "../editor/session";
import { isComparable } from "./comparison";

/** The present text, if what an earlier one would change can be marked in it. */
export function useComparison({ key, doc }: ShownVersion): NoteNode | null {
  const blocks = useNotesStore((s) => s.drafts[key]?.blocks);
  return useMemo(() => {
    if (!blocks) return null;
    const schema = getSchema(extensionsFor(key));
    const now = asDoc(blocks);
    return isComparable(schema.nodeFromJSON(now), schema.nodeFromJSON(doc)) ? now : null;
  }, [blocks, doc, key]);
}
