import type { AiAppsInfo } from "@/types";
import type { Commands } from "./backend";
import { bus } from "./bus";

const HELPER = "/Applications/Meeting Desk.app/Contents/MacOS/meeting-desk-mcp";
const SOCKET = "/Users/me/Library/Application Support/com.meetingdesk.app/ai-apps/socket";

export const aiAppsCommands: Commands = {
  ai_apps_info: (state): AiAppsInfo => ({
    configuration: JSON.stringify({ mcpServers: { "meeting-desk": { command: HELPER, args: [SOCKET] } } }, null, 2),
    command: `claude mcp add --scope user meeting-desk -- '${HELPER}' '${SOCKET}'`,
    connected: state.settings.aiApps.read ? [...state.aiApps] : [],
  }),
  set_ai_apps_access: (state, { access }) => {
    state.settings = {
      ...state.settings,
      aiApps: { read: access.read, change: access.read && access.change },
    };
    if (!access.read) state.aiApps = [];
    bus.emit("settings-changed");
    bus.emit("ai-apps-changed");
    return state.settings;
  },
};
