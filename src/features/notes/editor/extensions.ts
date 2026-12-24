import { type Extensions, Extension } from "@tiptap/react";
import { Placeholder } from "@tiptap/extension-placeholder";
import { TaskItem } from "@tiptap/extension-task-item";
import { TaskList } from "@tiptap/extension-task-list";
import { StarterKit } from "@tiptap/starter-kit";
import { AttachedFile, Picture } from "./attachments";
import { Link } from "./link";
import { Marked } from "./marked";
import { type TextKey, textOf } from "@/stores/texts";
import { Pending } from "./pending";
import { Proposal } from "./proposal";

const HEADINGS = ["Title", "Heading", "Subheading"];

const Keys = Extension.create({
  name: "noteKeys",
  addKeyboardShortcuts: () => ({
    "Mod-Shift-x": ({ editor }) => editor.commands.toggleStrike(),
  }),
});

/** Pictures and files belong to the notes of a meeting. */
function attachments(key: TextKey): Extensions {
  const { meetingId, part } = textOf(key);
  return part === "notes" ? [Picture.configure({ meetingId }), AttachedFile.configure({ meetingId })] : [];
}

/** The kinds of docs/notes.md and nothing else. */
export const extensionsFor = (key: TextKey): Extensions => [
  StarterKit.configure({
    heading: { levels: [1, 2, 3] },
    link: false,
    dropcursor: { color: false, class: "note-drop-line" },
    undoRedo: { depth: 200 },
  }),
  TaskList,
  TaskItem.configure({
    nested: true,
    a11y: { checkboxLabel: (node) => `Done: ${node.firstChild?.textContent || "empty item"}` },
  }),
  Link,
  ...attachments(key),
  Placeholder.configure({
    placeholder: ({ editor, node }) => {
      if (node.type.name === "heading") return HEADINGS[Number(node.attrs.level) - 1] ?? "";
      return editor.isEmpty ? "Write, or press / to add something" : "";
    },
  }),
  Keys,
  Marked,
  Pending,
  Proposal,
];
