import { screen, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { button, renderApp } from "./render-app";
import type { Scenario } from "./mock/state";

export const panel = () => screen.getByRole("complementary", { name: "Assistant" });
export const pane = () => within(panel());
export const field = () => screen.getByRole("textbox", { name: "Ask the Assistant" });
export const chip = () => screen.getByRole("button", { name: /^Asking about/ });

/** The answer is written word by word, which takes a while on a busy machine. */
export const answered = () => screen.findByRole("button", { name: "Send" }, { timeout: 4000 });

/** Beside the vendor review, or beside the list of meetings. */
export async function openPanel(scenario: Scenario = "assistant", meeting = true): Promise<UserEvent> {
  const user = await renderApp(scenario);
  if (meeting) {
    await user.click(await screen.findByRole("button", { name: "Vendor onboarding review" }));
    await screen.findByRole("tab", { name: "Transcript" });
  }
  await user.keyboard("{Meta>}j{/Meta}");
  await screen.findByRole("complementary", { name: "Assistant" });
  return user;
}

export async function openEarlier(user: UserEvent, title: string): Promise<void> {
  await user.click(await screen.findByRole("button", { name: "Conversations" }));
  const list = within(screen.getByRole("navigation", { name: "Conversations" }));
  await user.click(list.getByRole("button", { name: title }));
  await screen.findByRole("group", { name: "Conversation" });
}

export async function openChange(kind: string): Promise<UserEvent> {
  const user = await openPanel("assistant-changes");
  await openEarlier(user, kind === "all" ? "Tidy this meeting" : `Change: ${kind}`);
  return user;
}

export { button };
