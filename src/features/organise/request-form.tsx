import { type FormEvent, useRef } from "react";
import { Button } from "@/components/ui/button";
import { Field } from "@/components/ui/field";
import { Input } from "@/components/ui/input";

const EXAMPLES = [
  "Put all client calls in one folder",
  "Give every meeting a clear title",
  "Make a folder for each project",
];

interface RequestFormProps {
  id: string;
  value: string;
  onChange: (request: string) => void;
  onSubmit: () => void;
}

export function RequestForm({ id, value, onChange, onSubmit }: RequestFormProps) {
  const field = useRef<HTMLInputElement>(null);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    onSubmit();
  };
  return (
    <form id={id} onSubmit={submit}>
      <Field label="What would you like to change?" htmlFor={`${id}-request`}>
        <Input
          ref={field}
          id={`${id}-request`}
          autoFocus
          value={value}
          onChange={(event) => onChange(event.target.value)}
        />
      </Field>
      <div role="group" aria-label="Examples" className="mt-3 flex flex-wrap gap-2">
        {EXAMPLES.map((example) => (
          <Button
            key={example}
            size="sm"
            onClick={() => {
              onChange(example);
              field.current?.focus();
            }}
            className="font-normal"
          >
            {example}
          </Button>
        ))}
      </div>
    </form>
  );
}
