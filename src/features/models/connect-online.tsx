import { Confirm } from "@/components/ui/confirm";
import { ONLINE_APPS } from "@/lib/online-apps";
import { connectOnline } from "@/stores/online";
import type { OnlineApp } from "@/types";

/** Says what is sent, and to whom, before anything is. */
export function ConnectOnline({ app, onClose }: { app: OnlineApp; onClose: () => void }) {
  const { name, company, terms } = ONLINE_APPS[app];
  return (
    <Confirm
      title={`Connect ${name}?`}
      confirmLabel="Connect"
      tone="primary"
      onConfirm={() => connectOnline(app)}
      onClose={onClose}
    >
      <p>
        What you ask, and the parts of your meetings, notes and names needed to answer, are sent
        to {company}. Recordings (sound) are never sent.
      </p>
      <p>
        It also writes the summaries and titles of new meetings, so their words are sent too. You
        can turn that off after connecting.
      </p>
      <p>{terms}</p>
      <p>Check that your organisation allows this before you use it for confidential meetings.</p>
    </Confirm>
  );
}
