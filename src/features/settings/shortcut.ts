import type { ModifierKey, Shortcut } from "@/types";
import { macCode, macName } from "./mac-keys";

const SIGN: Record<ModifierKey, string> = {
  function: "fn",
  control: "⌃",
  option: "⌥",
  right_option: "Right ⌥",
  shift: "⇧",
  command: "⌘",
};

const NAME: Record<ModifierKey, string> = {
  function: "",
  control: "Control",
  option: "Option",
  right_option: "",
  shift: "Shift",
  command: "Command",
};

/** As in the menus of a Mac. */
export function shortcutName(shortcut: Shortcut): string {
  if (shortcut.kind === "modifier") return SIGN[shortcut.key];
  if (shortcut.kind === "mouse") return shortcut.button === 2 ? "Middle click" : `Mouse ${shortcut.button + 1}`;
  const order = Object.keys(SIGN) as ModifierKey[];
  const signs = order.filter((key) => shortcut.modifiers.includes(key)).map((key) => SIGN[key]);
  return signs.join("") + macName(shortcut.code);
}

/** The keys one by one, a lone modifier with its name. */
export function shortcutKeys(shortcut: Shortcut, label: string): string[] {
  if (shortcut.kind === "modifier") return [`${SIGN[shortcut.key]} ${NAME[shortcut.key]}`];
  if (shortcut.kind === "mouse") return [label];
  return labelKeys(label);
}

/** The keys of a shortcut as Rust names it, such as "⌥D". */
export function labelKeys(label: string): string[] {
  const signs = [...label].filter((sign) => "⌃⌥⇧⌘".includes(sign));
  return [...signs, label.replace(/^[⌃⌥⇧⌘]+/, "")].filter(Boolean);
}

export const sameShortcut = (a: Shortcut, b: Shortcut | null): boolean => b !== null && shortcutName(a) === shortcutName(b);

type Press = Pick<KeyboardEvent, "code" | "altKey" | "ctrlKey" | "metaKey" | "shiftKey">;

/** Keys that do something only together with others, or alone when tapped. */
const LONE: Record<string, ModifierKey> = { AltLeft: "option", AltRight: "right_option", ControlLeft: "control", MetaLeft: "command", MetaRight: "command" };
const HELD = /^(Alt|Control|Meta|Shift)(Left|Right)$|^Fn$|^CapsLock$/;

/** Nothing else is typed with them. */
const FUNCTION = /^F\d+$/;

export const heldKeys = ({ altKey, ctrlKey, metaKey, shiftKey }: Press): string =>
  [ctrlKey && "⌃", altKey && "⌥", shiftKey && "⇧", metaKey && "⌘"].filter(Boolean).join("");

export const isModifier = ({ code }: Press): boolean => HELD.test(code);
export const loneModifier = ({ code }: Press): ModifierKey | undefined => LONE[code];

export type Pressed = { shortcut: Shortcut } | { problem: string };

/** The combination that was pressed, or why it cannot be one. */
export function readPress(press: Press): Pressed {
  const { code: place, altKey, ctrlKey, metaKey, shiftKey } = press;
  const code = macCode(place);
  if (code === undefined) return { problem: "This key can't be used." };
  if (!altKey && !ctrlKey && !metaKey && !FUNCTION.test(place)) return { problem: "Hold ⌥, ⌃ or ⌘ with it." };
  if (metaKey && !altKey && !ctrlKey && !shiftKey) return { problem: "Other apps use ⌘ with a key. Add ⌥, ⌃ or ⇧." };
  const modifiers: ModifierKey[] = [];
  if (ctrlKey) modifiers.push("control");
  if (altKey) modifiers.push("option");
  if (shiftKey) modifiers.push("shift");
  if (metaKey) modifiers.push("command");
  return { shortcut: { kind: "keys", modifiers, code } };
}
