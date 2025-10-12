import globals from "globals";
import pluginReact from "eslint-plugin-react";
import js from "@eslint/js"; // built-in modern rules

export default [
  js.configs.recommended,

  // React plugin recommended config first
  pluginReact.configs.flat.recommended,
  // Then your custom overrides
  {
    files: ["**/*.{js,mjs,cjs,jsx}"],
    languageOptions: {
      globals: globals.browser,
    },
    settings: {
      react: {
        version: "detect",      // Automatically detect React version
        jsxRuntime: "automatic" // Use new JSX transform
      },
    },
    rules: {
      "react/react-in-jsx-scope": "off", // No need to import React manually
      "no-unused-vars": ["warn", { "argsIgnorePattern": "^_", "varsIgnorePattern": "^_" }],
      "indent": ["error", 2],                 // 2-space indentation
      "semi": ["error", "always"],            // require semicolons
      "quotes": ["error", "double"],          // enforce double quotes
      "object-curly-spacing": ["error", "always"],
      "array-bracket-spacing": ["error", "never"],
      "space-before-function-paren": ["error", "never"],
      "keyword-spacing": ["error", { before: true, after: true }],
      "comma-spacing": ["error", { before: false, after: true }]
    },
  },
];
