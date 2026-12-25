import { watchCorrection } from "./corrections";
import { spaced } from "./spacing";

export type TextField = HTMLInputElement | HTMLTextAreaElement;

/** Kinds of input that hold words. Never a password. */
const WORDS = ["text", "search", "url", "tel"];

/** A field that words can be written in now. */
export const isTextField = (element: Element | null): element is TextField =>
  (element instanceof HTMLTextAreaElement || (element instanceof HTMLInputElement && WORDS.includes(element.type))) &&
  !element.readOnly &&
  !element.disabled;

/** Puts dictated words at the cursor of a plain field. ⌘Z takes them back. */
export function insertInField(field: TextField, text: string): void {
  const { value } = field;
  const from = field.selectionStart ?? value.length;
  const to = field.selectionEnd ?? from;
  const words = spaced(value.slice(0, from), text, value.slice(to));
  if (!words) return;
  field.focus();
  // Deprecated, but the only way that the field can undo.
  if (!document.execCommand?.("insertText", false, words)) {
    field.setRangeText(words, from, to, "end");
    field.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertText", data: words }));
  }
  const behind = value.length - to;
  watchCorrection(words, () => (field.isConnected ? field.value.slice(from, Math.max(from, field.value.length - behind)) : null));
}
