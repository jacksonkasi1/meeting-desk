import { screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { useCalendar } from "@/stores/calendar";
import { useNav } from "@/stores/nav";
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

it("says so on a day without meetings, and offers no calendar to connect", async () => {
  const user = await openCalendar();
  for (let week = 0; week < 8; week += 1) await user.click(panel().getByRole("button", { name: "Next week" }));
  expect(panel().getByText("No meetings on this day")).toBeVisible();
  expect(chosen()).toHaveAccessibleName(/, no meetings$/);
  expect(panel().queryByRole("button", { name: /connect/i })).toBeNull();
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
