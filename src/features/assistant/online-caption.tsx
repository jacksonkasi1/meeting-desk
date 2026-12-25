import { ONLINE_APPS } from "@/lib/online-apps";
import { useOnlineModel } from "@/stores/online";
import { useSettings } from "@/stores/settings";

/** One quiet line under the field while the answers do not come from this Mac. */
export function OnlineCaption() {
  const online = useOnlineModel();
  const blocked = useSettings((s) => s.settings?.blockNetwork ?? false);
  if (!online) return null;
  const { name } = ONLINE_APPS[online.app];
  return (
    <p className="px-1 text-caption text-muted">
      {blocked
        ? `Internet access is blocked in Settings › Privacy, so ${name} can't answer.`
        : `Answers come from ${name}, online.`}
    </p>
  );
}
