import { Check, ChevronDown, SlidersHorizontal } from "lucide-react";
import { useEffect } from "react";
import { Menu, MenuItem, MenuLabel, MenuSeparator } from "@/components/ui/menu";
import { useMenuChoice } from "@/hooks/use-menu-choice";
import { microphonesOf, toggleSource } from "@/lib/sources";
import type { SteadyStatus } from "@/stores/recording";
import { notifyError } from "@/stores/toasts";
import { SETUP_LABEL } from "./recording-setup";
import { showRecorderSetup } from "./recorder-setup";
import { PART } from "./recorder-styles";
import { useDevices } from "./use-devices";
import { useRecordingChanges } from "./use-recording-changes";

/** The small arrow of the control: the microphones there are, those in use ticked. */
export function RecorderMics({ status, disabled }: { status: SteadyStatus; disabled: boolean }) {
  const { onChoose, onCloseAutoFocus } = useMenuChoice();
  return (
    <Menu
      onClosed={onCloseAutoFocus}
      trigger={
        <button type="button" aria-label="Choose microphone" disabled={disabled} className={PART}>
          <ChevronDown aria-hidden />
        </button>
      }
    >
      <Microphones status={status} onSetup={() => onChoose(showRecorderSetup)} />
    </Menu>
  );
}

/** Asks for the devices only while the list is open. */
function Microphones({ status, onSetup }: { status: SteadyStatus; onSetup: () => void }) {
  const { devices } = useDevices();
  const { error, editMicrophones } = useRecordingChanges();
  useEffect(() => {
    if (error) notifyError(error);
  }, [error]);
  const used = microphonesOf(status.sources);
  return (
    <>
      <MenuLabel>Microphone</MenuLabel>
      {devices?.map(({ id, name }) => {
        const on = used.some((source) => source.deviceId === id);
        return (
          <MenuItem
            key={id}
            role="menuitemcheckbox"
            aria-checked={on}
            // The list stays, so that a second microphone can be added.
            onSelect={(event) => {
              event.preventDefault();
              void editMicrophones((microphones) => toggleSource(microphones, id));
            }}
          >
            <span className="min-w-0 flex-1 truncate">{name}</span>
            <Check aria-hidden className={on ? "text-accent-text!" : "invisible"} />
          </MenuItem>
        );
      })}
      <MenuSeparator />
      <MenuItem onSelect={onSetup}>
        <SlidersHorizontal aria-hidden />
        {SETUP_LABEL}…
      </MenuItem>
    </>
  );
}
