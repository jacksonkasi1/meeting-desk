import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { AiAppsSettings } from "@/features/settings/ai-apps";
import { useSettings } from "@/stores/settings";
import { useToasts } from "@/stores/toasts";
import { backend } from "./mock/backend";

const READ = "Let AI apps read your meetings";
const CHANGE = "Let AI apps make changes";
const toggle = (name: string) => screen.getByRole("switch", { name });
const access = () => backend.state.settings.aiApps;

async function show() {
  const user = userEvent.setup();
  render(
    <TooltipProvider>
      <AiAppsSettings />
    </TooltipProvider>,
  );
  await screen.findByRole("switch", { name: READ });
  return user;
}

beforeEach(async () => {
  backend.reset();
  await useSettings.getState().load();
});

afterEach(() => useToasts.setState({ toasts: [] }));

it("is off until a person switches it on, and says what that means", async () => {
  const user = await show();
  expect(toggle(READ)).not.toBeChecked();
  expect(toggle(CHANGE)).toBeDisabled();
  expect(screen.getByText(/may send what it reads to its own online service/)).toBeInTheDocument();
  expect(screen.queryByText("Set up the other app")).toBeNull();

  await user.click(toggle(READ));
  expect(await screen.findByText("Set up the other app")).toBeInTheDocument();
  expect(access()).toEqual({ read: true, change: false });
  await user.click(toggle(CHANGE));
  await waitFor(() => expect(access()).toEqual({ read: true, change: true }));

  // Reading again later does not bring changes back.
  await user.click(toggle(READ));
  await waitFor(() => expect(access()).toEqual({ read: false, change: false }));
  expect(screen.queryByText("Set up the other app")).toBeNull();
  await user.click(toggle(READ));
  await waitFor(() => expect(toggle(READ)).toBeChecked());
  expect(toggle(CHANGE)).not.toBeChecked();
});

it("gives what an app needs to connect", async () => {
  const user = await show();
  await user.click(toggle(READ));
  await user.click(await screen.findByRole("button", { name: "Copy command" }));
  expect(await navigator.clipboard.readText()).toContain("claude mcp add --scope user meeting-desk -- '/Applications/Meeting Desk.app/");
  await user.click(screen.getByRole("button", { name: "Copy configuration" }));
  const copied = JSON.parse(await navigator.clipboard.readText()) as { mcpServers: Record<string, { args: string[] }> };
  expect(copied.mcpServers["meeting-desk"]?.args).toHaveLength(1);
});

it("shows who is connected, by a name nobody has checked", async () => {
  const user = await show();
  await user.click(toggle(READ));
  expect(await screen.findByText("No app is connected.")).toBeInTheDocument();
  expect(screen.getByText(/what the apps call themselves/)).toBeInTheDocument();
  act(() => {
    backend.state.aiApps = [
      { id: 1, name: "Some App", sinceMs: Date.now() },
      { id: 2, name: null, sinceMs: Date.now() },
    ];
    backend.emit("ai-apps-changed");
  });
  expect(await screen.findByText("“Some App”")).toBeInTheDocument();
  expect(screen.getByText("An app that gave no name")).toBeInTheDocument();
});

it("stays off when access could not be started", async () => {
  const user = await show();
  backend.failNext("set_ai_apps_access", { code: "storage_unavailable", message: "Access for AI apps could not be started.", action: null });
  await user.click(toggle(READ));
  await waitFor(() => expect(useToasts.getState().toasts).toHaveLength(1));
  expect(toggle(READ)).not.toBeChecked();
});
