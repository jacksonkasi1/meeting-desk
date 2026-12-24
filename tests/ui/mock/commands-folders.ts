import type { MeetingOverview } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";
import { fail, found } from "./fail";
import { type State, transcriptOf } from "./state";

const folderOf = (state: State, id: string) => found(state.folders.find((f) => f.id === id));

function refuseDuplicate(state: State, name: string, except?: string): void {
  const same = (f: { id: string; name: string }) =>
    f.id !== except && f.name.toLowerCase() === name.toLowerCase();
  if (state.folders.some(same)) fail("invalid_state", "There is already a folder with that name.");
}

function overview(state: State, id: string): MeetingOverview {
  const meeting = found(state.meetings.find((m) => m.id === id));
  const transcript = transcriptOf(state, id);
  const told = state.summaries.get(id)?.summary?.overview;
  const audioAvailable = meeting.audioState === "available";
  return {
    meetingId: id,
    speakers: transcript?.speakers.map((s) => s.name) ?? [],
    opening: told ?? transcript?.segments.slice(0, 4).map((s) => s.text).join(" ") ?? "",
    summarised: !!told,
    audioBytes: audioAvailable ? meeting.durationMs * 32 : 0,
    audioAvailable,
    audioPath: audioAvailable
      ? `/Users/me/Library/Application Support/com.meetingdesk.app/audio/${id}`
      : null,
  };
}

/** Folders, and what can be told about a meeting without opening it. */
export const folderCommands: Commands = {
  list_folders: (state) =>
    state.folders.map((f) => ({
      ...f,
      meetingCount: state.meetings.filter((m) => m.folderId === f.id).length,
    })),
  create_folder: (state, { name }) => {
    refuseDuplicate(state, name);
    const folder = { id: `f-${state.folders.length}-${name}`, name, icon: "folder", color: "gray" } as const;
    state.folders.push(folder);
    bus.emit("meetings-changed");
    return { ...folder, meetingCount: 0 };
  },
  rename_folder: (state, { id, name }) => {
    refuseDuplicate(state, name, id);
    folderOf(state, id).name = name;
    bus.emit("meetings-changed");
    return null;
  },
  set_folder_look: (state, { id, icon, color }) => {
    Object.assign(folderOf(state, id), { icon, color });
    bus.emit("meetings-changed");
    return null;
  },
  delete_folder: (state, { id }) => {
    state.folders.splice(state.folders.indexOf(folderOf(state, id)), 1);
    for (const meeting of state.meetings) if (meeting.folderId === id) meeting.folderId = null;
    bus.emit("meetings-changed");
    return null;
  },
  set_meeting_folder: (state, { meetingId, folderId }) => {
    found(state.meetings.find((m) => m.id === meetingId)).folderId = folderId;
    bus.emit("meetings-changed");
    return null;
  },
  meeting_overview: (state, { id }) => overview(state, id),
  reveal_meeting_audio: () => null,
};
