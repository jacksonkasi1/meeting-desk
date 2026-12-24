import { screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { useNav } from "@/stores/nav";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const dialog = () => within(screen.getByRole("dialog", { name: "Organise meetings" }));
const field = () => screen.getByRole("textbox", { name: "What would you like to change?" });
const change = (name: RegExp) => screen.findByRole("checkbox", { name });

async function open(scenario?: Scenario) {
  const user = await renderApp(scenario);
  await user.click(await screen.findByRole("button", { name: "Organise" }));
  return user;
}
async function ask(scenario?: Scenario) {
  const user = await open(scenario);
  await user.type(field(), "  Put client calls together{Enter}");
  return user;
}

it("fills in an example, ready to be changed", async () => {
  const user = await open();
  expect(button("Show Changes")).toBeDisabled();
  await user.click(button("Put all client calls in one folder"));
  expect(field()).toHaveValue("Put all client calls in one folder");
  expect(field()).toHaveFocus();
  expect(backend.called("plan_library")).toHaveLength(0);
});

it("lists every planned change before anything is changed", async () => {
  await ask();
  expect(backend.called("plan_library")).toEqual([{ request: "Put client calls together" }]);
  expect(await change(/^Weekly operations sync becomes Branch opening and audit dates/)).toBeChecked();
  // The meeting for which nothing would change is left out.
  expect(within(screen.getByRole("list", { name: "Planned changes" })).getAllByRole("listitem")).toHaveLength(4);
  expect((await change(/^Customer interview/)).closest("li")).toHaveTextContent("Client callsNew folder");
  // A folder that exists is not new, however it is written.
  const review = (await change(/^Vendor onboarding review/)).closest("li");
  expect(review).toHaveTextContent("Risk committee becomes hiring");
  expect(review).not.toHaveTextContent("New folder");
  expect(backend.called("apply_library_plan")).toHaveLength(0);
});

it("applies only what is ticked", async () => {
  const user = await ask();
  await user.click(await change(/^Customer interview/));
  await user.click(await change(/^Incident review/));
  await user.click(button("Apply 2 Changes"));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  const [{ plan } = {}] = backend.called("apply_library_plan");
  expect(plan.changes.map((c: { meetingId: string }) => c.meetingId)).toEqual(["m-ready", "m-review"]);
  expect(await screen.findByText("2 meetings changed")).toBeVisible();
  expect(await screen.findByRole("button", { name: "Branch opening and audit dates" })).toBeVisible();
  expect(button("Incident review")).toBeVisible();
});

it("unticks and ticks all at once", async () => {
  const user = await ask();
  const all = await screen.findByRole("checkbox", { name: "All 4 changes" });
  await user.click(all);
  expect(button("Apply 0 Changes")).toBeDisabled();
  await user.click(all);
  expect(button("Apply 4 Changes")).toBeEnabled();
});

it("changes nothing when cancelled", async () => {
  const user = await ask();
  await change(/^Customer interview/);
  await user.click(button("Cancel"));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(backend.called("apply_library_plan")).toHaveLength(0);
});

it("can be stopped while it looks, and keeps the request", async () => {
  const user = await ask("organise-slow");
  expect(await screen.findByRole("progressbar", { name: "Looking through your meetings" })).toBeVisible();
  await user.click(button("Cancel"));
  expect(backend.called("cancel_library_plan")).toHaveLength(1);
  expect(field()).toHaveValue("  Put client calls together");
  expect(screen.queryByRole("alert")).toBeNull();
});

it("stops looking when the dialog is closed", async () => {
  const user = await ask("organise-slow");
  await screen.findByRole("progressbar", { name: "Looking through your meetings" });
  await user.keyboard("{Escape}");
  await waitFor(() => expect(backend.called("cancel_library_plan")).toHaveLength(1));
});

it("says when there is nothing to change", async () => {
  await ask("organise-nothing");
  expect(await screen.findByText(/No changes found/)).toBeVisible();
  expect(field()).toBeVisible();
});

it("reports a failure and lets the person try again", async () => {
  const user = await open();
  backend.failNext("plan_library", { code: "worker_crashed", message: "The model stopped.", action: "Try again." });
  await user.type(field(), "Tidy up{Enter}");
  expect(await screen.findByRole("alert")).toHaveTextContent("The model stopped. Try again.");
  await user.click(button("Show Changes"));
  await change(/^Customer interview/);

  backend.failNext("apply_library_plan", { code: "internal", message: "The changes were not saved.", action: null });
  await user.click(button("Apply 4 Changes"));
  expect(await screen.findByRole("alert")).toHaveTextContent("The changes were not saved.");
  expect(button("Apply 4 Changes")).toBeEnabled();
});

it("leads to the models when none can do it", async () => {
  const user = await open("no-summary-model");
  expect(dialog().queryByRole("textbox")).toBeNull();
  await user.click(button("Open AI Models"));
  expect(useNav.getState().route).toEqual({ name: "models", show: "summaries" });
  expect(screen.queryByRole("dialog")).toBeNull();
});
