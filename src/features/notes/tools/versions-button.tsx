import { History } from "lucide-react";
import { useEffect, useId, useRef } from "react";
import { createPortal } from "react-dom";
import { IconButton } from "@/components/ui/icon-button";
import { useStaying } from "@/hooks/use-staying";
import { hidePanel, showPanel, useSidePanel } from "@/stores/side-panel";
import { ROUND } from "./round";
import { VersionsPanel, type VersionsPanelProps } from "./versions-panel";

interface VersionsButtonProps extends Omit<VersionsPanelProps, "open" | "onClose"> {
  onOpen?: () => void;
}

/** Opens the earlier states of a text beside it. They go when the text leaves the screen. */
export function VersionsButton({ onOpen, ...panel }: VersionsButtonProps) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const slot = useSidePanel((s) => s.slot);
  const open = useSidePanel((s) => s.owner === id);
  const stays = useStaying(open);
  const returning = useRef(false);
  useEffect(() => () => hidePanel(id), [id]);
  const show = () => {
    onOpen?.();
    showPanel(id);
  };
  const close = () => {
    returning.current = true;
    hidePanel(id);
  };
  // Only now: the button is out of reach as long as an earlier text is read.
  useEffect(() => {
    if (open || !returning.current) return;
    returning.current = false;
    button.current?.focus({ preventScroll: true });
  }, [open]);
  return (
    <>
      <IconButton
        ref={button}
        label={panel.label}
        aria-expanded={open}
        onClick={open ? close : show}
        className={ROUND}
      >
        <History />
      </IconButton>
      {slot && stays && createPortal(<VersionsPanel {...panel} open={open} onClose={close} />, slot)}
    </>
  );
}
