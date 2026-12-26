import type { AppError } from "@/types";
import { bus } from "./bus";
import { aiAppsCommands } from "./commands-ai-apps";
import { assistantCommands, haltAssistant } from "./commands-assistant";
import { deskCommands } from "./commands-desk";
import { floatingCommands, haltDictation } from "./commands-floating";
import { folderCommands } from "./commands-folders";
import { meetingCommands } from "./commands-meetings";
import { notesCommands } from "./commands-notes";
import { onlineCommands } from "./commands-online";
import { haltPlayback, playbackCommands } from "./commands-playback";
import { quickNoteCommands } from "./commands-quick-notes";
import { resetRewrite, rewriteCommands } from "./commands-rewrite";
import { halt, recordingCommands } from "./commands-recording";
import { settingsCommands } from "./commands-settings";
import { storageCommands } from "./commands-storage";
import { summaryCommands } from "./commands-summary";
import { transcriptCommands } from "./commands-transcript";
import { trashCommands } from "./commands-trash";
import { makeState, type Scenario, type State } from "./state";

// Arguments arrive untyped over IPC, as they do in the real backend.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type Args = Record<string, any>;
export type Commands = Record<string, (state: State, args: Args) => unknown>;

const COMMANDS: Commands = {
  ...meetingCommands,
  ...trashCommands,
  ...folderCommands,
  ...floatingCommands,
  ...recordingCommands,
  ...transcriptCommands,
  ...playbackCommands,
  ...settingsCommands,
  ...storageCommands,
  ...aiAppsCommands,
  ...onlineCommands,
  ...summaryCommands,
  ...notesCommands,
  ...quickNoteCommands,
  ...assistantCommands,
  ...deskCommands,
  ...rewriteCommands,
};

const fromUrl = new URLSearchParams(window.location.search).get("scenario") as Scenario | null;

export const backend = {
  state: makeState(fromUrl ?? "default"),
  calls: [] as { command: string; args: Args }[],
  failures: new Map<string, AppError>(),

  reset(scenario: Scenario = "default"): void {
    halt();
    haltAssistant();
    haltDictation();
    haltPlayback();
    resetRewrite();
    this.state = makeState(scenario);
    this.calls = [];
    this.failures.clear();
  },
  /** Makes the next call of a command reject. */
  failNext(command: string, error: AppError): void {
    this.failures.set(command, error);
  },
  called(command: string): Args[] {
    return this.calls.filter((c) => c.command === command).map((c) => c.args);
  },
  async invoke(command: string, args: Args): Promise<unknown> {
    this.calls.push({ command, args });
    const failure = this.failures.get(command);
    if (failure) {
      this.failures.delete(command);
      throw failure;
    }
    const run = COMMANDS[command];
    if (!run) throw new Error(`The mock has no command ${command}`);
    return run(this.state, args);
  },
  emit: bus.emit,
};
