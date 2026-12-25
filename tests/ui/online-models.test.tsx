import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { answerOnline, useOnline } from "@/stores/online";
import type { OnlineState } from "@/types";
import { backend } from "./mock/backend";
import type { Scenario } from "./mock/state";
import { button, renderApp } from "./render-app";

const ASTRA = { app: "codex", id: "gpt-6.3-astra", name: "GPT-6.3-Astra" } as const;
const GEMINI = { app: "antigravity", id: "gemini-9", name: "Gemini 9" } as const;
const SUMMARIES = "Write summaries and titles with it";
const PICTURES = "Let it see pictures in your notes";

const online = () => backend.state.settings.online;
const group = () => within(screen.getByRole("region", { name: "Connect Codex or Antigravity" }));
const press = (name: string, app: string) => group().findByRole("button", { name, description: app });
const setState = (app: string, state: OnlineState) => {
  const info = backend.state.onlineApps.find((one) => one.app === app);
  if (info) Object.assign(info, { state, models: state === "ready" ? [app === "codex" ? ASTRA : GEMINI] : [] });
};

async function openSummaries(prepare?: () => void, scenario?: Scenario) {
  const user = await renderApp(scenario, prepare);
  await user.click(button("AI Models"));
  await user.click(await screen.findByRole("tab", { name: "Summaries and Assistant" }));
  await screen.findByRole("region", { name: "Connect Codex or Antigravity" });
  return user;
}

const connected = (summaries = false) => () => {
  Object.assign(backend.state.settings.online, { connected: ["codex"], assistant: ASTRA, summaries });
};

beforeEach(() => useOnline.setState({ apps: null, checking: false, error: null, icons: null }));

it("says what is sent, and to whom, before it connects", async () => {
  const user = await openSummaries();
  await user.click(await press("Connect", "Codex"));
  const dialog = screen.getByRole("alertdialog", { name: "Connect Codex?" });
  expect(dialog).toHaveTextContent(
    "What you ask, and the parts of your meetings, notes and names needed to answer, are sent to OpenAI. This sends no sound: voice to text is a separate choice.",
  );
  expect(dialog).toHaveTextContent("It also writes the summaries and titles of new meetings, so their words are sent too.");
  expect(dialog).toHaveTextContent("The pictures in your notes of a meeting are sent too");
  expect(dialog).toHaveTextContent("It uses your ChatGPT plan's allowance.");
  expect(dialog).toHaveTextContent("Check that your organisation allows this before you use it for confidential meetings.");
  await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(backend.called("connect_online_app")).toEqual([]);

  await user.click(await press("Connect", "Codex"));
  await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Connect" }));
  expect(await press("Disconnect", "Codex")).toBeVisible();
  await waitFor(() => expect(online()).toMatchObject({ connected: ["codex"], assistant: ASTRA, summaries: true, pictures: true }));
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

it("says what Google may do with the text", async () => {
  const user = await openSummaries(() => setState("antigravity", "ready"));
  await user.click(await press("Connect", "Antigravity"));
  const dialog = screen.getByRole("alertdialog", { name: "Connect Antigravity?" });
  expect(dialog).toHaveTextContent("are sent to Google.");
  expect(dialog).toHaveTextContent("people at Google may read it");
  expect(dialog).toHaveTextContent("Pictures in your notes are not sent");
});

it("keeps the question open when connecting fails", async () => {
  const user = await openSummaries();
  await user.click(await press("Connect", "Codex"));
  backend.failNext("connect_online_app", { code: "invalid_state", message: "Codex is not ready.", action: null });
  await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Connect" }));
  expect(await screen.findByText("Codex is not ready.")).toBeVisible();
  expect(online().assistant).toBeNull();
});

it("leads to signing in, and checks again", async () => {
  const user = await openSummaries();
  expect(await group().findByText(/You are signed out/)).toBeVisible();
  expect(group().queryByRole("button", { name: "Connect", description: "Antigravity" })).toBeNull();
  await user.click(await press("Sign In", "Antigravity"));
  expect(backend.called("open_online_app")).toEqual([{ app: "antigravity" }]);
  setState("antigravity", "ready");
  await user.click(await press("Check Again", "Antigravity"));
  expect(await press("Connect", "Antigravity")).toBeEnabled();
});

it("names what to install, without a button that does nothing", async () => {
  await openSummaries(() => setState("codex", "not_installed"));
  expect(await group().findByText("Not installed. To use it, install the ChatGPT app first.")).toBeVisible();
  expect(group().queryByRole("button", { name: "Connect" })).toBeNull();
  expect(group().queryByRole("button", { name: "Sign In", description: "Codex" })).toBeNull();
});

it("goes back to this Mac when the app is disconnected", async () => {
  const user = await openSummaries(connected(true));
  await user.click(await press("Disconnect", "Codex"));
  expect(await press("Connect", "Codex")).toBeVisible();
  expect(online()).toMatchObject({ connected: [], assistant: null, summaries: false, pictures: false });
  expect(group().queryByRole("switch")).toBeNull();
});

it("sends whole meetings only once that is switched on", async () => {
  const user = await openSummaries(connected());
  const toggle = group().getByRole("switch", { name: SUMMARIES });
  expect(toggle).not.toBeChecked();
  expect(group().getByText("The words of every new meeting are sent there.")).toBeVisible();
  expect(group().getByText(/Who writes down what you say is chosen under Voice to text/)).toBeVisible();
  await user.click(toggle);
  await waitFor(() => expect(toggle).toBeChecked());
  expect(online().summaries).toBe(true);
});

it("sends no pictures for those who connected before, until they agree", async () => {
  const user = await openSummaries(connected(true));
  const toggle = group().getByRole("switch", { name: PICTURES });
  expect(toggle).not.toBeChecked();
  await user.click(toggle);
  await waitFor(() => expect(toggle).toBeChecked());
  expect(backend.called("set_online_pictures")).toEqual([{ on: true }]);
  expect(online().summaries).toBe(true);
});

it("does not carry that over to a model of another company", async () => {
  await openSummaries(() => {
    connected(true)();
    backend.state.settings.online.connected = ["codex", "antigravity"];
    backend.state.settings.online.pictures = true;
    setState("antigravity", "ready");
  });
  await answerOnline(GEMINI);
  expect(online().assistant).toEqual(GEMINI);
  expect(online().summaries).toBe(false);
  expect(online().pictures).toBe(false);
  await waitFor(() => expect(group().queryByRole("switch", { name: PICTURES })).toBeNull());
});

it("shows the icons of the apps", async () => {
  await openSummaries(connected());
  await waitFor(() => expect(document.querySelector('img[data-app="codex"]')).toBeInTheDocument());
  expect(backend.called("online_app_icons")).toHaveLength(1);
});

it("connects nothing and asks no app while the internet is blocked", async () => {
  const user = await openSummaries(undefined, "offline");
  for (const app of ["Codex", "Antigravity"]) expect(await press("Connect", app)).toBeDisabled();
  expect(backend.called("online_apps")).toEqual([]);
  expect(group().getByText(/Internet access is blocked in Settings › Privacy/)).toBeVisible();
  await user.click(group().getByRole("button", { name: "Open Privacy" }));
  expect(await screen.findByRole("switch", { name: "Block internet access" })).toBeChecked();
});
