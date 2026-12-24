import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useNav } from "@/stores/nav";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const sidebar = () => within(screen.getByRole("navigation", { name: "Main" }));
const entry = (name: string | RegExp) => sidebar().getByRole("button", { name });
const route = () => useNav.getState().route;

/** Changes the backend's jobs and announces it, as the backend does. */
const setJobs = (change: () => void) =>
  act(async () => {
    change();
    bus.emit("jobs-changed");
  });

it("lists the few places there are, and marks the current one", async () => {
  const user = await renderApp("empty");
  const names = sidebar().getAllByRole("button").map((b) => b.textContent);
  expect(names).toEqual(["Meetings", "Assistant", "AI Models", "Settings", "Help"]);
  expect(entry("Meetings")).toHaveAttribute("aria-current", "page");
  await user.click(entry("AI Models"));
  expect(entry("AI Models")).toHaveAttribute("aria-current", "page");
  expect(entry("Meetings")).not.toHaveAttribute("aria-current");
  await user.click(entry("Settings"));
  expect(await screen.findByRole("tab", { name: "General" })).toHaveAttribute("aria-selected", "true");
  await user.click(entry("Help"));
  expect(await screen.findByRole("dialog", { name: "Help" })).toBeVisible();
  expect(route().name).toBe("settings");
});

it("keeps Meetings marked while a transcript is open", async () => {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
  expect(route().name).toBe("transcript");
  expect(entry("Meetings")).toHaveAttribute("aria-current", "page");
});

it("shows the work in progress and opens it", async () => {
  const user = await renderApp();
  const card = await sidebar().findByRole("button", { name: /^Transcribing/ });
  expect(card).toHaveTextContent("42%");
  expect(within(card).getByRole("progressbar")).toHaveAttribute("aria-valuenow", "42");
  await user.click(card);
  expect(route().name).toBe("queue");
});

it("says how many meetings wait when none is running, and goes when all are done", async () => {
  await renderApp();
  await sidebar().findByRole("button", { name: /^Transcribing/ });
  await setJobs(() => Object.assign(backend.state.jobs[0] ?? {}, { state: "queued", progress: null }));
  expect(await sidebar().findByRole("button", { name: "2 meetings waiting" })).toBeVisible();
  await setJobs(() => backend.state.jobs.forEach((job) => Object.assign(job, { state: "completed" })));
  await waitFor(() => expect(sidebar().queryByText(/waiting/)).toBeNull());
  expect(sidebar().getAllByRole("button")).toHaveLength(5);
});

it("points to the models when there is none to transcribe with", async () => {
  const user = await renderApp("no-model");
  await user.click(await sidebar().findByRole("button", { name: /Choose a model/ }));
  expect(route().name).toBe("models");
});

it("does not ask for a model while the chosen one is being checked", async () => {
  await renderApp();
  await sidebar().findByRole("button", { name: /^Transcribing/ });
  const before = backend.called("list_models").length;
  await act(async () => {
    const active = backend.state.models.find((m) => m.active);
    Object.assign(active ?? {}, { status: { kind: "verifying" } });
    bus.emit("models-changed");
  });
  await waitFor(() => expect(backend.called("list_models").length).toBeGreaterThan(before));
  expect(sidebar().queryByRole("button", { name: /Choose a model/ })).toBeNull();
});

