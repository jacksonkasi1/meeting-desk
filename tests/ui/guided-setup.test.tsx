import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, expect, it } from "vitest";
import { App } from "@/app/app";
import { useOnline } from "@/stores/online";
import { restored, SETUP_STEPS, useSetup } from "@/stores/setup";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const TITLES = [
  "Welcome to Meeting Desk",
  "Allow what Meeting Desk needs",
  "Who writes down your words",
  "The Assistant and summaries",
  "Try dictation",
  "Almost ready",
] as const;

const NAMES = ["Welcome", "Permissions", "Your words", "Assistant", "Try it", "Done"];
const goTo = (index: number) => steps().getByRole("button", { name: NAMES[index] });

const title = (name: string) => screen.findByRole("heading", { level: 1, name });
const steps = () => within(screen.getByRole("navigation", { name: "Setup steps" }));
function speech() {
  const model = backend.state.models.find((m) => m.descriptor.id === "whisper-large-v3");
  if (!model) throw new Error("The mock has no such model.");
  return model;
}
const named = (name: string, of: string) => screen.findByRole("button", { name, description: of });

/** Opens the app as somebody would who has just installed it. */
async function start(scenario: Scenario = "new", prepare?: () => void) {
  backend.reset(scenario);
  prepare?.();
  const user = userEvent.setup();
  render(<App />);
  return user;
}

/** `after` is what happens once the setup has begun, such as a download that ends. */
async function startAt(step: (typeof SETUP_STEPS)[number], prepare?: () => void, after?: () => void) {
  const user = await start("new", prepare);
  await title(TITLES[0]);
  if (after) {
    after();
    backend.emit("models-changed");
  }
  await user.click(goTo(SETUP_STEPS.indexOf(step)));
  await title(TITLES[SETUP_STEPS.indexOf(step)] ?? "");
  return user;
}

/** As if the app had been closed and opened again. */
function reopen() {
  cleanup();
  useSetup.setState(restored());
  render(<App />);
}

beforeEach(() => useOnline.setState({ apps: null, checking: false, error: null, icons: null }));

it("greets a new person, and asks for nothing by itself", async () => {
  await start();
  expect(await title(TITLES[0])).toHaveFocus();
  expect(screen.queryByRole("navigation", { name: "" })).toBeNull();
  expect(steps().getAllByRole("listitem")).toHaveLength(6);
  expect(steps().getByRole("button", { current: "step" })).toHaveTextContent("Welcome");
  for (const command of ["request_mic_permission", "request_computer_sound_permission", "request_accessibility", "download_model", "online_apps"]) {
    expect(backend.called(command)).toEqual([]);
  }
});

it.each<[string, Scenario, (() => void) | undefined]>([
  ["meetings and models", "default", undefined],
  ["only models", "empty", undefined],
  ["only meetings", "no-model", () => backend.state.models.forEach((m) => Object.assign(m, { status: { kind: "notInstalled" } }))],
  ["only a connected app", "new", () => void (backend.state.settings.online.connected = ["codex"])],
  ["only an online voice", "new", () => void (backend.state.settings.online.voice = "deepgram")],
])("leaves somebody with %s alone after an update", async (_, scenario, prepare) => {
  await renderApp(scenario, prepare);
  expect(screen.queryByRole("navigation", { name: "Setup steps" })).toBeNull();
  expect(localStorage.getItem("setup")).toBe("used");
  // Nothing about a setup is said to them, whatever is missing.
  expect(screen.queryByRole("complementary", { name: "Setup" })).toBeNull();
});

it("decides nothing when it cannot tell, and asks again at the next start", async () => {
  await renderApp("new", () => backend.failNext("list_meetings", { code: "internal", message: "No answer.", action: null }));
  expect(screen.queryByRole("navigation", { name: "Setup steps" })).toBeNull();
  expect(localStorage.getItem("setup")).toBeNull();
  reopen();
  expect(await title(TITLES[0])).toBeVisible();
});

