import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { ScreenGuard } from "@/components/screen-guard";

afterEach(() => vi.restoreAllMocks());

it("says that a page failed, leaves the rest alone, and can try again", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  let broken = true;
  const Page = () => {
    if (broken) throw new Error("private words");
    return <p>The page</p>;
  };
  render(
    <>
      <p>Recording</p>
      <ScreenGuard>
        <Page />
      </ScreenGuard>
    </>,
  );
  expect(screen.getByText("Recording")).toBeVisible();
  expect(screen.getByRole("alert")).toHaveTextContent("This page can't be shown");
  expect(screen.queryByText(/private words/)).toBeNull();
  broken = false;
  await userEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(screen.getByText("The page")).toBeVisible();
});