it("offers a way to try again when the work in progress cannot be read", async () => {
  const user = await renderApp("default", () =>
    backend.failNext("list_jobs", { code: "internal", message: "The list can't be read.", action: null }),
  );
  await user.click(await sidebar().findByRole("button", { name: "Progress isn't available" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("The list can't be read.");
  await user.click(button("Try again"));
  expect(await sidebar().findByRole("button", { name: /^Transcribing/ })).toBeVisible();
});

it("still shows a failed meeting where meetings are listed, with a way to retry", async () => {
  const user = await renderApp();
  const title = "Customer interview, Coimbatore branch";
  const row = (await screen.findByRole("button", { name: title })).closest("li");
  expect(row).toHaveTextContent(/failed|not transcribed/i);
  await user.click(button(title));
  await user.click(await screen.findByRole("button", { name: "Try again" }));
  await waitFor(() => expect(backend.called("retry_job")).toEqual([{ id: "j-failed" }]));
});

it("keeps a running recording one click away", async () => {
  const user = await renderApp("recording");
  await user.click(entry("Settings"));
  const card = await sidebar().findByRole("button", { name: /Board preparation/ });
  expect(card).toHaveTextContent(/Recording12:3\d/);
  expect(card).not.toHaveAttribute("aria-current");
  await user.click(card);
  expect(route().name).toBe("recording");
  expect(card).toHaveAttribute("aria-current", "page");
  await act(() => backend.invoke("pause_recording", {}));
  expect(card).toHaveTextContent("Paused");
});

it.each<[string, Scenario, () => void]>([
  ["the menu bar", "recording", () => bus.emit("navigate", "record")],
  ["the keyboard", "recording", () => void document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "n", metaKey: true, bubbles: true }))],
])("goes to the running recording instead of starting another, from %s", async (_, scenario, start) => {
  await renderApp(scenario);
  await sidebar().findByRole("button", { name: /Board preparation/ });
  act(start);
  expect(await screen.findByRole("timer")).toBeVisible();
  expect(screen.queryByRole("dialog")).toBeNull();
});

it.each([
  ["/queue", { name: "queue" }],
  ["#/models", { name: "models" }],
  ["/assistant", { name: "assistant" }],
  ["settings/privacy", { name: "settings", tab: "privacy" }],
  ["settings/unknown", { name: "settings" }],
  ["meeting/m-ready", { name: "transcript", id: "m-ready" }],
  ["nowhere", { name: "meetings" }],
])("follows the route %s", async (path, expected) => {
  await renderApp();
  act(() => bus.emit("navigate", path));
  expect(route()).toEqual(expected);
});

it("moves through everything in the sidebar with the arrow keys", async () => {
  const user = await renderApp("recording");
  await sidebar().findByRole("button", { name: /Board preparation/ });
  await sidebar().findByRole("button", { name: /^Transcribing/ });
  const all = sidebar().getAllByRole("button");
  act(() => entry("Meetings").focus());
  for (const next of all.slice(1)) {
    await user.keyboard("{ArrowDown}");
    expect(next).toHaveFocus();
  }
  await user.keyboard("{Home}");
  expect(entry("Meetings")).toHaveFocus();
});

it("closes a dialog with Escape and gives the keyboard back", async () => {
  const user = await renderApp();
  await user.click(entry("Help"));
  await screen.findByRole("dialog", { name: "Help" });
  await user.keyboard("{Escape}");
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(entry("Help")).toHaveFocus();
});

it("gives the keyboard back to the menu a question was asked from", async () => {
  const user = await renderApp();
  const more = await screen.findByRole("button", { name: /More actions for Incident/ });
  await user.click(more);
  await user.click(await screen.findByRole("menuitem", { name: /Delete/ }));
  await screen.findByRole("alertdialog");
  await user.keyboard("{Escape}");
  await waitFor(() => expect(more).toHaveFocus());
});

it("finds meetings from any screen with the keyboard, and Escape clears the search", async () => {
  const user = await renderApp();
  await user.click(entry("AI Models"));
  await user.keyboard("{Meta>}f{/Meta}");
  await waitFor(() => expect(screen.getByRole("searchbox")).toHaveFocus());
  await user.keyboard("zebra{Escape}");
  expect(screen.getByRole("searchbox")).toHaveValue("");
});

it("does not open a search long after it was asked for", async () => {
  const user = await renderApp();
  // A meeting without a transcript has nothing to search.
  await user.click(await screen.findByRole("button", { name: "Design critique" }));
  await user.keyboard("{Meta>}f{/Meta}");
  const later = Date.now() + 60_000;
  const clock = vi.spyOn(Date, "now").mockReturnValue(later);
  await user.click(entry("Meetings"));
  const search = await screen.findByRole("searchbox");
  clock.mockRestore();
  expect(search).not.toHaveFocus();
});

it("keeps the keyboard on the page, and on the meeting a person comes back from", async () => {
  const user = await renderApp();
  (await screen.findByRole("button", { name: "Incident review" })).focus();
  await user.keyboard("{Enter}");
  await screen.findByRole("tab", { name: "Transcript" });
  expect(screen.getByRole("main")).toHaveFocus();
  await user.tab();
  expect(button("Back to meetings")).toHaveFocus();
  await user.keyboard("{Enter}");
  await waitFor(() => expect(button("Incident review")).toHaveFocus());
});
