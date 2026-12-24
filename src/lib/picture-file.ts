import type { AppError } from "@/types";

const TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];
const MAX_BYTES = 10 * 1024 * 1024;

const refused = (message: string, action: string): AppError => ({
  code: "invalid_input",
  message,
  action,
});

/** The picture on the clipboard, if that is what was copied. */
export function pastedPicture(data: DataTransfer): File | null {
  const picture = [...data.files].find((file) => file.type.startsWith("image/"));
  if (!picture) return null;
  const text = data.getData("text/plain").trim();
  // Some apps add a picture of the text that was copied. A file adds its name.
  return !text || text === picture.name ? picture : null;
}

/** The contents as base64, or the reason it cannot be used. */
export function readPicture(file: File): Promise<string> {
  if (!TYPES.includes(file.type)) {
    return Promise.reject(refused("This kind of picture can't be added.", "Use a PNG, JPEG, GIF or WebP picture."));
  }
  if (file.size > MAX_BYTES) {
    return Promise.reject(refused("This picture is too large.", "Use one of up to 10 MB."));
  }
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).replace(/^[^,]*,/, ""));
    reader.onerror = () => reject(refused("The picture couldn't be read.", "Copy it again."));
    reader.readAsDataURL(file);
  });
}
