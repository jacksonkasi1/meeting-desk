import { act, screen, waitFor, within } from "@testing-library/react";
import { expect, it } from "vitest";
import { useNav } from "@/stores/nav";
import type { Dictation } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { button, renderApp } from "./render-app";

const HOUR = 3_600_000;
/** Noon, so that an hour earlier is the same day wherever the test runs. */
const noon = (daysAgo: number) => new Date().setHours(12, 0, 0, 0) - daysAgo * 24 * HOUR;

const THREE: Dictation[] = [
  { id: 3, createdAtMs: noon(0), app: "Mail", text: "See you on Friday.", spoken: "uh see you on friday" },
  { id: 2, createdAtMs: noon(0) - HOUR, app: null, text: "Buy milk", spoken: null },
  { id: 1, createdAtMs: noon(1), app: "Notes", text: "Call the dentist", spoken: null },
];

async function open(dictations: Dictation[] = THREE, prepare?: () => void) {
  const user = await renderApp("default", () => {
    backend.state.dictations = structuredClone(dictations);
    prepare?.();
  });
  await user.click(within(screen.getByRole("navigation", { name: "Main" })).getByRole("button", { name: "Dictations" }));
  await screen.findByRole("heading", { name: "Dictations" });
  return user;
}
const page = () => within(screen.getByRole("main"));
const entries = () => page().queryAllByRole("listitem");
const texts = () => entries().map((entry) => entry.querySelector("p")?.textContent);
const kept = () => backend.state.settings.dictationHistory;
/** As it is read out: the drawn keys are for the eye only. */
function read(element: HTMLElement): string {
  const copy = element.cloneNode(true) as HTMLElement;
  copy.querySelectorAll("[aria-hidden]").forEach((drawn) => drawn.remove());
  return copy.textContent ?? "";
}

it("has a place in the sidebar, between Ask and Quick Notes", async () => {
  await open();
  const places = within(screen.getByRole("navigation", { name: "Main" })).getAllByRole("button");
  const names = places.map((place) => place.textContent);
  expect(names.slice(2, 5)).toEqual(["Ask", "Dictations", "Quick Notes"]);
  expect(button("Dictations")).toHaveAttribute("aria-current", "page");
  expect(useNav.getState().route).toEqual({ name: "dictations" });
});

it("shows the dictations by day, the newest first, with their time and app", async () => {
  await open();
  await waitFor(() => expect(texts()).toEqual(["See you on Friday.", "Buy milk", "Call the dentist"]));
  const days = page().getAllByRole("region").map((day) => day.getAttribute("aria-label"));
  expect(days).toEqual(["Today", "Yesterday"]);
  const today = within(page().getByRole("region", { name: "Today" }));
  expect(today.getAllByRole("listitem")).toHaveLength(2);
  const first = within(entries()[0] as HTMLElement);
  expect(first.getByText("uh see you on friday")).toBeInTheDocument();
  expect(first.getByText("Mail")).toBeInTheDocument();
  expect(first.getByText(/12:00/)).toBeInTheDocument();
  expect(first.getByRole("button", { name: /^Copy the dictation of/ })).toBeInTheDocument();
});

