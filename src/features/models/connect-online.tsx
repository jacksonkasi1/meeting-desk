import { Confirm } from "@/components/ui/confirm";
import { ONLINE_APPS } from "@/lib/online-apps";
import { connectOnline } from "@/stores/online";
import type { OnlineApp } from "@/types";

/** Says what is sent, and to whom, before anything is. */
export function ConnectOnline({ app, onClose }: { app: OnlineApp; onClose: () => void }) {
  const { name, company, terms, seesPictures } = ONLINE_APPS[app];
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
        to {company}. This sends no sound: voice to text is a separate choice.
      </p>
      <p>
        It also writes the summaries and titles of new meetings, so their words are sent too. You
        can turn that off after connecting.
      </p>
      <p>
        {seesPictures
          ? "The pictures in your notes of a meeting are sent too, for questions about that meeting and for its summary. You can turn that off as well."
          : `Pictures in your notes are not sent: ${name} takes only text here.`}
      </p>
      <p>{terms}</p>
      <p>Check that your organisation allows this before you use it for confidential meetings.</p>
    </Confirm>
  );
}
