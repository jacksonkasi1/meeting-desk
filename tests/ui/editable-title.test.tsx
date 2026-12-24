import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { EditableTitle } from "@/components/editable-title";

it("keeps a title that arrived while the field was open and untouched", async () => {
  const user = userEvent.setup();
  const save = vi.fn(async () => undefined);
  const { rerender } = render(<EditableTitle value="rec 01" onSave={save} />, { wrapper: TooltipProvider });
  await user.click(screen.getByRole("button", { name: "rec 01. Rename" }));
  rerender(<EditableTitle value="Quarterly risk report" onSave={save} />);
  await user.keyboard("{Enter}");
  expect(save).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "Quarterly risk report. Rename" })).toBeVisible();

  await user.click(screen.getByRole("button", { name: "Quarterly risk report. Rename" }));
  await user.keyboard("Mine{Enter}");
  expect(save).toHaveBeenCalledExactlyOnceWith("Mine");
});
