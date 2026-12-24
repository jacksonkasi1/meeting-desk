/**
 * The keys of a Mac: the place that WebKit names (`KeyboardEvent.code`) and
 * the virtual key code that macOS wants for it. The name is what a US keyboard
 * shows; Rust knows the one of this keyboard.
 */
type Key = [place: string, code: number, name: string];

const letters = (first: number, keys: string): Key[] => [...keys].map((key, i) => [`Key${key}`, first + i, key]);

const KEYS: Key[] = [
  ...letters(0, "ASDFHGZXCV"),
  ...letters(11, "BQWERYT"),
  ["Digit1", 18, "1"], ["Digit2", 19, "2"], ["Digit3", 20, "3"], ["Digit4", 21, "4"], ["Digit6", 22, "6"],
  ["Digit5", 23, "5"], ["Equal", 24, "="], ["Digit9", 25, "9"], ["Digit7", 26, "7"], ["Minus", 27, "-"],
  ["Digit8", 28, "8"], ["Digit0", 29, "0"], ["BracketRight", 30, "]"], ["KeyO", 31, "O"], ["KeyU", 32, "U"],
  ["BracketLeft", 33, "["], ["KeyI", 34, "I"], ["KeyP", 35, "P"], ["Enter", 36, "↩"], ["KeyL", 37, "L"],
  ["KeyJ", 38, "J"], ["Quote", 39, "'"], ["KeyK", 40, "K"], ["Semicolon", 41, ";"], ["Backslash", 42, "\\"],
  ["Comma", 43, ","], ["Slash", 44, "/"], ["KeyN", 45, "N"], ["KeyM", 46, "M"], ["Period", 47, "."],
  ["Space", 49, "Space"], ["Backquote", 50, "`"], ["Backspace", 51, "⌫"], ["Escape", 53, "⎋"],
  ["F5", 96, "F5"], ["F6", 97, "F6"], ["F7", 98, "F7"], ["F3", 99, "F3"], ["F8", 100, "F8"], ["F9", 101, "F9"],
  ["F11", 103, "F11"], ["F10", 109, "F10"], ["F12", 111, "F12"], ["F4", 118, "F4"], ["F2", 120, "F2"], ["F1", 122, "F1"],
  ["ArrowLeft", 123, "←"], ["ArrowRight", 124, "→"], ["ArrowDown", 125, "↓"], ["ArrowUp", 126, "↑"],
];

const codes = new Map(KEYS.map(([place, code]) => [place, code]));
const names = new Map(KEYS.map(([, code, name]) => [code, name]));

export const macCode = (place: string): number | undefined => codes.get(place);
export const macName = (code: number): string => names.get(code) ?? "?";
