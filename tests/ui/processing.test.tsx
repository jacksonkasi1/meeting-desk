import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { button, renderApp } from "./render-app";

const listed = async (name: string) => {
  const item = (await screen.findByRole("button", { name })).closest("li");
  if (!item) throw new Error(`${name} is not in a list`);
  return within(item);
};

it("shows measured progress, and none that was not measured", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: /^Transcribing/ }));
  const running = await listed("Quarterly risk committee");
  expect(running.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "42");
  expect(running.getByText(/about 9 min left/)).toBeVisible();

  const job = backend.state.jobs[0];
  Object.assign(job ?? {}, { state: "aligning", progress: null, remainingMs: null });
  bus.emit("jobs-changed");
  await waitFor(() => expect(running.getByText("Matching words to speakers")).toBeVisible());
  expect(running.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
});

it("cancels, retries and opens jobs", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: /^Transcribing/ }));
  const queued = await listed("Hiring panel, platform engineer");
  await user.click(queued.getByRole("button", { name: "Cancel" }));
  expect(await (await listed("Hiring panel, platform engineer")).findByText(/Cancelled/)).toBeVisible();

  const failed = await listed("Customer interview, Coimbatore branch");
  expect(failed.getByText(/wasn't enough free memory/)).toBeVisible();
  await user.click(failed.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(backend.called("retry_job")).toEqual([{ id: "j-failed" }]));

  await user.click(button("Finished"));
  const done = await listed("Vendor onboarding review");
  await user.click(done.getByRole("button", { name: "Open" }));
  expect(await screen.findByRole("list", { name: "Transcript" })).toBeVisible();
});

it.each([
  ["Customer interview, Coimbatore branch", "Transcription failed", "Try again"],
  ["Design critique", "Transcription was cancelled", "Try again"],
  ["Audit preparation", "This meeting was interrupted", "Open AI Models"],
  ["Quarterly risk committee", "Transcribing on this Mac", "Cancel"],
])("offers the right action for %s", async (title, heading, action) => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: title }));
  expect(await screen.findByRole("heading", { name: heading })).toBeVisible();
  expect(button(action)).toBeEnabled();
});

it("leads back to where a person came from", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: /^Transcribing/ }));
  await user.click(await screen.findByRole("button", { name: "Back" }));
  expect(await screen.findByRole("heading", { name: "Meetings", level: 1 })).toBeVisible();
});

it("does not offer a retry when the recording cannot be unlocked", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Compensation discussion" }));
  expect(await screen.findByText("This recording can't be recovered")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
});
