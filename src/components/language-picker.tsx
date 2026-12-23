import { ListboxPopover } from "@/components/ui/listbox-popover";
import { LANGUAGES, languageName, QUICK_LANGUAGES } from "@/lib/languages";

const AUTO = "auto";

const all = LANGUAGES.map(({ code, name }) => ({ value: code, label: name }));
const quick = QUICK_LANGUAGES.map((code) => ({
  value: code,
  label: languageName(code),
}));
const others = all.filter(({ value }) => !QUICK_LANGUAGES.includes(value));

interface LanguagePickerProps {
  id?: string;
  value: string | null;
  onChange: (language: string | null) => void;
  className?: string;
}

/** One language, or null for automatic detection. */
export function LanguagePicker({ id, value, onChange, className }: LanguagePickerProps) {
  return (
    <ListboxPopover
      id={id}
      label="Language"
      summary={value ? languageName(value) : "Auto-detect"}
      options={[{ value: AUTO, label: "Auto-detect" }, ...quick, ...others]}
      pinned={quick.length + 1}
      selected={[value ?? AUTO]}
      onToggle={(code) => onChange(code === AUTO ? null : code)}
      className={className}
    />
  );
}

interface CandidatePickerProps {
  value: string[];
  onChange: (languages: string[]) => void;
  className?: string;
}

/** The languages automatic detection chooses from. None selected means any. */
export function CandidateLanguagePicker({ value, onChange, className }: CandidatePickerProps) {
  const names = value.map(languageName);
  const summary =
    names.length === 0
      ? "Not chosen"
      : names.length <= 2
        ? names.join(", ")
        : `${names.slice(0, 2).join(", ")} and ${names.length - 2} more`;
  return (
    <ListboxPopover
      label="Languages you speak"
      summary={summary}
      options={[...quick, ...others]}
      pinned={quick.length}
      multiple
      selected={value}
      onToggle={(code) =>
        onChange(value.includes(code) ? value.filter((c) => c !== code) : [...value, code])
      }
      className={className}
    />
  );
}
