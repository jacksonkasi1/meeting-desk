import { useEffect, useState } from "react";
import { api } from "@/services/api";

/** The contents of a picture in the notes, once they are here. */
export function useKeptPicture(meetingId: string, id: string) {
  const [url, setUrl] = useState<string>();
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    let wanted = true;
    api.notePicture(meetingId, id).then(
      (found) => wanted && setUrl(found),
      () => wanted && setBroken(true),
    );
    return () => {
      wanted = false;
    };
  }, [meetingId, id]);
  return { url, broken, fail: () => setBroken(true) };
}
