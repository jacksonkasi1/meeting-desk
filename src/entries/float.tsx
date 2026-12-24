import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Float } from "@/features/float/float";
import "@/styles/index.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Float />
    </StrictMode>,
  );
}
