import { NodeSelection } from "@tiptap/pm/state";
import { type Editor, mergeAttributes, Node, ReactNodeViewRenderer } from "@tiptap/react";
import type { TextKey } from "@/stores/texts";
import { FileBlock } from "./file-block";
import { PictureBlock } from "./picture-block";

interface Kept {
  /** A picture or file belongs to one text. Pasted into another it stays out. */
  textKey: TextKey;
}

const number = (name: string) => ({
  default: 0,
  parseHTML: (element: HTMLElement) => Number(element.getAttribute(`data-${name}`)) || 0,
  renderHTML: (attrs: Record<string, unknown>) => ({ [`data-${name}`]: attrs[name] }),
});

const text = (name: string) => ({
  default: "",
  parseHTML: (element: HTMLElement) => element.getAttribute(`data-${name}`) ?? "",
  renderHTML: (attrs: Record<string, unknown>) => ({ [`data-${name}`]: attrs[name] }),
});

const kept = (kind: "picture" | "file", textKey: TextKey) => ({
  tag: `div[data-note="${kind}"]`,
  getAttrs: (element: HTMLElement) => (element.dataset.meeting === textKey ? null : false) as null | false,
});

const block = { group: "block", atom: true, selectable: true, draggable: true } as const;

export const Picture = Node.create<Kept>({
  name: "picture",
  ...block,
  addOptions: () => ({ textKey: "" }),
  addAttributes: () => ({ id: text("id"), width: number("width"), height: number("height") }),
  parseHTML() {
    return [kept("picture", this.options.textKey)];
  },
  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-note": "picture", "data-meeting": this.options.textKey })];
  },
  addNodeView: () => ReactNodeViewRenderer(PictureBlock),
  addKeyboardShortcuts: () => ({ Enter: ({ editor }) => pressMain(editor), Space: ({ editor }) => pressMain(editor) }),
});

export const AttachedFile = Node.create<Kept>({
  name: "file",
  ...block,
  addOptions: () => ({ textKey: "" }),
  addAttributes: () => ({ id: text("id"), name: text("name"), bytes: number("bytes") }),
  parseHTML() {
    return [kept("file", this.options.textKey)];
  },
  renderHTML({ HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-note": "file", "data-meeting": this.options.textKey })];
  },
  renderText: ({ node }) => String(node.attrs.name),
  addNodeView: () => ReactNodeViewRenderer(FileBlock),
});

/** Return or Space on a selected picture or file does what its main button does. */
function pressMain(editor: Editor): boolean {
  if (!(editor.state.selection instanceof NodeSelection)) return false;
  const dom = editor.view.nodeDOM(editor.state.selection.from) as HTMLElement | null;
  const button = dom?.querySelector<HTMLElement>("[data-main]");
  button?.click();
  return !!button;
}
