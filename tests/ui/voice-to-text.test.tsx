import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { useOnline } from "@/stores/online";
import type { OnlineState, VoiceService } from "@/types";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const voice = () => backend.state.settings.online.voice;
const group = () => within(screen.getByRole("region", { name: "Voice to text" }));
const press = (name: string, of: string) => group().findByRole("button", { name, description: of });
const none = (name: string, of: string) => expect(group().queryByRole("button", { name, description: of })).toBeNull();
const dialog = (name: string) => within(screen.getByRole("alertdialog", { name }));
const use = (service: VoiceService) => () => {
  backend.state.settings.online = { ...backend.state.settings.online, connected: ["codex"], voice: service };
  backend.state.voiceKeys.add(service);
};
const codexIs = (state: OnlineState) => () => {
  const codex = backend.state.onlineApps.find(({ app }) => app === "codex");
  if (codex) codex.state = state;
};

async function openSpeech(prepare?: () => void, scenario?: Scenario) {
  const user = await renderApp(scenario, prepare);
  await user.click(button("AI Models"));
  await screen.findByRole("region", { name: "Voice to text" });
  return user;
}

beforeEach(() => useOnline.setState({ apps: null, checking: false, error: null, icons: null }));

it("stands first under Speech, with this Mac in use and nobody asked", async () => {
  await openSpeech();
  expect(screen.getByRole("tab", { name: /^Speech/ })).toHaveAttribute("aria-selected", "true");
  const parts = within(screen.getByRole("tabpanel")).getAllByRole("heading", { level: 2 });
  expect(parts[0]).toHaveTextContent("Voice to text");
  expect(group().getAllByText("In Use")).toHaveLength(1);
  none("Use", "On this Mac");
  expect(group().getByText(/No sound is sent/)).toBeVisible();
  expect(group().getByText(/Antigravity has no voice for other apps/)).toBeVisible();
  expect(backend.called("online_apps")).toEqual([]);
});

it("takes a key once, and switches nothing on by itself", async () => {
  const user = await openSpeech();
  await user.click(await press("Add Key", "Deepgram"));
  const field = screen.getByLabelText("Key");
  expect(field).toHaveAttribute("type", "password");
  await user.type(field, "wrong");
  await user.click(button("Save Key"));
  expect(await screen.findByText(/did not accept your key/)).toBeVisible();
  await user.clear(field);
  await user.type(field, "made-up-key");
  await user.click(button("Save Key"));
  expect(await press("Use", "Deepgram")).toBeEnabled();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.body.innerHTML).not.toContain("made-up-key");
  expect(voice()).toBeNull();
  expect(group().getByText(/Your key is saved/)).toBeVisible();
});

it("says that sound is sent, to whom and who pays, before it is", async () => {
  const user = await openSpeech(() => void backend.state.voiceKeys.add("deepgram"));
  await user.click(await press("Use", "Deepgram"));
  const asked = screen.getByRole("alertdialog", { name: "Use Deepgram for voice to text?" });
  expect(asked).toHaveTextContent("the sound of your dictations and recordings is sent to Deepgram");
  expect(asked).toHaveTextContent("finished transcript of new meetings");
  expect(asked).toHaveTextContent("bills your account for each minute");
  expect(asked).toHaveTextContent("Speakers (Speaker 1, 2) are always told apart on this Mac.");
  expect(asked).toHaveTextContent("Does your organisation allow this?");
  await user.click(within(asked).getByRole("button", { name: "Cancel" }));
  expect(backend.called("choose_voice_service")).toEqual([]);

  await user.click(await press("Use", "Deepgram"));
  await user.click(dialog("Use Deepgram for voice to text?").getByRole("button", { name: "Use Deepgram" }));
  await waitFor(() => expect(voice()).toBe("deepgram"));
  expect(await screen.findByText("Not used while Deepgram writes your words.")).toBeVisible();
  await user.click(await press("Use", "On this Mac"));
  await waitFor(() => expect(voice()).toBeNull());
});

it("connects Codex in the same place, and asks about the sound separately", async () => {
  const user = await openSpeech();
  await user.click(await press("Connect and Use", "Codex"));
  await user.click(within(await screen.findByRole("alertdialog", { name: "Connect Codex?" })).getByRole("button", { name: "Connect" }));
  const asked = await screen.findByRole("alertdialog", { name: "Use Codex for voice to text?" });
  expect(asked).toHaveTextContent("This is a separate question");
  expect(asked).toHaveTextContent("is sent to OpenAI");
  expect(asked).toHaveTextContent("your ChatGPT plan's allowance");
  expect(asked).toHaveTextContent("experimental and may miss words");
  expect(asked).toHaveTextContent("finished transcript is still written on this Mac");
  expect(voice()).toBeNull();
  await user.click(within(asked).getByRole("button", { name: "Use Codex" }));
  await waitFor(() => expect(voice()).toBe("codex"));
  expect(await screen.findByText(/Writes the finished transcripts\. Codex writes/)).toBeVisible();
});

it("asks nothing more when a person does not connect Codex", async () => {
  const user = await openSpeech();
  await user.click(await press("Connect and Use", "Codex"));
  await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  expect(backend.state.settings.online.connected).toEqual([]);
});

it("leads to signing in to Codex", async () => {
  const user = await openSpeech(codexIs("signed_out"));
  await user.click(await press("Connect and Use", "Codex"));
  expect(await group().findByText(/You are signed out/)).toBeVisible();
  await user.click(await press("Sign In", "Codex"));
  expect(backend.called("open_online_app")).toEqual([{ app: "codex" }]);
  codexIs("ready")();
  await user.click(await press("Check Again", "Codex"));
  expect(await screen.findByRole("alertdialog", { name: "Connect Codex?" })).toBeVisible();
});

it("goes back to this Mac when the key is removed", async () => {
  const user = await openSpeech(use("openai"));
  await user.click(await press("Remove Key", "OpenAI"));
  const asked = dialog("Remove your OpenAI key?");
  expect(asked.getByText(/This Mac writes your words again/)).toBeVisible();
  await user.click(asked.getByRole("button", { name: "Remove Key" }));
  expect(await press("Add Key", "OpenAI")).toBeEnabled();
  expect(voice()).toBeNull();
});

it("offers only this Mac while the internet is blocked", async () => {
  await openSpeech(use("deepgram"), "offline");
  expect(group().getByText(/Internet access is blocked, so Deepgram can't write your words/)).toBeVisible();
  expect(await press("Use", "On this Mac")).toBeEnabled();
  expect(await press("Use", "Codex")).toBeDisabled();
  expect(await press("Add Key", "OpenAI")).toBeDisabled();
});

it("is in Settings and in the search too", async () => {
  const user = await renderApp();
  await user.click(button("Settings"));
  await user.click(await screen.findByRole("tab", { name: "AI apps" }));
  expect(await screen.findByRole("region", { name: "Voice to text" })).toBeVisible();
  await user.keyboard("{Meta>}k{/Meta}");
  await user.keyboard("voice to text");
  await user.click(await screen.findByRole("option", { name: /Voice to Text/ }));
  expect(await screen.findByRole("heading", { name: "AI Models" })).toBeVisible();
});

it("shows during a recording where the sound goes, and nothing otherwise", async () => {
  const user = await renderApp("live", use("deepgram"));
  await user.click(await screen.findByRole("button", { name: /Board preparation/ }));
  expect(await screen.findByText("Sound goes to Deepgram")).toBeVisible();
  await waitFor(() => expect(backend.state.recording).not.toBeNull());
});
