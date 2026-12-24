import { type Editor, EditorContent } from "@tiptap/react";
import { type ClipboardEvent, type KeyboardEvent, type MouseEvent, type ReactNode, useEffect, useRef } from "react";
import { ErrorNote } from "@/components/ui/note";
import { cn } from "@/lib/cn";
import type { TextKey } from "@/stores/texts";
import type { AppError } from "@/types";
import { useVersionPage } from "../versions/use-version-page";
import { VersionPage } from "../versions/version-page";
import { WritingTools } from "../tools/writing-tools";
import { InsertButton } from "./insert-button";
import { InsertMenu } from "./insert-menu";
import { Elsewhere } from "./elsewhere";
import { LinkCard, openAddress } from "./link-card";
import { LinkEditor } from "./link-editor";
import { onPaste } from "./paste";
import { cursorOf } from "./places";
import { SelectionToolbar } from "./selection-toolbar";
import { keepSession, sessionOf } from "./session";
import { useDictation } from "./use-dictation";
import { useInsertMenu } from "./use-insert-menu";
import { useLinkEditing } from "./use-link-editing";
import { useReportFocus } from "./use-report-focus";
import { useSurface } from "./use-surface";
import { useWritable } from "./use-writable";

interface NotesEditorProps {
  textKey: TextKey;
  className?: string;
  children?: ReactNode;
  /** More tools for a text of this kind. */
  tools?: ReactNode;
  /**
   * Gives the text the keyboard when it opens, and again whenever this changes.
   * The cursor is where it was, or at the end.
   */
  asked?: number;
}

/** A blank page to write on. Its text is in memory already. */
export default function NotesEditor({ textKey, ...page }: NotesEditorProps) {
  const editor = editorOf(textKey);
  useEffect(() => (editor ? keepSession(textKey) : undefined), [editor, textKey]);
  // An empty page instead would be saved over them.
  if (!editor) return <ErrorNote error={UNREADABLE} />;
  return <Page key={textKey} editor={editor} textKey={textKey} {...page} />;
}

const UNREADABLE: AppError = {
  code: "internal",
  message: "This text can't be shown.",
  action: "It is still kept as it is. Update Meeting Desk and open it again.",
};

function editorOf(key: TextKey): Editor | null {
  try {
    return sessionOf(key).editor;
  } catch {
    return null;
  }
}

function Page({ editor, textKey, className, children, tools, asked }: NotesEditorProps & { editor: Editor }) {
  const menu = useInsertMenu(editor, textKey);
  const editing = useLinkEditing(editor);
  const { writable, takeBack } = useWritable(editor, textKey);
  const page = useRef<HTMLDivElement>(null);
  const { version, returned } = useVersionPage(textKey, page);
  const writing = writable && !version;
  useReportFocus(editor, textKey);
  useSurface(editor, textKey);
  useDictation(editor, textKey);
  useEffect(() => {
    if (asked === undefined || !editor.isEditable) return;
    const cursor = cursorOf(textKey);
    // A text that is opened for the first time is shown from its beginning.
    editor.commands.focus(cursor ?? "end", { scrollIntoView: cursor !== null });
  }, [asked, editor, textKey]);

  /** Before the editor sees it. */
  const onKeyDownCapture = (event: KeyboardEvent) => {
    if (menu.onKey(event)) stop(event);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.metaKey && !event.shiftKey && event.key.toLowerCase() === "k") {
      stop(event);
      editing.start();
    }
    // A key that formats must not also do what it does elsewhere, as ⌘B.
    if (event.metaKey && event.defaultPrevented) event.stopPropagation();
  };
  const onClickCapture = (event: MouseEvent) => {
    if (!writable) return takeBack(event);
    const href = (event.target as HTMLElement).closest<HTMLElement>("a[data-href]")?.dataset.href;
    if (href && event.metaKey) openAddress(href);
  };
  const onPasteCapture = (event: ClipboardEvent) => {
    if (onPaste(textKey, editor.view, event.nativeEvent)) stop(event);
  };

  return (
    <div ref={page} className={cn("flex min-h-full flex-col", className)}>
      {version && <VersionPage key={version.id} version={version} />}
      {/* The editor itself stays, with its cursor and what can be undone. */}
      <div hidden={!!version} className={cn(returned && "animate-fade-in")}>
        <EditorContent
          editor={editor}
          onKeyDownCapture={onKeyDownCapture}
          onKeyDown={onKeyDown}
          onClickCapture={onClickCapture}
          onPasteCapture={onPasteCapture}
        />
        {children}
      </div>
      {/* The rest of the page, with room for the tools. The keyboard reaches the text itself. */}
      <div
        aria-hidden
        onClick={() => (writing ? editor.commands.focus("end") : !version && takeBack())}
        className={cn("min-h-dock flex-1", !version && "cursor-text")}
      />
      {writing && (
        <>
          <InsertButton editor={editor} />
          <InsertMenu editor={editor} menu={menu} />
          {!editing.link && <SelectionToolbar editor={editor} textKey={textKey} onLink={editing.start} />}
          {!editing.link && <LinkCard editor={editor} onEdit={editing.start} />}
          {editing.link && (
            <LinkEditor editor={editor} link={editing.link} onSave={editing.save} onClose={editing.close} />
          )}
        </>
      )}
      {writable ? (
        <WritingTools editor={editor} textKey={textKey} onLink={editing.start} hidden={!!version} more={tools} />
      ) : (
        <Elsewhere onTakeBack={takeBack} />
      )}
    </div>
  );
}

function stop(event: KeyboardEvent | ClipboardEvent): void {
  event.preventDefault();
  event.stopPropagation();
}
