import { type Editor, useEditorState } from "@tiptap/react";
import { IndentDecrease, IndentIncrease, Link as LinkIcon, type LucideIcon } from "lucide-react";
import { IconButton } from "@/components/ui/icon-button";
import { cn } from "@/lib/cn";
import { TEXT_STYLES } from "../editor/block-styles";
import { MARKS, PRESSED, toggleMark } from "../editor/marks";
import { BAR } from "./bar";

interface Tool {
  label: string;
  keys?: string;
  icon: LucideIcon;
  run: (editor: Editor) => unknown;
  /** Undefined for what is done rather than switched on. */
  isOn?: (editor: Editor) => boolean;
  isOff?: (editor: Editor) => boolean;
}

const itemOf = (editor: Editor) => (editor.isActive("taskItem") ? "taskItem" : "listItem");

const marks = MARKS.filter(({ kind }) => kind !== "strike").map((mark): Tool => ({
  ...mark,
  run: (editor) => toggleMark(editor, mark),
  isOn: (editor) => editor.isActive(mark.kind),
}));

const styles = (...labels: string[]) =>
  TEXT_STYLES.filter(({ label }) => labels.includes(label)).map((style): Tool => ({ ...style, isOn: style.isActive }));

const INDENT: Tool[] = [
  {
    label: "Indent",
    keys: "Tab",
    icon: IndentIncrease,
    run: (editor) => editor.chain().focus().sinkListItem(itemOf(editor)).run(),
    isOff: (editor) => !editor.can().sinkListItem(itemOf(editor)),
  },
  {
    label: "Outdent",
    keys: "⇧Tab",
    icon: IndentDecrease,
    run: (editor) => editor.chain().focus().liftListItem(itemOf(editor)).run(),
    isOff: (editor) => !editor.can().liftListItem(itemOf(editor)),
  },
];

const GROUPS: Tool[][] = [
  marks,
  styles("Bulleted list", "Numbered list", "Checklist"),
  [...styles("Quote"), ...INDENT],
];
const ALL = GROUPS.flat();

/** Everything the words at the cursor can be, for who prefers buttons. */
export function FormatBar({ editor, onLink }: { editor: Editor; onLink: () => void }) {
  const states = useEditorState({
    editor,
    selector: () => ({
      on: ALL.map((tool) => tool.isOn?.(editor)),
      off: ALL.map((tool) => tool.isOff?.(editor) ?? false),
      linked: editor.isActive("link"),
    }),
  });
  return (
    <div
      role="toolbar"
      aria-label="Formatting"
      // The text keeps its cursor.
      onMouseDown={(event) => event.preventDefault()}
      className={cn(BAR, "flex-wrap justify-center gap-y-0.5")}
    >
      {GROUPS.map((tools, group) => (
        <div key={group} className="flex shrink-0 items-center gap-0.5">
          {tools.map((tool) => {
            const index = ALL.indexOf(tool);
            return (
              <IconButton
                key={tool.label}
                label={tool.label}
                shortcut={tool.keys}
                aria-pressed={states.on[index]}
                disabled={states.off[index]}
                onClick={() => tool.run(editor)}
                className={PRESSED}
              >
                <tool.icon />
              </IconButton>
            );
          })}
          {group < GROUPS.length - 1 ? (
            <span aria-hidden className="mx-1 hidden h-5 w-px bg-line @md:block" />
          ) : (
            <IconButton label="Link" shortcut="⌘K" aria-pressed={states.linked} onClick={onLink} className={PRESSED}>
              <LinkIcon />
            </IconButton>
          )}
        </div>
      ))}
    </div>
  );
}
