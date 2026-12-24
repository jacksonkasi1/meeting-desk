import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { beforeEach, expect, it } from "vitest";
import { CallNotice } from "@/features/calls/call-notice";
import { Float } from "@/features/float/float";
import { CallReminderSettings } from "@/features/settings/call-reminders";
import { useNav } from "@/stores/nav";
import { useSettings } from "@/stores/settings";
import type { CallNotice as Notice } from "@/types";
import { backend } from "./mock/backend";
import { bus } from "./mock/bus";
import { makeFloatStatus } from "./mock/commands-floating";
import { button } from "./render-app";

const OFFER: Notice = { id: 1, question: "record", app: "Zoom", icon: null, quiet: false, stopsSoon: false };
const ENDED: Notice = { ...OFFER, id: 2, question: "stop" };
const tell = (notice: Notice | null) => act(async () => bus.emit("call-notice", notice));
const answers = () => backend.called("answer_call_notice");

beforeEach(() => {
  backend.reset();
  useNav.setState({ route: { name: "meetings" } });
});

it("offers to record a call, and records only when a person says so", async () => {
  const { container } = render(<CallNotice />);
  await waitFor(() => expect(backend.called("call_notice")).toHaveLength(1));
  expect(container).toBeEmptyDOMElement();
  await tell(OFFER);
  expect(screen.getByRole("status")).toHaveTextContent("Record this call?Zoom is using the microphone.");
  expect((await axe.run(container)).violations).toEqual([]);
  fireEvent.click(button("Not Now"));
  expect(answers()).toEqual([{ id: 1, yes: false }]);
  await waitFor(() => expect(container).toBeEmptyDOMElement());
  expect(backend.called("start_recording")).toHaveLength(0);

  await tell({ ...OFFER, id: 3 });
  fireEvent.click(button("Record"));
  expect(useNav.getState().route.name).toBe("recording");
  await waitFor(() => expect(backend.called("start_recording")).toHaveLength(1));
  // Answered, but without a second start by the Notetaker.
  expect(answers()[1]).toEqual({ id: 3, yes: false });
});

it("takes the offer away after a few seconds", async () => {
  const { container } = render(<CallNotice />);
  await tell(OFFER);
  expect(button("Record")).toBeInTheDocument();
  await tell({ ...OFFER, quiet: true });
  expect(container).toBeEmptyDOMElement();
});

it("asks whether to stop, and says when it will stop by itself", async () => {
  render(<CallNotice />);
  await tell(ENDED);
  expect(screen.getByRole("status")).toHaveTextContent("Stop recording?The Zoom call has ended.");
  expect(screen.queryByText(/in a few seconds/)).toBeNull();
  await tell({ ...ENDED, stopsSoon: true });
  expect(screen.getByText(/Recording stops in a few seconds/)).toBeInTheDocument();
  fireEvent.click(button("Keep Recording"));
  await tell({ ...ENDED, id: 4 });
  fireEvent.click(button("Stop"));
  expect(answers()).toEqual([{ id: 2, yes: false }, { id: 4, yes: true }]);
});

it("shows a question that came before the window", async () => {
  const listed = backend.invoke;
  backend.invoke = async (command, args) => (command === "call_notice" ? OFFER : listed.call(backend, command, args));
  try {
    render(<CallNotice />);
    expect(await screen.findByText("Record this call?")).toBeInTheDocument();
  } finally {
    backend.invoke = listed;
  }
});

it("asks on the floating control, but never over a dictation", async () => {
  render(<Float />);
  await screen.findByRole("img", { name: "Meeting Desk" });
  const show = (status: object) => act(async () => bus.emit("float-status", { ...makeFloatStatus(), ...status }));
  const icon = "data:image/png;base64,AA==";
  await show({ form: "call", call: { ...OFFER, icon } });
  const bar = screen.getByRole("region", { name: "Call in Zoom" });
  expect(bar.querySelector("img")).toHaveAttribute("src", icon);
  fireEvent.click(button("Start Notetaker"));
  fireEvent.click(button("Not now"));
  expect(answers()).toEqual([{ id: 1, yes: true }, { id: 1, yes: false }]);
  await show({ form: "card", call: ENDED });
  fireEvent.click(button("Stop"));
  expect(answers()[2]).toEqual({ id: 2, yes: true });
  await show({ form: "live", call: OFFER, dictation: { phase: "listening", id: 1, held: false, waitingForModel: false } });
  // The card leaves first.
  await waitFor(() => expect(screen.queryByText("Stop recording?")).toBeNull());
});

it("keeps a quiet offer on the Notetaker button until the call ends", async () => {
  render(<Float />);
  await screen.findByRole("img", { name: "Meeting Desk" });
  const show = (status: object) => act(async () => bus.emit("float-status", { ...makeFloatStatus(), ...status }));
  await show({ form: "open", call: { ...OFFER, quiet: true } });
  fireEvent.click(button("Record Zoom call"));
  expect(backend.called("float_press")).toEqual([{ action: "notetaker" }]);
  await show({ form: "open", call: null });
  expect(button("Start Notetaker")).toBeInTheDocument();
});

it("has a switch for each question, and stops unasked only if that is turned on", async () => {
  await useSettings.getState().load();
  function Panel() {
    const { settings, update } = useSettings();
    return settings && <CallReminderSettings settings={settings} update={(patch) => void update(patch)} />;
  }
  render(<Panel />);
  const user = userEvent.setup();
  const toggle = (name: string) => screen.getByRole("switch", { name });
  const saved = () => backend.state.settings.callReminders;
  expect(toggle("Stop without an answer")).not.toBeChecked();
  await user.click(toggle("Stop without an answer"));
  await waitFor(() => expect(saved().stopUnasked).toBe(true));
  await user.click(toggle("Offer to record calls"));
  await user.click(toggle("Ask to stop when a call ends"));
  await waitFor(() => expect(saved()).toEqual({ offer: false, askToStop: false, stopUnasked: true }));
  expect(screen.queryByRole("switch", { name: "Stop without an answer" })).toBeNull();
});
