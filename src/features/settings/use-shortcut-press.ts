import { type RefObject, useEffect, useRef, useState } from "react";
import { onFloat, shortcuts } from "@/services/float";
import type { Shortcut } from "@/types";
import { heldKeys, isModifier, loneModifier, readPress } from "./shortcut";

interface ShortcutPress {
  /** The button that starts it. */
  button: RefObject<HTMLElement | null>;
  /** One modifier alone, by tapping it. */
  allowLone: boolean;
  /** Why this one cannot be had, for example because it does something else. */
  refuse: (shortcut: Shortcut) => string | null;
  onChoose: (shortcut: Shortcut | null) => void;
}

/**
 * Waits for a person to press a new shortcut. The present ones do nothing
 * meanwhile. It listens to the whole window: WebKit does not give the keyboard
 * to a button that is clicked, so the button itself would never hear a key.
 */
export function useShortcutPress(options: ShortcutPress) {
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  /** The modifiers that are down, to show that the keys are heard. */
  const [held, setHeld] = useState("");
  const latest = useRef(options);
  useEffect(() => {
    latest.current = options;
  });

  const stop = () => setWaiting(false);
  const start = () => {
    setProblem(null);
    setHeld("");
    setWaiting(true);
  };

  useEffect(() => {
    if (!waiting) return;
    void shortcuts.pause(true).catch(() => undefined);
    /** The modifier that went down with nothing else since; empty when there was more. */
    let alone: string | null = null;

    const choose = (shortcut: Shortcut | null) => {
      const refused = shortcut && latest.current.refuse(shortcut);
      if (refused) return setProblem(refused);
      setWaiting(false);
      latest.current.onChoose(shortcut);
    };
    // Neither a button nor a shortcut of the app may act on it.
    const take = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      const plain = !event.altKey && !event.ctrlKey && !event.metaKey;
      if (plain && event.code === "Tab") return stop();
      take(event);
      setHeld(heldKeys(event));
      if (event.repeat) return;
      if (isModifier(event)) {
        alone = alone === null ? event.code : "";
        return;
      }
      alone = "";
      if (plain && event.code === "Escape") return stop();
      if (plain && event.code === "Backspace") return choose(null);
      const read = readPress(event);
      if ("problem" in read) setProblem(read.problem);
      else choose(read.shortcut);
    };
    const onKeyUp = (event: KeyboardEvent) => {
      take(event);
      const { altKey, ctrlKey, metaKey, shiftKey } = event;
      setHeld(heldKeys(event));
      const tapped = alone === event.code;
      if (!altKey && !ctrlKey && !metaKey && !shiftKey) alone = null;
      if (!tapped) return;
      if (!latest.current.allowLone) return setProblem("Press another key with it, such as M.");
      const key = loneModifier(event);
      if (key) choose({ kind: "modifier", key });
      else setProblem("⇧ alone is needed for typing. Tap ⌥, ⌃ or ⌘.");
    };
    const onPointerDown = ({ button, target }: PointerEvent) => {
      // The others may be the new shortcut. Rust says which one it was.
      if (button === 0 && !(target instanceof Node && latest.current.button.current?.contains(target))) stop();
    };

    const listening = new AbortController();
    const all = { capture: true, signal: listening.signal };
    window.addEventListener("keydown", onKeyDown, all);
    window.addEventListener("keyup", onKeyUp, all);
    window.addEventListener("pointerdown", onPointerDown, all);
    window.addEventListener("blur", (event) => event.target === window && stop(), all);
    const stopMouse = onFloat("mouse-pressed", (button) => choose({ kind: "mouse", button }));
    return () => {
      stopMouse();
      listening.abort();
      void shortcuts.pause(false).catch(() => undefined);
    };
  }, [waiting]);

  return { waiting, problem, held, start, stop };
}
