import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Notetaker } from "@/features/notetaker/notetaker";
import "@/styles/index.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Notetaker />
    </StrictMode>,
  );
}