it("finds, deletes one and deletes all after a question", async () => {
  const user = await open();
  await waitFor(() => expect(entries()).toHaveLength(3));
  await user.type(screen.getByRole("searchbox", { name: "Search your dictations" }), "milk");
  await waitFor(() => expect(texts()).toEqual(["Buy milk"]));
  expect(entries()[0]?.querySelector("mark")).toHaveTextContent("milk");
  await user.click(screen.getByRole("button", { name: /^Delete the dictation/ }));
  expect(await screen.findByText("Nothing found.")).toBeInTheDocument();
  expect(backend.state.dictations).toHaveLength(2);
  await user.click(button("Clear search"));
  await waitFor(() => expect(entries()).toHaveLength(2));

  await user.click(button("Delete All…"));
  const question = await screen.findByRole("alertdialog");
  expect(within(question).getByText("You can't undo this.")).toBeVisible();
  await user.click(within(question).getByRole("button", { name: "Cancel" }));
  expect(backend.state.dictations).toHaveLength(2);
  await user.click(button("Delete All…"));
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete All" }));
  await waitFor(() => expect(backend.state.dictations).toEqual([]));
  expect(await screen.findByText("No dictations yet")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Delete All…" })).toBeNull();
});

it("shows a new dictation while the page is open", async () => {
  await open();
  await waitFor(() => expect(entries()).toHaveLength(3));
  await act(async () => {
    backend.state.dictations.unshift({ id: 4, createdAtMs: noon(0) + HOUR, app: "Mail", text: "One more thing", spoken: null });
    bus.emit("dictations-changed");
  });
  await waitFor(() => expect(texts()[0]).toBe("One more thing"));
  expect(entries()).toHaveLength(4);
});

it("says how to dictate, with the shortcut that works now, while nothing is there", async () => {
  await open([], () => {
    backend.state.accessibility = { allowed: true, wasAllowed: true };
  });
  expect(await screen.findByText("No dictations yet")).toBeVisible();
  const how = screen.getByText(/in any app and speak/);
  expect(read(how)).toBe(
    "Press ⌥ Option in any app and speak. Press it again, and your words are typed where the cursor is. They are kept here for 30 days.",
  );
  expect(within(how).getAllByText("⌥ Option")[0]?.tagName).toBe("KBD");
  expect(screen.queryByRole("searchbox")).toBeNull();
  expect(screen.queryByRole("button", { name: "Delete All…" })).toBeNull();
});

it("names the keys that work until typing is allowed, and the button without a shortcut", async () => {
  await open([]);
  expect(read(await screen.findByText(/in any app and speak/))).toContain("Press ⌥ D in any app and speak.");
  await act(async () => {
    backend.state.settings.floating.dictate = null;
    bus.emit("settings-changed");
    bus.emit("shortcuts-changed");
  });
  expect(await screen.findByText(/Press the microphone of the floating button/)).toBeVisible();
});

it("offers to keep them with one button where that is off", async () => {
  const user = await open([], () => {
    backend.state.settings.dictationHistory = false;
  });
  expect(await screen.findByText("Your dictations are not kept")).toBeVisible();
  await user.click(button("Keep My Dictations"));
  await waitFor(() => expect(kept()).toBe(true));
  expect(await screen.findByText("No dictations yet")).toBeVisible();
});

it("still shows those from before it was switched off", async () => {
  const user = await open(THREE, () => {
    backend.state.settings.dictationHistory = false;
  });
  await waitFor(() => expect(entries()).toHaveLength(3));
  expect(screen.getByText(/New dictations are not kept/)).toBeVisible();
  await user.click(button("Keep My Dictations"));
  await waitFor(() => expect(kept()).toBe(true));
  await waitFor(() => expect(screen.queryByText(/New dictations are not kept/)).toBeNull());
  expect(entries()).toHaveLength(3);
});

it("shows the shortcut that pastes the last one, and where to change it", async () => {
  const user = await open();
  const hint = await screen.findByText(/to paste the last one again/);
  expect(read(hint)).toBe("Press ⌥ V in any app to paste the last one again.Change");
  await user.click(within(hint).getByRole("button", { name: "Change" }));
  expect(useNav.getState().route).toEqual({ name: "settings", tab: "dictation" });
  expect(await screen.findByRole("button", { name: /^Paste Last Dictation shortcut/ })).toBeVisible();
});

it("says so when pasting the last one has no shortcut", async () => {
  const user = await open(THREE, () => {
    backend.state.settings.floating.pasteLast = null;
  });
  const hint = await screen.findByText(/Pasting the last one again has no shortcut/);
  await user.click(within(hint).getByRole("button", { name: "Choose One" }));
  expect(useNav.getState().route).toEqual({ name: "settings", tab: "dictation" });
});
