import { useCallback, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Row, RowGroup } from "@/components/ui/rows";
import { Switch } from "@/components/ui/switch";
import { api } from "@/services/api";
import { attempt } from "@/stores/toasts";
import { DictationList } from "./dictation-list";
import type { PanelProps } from "./panel";

/** Whether dictations are kept, and those that are. */
export function DictationHistory({ settings: { dictationHistory: on }, update }: PanelProps) {
  const [open, setOpen] = useState(false);
  const [asking, setAsking] = useState(false);
  /** Some can be left from before it was switched off. */
  const [some, setSome] = useState(false);
  const look = useCallback(
    () =>
      api.listDictations().then((all) => all.length > 0, () => true).then((found) => {
        setSome(found);
        return found;
      }),
    [],
  );
  useEffect(() => void look(), [look]);

  const change = async (next: boolean) => {
    if (!next && (await look())) setAsking(true);
    else update({ dictationHistory: next });
  };
  const turnOff = async (clears: boolean) => {
    if (clears && (await attempt(api.clearDictations)) === undefined) return;
    if (clears) setSome(false);
    update({ dictationHistory: false });
    setAsking(false);
  };
  const close = () => {
    setOpen(false);
    void look();
  };

  return (
    <RowGroup title="History">
      <Row
        title="Keep what I dictate"
        description="The last 500 dictations of up to 30 days, encrypted on this Mac. Nothing you dictate into a password field is kept."
      >
        <Switch label="Keep what I dictate" checked={on} onChange={(next) => void change(next)} />
      </Row>
      {(on || some) && (
        <Row title="Your dictations">
          <Button size="sm" onClick={() => setOpen(true)}>Show</Button>
        </Row>
      )}
      {open && <DictationList onClose={close} />}
      {asking && (
        <Dialog
          open
          onOpenChange={(next) => !next && setAsking(false)}
          title="Delete your dictations too?"
          className="max-w-sm"
          footer={
            <>
              <Button onClick={() => void turnOff(false)}>Keep Them</Button>
              <Button variant="danger" onClick={() => void turnOff(true)}>Delete Them</Button>
            </>
          }
        >
          <p className="text-muted">
            New ones are no longer kept. Those you keep now go by themselves after 30 days.
          </p>
        </Dialog>
      )}
    </RowGroup>
  );
}
