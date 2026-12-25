import { ONLINE_APPS } from "@/lib/online-apps";
import type { OnlineApp, OnlineState } from "@/types";

interface Known {
  app: OnlineApp;
  state?: OnlineState;
  connected: boolean;
  blocked: boolean;
  checking: boolean;
}

/** How things stand with an app, and what a person can do about it. */
export function onlineStatus({ app, state, connected, blocked, checking }: Known): string {
  const { name, comesWith } = ONLINE_APPS[app];
  switch (state) {
    case "not_installed":
      return `Not installed. To use it, install ${comesWith} first.`;
    case "signed_out":
      return "You are signed out. Sign in, then check again.";
    case "failed":
      return `${name} didn't answer. Open ${comesWith} once, then check again.`;
    case "ready":
      return connected ? "Connected" : "Ready to connect";
    case undefined:
      if (connected) return "Connected";
      return checking && !blocked ? "Checking…" : "Not connected";
  }
}
