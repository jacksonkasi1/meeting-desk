import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DictationTimes } from "@/features/settings/dictation-times";

it("shows how long each step of a dictation took", async () => {
  render(<TooltipProvider><DictationTimes /></TooltipProvider>);
  const steps = "Ready 1.3 s · First words 2.4 s · After stop: last words 0.5 s · Tidying 0.0 s · Paste 0.1 s · Edits: this app does not show its text";
  expect(await screen.findByText(steps)).toBeInTheDocument();
  expect(screen.getByText(/Codex$/)).toBeInTheDocument();
});