it("can be skipped as a whole, for good", async () => {
  const user = await start();
  await user.click(await screen.findByRole("button", { name: "Skip Setup" }));
  expect(await screen.findByRole("button", { name: "AI Models" }, { timeout: 1500 })).toBeVisible();
  reopen();
  expect(await screen.findByRole("button", { name: "AI Models" })).toBeVisible();
  expect(screen.queryByRole("navigation", { name: "Setup steps" })).toBeNull();
});

it("lets every step be skipped and gone back to", async () => {
  const user = await start();
  await user.click(await screen.findByRole("button", { name: "Get Started" }));
  for (const name of TITLES.slice(1, 5)) {
    // The last of them gives the keyboard to its box.
    if (name === TITLES[4]) await title(name);
    else expect(await title(name)).toHaveFocus();
    await user.click(button("Skip for Now"));
  }
  await title(TITLES[5]);
  for (const name of TITLES.slice(0, 5).reverse()) {
    await user.click(button("Back"));
    await title(name);
  }
  expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  expect(backend.called("download_model")).toEqual([]);
  expect(backend.state.settings.online).toMatchObject({ connected: [], voice: null, assistant: null });
});

it("comes back to the same step after the app was closed", async () => {
  await startAt("words");
  expect(localStorage.getItem("setup")).toBe("words");
  reopen();
  expect(await title(TITLES[2])).toBeVisible();
  expect(steps().getByRole("button", { current: "step" })).toHaveTextContent("Your words");
  // The last step is one too, and not yet the end.
  await userEvent.setup().click(goTo(5));
  reopen();
  expect(await title(TITLES[5])).toBeVisible();
});

it("asks macOS only when a button is pressed, and shows what it answered", async () => {
  const user = await startAt("permissions");
  const allow = await named("Allow…", "Microphone");
  expect(button("Skip for Now")).toBeVisible();
  expect(backend.called("request_mic_permission")).toEqual([]);
  await user.click(allow);
  await waitFor(() => expect(backend.called("request_mic_permission")).toHaveLength(1));
  expect(backend.called("request_computer_sound_permission")).toEqual([]);
  await user.click(await named("Allow…", "Sound of other people on calls"));
  await user.click(button("Allow…"));
  expect(await screen.findAllByText("Allowed")).toHaveLength(3);
  expect(backend.called("request_accessibility")).toHaveLength(1);
  expect(button("Continue")).toBeVisible();
});

it("shows that the microphone hears something, only when asked, and lets go of it", async () => {
  const user = await startAt("permissions", () => void (backend.state.permission = "granted"));
  const test = await screen.findByRole("button", { name: "Test" });
  expect(backend.called("start_mic_test")).toEqual([]);
  await user.click(test);
  await waitFor(() => expect(backend.called("start_mic_test")).toEqual([{ sources: [expect.objectContaining({ deviceId: "builtin" })] }]));
  expect(await screen.findByText("It hears you.", undefined, { timeout: 4000 })).toBeVisible();
  await waitFor(() => expect(backend.state.testing).toBeNull());
  expect(screen.queryByRole("meter")).toBeNull();
  expect(button("Continue")).toBeVisible();
});

it("has no microphone check before the microphone is allowed", async () => {
  await startAt("permissions");
  await named("Allow…", "Microphone");
  expect(screen.queryByRole("button", { name: "Test" })).toBeNull();
  expect(screen.getByRole("region", { name: "Needed" })).toBeVisible();
  expect(screen.getByRole("region", { name: "Optional" })).toBeVisible();
});

