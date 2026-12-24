import type { Node, NodeType } from "@tiptap/pm/model";

const LISTS = ["bulletList", "orderedList", "taskList"];
export const isList = (node: Node | null | undefined) => LISTS.includes(node?.type.name ?? "");
export const isItem = (node: Node) => ["listItem", "taskItem"].includes(node.type.name);

/** The same things as entries of a list of another kind. */
export function asItems(type: NodeType, nodes: Node[]): Node[] {
  return nodes.flatMap((node) => {
    if (isList(node)) return node.children.map((item) => (item.type === type ? item : type.create(null, item.content)));
    const words = node.isTextblock ? type.schema.node("paragraph", null, node.content) : null;
    return words ? [type.create(null, words)] : (type.createAndFill(null, node) ?? []);
  });
}

/** Whether these can be entries without losing what they are. */
export const fitsList = (nodes: Node[]) => nodes.every((node) => isList(node) || node.type.name === "paragraph");
