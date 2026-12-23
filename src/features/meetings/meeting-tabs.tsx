import type { ReactNode } from "react";
import { Tabs } from "@/components/ui/tabs";
import { FolderHeading } from "@/features/folders/folder-heading";
import { FolderList } from "@/features/folders/folder-list";
import { useFolder } from "@/stores/folders";
import { type MeetingsTab, useFilters } from "./filters";

/** Every meeting by day, or the folders and what is in them. */
export function MeetingTabs({ list }: { list: ReactNode }) {
  const { tab, folderId, show } = useFilters();
  const folder = useFolder(folderId);
  const folders = folder ? (
    <>
      <FolderHeading folder={folder} onLeave={() => show("folders")} />
      {list}
    </>
  ) : (
    <FolderList onOpen={(id) => show("folders", id)} />
  );
  return (
    <Tabs<MeetingsTab>
      label="Meetings"
      value={tab}
      onChange={(next) => show(next)}
      tabs={[
        { id: "all", label: "All meetings", content: list },
        { id: "folders", label: "Folders", content: folders },
      ]}
    />
  );
}
