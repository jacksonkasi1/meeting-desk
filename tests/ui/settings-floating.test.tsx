import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { button, renderApp } from "./render-app";

const open = async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await screen.findByText("Floating control");
  return user;
};
const floating = () => backend.state.settings.floating;
const field = (name: string) => button(new RegExp(`^${name} shortcut`));

it("saves what the control shows and where", async () => {
  const user = await open();
  await user.click(screen.getByRole("switch", { name: "Show words while you speak" }));
  await waitFor(() => expect(floating().liveWords).toBe(false));
  await user.click(screen.getByRole("combobox", { name: "Position" }));
  await user.click(await screen.findByRole("option", { name: "Left edge" }));
  await waitFor(() => expect(floating().place).toBe("left"));
  await user.click(screen.getByRole("switch", { name: "Show over other apps" }));
  await waitFor(() => expect(floating().show).toBe(false));
  expect(screen.queryByRole("combobox", { name: "Position" })).toBeNull();
});

it("takes a combination by its keys, and says what is missing", async () => {
  const user = await open();
  await user.click(field("Notetaker"));
  fireEvent.keyDown(field("Notetaker"), { code: "KeyN" });
  expect(screen.getByText("Hold ⌥, ⌃ or ⌘ with it.")).toBeVisible();
  fireEvent.keyDown(field("Notetaker"), { code: "KeyN", metaKey: true });
  expect(screen.getByText(/Other apps use ⌘/)).toBeVisible();
  fireEvent.keyDown(field("Notetaker"), { code: "KeyN", altKey: true, shiftKey: true });
  await waitFor(() => expect(floating().notetaker).toEqual({ kind: "keys", modifiers: ["option", "shift"], code: 45 }));
  expect(await screen.findByRole("button", { name: "Notetaker shortcut: ⌥⇧N" })).toBeVisible();
  await waitFor(() => expect(backend.called("pause_shortcuts")).toEqual([{ paused: true }, { paused: false }]));
});

it("takes a tapped modifier alone only for dictating", async () => {
  const user = await open();
  const tap = (name: string) => {
    fireEvent.keyDown(field(name), { code: "AltRight", altKey: true });
    fireEvent.keyUp(field(name), { code: "AltRight" });
  };
  await user.click(field("Quick Notes"));
  tap("Quick Notes");
  expect(field("Quick Notes")).toHaveTextContent("Press keys…");
  await user.click(field("Dictate"));
  tap("Dictate");
  await waitFor(() => expect(floating().dictate).toEqual({ kind: "modifier", key: "right_option" }));
  expect(floating().quickNotes).toEqual({ kind: "keys", modifiers: ["option"], code: 12 });
});

it("removes a shortcut, and leaves it with Esc", async () => {
  const user = await open();
  await user.click(field("Notetaker"));
  fireEvent.keyDown(field("Notetaker"), { code: "Escape" });
  expect(field("Notetaker")).toHaveTextContent("⌥M");
  await user.click(button("Remove the shortcut for Notetaker"));
  await waitFor(() => expect(floating().notetaker).toBeNull());
  expect(await screen.findByRole("button", { name: "Notetaker shortcut: None" })).toBeVisible();
});

it("explains typing into other apps, and asks macOS only when pressed", async () => {
  const user = await open();
  expect(await screen.findByText(/Until then, use ⌥D/)).toBeVisible();
  expect(backend.called("request_accessibility")).toEqual([]);
  await user.click(button("Allow…"));
  expect(await screen.findByText("Allowed")).toBeVisible();
  await waitFor(() => expect(screen.queryByText(/Until then/)).toBeNull());
});
