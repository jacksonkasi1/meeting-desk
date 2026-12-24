import { Fragment, Slice } from "@tiptap/pm/model";
import type { EditorView } from "@tiptap/pm/view";
import { onlyAddress } from "@/lib/links";
import { pastedPicture, pictureProblem, readPicture } from "@/lib/picture-file";
import { placeOf } from "@/services/notes-place";
import { takesFiles, type TextKey } from "@/stores/texts";
import { notifyError, notifyHint } from "@/stores/toasts";
import { attachHere } from "./attach";
import { fromMarkdown, looksLikeMarkdown } from "./markdown";

/** How large it is, so that its room can be kept. */
async function sizeOf(file: File): Promise<{ width: number; height: number } | undefined> {
  try {
    const { width, height } = await createImageBitmap(file);
    return { width, height };
  } catch {
    return undefined;
  }
}

async function addPicture(key: TextKey, file: File): Promise<void> {
  const problem = pictureProblem(file);
  if (problem) return notifyError(problem);
  await attachHere(key, {
    label: "Adding picture…",
    size: sizeOf(file),
    add: async () => placeOf(key).addPicture(await readPicture(file)),
  });
}

/** An address pasted over words becomes their link. */
function linkSelection({ state, dispatch }: EditorView, text: string): boolean {
  const { selection, schema, tr } = state;
  const href = onlyAddress(text);
  const link = schema.marks.link;
  if (!href || !link || selection.empty || !selection.$from.parent.inlineContent) return false;
  dispatch(tr.addMark(selection.from, selection.to, link.create({ href })).scrollIntoView());
  return true;
}

/**
 * What a text field would not do by itself: pictures, links on words, and
 * Markdown. Everything else is taken over by the editor, as far as notes know it.
 */
export function onPaste(key: TextKey, view: EditorView, event: ClipboardEvent): boolean {
  const data = event.clipboardData;
  if (!data) return false;
  const { schema, selection, tr } = view.state;
  const picture = pastedPicture(data);
  if (picture) {
    if (schema.nodes.picture) void addPicture(key, picture);
    else notifyHint("Pictures can be added to My thoughts.");
    return true;
  }
  const text = data.getData("text/plain");
  if (!text && data.files.length > 0) {
    notifyError({
      code: "invalid_input",
      message: "Files can't be pasted here.",
      action: `Drag them from the Finder onto ${takesFiles(key) ? "the page" : "My thoughts"}.`,
    });
    return true;
  }
  if (selection.$from.parent.type.spec.code) return false;
  if (linkSelection(view, text)) return true;
  if (data.getData("text/html") || !looksLikeMarkdown(text)) return false;
  const nodes = fromMarkdown(schema, text);
  if (nodes.length === 0) return false;
  view.dispatch(tr.replaceSelection(Slice.maxOpen(Fragment.from(nodes))).setMeta("paste", true).scrollIntoView());
  return true;
}
