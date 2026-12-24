import type { Editor } from "@tiptap/react";
import { Floating } from "./floating";
import { StyleList } from "./style-list";
import type { useInsertMenu } from "./use-insert-menu";

/** Opens where "/" was typed, and narrows down with every letter after it. */
export function InsertMenu({ editor, menu }: { editor: Editor; menu: ReturnType<typeof useInsertMenu> }) {
  if (!menu.open || !menu.at) return null;
  return (
    <Floating editor={editor} label="Insert" at={{ from: menu.at.from, to: menu.at.from }} onClose={menu.close}>
      <StyleList
        label="Insert"
        styles={menu.found}
        active={menu.active}
        onActive={menu.move}
        onChoose={menu.choose}
      />
    </Floating>
  );
}
