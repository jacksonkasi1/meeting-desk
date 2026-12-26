import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const at = (path: string) => fileURLToPath(new URL(path, import.meta.url));

// The mock backend replaces the Tauri modules themselves, so nothing under
// src/ refers to it and a production build cannot pick it up.
const mockTauri = {
  "@tauri-apps/api/core": at("./tests/ui/mock/core.ts"),
  "@tauri-apps/api/event": at("./tests/ui/mock/event.ts"),
};

export default defineConfig(({ mode, command }) => {
  const mocked = mode === "mock" || mode === "test";
  if (mocked && command === "build") {
    throw new Error("The mock backend must never be built into a bundle.");
  }
  return {
    base: "./",
    plugins: [react(), tailwindcss()],
    clearScreen: false,
    resolve: { alias: { "@": at("./src"), ...(mocked ? mockTauri : {}) } },
    server: {
      port: 1420,
      strictPort: true,
      watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
    },
    // A page for each kind of window. Nothing else is split: without a network it
    // would save nothing.
    build: {
      target: "safari16",
      chunkSizeWarningLimit: 800,
      rollupOptions: {
        input: {
          main: at("./index.html"),
          float: at("./float.html"),
          notetaker: at("./notetaker.html"),
          quickNotes: at("./quick-notes.html"),
          rewrite: at("./rewrite.html"),
        },
      },
    },
    test: {
      environment: "jsdom",
      include: ["tests/ui/**/*.test.{ts,tsx}"],
      setupFiles: ["tests/ui/setup.ts"],
      css: false,
    },
  };
});
