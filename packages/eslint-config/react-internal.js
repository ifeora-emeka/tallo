import pluginReactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import { config as baseConfig } from "./base.js";

/**
 * A custom ESLint configuration for React libraries in this repo (no DOM).
 *
 * @type {import("eslint").Linter.Config[]} */
export const config = [
  ...baseConfig,
  {
    languageOptions: {
      globals: {
        // No DOM or browser globals: Tallo framework code runs without a browser (ARCHITECTURE §17, P2).
        ...globals.es2021,
      },
    },
  },
  pluginReactHooks.configs.flat.recommended,
];
