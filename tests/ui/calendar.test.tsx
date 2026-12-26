import { screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useCalendar } from "@/stores/calendar";
import { useNav } from "@/stores/nav";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const panel = () => within(screen.getByRole("complementary", { name: "Calendar" }));
const chosen = () => panel().getByRole("button", { pressed: true });

/** It stays drawn for as long as it takes to slide away. */
const gone = () => waitFor(() => expect(screen.queryByRole("complementary", { name: "Calendar" })).toBeNull());

async function openCalendar() {
  const user = await renderApp();
  await user.click(await screen.findByRole("button", { name: "Show calendar" }));
  await panel().findByRole("button", { name: "Vendor onboarding review" });
  return user;
}

it("is closed until it is asked for, and remembers that it was", async () => {
  const user = await renderApp();
  const toggle = await screen.findByRole("button", { name: "Show calendar" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("complementary", { name: "Calendar" })).toBeNull();
  await user.click(toggle);
  expect(button("Hide calendar")).toHaveAttribute("aria-expanded", "true");
  expect(localStorage.getItem("calendar-open")).toBe("true");
  await user.keyboard("{Alt>}{Meta>}b{/Meta}{/Alt}");
  expect(localStorage.getItem("calendar-open")).toBe("false");
});

it("shows today with its meetings, and opens the one that is chosen", async () => {
  const user = await openCalendar();
  expect(chosen()).toHaveAttribute("aria-current", "date");
  expect(chosen()).toHaveAccessibleName(/, 3 meetings$/);
  expect(panel().getByRole("heading", { name: /^Today/ })).toBeVisible();
  await user.click(panel().getByRole("button", { name: "Vendor onboarding review" }));
  expect(useNav.getState().route).toEqual({ name: "transcript", id: "m-review" });
});

it("goes from day to day with the keyboard, and back with Today", async () => {
  const user = await openCalendar();
  const today = useCalendar.getState().day;
  chosen().focus();
  await user.keyboard("{ArrowLeft}");
  expect(useCalendar.getState().day).toBeLessThan(today);
  expect(chosen()).toHaveFocus();
  expect(panel().getByRole("heading", { name: /^Yesterday/ })).toBeVisible();
  await user.keyboard("{Home}");
  expect(new Date(useCalendar.getState().day).getDay()).toBe(0);
  await user.keyboard("{End}");
  expect(new Date(useCalendar.getState().day).getDay()).toBe(6);
  await user.keyboard("{PageUp}");
  expect(new Date(useCalendar.getState().day).getMonth()).not.toBe(new Date(today).getMonth());
  await user.click(panel().getByRole("button", { name: "Previous week" }));
  await user.click(button("Today"));
  expect(useCalendar.getState().day).toBe(today);
});

it("says so on a day without meetings, and reads no calendar unasked", async () => {
  const user = await openCalendar();
  for (let week = 0; week < 8; week += 1) await user.click(panel().getByRole("button", { name: "Next week" }));
  expect(panel().getByText("No meetings on this day")).toBeVisible();
  expect(chosen()).toHaveAccessibleName(/, no meetings$/);
  expect(panel().queryByRole("button", { name: /connect|sign in/i })).toBeNull();
  expect(panel().getByRole("button", { name: "Show Calendar Events" })).toBeVisible();
  expect(backend.called("calendar_events")).toEqual([]);
  expect(backend.called("request_calendar_permission")).toEqual([]);
});

it("lists the events of the Mac's Calendar once that is asked for and allowed", async () => {
  const user = await openCalendar();
  await user.click(panel().getByRole("button", { name: "Show Calendar Events" }));
  const events = within(await panel().findByRole("region", { name: "From your Calendar" }));
  expect(backend.state.settings.macCalendar).toBe(true);
  expect(backend.called("request_calendar_permission")).toHaveLength(1);
  const rows = (await events.findAllByRole("listitem")).map((row) => row.textContent);
  expect(rows[0]).toBe("All dayOffsite week");
  expect(rows[1]).toMatch(/^10:00.*Weekly sync with the vendor$/);
  expect(rows[3]).toMatch(/Untitled event$/);
  // One day at a time, from its first moment to the first of the next.
  const [{ fromMs, toMs }] = backend.called("calendar_events") as [{ fromMs: number; toMs: number }];
  expect(new Date(fromMs).getHours()).toBe(0);
  expect(Math.round((toMs - fromMs) / 3_600_000)).toBeGreaterThanOrEqual(23);
  expect(fromMs).toBeLessThan(useCalendar.getState().day);
  // Another day is read when it is chosen.
  await user.click(panel().getByRole("button", { name: "Next week" }));
  await waitFor(() => expect(backend.called("calendar_events")).toHaveLength(2));
});

it("starts a recording with the name of an event, and keeps that name", async () => {
  const user = await renderApp("mac-calendar");
  await user.click(await screen.findByRole("button", { name: "Show calendar" }));
  await user.click(await panel().findByRole("button", { name: "Record Weekly sync with the vendor" }));
  await waitFor(() => expect(backend.state.recording?.title).toBe("Weekly sync with the vendor"));
  expect(useNav.getState().route.name).toBe("recording");
  expect(backend.called("start_recording")[0]).toMatchObject({ title: "Weekly sync with the vendor" });
  // As a name a person gave, so none made from what is said replaces it.
  await waitFor(() =>
    expect(backend.called("rename_meeting")).toEqual([{ id: "m-live", title: "Weekly sync with the vendor" }]),
  );
});

it("says how to allow the Calendar when macOS refuses, and reads nothing", async () => {
  const user = await renderApp("mac-calendar-denied");
  await user.click(await screen.findByRole("button", { name: "Show calendar" }));
  expect(await panel().findByText(/Access to your Calendar is off/)).toBeVisible();
  await user.click(panel().getByRole("button", { name: "Open System Settings" }));
  expect(backend.called("open_calendar_settings")).toHaveLength(1);
  expect(backend.called("calendar_events")).toEqual([]);
  expect(panel().queryByRole("region", { name: "From your Calendar" })).toBeNull();
});

it("takes the room of the names in a small window, and gives it back", async () => {
  vi.stubGlobal("innerWidth", 900);
  const user = await openCalendar();
  expect(screen.queryByText("Meeting Desk")).toBeNull();
  await user.click(button("Show sidebar"));
  expect(screen.getByText("Meeting Desk")).toBeVisible();
  await gone();
  vi.stubGlobal("innerWidth", 1024);
});

it("gives way to the preview and to the Assistant, one panel at a time", async () => {
  const user = await openCalendar();
  await user.click(button("Show preview"));
  await gone();
  await user.click(button("Show calendar"));
  expect(button("Show preview")).toBeVisible();
  await user.keyboard("{Meta>}j{/Meta}");
  expect(await screen.findByRole("complementary", { name: "Assistant" })).toBeVisible();
  await gone();
});
