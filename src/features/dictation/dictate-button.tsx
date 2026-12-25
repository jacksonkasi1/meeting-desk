import { type RefObject, useEffect, useId } from "react";
import { DictationHere } from "./dictation-here";
import { offerField } from "./here";
import { insertInField, type TextField } from "./insert-in-field";
import { MicButton } from "./mic-button";

interface DictateButtonProps {
  field: RefObject<TextField | null>;
  /** "Dictate your question" */
  label: string;
  className?: string;
}

/** Offers a plain text field for dictation while it is on the screen. Returns what names it. */
export function useDictationField(field: RefObject<TextField | null>): string {
  const id = useId();
  useEffect(() => {
    const element = field.current;
    if (!element) return;
    const hasKeyboard = () => document.activeElement === element;
    // Before that the browser says that the cursor is at the start.
    let used = hasKeyboard();
    const onFocus = () => (used = true);
    element.addEventListener("focus", onFocus);
    const withdraw = offerField(id, {
      insert: (text) => {
        if (!used) element.setSelectionRange(element.value.length, element.value.length);
        insertInField(element, text);
      },
      hasKeyboard,
    });
    return () => {
      element.removeEventListener("focus", onFocus);
      withdraw();
    };
  }, [id, field]);
  return id;
}

/**
 * The microphone of a plain text field, with its bar. The bar stands above the
 * nearest `relative` element around the button.
 */
export function DictateButton({ field, label, className }: DictateButtonProps) {
  const id = useDictationField(field);
  return (
    <>
      <MicButton field={id} label={label} className={className} />
      <div className="pointer-events-none absolute inset-x-0 bottom-full z-10 mb-2 flex justify-center *:pointer-events-auto">
        <DictationHere field={id} />
      </div>
    </>
  );
}
