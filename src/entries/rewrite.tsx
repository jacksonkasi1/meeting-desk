import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RewriteCard } from "@/features/rewrite/rewrite-card";
import "@/styles/index.css";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <RewriteCard />
    </StrictMode>,
  );
}
