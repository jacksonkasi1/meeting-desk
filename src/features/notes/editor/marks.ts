import type { Editor } from "@tiptap/react";
import { Bold, Code, Italic, type LucideIcon, Strikethrough, Underline } from "lucide-react";

export interface MarkStyle {
  kind: "bold" | "italic" | "underline" | "strike" | "code";
  label: string;
  keys: string;
  icon: LucideIcon;
}

export const MARKS: MarkStyle[] = [
  { kind: "bold", label: "Bold", keys: "⌘B", icon: Bold },
  { kind: "italic", label: "Italic", keys: "⌘I", icon: Italic },
  { kind: "underline", label: "Underline", keys: "⌘U", icon: Underline },
  { kind: "strike", label: "Strikethrough", keys: "⇧⌘X", icon: Strikethrough },
  { kind: "code", label: "Code", keys: "⌘E", icon: Code },
];

export const toggleMark = (editor: Editor, { kind }: MarkStyle) => editor.chain().focus().toggleMark(kind).run();

/** A button for something that applies where the cursor is. */
export const PRESSED = "aria-pressed:bg-accent-soft aria-pressed:text-accent-text";
