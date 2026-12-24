/**
 * Replaces the selection as if it was typed, so that the page scrolls to it
 * and the change is noticed.
 */
export function insertText(field: HTMLTextAreaElement, text: string): void {
  field.focus();
  // Deprecated, but the only way to type for a person, and WebKit keeps it.
  const command = text ? "insertText" : "delete";
  if (typeof document.execCommand === "function" && document.execCommand(command, false, text)) return;
  field.setRangeText(text, field.selectionStart, field.selectionEnd, "end");
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

const ITEM = /^(\s*- )(.*)$/;

/** Return in a list starts the next line of it; in an empty line it ends the list. */
export function continueList(field: HTMLTextAreaElement): boolean {
  const { value, selectionStart, selectionEnd } = field;
  if (selectionStart !== selectionEnd) return false;
  const lineStart = value.lastIndexOf("\n", selectionStart - 1) + 1;
  const [, mark, words] = ITEM.exec(value.slice(lineStart, selectionStart)) ?? [];
  if (!mark) return false;
  if (words?.trim()) insertText(field, `\n${mark}`);
  else {
    field.setSelectionRange(lineStart, selectionStart);
    insertText(field, "");
  }
  return true;
}
