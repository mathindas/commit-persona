import js from "@eslint/js";
import ts from "typescript-eslint";
import svelte from "eslint-plugin-svelte";
export default [
  js.configs.recommended,
  ...ts.configs.recommended,
  ...svelte.configs.recommended,
  {
    files: ["**/*.svelte"],
    languageOptions: {
      globals: {
        HTMLDialogElement: "readonly",
        HTMLSelectElement: "readonly",
        HTMLHeadingElement: "readonly",
        HTMLInputElement: "readonly",
        HTMLButtonElement: "readonly",
        HTMLDivElement: "readonly",
        HTMLElement: "readonly",
        KeyboardEvent: "readonly",
        Node: "readonly",
        Event: "readonly",
        requestAnimationFrame: "readonly",
        SubmitEvent: "readonly",
        window: "readonly",
        document: "readonly",
        localStorage: "readonly",
      },
      parserOptions: { parser: ts.parser, extraFileExtensions: [".svelte"] },
    },
  },
];
