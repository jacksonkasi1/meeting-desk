import { Note } from "@/components/ui/note";

/** Why nothing can be downloaded or connected, and where that is changed. */
export function BlockedNote() {
  return (
    <Note className="mb-6">
      Internet access is blocked in Settings, under Privacy. Models can't be downloaded and online
      services can't be used until you allow it there.
    </Note>
  );
}
