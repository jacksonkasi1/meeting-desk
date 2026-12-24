import { Editor } from "@tiptap/react";
import { type NoteNode, toBlocks } from "@/lib/note-blocks";
import { toAppError } from "@/services/api";
import { draftOf, editNotes, holdNotes, openNotes, useNotesStore } from "@/stores/notes";
import { useNav } from "@/stores/nav";
import { useRecording } from "@/stores/recording";
import { TEXT_NAME, type TextKey, textOf } from "@/stores/texts";
import { extensionsFor } from "./extensions";
import { followPlaces } from "./places";
import { isLoaded, showInstead } from "./swap";

/**
 * The editor of one text, such as the notes of a meeting. It outlives the page that shows it, so
 * that undo and the cursor are still there after a look at the transcript,
 * and so that notes can be changed while they are not on the screen.
 */
export interface Session {
  key: TextKey;
  editor: Editor;
}

interface Open extends Session {
  users: number;
  release: () => void;
}

const sessions = new Map<string, Open>();

/** Whether a person is still in this meeting, on whichever of its pages. */
function inMeeting(meetingId: string): boolean {
  const { route, before } = useNav.getState();
  const at = route.name === "assistant" ? before : route;
  if (at.name === "transcript") return at.id === meetingId;
  return at.name === "recording" && useRecording.getState().status?.meetingId === meetingId;
}

function closeUnused(): void {
  for (const [id, { users, editor, release }] of sessions) {
    if (users > 0 || inMeeting(textOf(id).meetingId)) continue;
    sessions.delete(id);
    editor.destroy();
    release();
  }
}
useNav.subscribe(closeUnused);

/** The last line is always there to write on, also below a picture. */
const asDoc = (blocks: NoteNode[]): NoteNode => ({
  type: "doc",
  content: blocks.at(-1)?.type === "paragraph" ? blocks : [...blocks, { type: "paragraph" }],
});

/** Shows a text that was replaced elsewhere, such as a summary written anew. */
function followLoads(key: TextKey, editor: Editor): () => void {
  let shown = draftOf(key)?.loads ?? 0;
  return useNotesStore.subscribe(({ drafts }) => {
    const draft = drafts[key];
    if (!draft || draft.loads === shown) return;
    shown = draft.loads;
    showInstead(editor, asDoc(draft.blocks));
  });
}

/** The line being written stays above the tools and the recording bar, which float over the page. */
const ROOM = { top: 8, bottom: 136, left: 0, right: 0 };

function start(key: TextKey): Open {
  const editor = new Editor({
    extensions: extensionsFor(key),
    content: asDoc(draftOf(key)?.blocks ?? []),
    injectCSS: false,
    // Never shown as if they were empty, which would replace them.
    enableContentCheck: true,
    editorProps: {
      scrollMargin: ROOM,
      scrollThreshold: ROOM,
      attributes: { "aria-label": TEXT_NAME[textOf(key).part], "aria-multiline": "true", class: "notes", spellcheck: "true" },
      // Google Docs wraps everything it copies in a bold that is not one.
      transformPastedHTML: (html) => html.replace(/<b\b[^>]*\bid="docs-internal-guid[^>]*>/gi, "<span>"),
      // Files come from the backend, which knows where they are.
      handleDrop: (_, event) => (event.dataTransfer?.files.length ?? 0) > 0,
    },
    onUpdate: ({ editor: { state }, transaction }) => {
      if (!isLoaded(transaction)) editNotes(key, toBlocks(state.doc.toJSON()));
    },
  });
  followPlaces(key, editor);
  const [unfollow, forget] = [followLoads(key, editor), holdNotes(key)];
  const release = () => {
    unfollow();
    forget();
  };
  const session = { key, editor, users: 0, release };
  sessions.set(key, session);
  return session;
}

/** The editor of notes that are in memory. It is kept while a person is in the meeting. */
export const sessionOf = (key: TextKey): Session => sessions.get(key) ?? start(key);

/** While the editor is needed. Returns a function for when it is not any more. */
export function keepSession(key: TextKey): () => void {
  const session = sessions.get(key) ?? start(key);
  session.users += 1;
  return () => {
    session.users -= 1;
    closeUnused();
  };
}

/** Does something with a text, whether they are open or not. */
export async function withNotes<T>(key: TextKey, run: (session: Session) => Promise<T> | T): Promise<T> {
  const release = holdNotes(key);
  try {
    await openNotes(key);
    const leave = keepSession(key);
    try {
      return await run(sessionOf(key));
    } finally {
      leave();
    }
  } catch (cause) {
    throw toAppError(cause);
  } finally {
    release();
  }
}
