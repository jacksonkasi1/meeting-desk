import type { Option } from "@/components/ui/select";
import { LANGUAGES, QUICK_LANGUAGES } from "@/lib/languages";

const KEY = "rewrite-language";

/** By name, as a model is told it. The ones people here use most come first. */
export const TRANSLATE_TO: Option<string>[] = [
  ...LANGUAGES.filter(({ code }) => QUICK_LANGUAGES.includes(code)),
  ...LANGUAGES.filter(({ code }) => !QUICK_LANGUAGES.includes(code)),
].map(({ name }) => ({ value: name, label: name }));

/** The language chosen last time, kept in this window only. */
export const lastLanguage = (): string => {
  const saved = localStorage.getItem(KEY);
  return TRANSLATE_TO.some(({ value }) => value === saved) && saved ? saved : "English";
};

export const rememberLanguage = (language: string): void => localStorage.setItem(KEY, language);
