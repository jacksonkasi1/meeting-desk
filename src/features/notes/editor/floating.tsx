import type { Editor } from "@tiptap/react";
import { Popover as Radix } from "radix-ui";
import { type ReactNode, useMemo } from "react";
import { cn } from "@/lib/cn";
import type { Range } from "./touched";

interface FloatingProps {
  editor: Editor;
  label: string;
  role?: string;
  /** The words it belongs to. */
  at: Range;
  side?: "top" | "bottom" | "left";
  align?: "start" | "center";
  onClose?: () => void;
  /** Only something to type in takes the keyboard from the notes. */
  takesKeyboard?: boolean;
  /** Without a ground of its own. */
  bare?: boolean;
  className?: string;
  children: ReactNode;
}

const stay = (event: Event) => event.preventDefault();

/** A small panel beside some words of the notes, which keep the keyboard. */
export function Floating(props: FloatingProps) {
  const { editor, label, role, at, side = "bottom", align = "start", onClose, takesKeyboard, bare, className, children } = props;
  const { from, to } = at;
  const anchor = useMemo(
    () => ({ current: { getBoundingClientRect: () => rectOf(editor, from, to), contextElement: editor.view.dom } }),
    [editor, from, to],
  );
  return (
    <Radix.Root open onOpenChange={(open) => !open && onClose?.()}>
      <Radix.Anchor virtualRef={anchor} />
      <Radix.Portal>
        <Radix.Content
          role={role}
          aria-label={label}
          side={side}
          align={align}
          sideOffset={6}
          collisionPadding={8}
          hideWhenDetached
          onOpenAutoFocus={takesKeyboard ? undefined : stay}
          onCloseAutoFocus={stay}
          // A click on a button must not end the selection it is for.
          onMouseDown={takesKeyboard ? undefined : (event) => event.preventDefault()}
          className={cn("z-50 outline-none animate-fade-in", !bare && "rounded-card bg-raised shadow-pop", className)}
        >
          {children}
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}

function rectOf(editor: Editor, from: number, to: number): DOMRect {
  const size = editor.state.doc.content.size;
  const start = editor.view.coordsAtPos(Math.min(from, size), 1);
  const end = editor.view.coordsAtPos(Math.min(to, size), -1);
  // Over several lines it belongs to the whole width of them.
  const left = Math.min(start.left, end.left);
  const right = Math.max(start.right, end.right);
  return new DOMRect(left, start.top, right - left, end.bottom - start.top);
}
