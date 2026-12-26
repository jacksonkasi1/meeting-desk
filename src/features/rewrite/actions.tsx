import { ArrowUp } from "lucide-react";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { RewriteAction } from "@/types";
import { lastLanguage, rememberLanguage, TRANSLATE_TO } from "./languages";
import type { Card } from "./use-card";

/** As much as the model is given. */
const MOST = 400;

const QUICK: [RewriteAction, string][] = [
  ["fix_grammar", "Fix Grammar"],
  ["rephrase", "Rephrase"],
  ["shorter", "Shorter"],
];

/** What a new version can be asked for: three quick ones, a language, or one's own words. */
export function Actions({ card }: { card: Card }) {
  const { writing } = card.state;
  const [language, setLanguage] = useState(lastLanguage);
  const [instruction, setInstruction] = useState("");
  const ask = (action: RewriteAction) => card.run({ action, instruction: "", language: "" });
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const own = instruction.trim();
    if (own) card.run({ action: "own", instruction: own, language: "" });
  };
  return (
    <>
      <div className="flex flex-wrap items-center gap-1.5">
        {QUICK.map(([action, label]) => (
          <Button key={action} size="sm" disabled={writing} onClick={() => ask(action)}>
            {label}
          </Button>
        ))}
        <span className="flex items-center gap-1">
          <Button
            size="sm"
            disabled={writing}
            onClick={() => card.run({ action: "translate", instruction: "", language })}
          >
            Translate
          </Button>
          <Select
            label="Translate to"
            value={language}
            options={TRANSLATE_TO}
            disabled={writing}
            onChange={(next) => {
              setLanguage(next);
              rememberLanguage(next);
            }}
            className="h-7 w-28"
          />
        </span>
      </div>
      <form onSubmit={submit} className="flex items-center gap-1.5">
        <Input
          aria-label="Say how to change it"
          placeholder="Or say how to change it, such as “more formal”"
          dir="auto"
          maxLength={MOST}
          value={instruction}
          onChange={(event) => setInstruction(event.target.value)}
        />
        <IconButton
          type="submit"
          label="Write it this way"
          variant="secondary"
          disabled={writing || instruction.trim() === ""}
        >
          <ArrowUp />
        </IconButton>
      </form>
    </>
  );
}
