import type { Editor } from "@tiptap/react";
import { Code, Heading1, Heading2, Heading3, List, ListChecks, ListOrdered, type LucideIcon, Minus, Paperclip, Quote, Type } from "lucide-react";

export interface BlockStyle {
  label: string;
  /** Other words a person may look for it by. */
  also?: string;
  icon: LucideIcon;
  keys?: string;
  run: (editor: Editor) => void;
}

export interface TextStyle extends BlockStyle {
  isActive: (editor: Editor) => boolean;
}

type Level = 1 | 2 | 3;

const heading = (label: string, icon: LucideIcon, level: Level): TextStyle => ({
  label,
  icon,
  keys: `⌥⌘${level}`,
  also: `heading ${level}`,
  // Out of a list first: an entry of a list cannot be a heading.
  run: (editor) => editor.chain().focus().clearNodes().setHeading({ level }).run(),
  isActive: (editor) => editor.isActive("heading", { level }),
});

/** What the lines that are selected can be. */
export const TEXT_STYLES: TextStyle[] = [
  {
    label: "Text",
    also: "paragraph plain",
    icon: Type,
    keys: "⌥⌘0",
    run: (editor) => editor.chain().focus().clearNodes().run(),
    isActive: () => false,
  },
  heading("Title", Heading1, 1),
  heading("Heading", Heading2, 2),
  heading("Subheading", Heading3, 3),
  {
    label: "Bulleted list",
    also: "points",
    icon: List,
    keys: "⇧⌘8",
    run: (editor) => editor.chain().focus().toggleBulletList().run(),
    isActive: (editor) => editor.isActive("bulletList"),
  },
  {
    label: "Numbered list",
    also: "ordered",
    icon: ListOrdered,
    keys: "⇧⌘7",
    run: (editor) => editor.chain().focus().toggleOrderedList().run(),
    isActive: (editor) => editor.isActive("orderedList"),
  },
  {
    label: "Checklist",
    also: "to-do task",
    icon: ListChecks,
    keys: "⇧⌘9",
    run: (editor) => editor.chain().focus().toggleTaskList().run(),
    isActive: (editor) => editor.isActive("taskList"),
  },
  {
    label: "Quote",
    icon: Quote,
    keys: "⇧⌘B",
    run: (editor) => editor.chain().focus().toggleBlockquote().run(),
    isActive: (editor) => editor.isActive("blockquote"),
  },
  {
    label: "Code",
    icon: Code,
    keys: "⌥⌘C",
    run: (editor) => editor.chain().focus().toggleCodeBlock().run(),
    isActive: (editor) => editor.isActive("codeBlock"),
  },
];

/** What can be put on an empty line, which is text already. */
export const insertions = (chooseFiles: (() => void) | false): BlockStyle[] => [
  ...TEXT_STYLES.slice(1),
  {
    label: "Divider",
    also: "line",
    icon: Minus,
    run: (editor) => editor.chain().focus().setHorizontalRule().run(),
  },
  ...(chooseFiles
    ? [{ label: "Picture or file", also: "image photo document attach", icon: Paperclip, run: chooseFiles }]
    : []),
];
