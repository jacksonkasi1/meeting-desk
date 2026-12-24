import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QuickNotes } from "@/features/quick-notes/quick-notes";
import "@/styles/index.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <QuickNotes />
    </StrictMode>,
  );
}
