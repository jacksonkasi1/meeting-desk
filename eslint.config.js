import js from "@eslint/js";
import reactHooks from "eslint-plugin-react-hooks";
import tseslint from "typescript-eslint";

export default tseslint.config(
  { ignores: ["dist", "target", "node_modules", "crates", "src-tauri", "src/types/generated"] },
  js.configs.recommended,
  ...tseslint.configs.strict,
  reactHooks.configs.flat["recommended-latest"],
  {
    files: ["src/**/*.{ts,tsx}"],
    rules: {
      "no-console": "error",
      // Components reach the backend only through services/api.ts.
      "no-restricted-imports": [
        "error",
        { patterns: [{ group: ["@tauri-apps/*"], message: "Use services/api.ts." }] },
      ],
    },
  },
  { files: ["src/services/**"], rules: { "no-restricted-imports": "off" } },
  {
    files: ["tests/ui/*.mjs"],
    languageOptions: { globals: { document: "readonly", window: "readonly", console: "readonly", process: "readonly", URL: "readonly" } },
  },
);