it("sends somebody who said no to System Settings, and never asks again", async () => {
  const user = await startAt("permissions", () => {
    backend.state.permission = "denied";
  });
  expect(await screen.findByText(/It is off in System Settings/)).toBeVisible();
  expect(button("Skip for Now")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Allow…", description: "Microphone" })).toBeNull();
  await user.click(button("Open System Settings"));
  expect(backend.called("open_mic_settings")).toHaveLength(1);
  expect(backend.called("request_mic_permission")).toEqual([]);
  // What is changed there shows here without a press.
  backend.state.permission = "granted";
  await waitFor(() => expect(screen.queryByText(/It is off in System Settings/)).toBeNull(), { timeout: 5000 });
  await user.click(button("Continue"));
  await title(TITLES[2]);
});

it("downloads the recommended model only when it is chosen, with its size", async () => {
  const user = await startAt("words");
  const group = within(screen.getByRole("region", { name: "Speech model" }));
  expect(group.getByText("Whisper Large v3")).toBeVisible();
  expect(group.getByText("Recommended")).toBeVisible();
  expect(group.getByText("3.1 GB")).toBeVisible();
  expect(backend.called("download_model")).toEqual([]);
  await user.click(group.getByRole("button", { name: "Download" }));
  expect(backend.called("download_model")).toEqual([{ id: "whisper-large-v3" }]);
  expect(await group.findByRole("progressbar", { name: "Downloading Whisper Large v3" })).toBeVisible();
  // It goes on while the person does.
  expect(button("Continue")).toBeVisible();
});

it("says why a download failed and offers it again", async () => {
  const user = await startAt("words");
  await user.click(within(screen.getByRole("region", { name: "Speech model" })).getByRole("button", { name: "Download" }));
  speech().status = { kind: "failed", message: "The download stopped. Check your connection." };
  backend.emit("models-changed");
  expect(await screen.findByRole("alert")).toHaveTextContent("The download stopped. Check your connection.");
  expect(button("Skip for Now")).toBeVisible();
  await user.click(button("Try Again"));
  expect(backend.called("download_model")).toHaveLength(2);
});

const finished = (model: ReturnType<typeof speech>) => {
  model.status = { kind: "installed" };
  backend.emit("models-changed");
};

it("uses a model downloaded here as soon as it is ready, when nothing did that work before", async () => {
  const user = await startAt("words");
  await user.click(within(screen.getByRole("region", { name: "Speech model" })).getByRole("button", { name: "Download" }));
  await screen.findByRole("progressbar", { name: "Downloading Whisper Large v3" });
  expect(backend.called("activate_model")).toEqual([]);
  finished(speech());
  await waitFor(() => expect(backend.called("activate_model")).toEqual([{ id: "whisper-large-v3" }]));
  expect(await screen.findByText("In Use")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Use Model" })).toBeNull();
  expect(button("Continue")).toBeVisible();
});

it("keeps the model that was in use, and the button, when another is downloaded here", async () => {
  const inUse = () => {
    const other = backend.state.models.find((m) => m.descriptor.id === "parakeet");
    if (other) Object.assign(other, { status: { kind: "installed" }, active: true });
  };
  const user = await startAt("words", undefined, inUse);
  await user.click(await screen.findByRole("button", { name: "Other speech models" }));
  await user.click(await named("Download", "Whisper Large v3"));
  await screen.findByRole("progressbar", { name: "Downloading Whisper Large v3" });
  finished(speech());
  expect(await named("Use Model", "Whisper Large v3")).toBeVisible();
  expect(backend.called("activate_model")).toEqual([]);
});

it("says so when a downloaded model is not the one in use yet", async () => {
  await startAt("words", undefined, () => void (speech().status = { kind: "installed" }));
  expect(await screen.findByText("Whisper Large v3 is downloaded. Press Use Model.")).toBeVisible();
  expect(button("Use Model")).toBeVisible();
});

it("keeps the question before anything is sent to an online service", async () => {
  const user = await startAt("words");
  // This Mac is what shows first. The services are one press away, and nothing is chosen by looking.
  expect(screen.getByRole("tab", { name: "On this Mac" })).toHaveAttribute("aria-selected", "true");
  expect(screen.queryByRole("region", { name: "Voice to text" })).toBeNull();
  await user.click(screen.getByRole("tab", { name: "Online, with Codex or a key" }));
  expect(screen.queryByRole("region", { name: "Speech model" })).toBeNull();
  await user.click(await named("Connect and Use", "Codex"));
  const asked = within(await screen.findByRole("alertdialog", { name: "Connect Codex?" }));
  expect(asked.getByText(/are sent\s+to OpenAI/)).toBeVisible();
  await user.click(asked.getByRole("button", { name: "Cancel" }));
  expect(backend.state.settings.online).toMatchObject({ connected: [], voice: null });
  expect(button("Skip for Now")).toBeVisible();
});

it("offers a model or a connected app for the Assistant, and neither is needed", async () => {
  const user = await startAt("assistant");
  expect(within(screen.getByRole("region", { name: "On this Mac" })).getByText("7.6 GB")).toBeVisible();
  const search = within(screen.getByRole("region", { name: "Find by meaning" }));
  expect(search.getByText(/^Optional\./)).toBeVisible();
  expect(search.getByText("334 MB")).toBeVisible();
  expect(backend.called("download_model")).toEqual([]);
  await user.click(await named("Connect", "Codex"));
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Connect" }));
  expect(await screen.findByRole("button", { name: "Continue" })).toBeVisible();
  expect(backend.state.settings.online.connected).toEqual(["codex"]);
});

it("tries dictation with the shortcut that works now", async () => {
  const user = await startAt("try", undefined, () => Object.assign(speech(), { status: { kind: "installed" }, active: true }));
  const box = screen.getByRole("textbox", { name: "Try dictation here" });
  await waitFor(() => expect(box).toHaveFocus());
  // Until typing is allowed, a lone ⌥ cannot be heard: the keys that work are shown, once.
  expect(await screen.findByRole("button", { name: "Dictate shortcut: ⌥D" })).toBeVisible();
  expect(screen.getAllByText("D")).toHaveLength(1);
  expect(box).toHaveAccessibleDescription(/press the shortcut and speak/);
  expect(screen.getByText(/Once typing into other apps is allowed, ⌥ alone works too/)).toBeVisible();
  expect(screen.queryByText(/Until then, use/)).toBeNull();
  expect(screen.queryByText(/choose who writes down your words/)).toBeNull();
  await user.click(button("Dictate into the box"));
  await waitFor(() => expect(backend.called("dictate_here")).toHaveLength(1));
  await waitFor(() => expect(backend.state.said).not.toBe(""));
  // The box and the bar above it both end it.
  const [finish] = screen.getAllByRole("button", { name: "Finish dictation" });
  if (finish) await user.click(finish);
  await waitFor(() => expect(box).not.toHaveValue(""));
  expect(await screen.findByText(/It works/)).toBeVisible();
  expect(button("Continue")).toBeVisible();
});

it("lets the shortcut for dictation be chosen with the control of Settings", async () => {
  await startAt("try");
  expect(await screen.findByRole("button", { name: /^Dictate shortcut:/ })).toBeVisible();
  expect(button("Remove the shortcut for Dictate")).toBeVisible();
});

it("says what dictation still needs", async () => {
  const user = await startAt("try");
  // Said calmly, not as a warning, and with the way there.
  expect(screen.getByRole("status")).toHaveTextContent("One thing first: choose who writes down your words.");
  await user.click(button("Choose Now"));
  await title(TITLES[2]);
});

it("says that dictation waits for a download that is under way", async () => {
  const user = await startAt("words");
  await user.click(within(screen.getByRole("region", { name: "Speech model" })).getByRole("button", { name: "Download" }));
  await user.click(goTo(4));
  expect(await screen.findByText("Whisper Large v3 is downloading. Dictation works as soon as it is ready.")).toBeVisible();
  expect(button("Show Download")).toBeVisible();
});

it("ends with how things stand and a way to what is open", async () => {
  const ready = () => Object.assign(speech(), { status: { kind: "installed" }, active: true });
  const user = await startAt("done", () => void (backend.state.permission = "granted"), ready);
  expect(await screen.findByText("Whisper Large v3, on this Mac")).toBeVisible();
  expect(await screen.findAllByText("Allowed")).toHaveLength(1);
  expect(screen.queryByRole("button", { name: "Set up: Your words" })).toBeNull();
  await user.click(await screen.findByRole("button", { name: "Set up: Type into other apps" }));
  await title(TITLES[1]);
  await user.click(goTo(5));
  await user.click(button("Open Meeting Desk"));
  expect(await screen.findByRole("button", { name: "AI Models" })).toBeVisible();
  expect(localStorage.getItem("setup")).toBe("over");
});

it("offers two everyday settings at the end, and changes neither by itself", async () => {
  const user = await startAt("done");
  const login = await screen.findByRole("switch", { name: "Open at login" });
  expect(login).not.toBeChecked();
  expect(screen.getByRole("switch", { name: "Offer to record calls" })).toBeChecked();
  await user.click(login);
  await waitFor(() => expect(backend.state.settings.startAtLogin).toBe(true));
});

it("goes on while a download runs, and uses it when it ends after the setup", async () => {
  const user = await startAt("words");
  await user.click(within(screen.getByRole("region", { name: "Speech model" })).getByRole("button", { name: "Download" }));
  await user.click(goTo(1));
  // Wherever a person goes, one line says that it is on its way.
  expect(await screen.findByText("Downloading Whisper Large v3 · 0%")).toBeVisible();
  await user.click(goTo(5));
  expect(await screen.findByRole("progressbar", { name: "Downloading Whisper Large v3" })).toBeVisible();
  expect(screen.getByText(/The download goes on/)).toBeVisible();
  await user.click(button("Open Meeting Desk"));
  await screen.findByRole("button", { name: "AI Models" });
  finished(speech());
  await waitFor(() => expect(backend.called("activate_model")).toEqual([{ id: "whisper-large-v3" }]));
});

const reminder = () => screen.findByRole("complementary", { name: "Setup" });

it("reminds of what is still open after the setup, and leads there", async () => {
  const user = await start();
  await user.click(await screen.findByRole("button", { name: "Skip Setup" }));
  expect(await reminder()).toHaveTextContent("Still to set up: the microphone, who writes down your words.");
  await user.click(button("Finish Setup"));
  await title(TITLES[1]);
});

it("puts the reminder away for good", async () => {
  const user = await start();
  await user.click(await screen.findByRole("button", { name: "Skip Setup" }));
  await reminder();
  await user.click(button("Don't remind me again"));
  expect(screen.queryByRole("complementary", { name: "Setup" })).toBeNull();
  reopen();
  await screen.findByRole("button", { name: "AI Models" });
  await waitFor(() => expect(backend.called("list_models").length).toBeGreaterThan(1));
  expect(screen.queryByRole("complementary", { name: "Setup" })).toBeNull();
  // Going through the setup again does not bring it back either.
  await userEvent.setup().click(button("Settings"));
  await userEvent.setup().click(await screen.findByRole("button", { name: "Open Setup" }));
  await userEvent.setup().click(await screen.findByRole("button", { name: "Skip Setup" }));
  await screen.findByRole("button", { name: "AI Models" });
  expect(screen.queryByRole("complementary", { name: "Setup" })).toBeNull();
});

it("reminds of nothing once the microphone and the words are there", async () => {
  const user = await startAt("done", () => void (backend.state.permission = "granted"), () =>
    Object.assign(speech(), { status: { kind: "installed" }, active: true }),
  );
  await user.click(button("Open Meeting Desk"));
  await screen.findByRole("button", { name: "AI Models" });
  await waitFor(() => expect(backend.called("mic_permission").length).toBeGreaterThan(0));
  expect(screen.queryByRole("complementary", { name: "Setup" })).toBeNull();
});

it("opens again from Settings", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("button", { name: "Open Setup" }));
  expect(await title(TITLES[0])).toBeVisible();
  // Somebody who has everything sees that, and nothing to do.
  await user.click(goTo(2));
  expect(await screen.findByRole("button", { name: "Continue" })).toBeVisible();
  // What is there already is not offered again.
  await user.click(goTo(3));
  await title(TITLES[3]);
  expect(screen.queryByRole("region", { name: "Find by meaning" })).toBeNull();
});

it.each(SETUP_STEPS)("has no accessibility violations in the step %s", async (step) => {
  await startAt(step);
  await waitFor(() => expect(backend.called("accessibility").length + backend.called("list_models").length).toBeGreaterThan(0));
  const { violations } = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(violations).toEqual([]);
});
