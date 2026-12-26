import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { button, renderApp } from "./render-app";

const open = async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "Dictation" }));
  await screen.findByText("Floating button");
  return user;
};
const floating = () => backend.state.settings.floating;
/** As WebKit does it: a clicked button does not get the keyboard. */
const press = (kind: "keyDown" | "keyUp", keys: object) => {
  (document.activeElement as HTMLElement | null)?.blur();
  fireEvent[kind](document.body, keys);
};
const field = (name: string) => button(new RegExp(`^${name} shortcut`));

it("saves what the control shows and where", async () => {
  const user = await open();
  await user.click(screen.getByRole("switch", { name: "Show words while you speak" }));
  await waitFor(() => expect(floating().liveWords).toBe(false));
  await user.click(screen.getByRole("combobox", { name: "Position" }));
  await user.click(await screen.findByRole("option", { name: "Left edge" }));
  await waitFor(() => expect(floating().place).toBe("left"));
  await user.click(screen.getByRole("switch", { name: "Show the floating button" }));
  await waitFor(() => expect(floating().show).toBe(false));
  expect(screen.queryByRole("combobox", { name: "Position" })).toBeNull();
});

it("takes a combination by its keys, and says what is missing", async () => {
  const user = await open();
  await user.click(field("Notetaker"));
  press("keyDown", { code: "KeyN" });
  expect(screen.getByText("Hold ⌥, ⌃ or ⌘ with it.")).toBeVisible();
  press("keyDown", { code: "KeyN", metaKey: true });
  expect(screen.getByText(/Other apps use ⌘/)).toBeVisible();
  press("keyDown", { code: "KeyN", altKey: true, shiftKey: true });
  await waitFor(() => expect(floating().notetaker).toEqual({ kind: "keys", modifiers: ["option", "shift"], code: 45 }));
  expect(await screen.findByRole("button", { name: "Notetaker shortcut: ⌥⇧N" })).toBeVisible();
  await waitFor(() => expect(backend.called("pause_shortcuts")).toEqual([{ paused: true }, { paused: false }]));
});

it("takes a tapped modifier alone only for dictating", async () => {
  const user = await open();
  const tap = () => {
    press("keyDown", { code: "AltRight", altKey: true });
    press("keyUp", { code: "AltRight" });
  };
  await user.click(field("Quick Notes"));
  tap();
  expect(screen.getByText("Press another key with it, such as M.")).toBeVisible();
  await user.click(field("Dictate"));
  tap();
  await waitFor(() => expect(floating().dictate).toEqual({ kind: "modifier", key: "right_option" }));
  expect(floating().quickNotes).toEqual({ kind: "keys", modifiers: ["option"], code: 12 });
});

it("removes a shortcut, and leaves it with Esc", async () => {
  const user = await open();
  await user.click(field("Notetaker"));
  press("keyDown", { code: "Escape" });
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

it("shows the keys that are held, and refuses one that is in use", async () => {
  const user = await open();
  await user.click(field("Quick Notes"));
  press("keyDown", { code: "AltLeft", altKey: true });
  expect(field("Quick Notes")).toHaveTextContent("⌥");
  press("keyDown", { code: "KeyM", altKey: true });
  expect(screen.getByText("You use this for Notetaker.")).toBeVisible();
  press("keyUp", { code: "KeyM", altKey: true });
  press("keyUp", { code: "AltLeft" });
  expect(floating().quickNotes).toEqual({ kind: "keys", modifiers: ["option"], code: 12 });
  press("keyDown", { code: "F6" });
  await waitFor(() => expect(floating().quickNotes).toEqual({ kind: "keys", modifiers: [], code: 97 }));
});

it("takes ⌘ with ⇧, and stops waiting when something else is clicked", async () => {
  const user = await open();
  await user.click(field("Dictate"));
  press("keyDown", { code: "KeyD", metaKey: true, shiftKey: true });
  await waitFor(() => expect(floating().dictate).toEqual({ kind: "keys", modifiers: ["shift", "command"], code: 2 }));
  await user.click(field("Notetaker"));
  await user.click(screen.getByText("Floating button"));
  expect(screen.queryByText("Press keys…")).toBeNull();
});

it("takes a side button of the mouse", async () => {
  const user = await open();
  await user.click(field("Dictate"));
  act(() => bus.emit("mouse-pressed", 3));
  await waitFor(() => expect(floating().dictate).toEqual({ kind: "mouse", button: 3 }));
  expect(await screen.findByRole("button", { name: "Dictate shortcut: Mouse 4" })).toBeVisible();
  expect(screen.getByText("The app under the pointer gets the click too.")).toBeVisible();
  await user.click(screen.getByRole("switch", { name: "Sounds" }));
  await waitFor(() => expect(floating().sounds).toBe(false));
  await user.click(screen.getByRole("switch", { name: "Silence other sounds" }));
  await waitFor(() => expect(floating().hush).toBe(false));
});

it("pastes the last dictation with ⌥V, and changes selected text only with a shortcut of one's own", async () => {
  const user = await open();
  expect(field("Paste Last Dictation")).toHaveTextContent("⌥V");
  expect(field("Change Selected Text")).toHaveTextContent("None");
  await user.click(field("Change Selected Text"));
  press("keyDown", { code: "KeyV", altKey: true });
  expect(screen.getByText("You use this for Paste Last Dictation.")).toBeVisible();
  press("keyDown", { code: "KeyM", altKey: true });
  expect(screen.getByText("You use this for Notetaker.")).toBeVisible();
  // ⌥R comes with the app for the card of a selected text.
  press("keyDown", { code: "KeyR", altKey: true });
  expect(screen.getByText("You use this for Improve Selected Text.")).toBeVisible();
  press("keyDown", { code: "KeyT", altKey: true });
  await waitFor(() => expect(floating().rewrite).toEqual({ kind: "keys", modifiers: ["option"], code: 17 }));
  await user.click(button("Remove the shortcut for Paste Last Dictation"));
  await waitFor(() => expect(floating().pasteLast).toBeNull());
  expect(floating().pasteLastGiven).toBe(true);
  await user.click(field("Paste Last Dictation"));
  press("keyDown", { code: "KeyV", altKey: true, ctrlKey: true });
  await waitFor(() => expect(floating().pasteLast).toEqual({ kind: "keys", modifiers: ["control", "option"], code: 9 }));
});
