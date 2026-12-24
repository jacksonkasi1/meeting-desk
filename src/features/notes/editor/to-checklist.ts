import { Fragment, type Node } from "@tiptap/pm/model";
import type { EditorState, Transaction } from "@tiptap/pm/state";
import { asItems, fitsList, isList } from "./list-items";

const isLine = (node: Node) => (node.type.name === "paragraph" && node.content.size > 0) || isList(node);

/**
 * The document with the selected lines and lists as one checklist each, or
 * with all of them. Headings and everything else stay between them.
 */
export function toChecklist({ doc, selection, schema, tr }: EditorState): Transaction {
  const { taskList, taskItem } = schema.nodes;
  if (!taskList || !taskItem) return tr;
  const chosen = (from: number, node: Node) =>
    selection.empty || (from < selection.to && from + node.nodeSize > selection.from);
  const blocks: Node[] = [];
  doc.forEach((node, from) => {
    const last = blocks.at(-1);
    const items = chosen(from, node) && isLine(node) && fitsList([node]) ? asItems(taskItem, [node]) : null;
    if (items && last?.type === taskList) blocks[blocks.length - 1] = last.copy(last.content.append(Fragment.from(items)));
    else blocks.push(items ? taskList.create(null, items) : node);
  });
  return tr.replaceWith(0, doc.content.size, blocks);
}
