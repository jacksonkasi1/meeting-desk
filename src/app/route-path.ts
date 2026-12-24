import type { Route } from "@/stores/nav";

const joined = (...parts: (string | number | undefined)[]): string =>
  parts.slice(0, parts.findLastIndex((part) => part !== undefined) + 1).join("/");

/** A route as `openRoute` reads it, to send it to the main window. */
export function pathOf(route: Route): string {
  switch (route.name) {
    case "recording":
      return joined("recording", route.part, route.startMs === undefined ? undefined : Math.round(route.startMs));
    case "transcript":
      return joined("transcript", route.id, route.part, route.segmentId);
    case "models":
      return joined("models", route.show);
    case "settings":
      return joined("settings", route.tab);
    default:
      return route.name;
  }
}
