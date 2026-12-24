import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { shortcuts } from "@/services/float";
import type { Shortcut } from "@/types";
import { isModifier, loneModifier, readPress } from "./shortcut";

interface ShortcutPress {
  /** ⌥ alone, by tapping it. */
  allowLone: boolean;
  onChoose: (shortcut: Shortcut | null) => void;
}

/** Waits for a person to press a new shortcut. The present ones do nothing meanwhile. */
export function useShortcutPress({ allowLone, onChoose }: ShortcutPress) {
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  /** The modifier that went down with nothing else since; empty when there was more. */
  const alone = useRef<string | null>(null);

  useEffect(() => {
    if (!waiting) return;
    void shortcuts.pause(true).catch(() => undefined);
    return () => void shortcuts.pause(false).catch(() => undefined);
  }, [waiting]);

  const start = () => {
    alone.current = null;
    setProblem(null);
    setWaiting(true);
  };
  const stop = () => {
    setProblem(null);
    setWaiting(false);
  };
  const choose = (shortcut: Shortcut | null) => {
    stop();
    onChoose(shortcut);
  };

  const onKeyDown = (event: KeyboardEvent) => {
    if (!waiting || event.key === "Tab") return;
    // Neither the button nor a shortcut of the app may act on it.
    event.preventDefault();
    event.stopPropagation();
    const press = event.nativeEvent;
    if (isModifier(press)) {
      if (!event.repeat) alone.current = alone.current === null ? press.code : "";
      return;
    }
    alone.current = "";
    const plain = !press.altKey && !press.ctrlKey && !press.metaKey;
    if (plain && press.code === "Escape") return stop();
    if (plain && press.code === "Backspace") return choose(null);
    const read = readPress(press);
    if ("problem" in read) setProblem(read.problem);
    else choose(read.shortcut);
  };
  const onKeyUp = (event: KeyboardEvent) => {
    if (!waiting) return;
    event.preventDefault();
    const press = event.nativeEvent;
    const key = alone.current === press.code ? loneModifier(press) : undefined;
    if (key && allowLone) return choose({ kind: "modifier", key });
    const { altKey, ctrlKey, metaKey, shiftKey } = press;
    if (!altKey && !ctrlKey && !metaKey && !shiftKey) alone.current = null;
  };
  return { waiting, problem, start, stop, handlers: { onKeyDown, onKeyUp, onBlur: stop } };
}
