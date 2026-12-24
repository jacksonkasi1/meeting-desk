import { useEffect, useState } from "react";
import { placeOf } from "@/services/notes-place";
import type { TextKey } from "@/stores/texts";

/** The contents of a picture in the notes, once they are here. */
export function useKeptPicture(textKey: TextKey, id: string) {
  const [url, setUrl] = useState<string>();
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    let wanted = true;
    placeOf(textKey).picture(id).then(
      (found) => wanted && setUrl(found),
      () => wanted && setBroken(true),
    );
    return () => {
      wanted = false;
    };
  }, [textKey, id]);
  return { url, broken, fail: () => setBroken(true) };
}
