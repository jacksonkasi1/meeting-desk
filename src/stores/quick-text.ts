import { quickNotes } from "@/services/quick-notes";
import { toBlocks } from "@/lib/note-blocks";
import { replaceDraft, saveNotes } from "@/stores/notes";
import { revisions } from "@/stores/quick-revisions";
import { quickKey } from "@/stores/texts";

/** Brings an earlier state of a note back. The present one takes its place in the history. */
export async function restoreQuickVersion(id: string, version: number): Promise<void> {
  const key = quickKey(id);
  await saveNotes(key);
  const { doc, revision } = await quickNotes.restoreVersion(id, version);
  revisions.set(id, revision);
  replaceDraft(key, toBlocks(doc));
}
